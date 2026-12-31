import { cleanup, render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import App from "./App.svelte";
import type { Exam, Game, Guard, Monster, View } from "./api";

const invoke = vi.hoisted(() => vi.fn());
type Listener = (event: { payload: unknown }) => void;
const listeners = vi.hoisted(() => new Map<string, Set<Listener>>());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, then: Listener) => {
    const all = listeners.get(name) ?? new Set();
    listeners.set(name, all.add(then));
    return () => all.delete(then);
  },
}));

const base: Game = {
  id: "fivem",
  name: "FiveM",
  found: true,
  open: false,
  verdict: { rating: "fair", reasons: ["Seu PC tem 8 GB de memória e o recomendado é 16 GB."], level: "lighter" },
  level: null,
  cap: null,
  floor: "lightest",
  aim: { goal: 60, step: null, status: "idle" },
  holds: false,
  pixels: null,
  measures: { without: null, with: null, level: null },
  gain: null,
  problem: null,
};
const viewWith = (fivem: Partial<Game> = {}): View => ({
  pc: { ram_gb: 8, cpu: "Intel(R) Core(TM) i3-4170", gpu: "NVIDIA GeForce GTX 750 Ti", vram_gb: 2, two_gpus: false },
  games: [
    { ...base, ...fivem },
    { ...base, id: "gta-v", name: "GTA V", found: false },
    { ...base, id: "hogwarts", name: "Hogwarts Legacy" },
  ],
});

let answers: Record<string, () => unknown>;
beforeEach(() => {
  answers = {
    view: () => viewWith(),
    monster: () => monsterWith(),
    exam: () => exam,
    guard: () => guardWith(),
    version: () => "0.5.1",
    find_update: () => null,
  };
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
  events: [],
  crashes: [],
};
const withErrors = (state: "bad" | "improve"): Exam => ({
  ...exam,
  parts: [
    {
      id: "errors",
      name: "Erros anotados pelo Windows",
      state,
      found: "Nos últimos 7 dias: a placa de vídeo parou de responder 1 vez.",
      advice: "Volte a placa de vídeo ao ajuste de fábrica.",
      link: null,
    },
    ...exam.parts,
  ],
  events: [
    { kind: "card", when: "2026-12-29T22:14:05.5553441Z", what: null },
    { kind: "crash", when: "2026-12-29T22:14:09Z", what: "GTA5.exe (atidxx64.dll)" },
  ],
});
const monsterWith = (more: Partial<Monster> = {}): Monster => ({
  on: false,
  tunings: [
    { id: "gravacao", name: "Sem gravação escondida", about: "Não grava.", done: false, suggested: true },
    { id: "modo-jogo", name: "Prioridade para o jogo", about: "Segura tarefas.", done: true, suggested: true },
    { id: "inicio:Discord", name: "Discord", about: "Não abre sozinho.", done: false, suggested: true },
    { id: "inicio:Mouse", name: "Mouse", about: "Não abre sozinho.", done: false, suggested: false },
  ],
  problem: null,
  ...more,
});

const guardWith = (more: Partial<Guard> = {}): Guard => ({
  on: true,
  auto_light: true,
  playing: null,
  last: null,
  programs: [
    { name: "chrome", exe: "chrome.exe", ram_mb: 1840, care: "slow", chosen: false },
    { name: "Discord", exe: "Discord.exe", ram_mb: 412, care: "leave", chosen: false },
  ],
  lightened: [],
  cores: { total: 6, shared: 1 },
  ...more,
});

test("o vigia mostra o jogo aberto, o que ele segura, e se atualiza sozinho", async () => {
  render(App);
  expect(await screen.findByText("De olho")).toBeVisible();
  answers.guard = () =>
    guardWith({
      playing: {
        name: "FiveM",
        exe: "FiveM_GTAProcess.exe",
        away: false,
        held: [
          { name: "chrome", count: 12 },
          { name: "qbittorrent", count: 1 },
        ],
      },
    });
  listeners.get("guard")!.forEach((then) => then({ payload: null }));
  expect(await screen.findByText("Jogando FiveM")).toBeVisible();
  expect(screen.getByText("2 programas segurados:")).toBeVisible();
  expect(screen.getByText("qbittorrent")).toBeVisible();
});

test("a pessoa escolhe o que fazer com um programa", async () => {
  answers.choose_care = () => guardWith();
  render(App);
  await userEvent.click(await screen.findByText(/^Escolher o que fazer/));
  const discord = screen.getByRole("combobox", { name: "O que fazer com Discord" });
  expect(discord).toHaveValue("leave");
  expect(within(discord).getAllByRole("option").map((one) => one.textContent)).toEqual(["Deixar em paz", "Segurar"]);
  await userEvent.selectOptions(discord, "Segurar");
  expect(calls("choose_care")).toEqual([["choose_care", { exe: "Discord.exe", care: "slow" }]]);
});

test("desligar o vigia atualiza o Modo Monstro", async () => {
  answers.monster = () => monsterWith({ on: true });
  answers.set_guard = () => {
    answers.guard = () => guardWith({ on: false });
    return guardWith({ on: false });
  };
  render(App);
  const before = await screen.findByRole("button", { name: "Desligar vigia" });
  const loads = calls("monster").length;
  await userEvent.click(before);
  expect(calls("set_guard")).toEqual([["set_guard", { on: false }]]);
  expect(await screen.findByText("Desligado")).toBeVisible();
  expect(calls("monster").length).toBeGreaterThan(loads);
});

test("corrige o que não é jogo na última partida", async () => {
  answers.guard = () =>
    guardWith({ last: { name: "editor", exe: "editor.exe", minutes: 42, held: ["chrome", "qbittorrent"] } });
  answers.mark_game = () => guardWith();
  render(App);
  expect(await screen.findByText(/editor, 42 min/)).toHaveTextContent("Segurou chrome e qbittorrent.");
  await userEvent.click(screen.getByRole("button", { name: "editor não é um jogo" }));
  expect(calls("mark_game")).toEqual([["mark_game", { exe: "editor.exe", isGame: false }]]);
});

test("os cuidados com a placa só aparecem para quem tem a família da RX 580", async () => {
  const view = viewWith();
  answers.view = () => ({ ...view, pc: { ...view.pc!, gpu: "Radeon RX 580 Series" } });
  answers.open_amd = () => Promise.reject("Não achei o AMD Software neste PC.");
  const { unmount } = render(App);
  expect(await screen.findByRole("heading", { name: "Cuidados com a RX 580" })).toBeVisible();
  const steps = screen.getAllByRole("heading", { level: 4 }).map((one) => one.textContent);
  expect(steps).toContain("Volte a placa ao ajuste de fábrica");
  // Subir energia e memória da placa pode travar o jogo e desligar o PC. A 0.5.0 sugeria isso.
  expect(steps.join()).not.toMatch(/solte|suba/i);
  await userEvent.click(screen.getByRole("button", { name: "Abrir AMD Software" }));
  expect(await screen.findByText(/Não achei o AMD Software/)).toBeVisible();
  unmount();
  answers.view = () => viewWith();
  render(App);
  await screen.findByText("De olho");
  expect(screen.queryByText(/^Cuidados com a/)).toBeNull();
});

/** Os títulos dos cuidados com a RX 580, com este exame. */
async function careWith(parts: Exam["parts"], two_gpus = false) {
  const view = viewWith();
  answers.view = () => ({ ...view, pc: { ...view.pc!, gpu: "Radeon RX 580 Series", two_gpus } });
  answers.exam = () => ({ ...exam, parts });
  const { unmount } = render(App);
  await screen.findByRole("list", { name: "Peças do PC" });
  const list = screen.getByRole("list", { name: "Cuidados com a RX 580" });
  const steps = within(list).getAllByRole("heading").map((one) => one.textContent);
  const text = list.textContent;
  unmount();
  return { steps, text };
}

test("em notebook, os cuidados com a placa falam de tomada e ventilação, e não de fonte e cabos", async () => {
  const battery = { id: "power", name: "Energia", state: "good", found: "Notebook na tomada.", advice: null, link: null } as const;
  const laptop = await careWith([...exam.parts, battery], true);
  expect(laptop.steps).toEqual([
    "Volte a placa ao ajuste de fábrica",
    "Limite os quadros à sua tela",
    "Deixe o notebook respirar",
    "Jogue na tomada",
    "Confira se o jogo abriu nela",
  ]);
  expect(laptop.text).toMatch(/técnico/);
  expect(laptop.text).not.toMatch(/fonte|cabo de energia|gabinete/);
  const single = await careWith([...exam.parts, battery]);
  expect(single.steps).not.toContain("Confira se o jogo abriu nela");
  const desktop = await careWith(exam.parts, true);
  expect(desktop.steps).toContain("Confira a fonte e os cabos");
  expect(desktop.steps).not.toContain("Jogue na tomada");
});

test("sem saber se é notebook, não manda mexer em fonte nem em cabo", async () => {
  const view = viewWith();
  answers.view = () => ({ ...view, pc: { ...view.pc!, gpu: "Radeon RX 580 Series" } });
  answers.exam = () => null;
  render(App);
  await screen.findByText(/Não consegui examinar este PC/);
  expect(screen.getByRole("heading", { name: "Limite os quadros à sua tela" })).toBeVisible();
  expect(screen.queryByRole("heading", { name: "Confira a fonte e os cabos" })).toBeNull();
  expect(screen.queryByRole("heading", { name: "Jogue na tomada" })).toBeNull();
});

test("mostra um jogo da Unreal achado sozinho", async () => {
  const view = viewWith();
  answers.view = () => ({ ...view, games: [...view.games, { ...base, id: "unreal:Pal", name: "Palworld" }] });
  answers.install = () => viewWith();
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: /^Palworld/ }));
  await userEvent.click(screen.getByRole("button", { name: "Instalar modo leve" }));
  expect(calls("install")).toEqual([["install", { game: "unreal:Pal", level: "lighter" }]]);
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
  listeners.get("download")!.forEach((then) => then({ payload: { done: 5, total: 10 } }));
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

test("erro sério anotado pelo Windows vem antes do resto; programa que fechou não segura o PC", async () => {
  answers.exam = () => withErrors("bad");
  const { unmount } = render(App);
  expect(await screen.findByText("O Windows anotou erros sérios neste PC")).toBeVisible();
  unmount();
  answers.exam = () => withErrors("improve");
  render(App);
  expect(await screen.findByText("2 coisas seguram o seu PC")).toBeVisible();
});

const withCrash: Exam = {
  ...exam,
  parts: [
    {
      id: "crashes",
      name: "Quedas do jogo",
      state: "bad",
      found: "O ArcaneMP caiu 1 vez nos últimos 7 dias, depois de 41 min: faltou memória no PC.",
      advice: "Feche o navegador antes de jogar.",
      link: null,
    },
    ...exam.parts,
  ],
  crashes: [
    {
      game: "ArcaneMP",
      when: Date.UTC(2026, 11, 29, 22, 14, 5),
      cause: "memory",
      minutes: 41,
      card: "Radeon RX 580 Series",
      free_mb: 300,
      total_mb: 16300,
    },
    {
      game: "ArcaneMP",
      when: Date.UTC(2026, 11, 28, 22, 14, 5),
      cause: "other",
      minutes: null,
      card: null,
      free_mb: null,
      total_mb: null,
    },
  ],
};

test("jogo que caiu: aponta para o motivo", async () => {
  answers.exam = () => withCrash;
  render(App);
  expect(await screen.findByText("Um jogo caiu nos últimos dias")).toBeVisible();
  expect(screen.getByText(/Veja o motivo em “Quedas do jogo”/)).toBeVisible();
  expect(screen.getByText(/faltou memória no PC/)).toBeVisible();
});

test("explica que a janela fecha sozinha quando o jogo abre", async () => {
  render(App);
  await screen.findByText("De olho");
  expect(screen.getByText(/Esta janela fecha sozinha/)).toHaveTextContent(/ícone perto do relógio/);
});

test("o ArcaneMP tem página própria, separada da do Hogwarts Legacy", async () => {
  const view = viewWith();
  answers.view = () => ({ ...view, games: [...view.games, { ...base, id: "arcanemp", name: "ArcaneMP" }] });
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: /^ArcaneMP/ }));
  expect(screen.getByText(/detalhe da multidão no mínimo/)).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: /^Hogwarts Legacy/ }));
  expect(screen.getByText(/O ArcaneMP tem configurações próprias/)).toBeVisible();
});

test("copia um relatório para mandar a quem vai ajudar", async () => {
  answers.exam = () => ({
    ...withErrors("bad"),
    crashes: withCrash.crashes,
    events: [
      ...withErrors("bad").events,
      { kind: "hang", when: "2026-12-29T22:14:10Z", what: "ArcaneMPLauncher.exe" },
      { kind: "memory", when: "2026-12-29T22:14:11Z", what: "chrome.exe" },
    ],
  });
  answers.monster = () => monsterWith({ on: true });
  answers.guard = () =>
    guardWith({ last: { name: "FiveM", exe: "FiveM.exe", minutes: 95, held: ["chrome"] } });
  let copied = "";
  let works = true;
  const writeText = async (text: string) => {
    if (!works) throw new Error("não deixou");
    copied = text;
  };
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: "Copiar relatório" }));
  expect(await screen.findByText(/Relatório copiado/)).toBeVisible();
  const day = new Date("2026-12-29T22:14:05Z").toLocaleString("pt-BR");
  for (const line of [
    "RodaLeve 0.5.1",
    "NVIDIA GeForce GTX 750 Ti",
    "Driver de 06/2022",
    `${day}: a placa de vídeo parou de responder`,
    "programa fechou com erro: GTA5.exe (atidxx64.dll)",
    "programa parou de responder: ArcaneMPLauncher.exe",
    "a memória do PC acabou: chrome.exe",
    `${day}: ArcaneMP, faltou memória no PC, depois de 41 min, na Radeon RX 580 Series, com 0,3 GB livres de 16 GB`,
    ": ArcaneMP, motivo desconhecido\n",
    "Vigia: ligado",
    "Última partida: FiveM, 95 min. Segurou chrome.",
    "Prioridade para o jogo",
  ]) {
    expect(copied).toContain(line);
  }
  // Se o Windows não deixar copiar, a pessoa ainda consegue.
  works = false;
  await userEvent.click(screen.getByRole("button", { name: "Copiar relatório" }));
  expect(await screen.findByRole("textbox", { name: "Relatório" })).toHaveValue(copied);
});

test("liga só o que está marcado, no Windows e nos jogos encontrados", async () => {
  answers.turn_on = () => ({
    view: viewWith({ level: "lighter", holds: true }),
    monster: monsterWith({ on: true }),
    problems: [],
  });
  render(App);
  expect(await screen.findByRole("checkbox", { name: /Sem gravação escondida/ })).toBeChecked();
  expect(screen.getByRole("checkbox", { name: /Prioridade para o jogo/ })).toBeDisabled();
  expect(screen.getByRole("checkbox", { name: /Mouse/ })).not.toBeChecked();
  expect(screen.queryByRole("checkbox", { name: /^Modo leve no GTA V/ })).toBeNull();
  await userEvent.click(screen.getByRole("checkbox", { name: /Discord/ }));
  await userEvent.click(screen.getByRole("checkbox", { name: /^Modo leve no Hogwarts Legacy/ }));
  await userEvent.click(screen.getByRole("button", { name: "Ligar Modo Monstro" }));
  expect(calls("turn_on")).toEqual([["turn_on", { tunings: ["gravacao"], games: ["fivem"] }]]);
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

test("quem já tinha o Modo Monstro liga o que falta e vê o vigia ligado", async () => {
  answers.monster = () => monsterWith({ on: true });
  answers.guard = () => guardWith({ on: false, auto_light: false });
  answers.turn_on = () => {
    answers.guard = () => guardWith();
    return { view: viewWith(), monster: monsterWith({ on: true }), problems: [] };
  };
  render(App);
  expect(await screen.findByText("Desligado")).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "Ligar o que falta" }));
  expect(await screen.findByText("De olho")).toBeVisible();
});

/** Uma resposta que só chega quando o teste manda. */
function late<T>() {
  let answer!: (value: T) => void;
  const waiting = new Promise<T>((resolve) => (answer = resolve));
  return { waiting, answer };
}

test("uma leitura atrasada não apaga o que a pessoa acabou de fazer", async () => {
  await openFiveM();
  const old = late<View>();
  answers.view = () => old.waiting;
  answers.install = () => viewWith({ level: "lighter", holds: true });
  window.dispatchEvent(new Event("focus"));
  await userEvent.click(await screen.findByRole("button", { name: /^Instalar/ }));
  expect(await screen.findByRole("button", { name: /^FiveM Mais leve, instalado/ })).toBeVisible();
  old.answer(viewWith());
  await new Promise((resolve) => setTimeout(resolve));
  expect(screen.getByRole("button", { name: /^FiveM Mais leve, instalado/ })).toBeVisible();
});

test("um aviso atrasado do vigia não desfaz o botão que a pessoa apertou", async () => {
  render(App);
  await screen.findByRole("button", { name: "Desligar vigia" });
  const old = late<Guard>();
  answers.guard = () => old.waiting;
  answers.set_guard = () => {
    answers.guard = () => guardWith({ on: false });
    return guardWith({ on: false });
  };
  listeners.get("guard")!.forEach((then) => then({ payload: null }));
  await userEvent.click(screen.getByRole("button", { name: "Desligar vigia" }));
  old.answer(guardWith());
  await new Promise((resolve) => setTimeout(resolve));
  expect(screen.getByRole("button", { name: "Ligar vigia" })).toBeVisible();
});

test("problemas e programas com o mesmo nome não quebram a tela", async () => {
  answers.monster = () => monsterWith({ on: true });
  answers.turn_off = () => ({
    view: viewWith(),
    monster: monsterWith(),
    problems: ["Atualizador: o Windows não deixou.", "Atualizador: o Windows não deixou."],
  });
  answers.guard = () =>
    guardWith({
      playing: {
        name: "Jogo",
        exe: "jogo.exe",
        away: false,
        held: [
          { name: "Atualizador", count: 1 },
          { name: "Atualizador", count: 1 },
        ],
      },
    });
  render(App);
  expect(await screen.findAllByText("Atualizador")).toHaveLength(2);
  await userEvent.click(await screen.findByRole("button", { name: "Voltar tudo ao que era" }));
  expect(await screen.findAllByText(/Atualizador: o Windows/)).toHaveLength(2);
});

test("a medição continua na tela quando a pessoa troca de página", async () => {
  const slow = late<View>();
  answers.measure = () => slow.waiting;
  await openFiveM();
  await userEvent.click(await screen.findByRole("button", { name: "Medir agora" }));
  await userEvent.click(screen.getByRole("button", { name: /^Outros jogos/ }));
  await userEvent.click(screen.getByRole("button", { name: /^FiveM/ }));
  expect(await screen.findByRole("button", { name: "Medindo…" })).toBeDisabled();
  slow.answer(viewWith({ measures: { without: { average: 48, worst: 22 }, with: null, level: null } }));
  expect(await screen.findByRole("button", { name: "Medir agora" })).toBeEnabled();
});

const piece = async (name: string) => within(await screen.findByRole("article", { name }));

test("a Supernova e o Kaibam dizem o que fazem de verdade neste PC", async () => {
  answers.view = () => viewWith({ level: "lighter", holds: true, pixels: 56, gain: 38 });
  render(App);
  const supernova = await piece("Supernova 5000");
  expect(supernova.getByText("Pronta, esperando um jogo")).toBeVisible();
  expect(supernova.getByText(/em cima da NVIDIA GeForce GTX 750 Ti/)).toBeVisible();
  expect(supernova.getByText(/FiveM: desenha 56% dos pontos/)).toBeVisible();
  expect(supernova.getByText(/Medido no FiveM: 38%\s+mais quadros/)).toBeVisible();
  expect(supernova.queryByText(/duas placas/)).toBeNull();
  const kaibam = await piece("Kaibam 777");
  expect(kaibam.getByText(/só usam 1 dos 6 núcleos. Os outros 5 ficam livres deles/)).toBeVisible();
  expect(screen.getByText(/Força nova elas não criam/)).toBeVisible();
  expect(screen.getByRole("link", { name: /^Placa de vídeo com Supernova 5000: dá para melhorar/ })).toBeVisible();
});

test("a Supernova não inventa ganho que não foi medido", async () => {
  render(App);
  const supernova = await piece("Supernova 5000");
  expect(supernova.getByText(/ainda não foi medido/)).toBeVisible();
  expect(supernova.queryByText(/mais quadros/)).toBeNull();
});

test("notebook com duas placas e processador pequeno", async () => {
  const view = viewWith();
  answers.view = () => ({ ...view, pc: { ...view.pc!, two_gpus: true } });
  answers.guard = () => guardWith({ on: false, cores: { total: 2, shared: 0 } });
  render(App);
  const supernova = await piece("Supernova 5000");
  expect(supernova.getByText(/tem duas placas de vídeo. Ligue/)).toBeVisible();
  const kaibam = await piece("Kaibam 777");
  expect(kaibam.getByText("Desligado. Ligue o vigia")).toBeVisible();
  expect(kaibam.getByText(/São só 2 núcleos, poucos para separar/)).toBeVisible();
  expect(screen.getByRole("link", { name: /^Processador:/ })).toBeVisible();
});

test("avisa da versão nova e atualiza por dentro do app", async () => {
  let finish!: () => void;
  answers.find_update = () => ({ version: "0.6.0", notes: "- Mais rápido no FiveM" });
  answers.update = () => new Promise<void>((resolve) => (finish = resolve));
  render(App);
  expect(await screen.findByText("Versão 0.6.0 pronta")).toBeVisible();
  expect(screen.getByText(/Mais rápido no FiveM/)).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Atualizar agora" }));
  expect(calls("update")).toHaveLength(1);
  expect(screen.getByRole("button", { name: "Baixando…" })).toBeDisabled();
  listeners.get("download")!.forEach((then) => then({ payload: { done: 50, total: 200 } }));
  expect(await screen.findByRole("progressbar")).toHaveAttribute("value", "50");
  finish();
  expect(await screen.findByText(/fecha e abre de novo sozinho/)).toBeVisible();
});

test("procura versão nova quando a pessoa pede", async () => {
  render(App);
  expect(await screen.findByText("Versão 0.5.1")).toBeVisible();
  await userEvent.click(await screen.findByRole("button", { name: "Procurar atualização" }));
  expect(await screen.findByText("Você já está na versão mais nova.")).toBeVisible();
});

test("sem internet, só reclama se a pessoa pediu", async () => {
  answers.find_update = () => Promise.reject("Não consegui procurar versão nova.");
  render(App);
  const search = await screen.findByRole("button", { name: "Procurar atualização" });
  expect(screen.queryByText(/Não consegui procurar/)).toBeNull();
  await userEvent.click(search);
  expect(await screen.findByText("Não consegui procurar versão nova.")).toBeVisible();
});

test("a atualização que falha explica e deixa tentar de novo", async () => {
  answers.find_update = () => ({ version: "0.6.0", notes: "" });
  answers.update = () => Promise.reject("Feche o jogo antes de atualizar.");
  render(App);
  await userEvent.click(await screen.findByRole("button", { name: "Atualizar agora" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Feche o jogo antes de atualizar.");
  expect(screen.getByRole("button", { name: "Atualizar agora" })).toBeEnabled();
});

const measured = { without: null, with: { average: 42, worst: 28, limit: "gpu" as const }, level: "lighter" as const };

test("a Supernova diz o que falta para a meta e espera o jogo fechar", async () => {
  answers.view = () =>
    viewWith({
      open: true,
      level: "lighter",
      holds: true,
      floor: "supernova",
      measures: measured,
      aim: { goal: 60, step: { what: "next", level: "lightest", cap: null }, status: "waiting" },
    });
  answers.skip = () => viewWith({ open: true, level: "lighter", holds: true, measures: measured });
  await openFiveM();
  const goal = within(await screen.findByRole("region", { name: "Meta da Supernova 5000" }));
  expect(goal.getByText(/A placa de vídeo está no limite/)).toBeVisible();
  expect(goal.getByText(/Feche o FiveM/)).toHaveTextContent("nível O mais leve");
  await userEvent.click(goal.getByRole("button", { name: "Não mudar" }));
  expect(calls("skip")).toEqual([["skip", { game: "fivem" }]]);
  expect(goal.queryByText(/Feche o FiveM/)).toBeNull();
});

test("a pessoa muda a meta", async () => {
  answers.set_goal = () => viewWith({ aim: { goal: 144, step: null, status: "idle" } });
  await openFiveM();
  const goal = await screen.findByRole("combobox", { name: /quadros por segundo/ });
  expect(goal).toHaveValue("60");
  await userEvent.selectOptions(goal, "144");
  expect(calls("set_goal")).toEqual([["set_goal", { game: "fivem", goal: 144 }]]);
  expect(goal).toHaveValue("144");
});

test("conta o que entrou, quando chegou e quando não dá mais", async () => {
  const cases: [Partial<Game>, RegExp][] = [
    [
      { aim: { goal: 60, step: { what: "next", level: "lighter", cap: 60 }, status: "applied" } },
      /Entrou: nível Mais leve, com limite de 60 quadros/,
    ],
    [{ aim: { goal: 60, step: { what: "reached" }, status: "idle" } }, /Meta batida/],
    [
      { aim: { goal: 60, step: { what: "floor", limit: "cpu" }, status: "idle" } },
      /já cortou tudo o que este jogo deixa/,
    ],
    [
      { aim: { goal: 60, step: { what: "next", level: "lighter", cap: null }, status: "failed" } },
      /Não consegui colocar/,
    ],
  ];
  for (const [state, text] of cases) {
    answers.view = () => viewWith({ level: "lighter", holds: true, measures: measured, ...state });
    await openFiveM();
    expect(await screen.findByText(text)).toBeVisible();
    cleanup();
  }
});

test("a medição sem o modo leve indica por onde começar", async () => {
  answers.view = () =>
    viewWith({
      measures: { without: { average: 30, worst: 20, limit: "cpu" }, with: null, level: null },
      aim: { goal: 60, step: { what: "next", level: "lightest", cap: null }, status: "idle" },
    });
  await openFiveM();
  expect(await screen.findByRole("radio", { name: /^O mais leve/ })).toBeChecked();
  expect(screen.getByText("Indicado pela medição")).toBeVisible();
  expect(screen.queryByText("Indicado para o seu PC")).toBeNull();
});

test("o nível Supernova só aparece nos jogos em que ele muda algo", async () => {
  const view = viewWith();
  answers.view = () => ({
    ...view,
    games: view.games.map((game) => (game.id === "hogwarts" ? { ...game, floor: "supernova" as const } : game)),
  });
  await openFiveM();
  await screen.findByRole("radio", { name: /^O mais leve/ });
  expect(screen.queryByRole("radio", { name: /^Supernova/ })).toBeNull();
  await userEvent.click(screen.getByRole("button", { name: /^Hogwarts Legacy/ }));
  expect(screen.getByRole("radio", { name: /^Supernova/ })).toBeVisible();
});

test("com o limite ligado, explica que o FPS para na meta de propósito", async () => {
  const measures = {
    without: { average: 70, worst: 20 },
    with: { average: 60, worst: 52 },
    level: "lighter" as const,
  };
  answers.view = () => viewWith({ level: "lighter", holds: true, measures, gain: -14, cap: 60 });
  await openFiveM();
  expect(await screen.findByText("14% menos quadros por segundo")).toBeVisible();
  expect(screen.getByText(/para em 60 de propósito/)).toHaveTextContent("Nas travadas, foi de 20 para 52");
});
