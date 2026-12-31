import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import App from "./App.svelte";
import type { Exam, Game, Guard, Monster, View, Voice } from "./api";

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
  verdict: { rating: "fair", reasons: ["Seu PC tem 8 GB de memória e o recomendado é 16 GB."], level: "lighter" },
  level: null,
  pixels: null,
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
    voice: () => voiceWith(),
    version: () => "0.5.1",
    find_update: () => null,
  };
  invoke.mockReset();
  invoke.mockImplementation(async (command: string) => answers[command]?.());
});
const calls = (command: string) => invoke.mock.calls.filter(([name]) => name === command);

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

const voiceWith = (more: Partial<Voice> = {}): Voice => ({
  on: false,
  kind: "deep",
  tone: 0,
  cable: true,
  restart: false,
  mics: [
    { id: "a", name: "Microfone (Realtek)" },
    { id: "b", name: "Headset" },
  ],
  mic: null,
  using: "Microfone (Realtek)",
  live: false,
  hearing: false,
  level: 0,
  problem: null,
  ...more,
});

test("o menu só tem o Modo Monstro e o modificador de voz", async () => {
  render(App);
  await screen.findByText("De olho");
  const pages = within(screen.getByRole("navigation", { name: "Páginas" })).getAllByRole("listitem");
  expect(pages.map((page) => page.textContent)).toEqual([
    "Modo Monstro Seu PC inteiro",
    "Modificador de voz Para jogos com microfone",
  ]);
  expect(await screen.findByText(/GTX 750 Ti de 2 GB,\s+8 GB de memória/)).toBeVisible();
});

test("atualiza quando a pessoa volta ao app, e avisa do jogo com registro estragado", async () => {
  render(App);
  await screen.findByText("De olho");
  expect(screen.queryByRole("alert")).toBeNull();
  answers.view = () => viewWith({ problem: "O registro deste jogo estragou." });
  window.dispatchEvent(new Event("focus"));
  expect(await screen.findByRole("alert")).toHaveTextContent("FiveM: O registro deste jogo estragou.");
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
  answers.voice = () => voiceWith({ on: true, using: "Headset do João" });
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
    "Smoth RunVoice 0.5.1",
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
    "- FiveM: Seu PC tem 8 GB de memória e o recomendado é 16 GB.",
    "Modificador de voz: ligado, microfone virtual instalado",
  ]) {
    expect(copied).toContain(line);
  }
  // O nome de um fone sem fio costuma ter o nome da pessoa.
  expect(copied).not.toContain("João");
  // Se o Windows não deixar copiar, a pessoa ainda consegue.
  works = false;
  await userEvent.click(screen.getByRole("button", { name: "Copiar relatório" }));
  expect(await screen.findByRole("textbox", { name: "Relatório" })).toHaveValue(copied);
});

test("liga só o que está marcado, no Windows e nos jogos encontrados", async () => {
  answers.turn_on = () => ({
    view: viewWith({ level: "lighter" }),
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
  render(App);
  await screen.findByText("De olho");
  const old = late<View>();
  answers.view = () => old.waiting;
  answers.turn_on = () => ({
    view: viewWith({ level: "lighter", pixels: 56 }),
    monster: monsterWith({ on: true }),
    problems: [],
  });
  window.dispatchEvent(new Event("focus"));
  await userEvent.click(await screen.findByRole("button", { name: "Ligar Modo Monstro" }));
  expect(await screen.findByText(/FiveM: desenha 56% dos pontos/)).toBeVisible();
  old.answer(viewWith());
  await new Promise((resolve) => setTimeout(resolve));
  expect(screen.getByText(/FiveM: desenha 56% dos pontos/)).toBeVisible();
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

const piece = async (name: string) => within(await screen.findByRole("article", { name }));

test("a Supernova e o Kaibam dizem o que fazem de verdade neste PC", async () => {
  answers.view = () => viewWith({ level: "lighter", pixels: 56 });
  render(App);
  const supernova = await piece("Supernova 5000");
  expect(supernova.getByText("Pronta, esperando um jogo")).toBeVisible();
  expect(supernova.getByText(/em cima da NVIDIA GeForce GTX 750 Ti/)).toBeVisible();
  expect(supernova.getByText(/FiveM: desenha 56% dos pontos/)).toBeVisible();
  expect(supernova.queryByText(/duas placas/)).toBeNull();
  const kaibam = await piece("Kaibam 777");
  expect(kaibam.getByText(/só usam 1 dos 6 núcleos. Os outros 5 ficam livres deles/)).toBeVisible();
  expect(screen.getByText(/Força nova elas não criam/)).toBeVisible();
  expect(screen.getByRole("link", { name: /^Placa de vídeo com Supernova 5000: dá para melhorar/ })).toBeVisible();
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

async function openVoice(first: Partial<Voice> = {}) {
  answers.voice = () => voiceWith(first);
  const page = render(App);
  await userEvent.click(await screen.findByRole("button", { name: /^Modificador de voz/ }));
  await screen.findByRole("group", { name: "Escolha a voz" });
  return page;
}
/** Uma ordem que muda a situação, como no programa de verdade. */
const answer = (command: string, next: Partial<Voice>) => {
  answers[command] = () => {
    answers.voice = () => voiceWith(next);
    return voiceWith(next);
  };
};

test("voz: instala o microfone virtual, com o nome de quem fez, e pede para reiniciar", async () => {
  await openVoice({ cable: false });
  expect(screen.getByRole("heading", { name: "Falta o microfone virtual" })).toBeVisible();
  expect(screen.getByText(/VB-CABLE, da VB-Audio.*vive de doações/)).toBeVisible();
  expect(screen.getByRole("button", { name: "Ligar modificador" })).toBeDisabled();
  await userEvent.click(screen.getByRole("button", { name: "www.vb-cable.com" }));
  expect(calls("open_link")).toEqual([["open_link", { link: "cable" }]]);

  const installed = late<Voice>();
  answers.install_cable = () => installed.waiting;
  await userEvent.click(screen.getByRole("button", { name: "Instalar microfone virtual" }));
  listeners.get("download")!.forEach((then) => then({ payload: { done: 1, total: 2 } }));
  expect(await screen.findByRole("button", { name: "Baixando…" })).toBeDisabled();
  listeners.get("download")!.forEach((then) => then({ payload: { done: 2, total: 2 } }));
  expect(await screen.findByRole("button", { name: "Instalando…" })).toBeDisabled();
  answers.voice = () => voiceWith({ cable: false, restart: true });
  installed.answer(voiceWith({ cable: false, restart: true }));
  expect(await screen.findByRole("heading", { name: "Falta reiniciar o PC" })).toBeVisible();
  expect(screen.getByRole("button", { name: "Instalar de novo" })).toBeEnabled();
});

test("voz: liga, mostra quando está no ar, e desliga", async () => {
  await openVoice();
  expect(screen.queryByRole("heading", { name: "Falta o microfone virtual" })).toBeNull();
  answer("set_voice", { on: true });
  await userEvent.click(screen.getByRole("button", { name: "Ligar modificador" }));
  expect(calls("set_voice")).toEqual([["set_voice", { on: true }]]);
  expect(await screen.findByRole("button", { name: /^Modificador de voz Ligado/ })).toBeVisible();
  answers.voice = () => voiceWith({ on: true, live: true, level: 0.25 });
  listeners.get("voice")!.forEach((then) => then({ payload: null }));
  expect(await screen.findByText("No ar")).toBeVisible();
  expect(screen.getByRole("meter", { name: "Volume da sua fala" })).toHaveAttribute("aria-valuenow", "25");
  answer("set_voice", {});
  await userEvent.click(screen.getByRole("button", { name: "Desligar modificador" }));
  expect(await screen.findByText("Os jogos ouvem a sua voz de verdade.")).toBeVisible();
});

test("voz: escolhe a voz, o ajuste fino e o microfone", async () => {
  await openVoice({ tone: 2 });
  expect(screen.getByRole("radio", { name: /^Grave/ })).toBeChecked();
  expect(screen.getAllByRole("radio")).toHaveLength(10);
  answer("choose_voice", { kind: "robot", tone: 2 });
  await userEvent.click(screen.getByRole("radio", { name: /^Robô/ }));
  expect(calls("choose_voice")).toEqual([["choose_voice", { kind: "robot", tone: 2 }]]);
  const slider = screen.getByRole("slider", { name: /^Ajuste fino/ });
  expect(slider).toHaveAttribute("aria-valuetext", "2 pontos mais fina");
  await fireEvent.change(slider, { target: { value: "-1" } });
  expect(calls("choose_voice")[1]).toEqual(["choose_voice", { kind: "robot", tone: -1 }]);

  const mic = screen.getByRole("combobox", { name: "Seu microfone de verdade" });
  expect(within(mic).getAllByRole("option").map((one) => one.textContent)).toEqual([
    "O que o Windows usa: Microfone (Realtek)",
    "Microfone (Realtek)",
    "Headset",
  ]);
  answer("choose_mic", { mic: "b", using: "Headset" });
  await userEvent.selectOptions(mic, "Headset");
  await userEvent.selectOptions(mic, "");
  expect(calls("choose_mic")).toEqual([
    ["choose_mic", { mic: "b" }],
    ["choose_mic", { mic: null }],
  ]);
});

test("voz: a pessoa se ouve antes de instalar qualquer coisa, e sair da página para isso", async () => {
  await openVoice({ cable: false });
  answer("hear_voice", { cable: false, hearing: true });
  await userEvent.click(screen.getByRole("button", { name: "Ouvir a minha voz" }));
  expect(await screen.findByText(/Use fone de ouvido/)).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: /^Modo Monstro/ }));
  expect(calls("hear_voice")).toEqual([
    ["hear_voice", { on: true }],
    ["hear_voice", { on: false }],
  ]);
});

test("voz: diz o que deu errado e onde arrumar", async () => {
  await openVoice({ on: true, problem: "O Windows não deixou: o acesso ao microfone está bloqueado." });
  expect(screen.getByRole("alert")).toHaveTextContent(/está bloqueado/);
  await userEvent.click(screen.getByRole("button", { name: "Abrir ajustes do microfone" }));
  expect(calls("open_link")).toEqual([["open_link", { link: "mic-settings" }]]);
  answers.set_voice = () => Promise.reject("O Windows não deixou.");
  await userEvent.click(screen.getByRole("button", { name: "Desligar modificador" }));
  expect(await screen.findByText("O Windows não deixou.")).toBeVisible();
  expect(screen.getByRole("button", { name: "Desligar modificador" })).toBeEnabled();
});
