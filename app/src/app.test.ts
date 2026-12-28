import { render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import App from "./App.svelte";
import type { Exam, Game, Monster, View } from "./api";

const invoke = vi.hoisted(() => vi.fn());
const listeners = vi.hoisted(() => new Map<string, (event: { payload: unknown }) => void>());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, then: (event: { payload: unknown }) => void) => {
    listeners.set(name, then);
    return () => listeners.delete(name);
  },
}));

const base: Game = {
  id: "fivem",
  name: "FiveM",
  found: true,
  open: false,
  verdict: { rating: "fair", reasons: ["Seu PC tem 8 GB de memória e o recomendado é 16 GB."], level: "lighter" },
  level: null,
  holds: false,
  measures: { without: null, with: null, level: null },
  gain: null,
  problem: null,
};
const viewWith = (fivem: Partial<Game> = {}): View => ({
  pc: { ram_gb: 8, cpu: "Intel(R) Core(TM) i3-4170", gpu: "NVIDIA GeForce GTX 750 Ti", vram_gb: 2 },
  games: [
    { ...base, ...fivem },
    { ...base, id: "gta-v", name: "GTA V", found: false },
    { ...base, id: "hogwarts", name: "Hogwarts Legacy" },
  ],
});

let answers: Record<string, () => unknown>;
beforeEach(() => {
  answers = { view: () => viewWith(), monster: () => monsterWith(), exam: () => exam };
  invoke.mockReset();
  invoke.mockImplementation(async (command: string) => answers[command]?.());
});
const calls = (command: string) => invoke.mock.calls.filter(([name]) => name === command);

async function openFiveM() {
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: /^FiveM/ }));
}

const exam: Exam = {
  parts: [
    {
      id: "disk",
      name: "Disco",
      state: "bad",
      found: "C: HD, 300 GB livres de 930.",
      advice: "Um SSD é a troca mais barata que mais muda o PC.",
      link: null,
    },
    {
      id: "gpu",
      name: "Placa de vídeo",
      state: "improve",
      found: "Radeon RX 580 Series, 8 GB. Driver de 06/2022.",
      advice: "O driver tem mais de um ano.",
      link: "amd-driver",
    },
    { id: "memory", name: "Memória", state: "good", found: "16 GB DDR4 em 2 pentes.", advice: null, link: null },
  ],
  slots: [{ mb: 8192, kind: "DDR4", speed: 3200, configured: 3200 }, null],
};
const monsterWith = (more: Partial<Monster> = {}): Monster => ({
  on: false,
  tunings: [
    { id: "energia", name: "Energia no máximo", about: "Não economiza.", done: false, suggested: true },
    { id: "modo-jogo", name: "Prioridade para o jogo", about: "Segura tarefas.", done: true, suggested: true },
    { id: "inicio:Discord", name: "Discord", about: "Não abre sozinho.", done: false, suggested: true },
    { id: "inicio:Mouse", name: "Mouse", about: "Não abre sozinho.", done: false, suggested: false },
  ],
  problem: null,
  ...more,
});

test("mostra o PC e o que esperar do jogo", async () => {
  await openFiveM();
  expect(await screen.findByText(/GTX 750 Ti/)).toBeVisible();
  expect(screen.getByText(/8 GB de memória, /)).toBeVisible();
  expect(screen.getByText("Deve rodar com o modo leve")).toBeVisible();
  expect(screen.getByText(/o recomendado é 16 GB/)).toBeVisible();
});

test("instala o nível indicado com um clique", async () => {
  answers.install = () => viewWith({ level: "lighter", holds: true });
  await openFiveM();
  expect(await screen.findByRole("radio", { name: /^Mais leve/ })).toBeChecked();
  await userEvent.click(screen.getByRole("button", { name: "Instalar modo leve" }));
  expect(calls("install")).toEqual([["install", { game: "fivem", level: "lighter" }]]);
  expect(await screen.findByText("Modo leve instalado: Mais leve")).toBeVisible();
  expect(screen.getByRole("button", { name: "Desfazer tudo" })).toBeEnabled();
});

test("troca de nível e desfaz", async () => {
  answers.view = () => viewWith({ level: "lighter", holds: true });
  answers.install = () => viewWith({ level: "lightest", holds: true });
  answers.undo = () => viewWith();
  await openFiveM();
  const change = await screen.findByRole("button", { name: "Trocar nível" });
  expect(change).toBeDisabled();
  await userEvent.click(screen.getByRole("radio", { name: /^O mais leve/ }));
  await userEvent.click(change);
  expect(calls("install")[0]).toEqual(["install", { game: "fivem", level: "lightest" }]);
  await userEvent.click(await screen.findByRole("button", { name: "Desfazer tudo" }));
  expect(calls("undo")).toEqual([["undo", { game: "fivem" }]]);
  expect(await screen.findByRole("button", { name: "Instalar modo leve" })).toBeVisible();
});

test("avisa que o jogo trocou as configurações", async () => {
  answers.view = () => viewWith({ level: "lighter", holds: false });
  await openFiveM();
  expect(await screen.findByText(/O jogo trocou parte das configurações/)).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Instalar de novo" }));
  expect(calls("install")[0]).toEqual(["install", { game: "fivem", level: "lighter" }]);
});

test("mostra o erro e deixa tentar de novo", async () => {
  answers.install = () => {
    throw "Feche o FiveM antes. Ele regrava as configurações quando fecha.";
  };
  await openFiveM();
  await userEvent.click(await screen.findByRole("button", { name: "Instalar modo leve" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Feche o FiveM antes");
  expect(screen.getByRole("button", { name: "Instalar modo leve" })).toBeEnabled();
});

test("jogo aberto: não deixa instalar e explica", async () => {
  answers.view = () => viewWith({ open: true });
  await openFiveM();
  expect(await screen.findByText(/Feche o FiveM para instalar/)).toBeVisible();
  expect(screen.getByRole("button", { name: "Instalar modo leve" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Medir agora" })).toBeEnabled();
});

test("jogo que nunca foi aberto", async () => {
  await openFiveM();
  await userEvent.click(await screen.findByRole("button", { name: /GTA V/ }));
  expect(screen.getByText(/Abra o jogo uma vez, feche e volte aqui/)).toBeVisible();
  expect(screen.queryByRole("button", { name: "Instalar modo leve" })).toBeNull();
});

test("mede e compara antes e depois", async () => {
  let finish!: (view: View) => void;
  answers.view = () => viewWith({ open: true });
  answers.measure = () => new Promise((resolve) => (finish = resolve));
  await openFiveM();
  await userEvent.click(await screen.findByRole("button", { name: "Medir agora" }));
  expect(screen.getByText(/volte para o jogo/)).toBeVisible();
  finish(
    viewWith({
      open: true,
      level: "lighter",
      holds: true,
      measures: { without: { average: 21.6, worst: 8 }, with: { average: 41, worst: 24 }, level: "lighter" },
      gain: 90,
    }),
  );
  expect(await screen.findByText("90% mais quadros por segundo")).toBeVisible();
  const before = screen.getByRole("group", { name: "Sem o modo leve" });
  expect(within(before).getByText("22")).toBeVisible();
  expect(before.querySelectorAll("rect")).toHaveLength(22);
});

test("não esconde quando ficou pior", async () => {
  answers.view = () =>
    viewWith({
      level: "light",
      holds: true,
      measures: { without: { average: 40, worst: 20 }, with: { average: 36, worst: 20 }, level: "light" },
      gain: -10,
    });
  await openFiveM();
  expect(await screen.findByText("10% menos quadros por segundo")).toBeVisible();
});

test("ampliador para os outros jogos", async () => {
  let finish!: () => void;
  answers.open_upscaler = () => new Promise<void>((resolve) => (finish = resolve));
  await openFiveM();
  await userEvent.click(await screen.findByRole("button", { name: /Outros jogos/ }));
  await userEvent.click(screen.getByRole("button", { name: "Abrir ampliador" }));
  listeners.get("download")!({ payload: { done: 5, total: 10 } });
  expect(await screen.findByRole("progressbar")).toHaveAttribute("value", "5");
  finish();
  await vi.waitFor(() => expect(screen.queryByRole("progressbar")).toBeNull());
  expect(screen.getByText(/Alt \+ Shift \+ A/)).toBeVisible();
});

test("atualiza quando a pessoa volta ao app", async () => {
  await openFiveM();
  await screen.findByText("Deve rodar com o modo leve");
  answers.view = () => viewWith({ open: true });
  window.dispatchEvent(new Event("focus"));
  expect(await screen.findByText(/Feche o FiveM para instalar/)).toBeVisible();
});

test("sem analisar o PC, não diz que um nível é o indicado", async () => {
  answers.view = () => ({ ...viewWith({ verdict: null }), pc: null });
  await openFiveM();
  expect(await screen.findByText(/Não consegui analisar este PC/)).toBeVisible();
  expect(screen.queryByText("Indicado para o seu PC")).toBeNull();
  expect(screen.getByRole("button", { name: "Instalar modo leve" })).toBeEnabled();
});

test("registro estragado: explica e não oferece mexer no jogo", async () => {
  answers.view = () => viewWith({ problem: "O registro deste jogo estragou." });
  await openFiveM();
  expect(await screen.findByRole("alert")).toHaveTextContent("O registro deste jogo estragou.");
  expect(screen.queryByRole("button", { name: "Instalar modo leve" })).toBeNull();
});

test("arquivo sumiu com o modo leve instalado: diz que o original está guardado", async () => {
  answers.view = () => viewWith({ found: false, level: "light" });
  await openFiveM();
  expect(await screen.findByText(/As configurações originais continuam guardadas/)).toBeVisible();
});

test("exame: diz quantas coisas seguram o PC, o pior primeiro, e abre a página do driver", async () => {
  render(App);
  expect(await screen.findByText("2 coisas seguram o seu PC")).toBeVisible();
  const rows = within(screen.getByRole("list", { name: "Peças do PC" })).getAllByRole("listitem");
  expect(rows[0]).toHaveTextContent(/Disco.*Arrume primeiro.*SSD/);
  expect(rows[2]).toHaveTextContent(/Memória.*Está bom/);
  await userEvent.click(within(rows[1]!).getByRole("button", { name: "Abrir página da AMD" }));
  expect(calls("open_link")).toEqual([["open_link", { link: "amd-driver" }]]);
});

test("liga só o que está marcado, no Windows e nos jogos encontrados", async () => {
  answers.turn_on = () => ({
    view: viewWith({ level: "lighter", holds: true }),
    monster: monsterWith({ on: true }),
    problems: [],
  });
  render(App);
  expect(await screen.findByRole("checkbox", { name: /Energia no máximo/ })).toBeChecked();
  expect(screen.getByRole("checkbox", { name: /Prioridade para o jogo/ })).toBeDisabled();
  expect(screen.getByRole("checkbox", { name: /Mouse/ })).not.toBeChecked();
  expect(screen.queryByRole("checkbox", { name: /GTA V/ })).toBeNull();
  await userEvent.click(screen.getByRole("checkbox", { name: /Discord/ }));
  await userEvent.click(screen.getByRole("checkbox", { name: /Hogwarts Legacy/ }));
  await userEvent.click(screen.getByRole("button", { name: "Ligar Modo Monstro" }));
  expect(calls("turn_on")).toEqual([["turn_on", { tunings: ["energia"], games: ["fivem"] }]]);
  expect(await screen.findByRole("button", { name: "Voltar tudo ao que era" })).toBeVisible();
  expect(screen.getByRole("button", { name: /^FiveM/ })).toHaveTextContent("Mais leve, instalado");
});

test("mostra o que o Windows recusou e desliga tudo", async () => {
  answers.monster = () => monsterWith({ on: true });
  answers.turn_off = () => ({ view: viewWith(), monster: monsterWith(), problems: ["Feche o FiveM antes."] });
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: "Voltar tudo ao que era" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Feche o FiveM antes.");
  expect(screen.queryByRole("button", { name: "Voltar tudo ao que era" })).toBeNull();
});

test("sem exame, os ajustes continuam funcionando", async () => {
  answers.exam = () => null;
  render(App);
  expect(await screen.findByText(/Não consegui examinar este PC/)).toBeVisible();
  expect(screen.getByRole("button", { name: "Ligar Modo Monstro" })).toBeEnabled();
});

test("registro do Modo Monstro estragado: explica e não deixa ligar", async () => {
  answers.monster = () => monsterWith({ problem: "O registro do Modo Monstro estragou." });
  render(App);
  expect(await screen.findByRole("alert")).toHaveTextContent("estragou");
  expect(screen.getByRole("button", { name: "Ligar Modo Monstro" })).toBeDisabled();
});

test("medição aponta quem segura o FPS", async () => {
  const fps = { average: 48, worst: 22, limit: "cpu" as const };
  answers.view = () => viewWith({ measures: { without: fps, with: null, level: null } });
  await openFiveM();
  expect(await screen.findByText(/O processador está no limite/)).toBeVisible();
});
