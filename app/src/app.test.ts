import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import App from "./App.svelte";
import type { Sound, Voice } from "./api";
import { cast } from "./cast";
import { read, show } from "./keys";
import { notesIn, speak } from "./language.svelte";
import { groups } from "./maker";
import { shape } from "./mouth";
import { en } from "./words/en";
import { pt } from "./words/pt";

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
const tell = (name: string, payload?: unknown) => listeners.get(name)?.forEach((then) => then({ payload }));

const plain: Sound = {
  pitch: 0, aim: null, lively: 1, tune: false, tremor: 0, throat: 1, below: 0, above: 0, growl: 0, whisper: 0, synth: 0,
  ring: 0, ring_hz: 60, crush: 0, radio: 0, low: 420, high: 2900, drive: 0.5, crowd: 0, wave: 0, wave_hz: 4, chop: 0,
  chop_hz: 12, warm: 0, bright: 0, close: 0, metal: 0, echo: 0, echo_ms: 260, room: 0, size: 0.5,
};
const voiceWith = (some: Partial<Voice> = {}): Voice => ({
  language: "pt", on: false, voice: "sexy-man", tone: 0, favorites: [], mine: [], keys: {}, clean: true, cable: true, restart: false,
  mics: [{ id: "headset", name: "Headset USB" }], mic: null, using: "Headset USB", live: false, hearing: false,
  phrase: "none", problem: null, ...some,
});
const boss = { id: "minha-1", name: "Chefão", look: "orc", sound: { ...plain, growl: 0.6 } };

/** O programa de mentira: guarda o estado, e cada pedido muda o que o de verdade mudaria. */
let now: Voice;
let answers: Record<string, (args: never) => unknown>;
const turn = (some: Partial<Voice>) => (now = { ...now, ...some });
beforeEach(() => {
  cleanup();
  listeners.clear();
  speak("pt");
  now = voiceWith();
  answers = {
    voice: () => now,
    level: () => 0.4,
    set_language: ({ language }: { language: Voice["language"] }) => turn({ language }),
    version: () => "1.0.0",
    find_update: () => null,
    set_voice: ({ on }: { on: boolean }) => turn({ on }),
    choose_voice: ({ id }: { id: string }) => turn({ voice: id, tone: 0 }),
    set_tone: ({ tone }: { tone: number }) => turn({ tone }),
    set_favorite: ({ id, on }: { id: string; on: boolean }) => turn({ favorites: on ? [...now.favorites, id] : [] }),
    set_clean: ({ on }: { on: boolean }) => turn({ clean: on }),
    choose_mic: ({ mic }: { mic: string | null }) => turn({ mic }),
    hear_voice: ({ on }: { on: boolean }) => turn({ hearing: on }),
    recipe: () => ({ ...plain, aim: 75 }),
    keep_voice: ({ mine }: { mine: typeof boss }) => turn({ mine: [{ ...mine, id: "minha-1" }], voice: "minha-1" }),
    forget_voice: () => turn({ mine: [], voice: "normal" }),
    record_phrase: () => turn({ phrase: "recording" }),
    stop_phrase: () => turn({ phrase: "ready" }),
    play_phrase: () => turn({ phrase: "playing" }),
    set_key: ({ what, key }: { what: string; key: string | null }) => turn({ keys: key ? { [what]: key } : {} }),
    install_cable: () => turn({ cable: true }),
    remove_cable: () => turn({ cable: false }),
  };
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args: never) => answers[command]?.(args));
});
const calls = (command: string) => invoke.mock.calls.filter(([name]) => name === command).map(([, args]) => args);
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const stage = () => within(screen.getByRole("region", { name: /^(Voz escolhida|Chosen voice)$/ }));
async function open(some: Partial<Voice> = {}) {
  turn(some);
  render(App);
  await screen.findByRole("region", { name: /^(Voz escolhida|Chosen voice)$/ });
}

test("cada voz pronta tem um cartaz, com nome único", async () => {
  await open();
  for (const { id } of cast) expect(screen.getAllByRole("button", { name: pt.voices[id].name }).length).toBe(1);
  expect(cast.map(({ id }) => id).sort()).toEqual(Object.keys(pt.voices).sort());
  expect(new Set(Object.values(en.voices).map(({ name }) => name)).size).toBe(cast.length);
});

test("escolher uma voz a leva para o palco", async () => {
  await open();
  await userEvent.click(button("Feminina suave"));
  expect(calls("choose_voice")).toEqual([{ id: "soft-woman" }]);
  expect(stage().getByRole("heading", { name: "Feminina suave" })).toBeTruthy();
  expect(button("Feminina suave").getAttribute("aria-pressed")).toBe("true");
});

test("liga, e avisa quando um programa está ouvindo", async () => {
  await open();
  await userEvent.click(button("Ligar a voz"));
  expect(calls("set_voice")).toEqual([{ on: true }]);
  expect(stage().getByText("Ligada.")).toBeTruthy();
  turn({ live: true });
  tell("voice");
  expect(await stage().findByText("No ar.")).toBeTruthy();
  await userEvent.click(button("Desligar a voz"));
  expect(calls("set_voice")).toEqual([{ on: true }, { on: false }]);
});

test("sem o microfone virtual, o botão grande instala", async () => {
  await open({ cable: false });
  expect(screen.queryByRole("button", { name: "Ligar a voz" })).toBeNull();
  await userEvent.click(button("Instalar microfone virtual"));
  expect(calls("install_cable").length).toBe(1);
  expect(button("Ligar a voz")).toBeTruthy();
});

test("mexer em outra coisa durante a instalação não deixa instalar duas vezes", async () => {
  await open({ cable: false });
  let finish = () => {};
  answers.install_cable = () => new Promise((done) => (finish = () => done(turn({ cable: true }))));
  await userEvent.click(button("Instalar microfone virtual"));
  tell("progress", { done: 1, total: 1 });
  await userEvent.click(button("Feminina suave"));
  await userEvent.click(button("English"));
  expect(button(/Installing|Downloading/).hasAttribute("disabled")).toBe(true);
  finish();
  expect(await screen.findByRole("button", { name: "Turn voice on" })).toBeTruthy();
  expect(button("Turn voice on").hasAttribute("disabled")).toBe(false);
  expect(calls("install_cable").length).toBe(1);
});

test("depois de instalar, pede para reiniciar o PC", async () => {
  await open({ cable: false, restart: true });
  expect(stage().getByText("Falta reiniciar o PC.")).toBeTruthy();
  expect(button("Instalar de novo")).toBeTruthy();
});

test("o que deu errado aparece, com a saída para o microfone bloqueado", async () => {
  await open();
  answers.set_voice = () => {
    throw { code: "mic-blocked", detail: null };
  };
  await userEvent.click(button("Ligar a voz"));
  expect((await stage().findByRole("alert")).textContent).toContain("bloqueado");
  await userEvent.click(button("Abrir ajustes do microfone"));
  expect(calls("open_link")).toEqual([{ link: "mic-settings" }]);
});

test("a frase gravada apresenta cada voz escolhida", async () => {
  await open();
  await userEvent.click(button("Gravar uma frase"));
  await userEvent.click(button("Parar de gravar"));
  await userEvent.click(button("Demônio"));
  await waitFor(() => expect(calls("play_phrase").length).toBe(1));
  const order = invoke.mock.calls.map(([name]) => name);
  expect(order.lastIndexOf("choose_voice")).toBeLessThan(order.indexOf("play_phrase"));
});

test("no ar, trocar de voz não toca a frase", async () => {
  await open({ on: true, live: true, phrase: "ready" });
  await userEvent.click(button("Demônio"));
  await waitFor(() => expect(button("Demônio").getAttribute("aria-pressed")).toBe("true"));
  expect(calls("play_phrase")).toEqual([]);
});

test("o ajuste fino diz para que lado foi, e não vale para a voz normal", async () => {
  await open();
  const slider = screen.getByLabelText<HTMLInputElement>("Ajuste fino");
  await fireEvent.change(slider, { target: { value: "-3" } });
  expect(calls("set_tone")).toEqual([{ tone: -3 }]);
  expect(await screen.findByText("3 pontos mais grossa")).toBeTruthy();
  await userEvent.click(button("Normal"));
  expect(slider.disabled).toBe(true);
});

test("as favoritas têm a própria aba", async () => {
  await open();
  await userEvent.click(button("Favoritas"));
  expect(screen.getByText("Nenhuma favorita ainda")).toBeTruthy();
  await userEvent.click(button("Pôr nas favoritas"));
  expect(calls("set_favorite")).toEqual([{ id: "sexy-man", on: true }]);
  expect(await screen.findByRole("button", { name: /^Masculina sexy\s*Favorita$/ })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Demônio" })).toBeNull();
});

test("cada aba mostra só as vozes dela", async () => {
  await open({ mine: [boss] });
  expect(button("Chefão")).toBeTruthy();
  await userEvent.click(button("Criaturas"));
  expect(button("Bruxa")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Locutor" })).toBeNull();
  await userEvent.click(button("Minhas"));
  expect(button("Chefão")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Bruxa" })).toBeNull();
});

test("cria uma voz: ouve enquanto mexe e guarda com o nome", async () => {
  await open();
  await userEvent.click(button("Criar voz"));
  await fireEvent.input(await screen.findByRole("slider", { name: "Rosnado" }), { target: { value: "60" } });
  await waitFor(() => expect(calls("try_voice").at(-1)).toEqual({ sound: { ...plain, aim: 75, growl: 0.6 } }));
  await userEvent.type(screen.getByLabelText("Nome"), "  Chefão ");
  expect(stage().getByRole("heading", { name: "Chefão" })).toBeTruthy();
  await userEvent.click(button("Guardar voz"));
  expect(calls("keep_voice")).toEqual([
    { mine: { id: "", name: "Chefão", look: "sexy-man", sound: { ...plain, aim: 75, growl: 0.6 } } },
  ]);
  expect(await screen.findByRole("button", { name: "Chefão" })).toBeTruthy();
  // Fechado o editor, volta a valer a voz escolhida.
  expect(calls("try_voice").at(-1)).toEqual({ sound: null });
});

test("cancelar não guarda nada e volta para a voz escolhida", async () => {
  await open();
  await userEvent.click(button("Criar voz"));
  await screen.findByRole("slider", { name: "Rosnado" });
  await userEvent.click(button("Cancelar"));
  expect(calls("keep_voice")).toEqual([]);
  expect(calls("try_voice").at(-1)).toEqual({ sound: null });
  expect(stage().getByRole("heading", { name: "Masculina sexy" })).toBeTruthy();
});

test("edita e apaga uma voz da pessoa, perguntando antes de apagar", async () => {
  await open({ mine: [boss], voice: boss.id });
  await userEvent.click(button("Editar"));
  expect(screen.getByLabelText<HTMLInputElement>("Nome").value).toBe("Chefão");
  expect(screen.getByRole<HTMLInputElement>("slider", { name: "Rosnado" }).value).toBe("60");
  await userEvent.click(button("Guardar voz"));
  expect(calls("keep_voice")).toEqual([{ mine: boss }]);
  await userEvent.click(button("Apagar"));
  expect(calls("forget_voice")).toEqual([]);
  await userEvent.click(button("Apagar mesmo"));
  expect(calls("forget_voice")).toEqual([{ id: boss.id }]);
});

test("cria um atalho com as teclas apertadas, e os outros param enquanto isso", async () => {
  await open();
  const key = button("Masculina sexy: criar");
  await userEvent.click(key);
  expect(calls("read_keys")).toEqual([{ on: true }]);
  await fireEvent.keyDown(key, { key: "Control", code: "ControlLeft", ctrlKey: true });
  expect(calls("set_key")).toEqual([]);
  await fireEvent.keyDown(key, { key: "V", code: "KeyV", ctrlKey: true, shiftKey: true });
  expect(calls("set_key")).toEqual([{ what: "sexy-man", key: "Control+Shift+KeyV" }]);
  expect(await screen.findByRole("button", { name: "Masculina sexy: Ctrl + Shift + V" })).toBeTruthy();
  await userEvent.click(button("Tirar o atalho: Masculina sexy"));
  expect(calls("set_key").at(-1)).toEqual({ what: "sexy-man", key: null });
});

test("Esc desiste do atalho", async () => {
  await open();
  const key = button("Masculina sexy: criar");
  await userEvent.click(key);
  await fireEvent.keyDown(key, { key: "Escape", code: "Escape" });
  expect(calls("read_keys")).toEqual([{ on: true }, { on: false }]);
  expect(calls("set_key")).toEqual([]);
});

test("os ajustes trocam o microfone, a limpeza e tiram o microfone virtual", async () => {
  await open({ mic: "sumiu" });
  await userEvent.click(button("Ajustes"));
  const mic = screen.getByLabelText<HTMLSelectElement>("O seu microfone");
  expect(mic.selectedOptions[0]?.textContent).toBe("O que você escolheu (desconectado)");
  await userEvent.selectOptions(mic, "headset");
  await userEvent.selectOptions(mic, "");
  expect(calls("choose_mic")).toEqual([{ mic: "headset" }, { mic: null }]);
  await userEvent.click(screen.getByRole("switch"));
  expect(calls("set_clean")).toEqual([{ on: false }]);
  await userEvent.click(button("Tirar do PC"));
  expect(calls("remove_cable")).toEqual([]);
  await userEvent.click(button("Tirar mesmo"));
  expect(calls("remove_cable").length).toBe(1);
  expect(button("Instalar microfone virtual")).toBeTruthy();
});

test("atualiza por dentro do programa", async () => {
  answers.find_update = () => ({ version: "1.1.0", notes: "Mais vozes." });
  let finish = () => {};
  answers.update = () => new Promise<void>((done) => (finish = done));
  await open();
  await userEvent.click(await screen.findByRole("button", { name: "Atualizar agora" }));
  tell("download", { done: 5, total: 10 });
  expect((await screen.findByRole<HTMLProgressElement>("progressbar")).value).toBe(5);
  finish();
  expect(await screen.findByText(/fecha e abre de novo sozinho/)).toBeTruthy();
});

test("sem novidade, diz que está na versão mais nova", async () => {
  await open();
  await userEvent.click(button("Procurar atualização"));
  expect(await screen.findByText("Você já está na versão mais nova.")).toBeTruthy();
});

test("os atalhos se leem como no teclado", () => {
  expect(show("shift+control+KeyV")).toBe("Ctrl + Shift + V");
  expect(show("Numpad7")).toBe("Num 7");
  expect(show("F9")).toBe("F9");
  expect(show("control+ArrowUp")).toBe("Ctrl + seta para cima");
  speak("en");
  expect(show("control+ArrowUp")).toBe("Ctrl + Up arrow");
  expect(read(new KeyboardEvent("keydown", { key: "1", code: "Digit1", altKey: true }))).toBe("Alt+Digit1");
  expect(read(new KeyboardEvent("keydown", { key: "Alt", code: "AltLeft", altKey: true }))).toBeNull();
});

test("cada controle do editor mostra o que grava, sem passar das pontas", () => {
  for (const slider of groups.flatMap((group) => group.sliders)) {
    for (const start of [plain, { ...plain, aim: 82 }]) {
      for (const value of [slider.min, (slider.min + slider.max) / 2, slider.max]) {
        const at = slider.get(slider.set(start, value));
        expect(at, slider.id).toBeGreaterThanOrEqual(slider.min);
        expect(at, slider.id).toBeLessThanOrEqual(slider.max);
      }
    }
    const middle = Math.round((slider.min + slider.max) / 2 / slider.step) * slider.step;
    expect(slider.get(slider.set(plain, middle)), slider.id).toBe(middle);
  }
});

test("a boca abre com a fala", () => {
  const lips = { kind: "lips", color: "#000" } as const;
  expect(shape(lips, 1).floor - shape(lips, 1).teeth).toBeGreaterThan(shape(lips, 0).floor - shape(lips, 0).teeth + 30);
  expect(shape(lips, 0.5).outer).not.toContain("NaN");
});

/** Tudo o que a pessoa lê ou ouve na tela agora. */
function spoken(): string[] {
  const all = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const found: string[] = [];
  while (all.nextNode()) found.push(all.currentNode.textContent ?? "");
  for (const one of document.querySelectorAll("*")) {
    // O botão que troca de língua fala a outra de propósito.
    if (one.hasAttribute("lang")) continue;
    for (const name of ["aria-label", "title", "placeholder", "aria-valuetext"]) found.push(one.getAttribute(name) ?? "");
  }
  return found.map((text) => text.trim()).filter(Boolean);
}
/** Todas as frases de uma língua. */
const phrases = (words: unknown): string[] =>
  typeof words === "string" ? [words] : typeof words === "object" && words ? Object.values(words).flatMap(phrases) : [];
// "English" está escrito assim nas duas telas.
const english = new Set([...phrases(en), pt.otherLanguage]);
const onlyPortuguese = phrases(pt).filter((text) => !english.has(text));
const noPortuguese = (where: string) => {
  const inside = (text: string) => onlyPortuguese.some((one) => text === one || (one.length > 12 && text.includes(one)));
  expect(spoken().filter(inside), where).toEqual([]);
};

test("o botão English passa a tela inteira para inglês, e volta", async () => {
  answers.find_update = () => ({ version: "1.2.0", notes: "- Mais vozes.\n\n### English\n\n- More voices." });
  await open({ mine: [boss], favorites: ["demon"], keys: { demon: "Control+ArrowUp" } });
  await userEvent.click(button("English"));
  expect(calls("set_language")).toEqual([{ language: "en" }]);
  expect(document.documentElement.lang).toBe("en");
  expect(screen.getByRole("region", { name: "Chosen voice" })).toBeTruthy();
  expect(button("Turn voice on")).toBeTruthy();
  expect(screen.getByText("- More voices.")).toBeTruthy();
  noPortuguese("as vozes");
  for (const tab of ["People", "Creatures", "Machines", "Places", "Favorites", "Mine"]) {
    await userEvent.click(button(tab));
    noPortuguese(tab);
  }
  await userEvent.click(button("Settings"));
  noPortuguese("os ajustes");
  await userEvent.click(button("Back to voices"));
  await userEvent.click(button("Create voice"));
  await screen.findByRole("slider", { name: "Growl" });
  noPortuguese("o editor");
  await userEvent.click(button("Cancel"));
  for (const some of [
    { on: true }, { on: true, live: true }, { hearing: true }, { phrase: "recording" }, { phrase: "playing" },
    { phrase: "ready" }, { voice: boss.id }, { cable: false }, { cable: false, restart: true }, { tone: -3 },
  ] satisfies Partial<Voice>[]) {
    now = voiceWith({ language: "en", mine: [boss], ...some });
    tell("voice");
    await new Promise((done) => setTimeout(done));
    noPortuguese(JSON.stringify(some));
  }
  await userEvent.click(button("Português"));
  expect(calls("set_language").at(-1)).toEqual({ language: "pt" });
  expect(document.documentElement.lang).toBe("pt-BR");
  expect(button("Ligar a voz")).toBeTruthy();
});

test("sem favoritas nem vozes próprias, os convites também mudam de língua", async () => {
  await open({ language: "en" });
  await userEvent.click(button("Favorites"));
  expect(screen.getByText("No favorites yet")).toBeTruthy();
  await userEvent.click(button("Mine"));
  expect(screen.getByText("No voices of yours yet")).toBeTruthy();
  noPortuguese("os convites");
});

test("os ajustes também trocam a língua", async () => {
  await open({ language: "en" });
  await userEvent.click(button("Settings"));
  expect(button("English").getAttribute("aria-pressed")).toBe("true");
  await userEvent.click(button("Português (Brasil)"));
  expect(screen.getByRole("heading", { name: "Ajustes" })).toBeTruthy();
});

test("um erro na tela muda de língua junto, com o que só o Windows sabe", async () => {
  await open();
  answers.set_voice = () => {
    throw { code: "sound", detail: "0x88890004" };
  };
  await userEvent.click(button("Ligar a voz"));
  expect((await stage().findByRole("alert")).textContent).toContain("O Windows não deixou usar o som: 0x88890004");
  answers.set_language = () => {
    throw { code: "file", detail: "voz.json" };
  };
  await userEvent.click(button("English"));
  expect((await stage().findByRole("alert")).textContent).toContain("voz.json");
  now = voiceWith({ language: "en", problem: { code: "no-mic", detail: null } });
  tell("voice");
  await waitFor(() => expect(button("Turn voice on")).toBeTruthy());
  expect(stage().getByRole("alert").textContent).toContain("Couldn’t read or save voz.json");
});

test("as novidades aparecem na língua da pessoa, e as antigas só em português", () => {
  const both = "- **Inglês** no app.\r\n\r\n### English\r\n\r\n- The app speaks **English**.";
  expect(notesIn("pt", both)).toBe("- Inglês no app.");
  expect(notesIn("en", both)).toBe("- The app speaks English.");
  expect(notesIn("en", "- Mais vozes.")).toBe("- Mais vozes.");
});

test("nenhuma frase fica escrita direto na tela, fora dos arquivos de palavras", () => {
  const files = import.meta.glob<string>(["./*.svelte", "!./Mouth.svelte"], { query: "?raw", import: "default", eager: true });
  const names = ["SmoothVoicer", "English", "Português (Brasil)", "Tab", "Escape", "VB-CABLE"];
  expect(Object.keys(files).length).toBeGreaterThan(5);
  for (const [file, source] of Object.entries(files)) {
    const code = source.replace(/<style[\s\S]*<\/style>|<!--[\s\S]*?-->|\/\*[\s\S]*?\*\/|^\s*\/\/.*$/gm, "");
    // Uma conta não é uma frase: só o que fica em volta dela.
    const literals = [...code.matchAll(/["'`]([^"'`\n]*)["'`]/g)].map(([, text]) => (text ?? "").replace(/\$?\{[^}]*\}/g, ""));
    let markup = code.replace(/<script[\s\S]*?<\/script>/g, "");
    for (let before = ""; before !== markup; ) [before, markup] = [markup, markup.replace(/\{[^{}]*\}/g, "")];
    const texts = [...markup.matchAll(/>([^<>]+)</g)].map(([, text]) => text ?? "");
    const loose = [...literals.filter((text) => !text.startsWith("./") && /[A-ZÀ-Ú][a-zà-ú]{2,}|[à-ú]/.test(text)), ...texts.filter((text) => /[a-zà-ú]{2,}/i.test(text))];
    expect(loose.map((text) => text.trim()).filter((text) => !names.includes(text)), file).toEqual([]);
  }
});
