import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** `fivem`, `gta-v`, `arcanemp`, `hogwarts` ou `unreal:` e o nome da pasta do jogo. */
export type GameId = string;
export type Level = "light" | "lighter" | "lightest" | "supernova";
export type Rating = "good" | "fair" | "poor" | "unlikely" | "unknown";
export type Game = {
  id: GameId;
  name: string;
  found: boolean;
  verdict: { rating: Rating; reasons: string[]; level: Level } | null;
  level: Level | null;
  /** Quantos por cento dos pontos da tela o jogo desenha; o resto é ampliado. */
  pixels: number | null;
  /** Algo impede de mexer neste jogo. */
  problem: string | null;
};
export type Pc = { ram_gb: number; cpu: string; gpu: string | null; vram_gb: number | null; two_gpus: boolean };
export type View = { pc: Pc | null; games: Game[] };
export type Progress = { done: number; total: number | null };

export type State = "bad" | "improve" | "unknown" | "good";
export type PartId = "disk" | "gpu" | "memory" | "cpu" | "screen" | "programs" | "power" | "errors" | "crashes";
export type Link =
  | "amd-driver"
  | "nvidia-driver"
  | "intel-driver"
  | "screen-settings"
  | "cable"
  | "mic-settings";
export type Part = {
  id: PartId;
  name: string;
  state: State;
  found: string;
  advice: string | null;
  link: Link | null;
};
export type Stick = { mb: number; kind: string | null; speed: number; configured: number };
/**
 * Um erro que o Windows anotou. `what`: o programa e a parte dele que falhou. Em `memory`, quem mais ocupava.
 */
export type Event = {
  kind: "card" | "power" | "part" | "blue-screen" | "device" | "crash" | "hang" | "memory";
  when: string;
  what: string | null;
};
/** Uma queda que o próprio jogo anotou. `when`: milissegundos desde 1970. `card`: a placa em que ele rodava. */
export type Crash = {
  game: string;
  when: number;
  cause: "memory" | "video-memory" | "card" | "other";
  minutes: number | null;
  card: string | null;
  free_mb: number | null;
  total_mb: number | null;
};
/** `slots`: encaixes de memória, com `null` nos vazios. `events` e `crashes`: os erros e as quedas de sete dias. */
export type Exam = { parts: Part[]; slots: (Stick | null)[]; events: Event[]; crashes: Crash[] };
export type Tuning = { id: string; name: string; about: string; done: boolean; suggested: boolean };
export type Monster = { on: boolean; tunings: Tuning[]; problem: string | null };
export type Changed = { view: View; monster: Monster; problems: string[] };

/** O que fazer com um programa enquanto o jogo está na frente. */
export type Care = "leave" | "slow";
export type GuardProgram = { name: string; exe: string; ram_mb: number; care: Care; chosen: boolean };
export type Guard = {
  on: boolean;
  auto_light: boolean;
  /** `away`: a pessoa saiu do jogo por um momento. */
  playing: {
    name: string;
    exe: string;
    away: boolean;
    held: { name: string; count: number }[];
  } | null;
  last: { name: string; exe: string; minutes: number; held: string[] } | null;
  programs: GuardProgram[];
  lightened: string[];
  /** Os programas segurados só usam `shared` dos núcleos. Zero: são poucos para dividir. */
  cores: { total: number; shared: number };
};

export type VoiceKind =
  | "deep"
  | "monster"
  | "man"
  | "woman"
  | "high"
  | "squirrel"
  | "robot"
  | "radio"
  | "cave"
  | "normal";
export type Voice = {
  on: boolean;
  kind: VoiceKind;
  /** O ajuste fino, em meios-tons, de -12 a 12. */
  tone: number;
  /** O microfone virtual está instalado. */
  cable: boolean;
  /** Falta reiniciar o PC para ele aparecer. */
  restart: boolean;
  mics: { id: string; name: string }[];
  /** O escolhido. `null`: o que o Windows usa. */
  mic: string | null;
  /** O nome do que está valendo. */
  using: string | null;
  /** Um programa está ouvindo a voz mudada agora. */
  live: boolean;
  /** A pessoa está se ouvindo. */
  hearing: boolean;
  /** O volume da fala, de 0 a 1. */
  level: number;
  problem: string | null;
};

/** Uma versão mais nova do Smoth RunVoice, com o que mudou nela. */
export type News = { version: string; notes: string };

export const version = () => invoke<string>("version");
export const findUpdate = () => invoke<News | null>("find_update");
/** Baixa, instala e fecha o Smoth RunVoice, que abre de novo sozinho. */
export const update = () => invoke<void>("update");
export const guard = () => invoke<Guard>("guard");
export const setGuard = (on: boolean) => invoke<Guard>("set_guard", { on });
export const setAutoLight = (on: boolean) => invoke<Guard>("set_auto_light", { on });
export const chooseCare = (exe: string, care: Care | null) => invoke<Guard>("choose_care", { exe, care });
export const markGame = (exe: string, isGame: boolean | null) => invoke<Guard>("mark_game", { exe, isGame });
export const onGuard = (then: () => void) => listen("guard", then);
export const voice = () => invoke<Voice>("voice");
export const setVoice = (on: boolean) => invoke<Voice>("set_voice", { on });
export const chooseVoice = (kind: VoiceKind, tone: number) => invoke<Voice>("choose_voice", { kind, tone });
export const chooseMic = (mic: string | null) => invoke<Voice>("choose_mic", { mic });
export const hearVoice = (on: boolean) => invoke<Voice>("hear_voice", { on });
export const installCable = () => invoke<Voice>("install_cable");
export const removeCable = () => invoke<Voice>("remove_cable");
export const onVoice = (then: () => void) => listen("voice", then);
export const openAmd = () => invoke<void>("open_amd");
export const exam = () => invoke<Exam | null>("exam");
export const monster = () => invoke<Monster>("monster");
export const turnOn = (tunings: string[], games: GameId[]) =>
  invoke<Changed>("turn_on", { tunings, games });
export const turnOff = () => invoke<Changed>("turn_off");
export const openLink = (link: Link) => invoke<void>("open_link", { link });
export const view = () => invoke<View>("view");
export const onProgress = (then: (progress: Progress) => void) =>
  listen<Progress>("download", (event) => then(event.payload));
