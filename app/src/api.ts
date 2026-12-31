import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** `fivem`, `gta-v`, `arcanemp`, `hogwarts` ou `unreal:` e o nome da pasta do jogo. */
export type GameId = string;
export type Level = "light" | "lighter" | "lightest" | "supernova";
export type Rating = "good" | "fair" | "poor" | "unlikely" | "unknown";
/** `worst` é a média do 1% de quadros mais lentos. */
export type Fps = { average: number; worst: number; limit?: Limit | null };

export type Limit = "gpu" | "cpu" | "cap";
/** O que a Supernova decidiu depois da última medição. */
export type Step =
  | { what: "reached" }
  | { what: "next"; level: Level; cap: number | null }
  | { what: "capped" }
  | { what: "floor"; limit: Limit | null };
export type Aim = {
  goal: number;
  step: Step | null;
  /** `waiting`: entra quando o jogo fechar. `applied`: entrou, e falta medir de novo. */
  status: "idle" | "waiting" | "applied" | "failed";
};

export type Game = {
  id: GameId;
  name: string;
  found: boolean;
  open: boolean;
  verdict: { rating: Rating; reasons: string[]; level: Level } | null;
  level: Level | null;
  /** Limite de quadros que o modo leve deixou no jogo. */
  cap: number | null;
  /** O último nível que ainda muda algo neste jogo. */
  floor: Level;
  aim: Aim;
  holds: boolean;
  /** Quantos por cento dos pontos da tela o jogo desenha; o resto é ampliado. */
  pixels: number | null;
  measures: { without: Fps | null; with: Fps | null; level: Level | null };
  gain: number | null;
  /** Algo impede de mexer neste jogo. */
  problem: string | null;
};
export type Pc = { ram_gb: number; cpu: string; gpu: string | null; vram_gb: number | null; two_gpus: boolean };
export type View = { pc: Pc | null; games: Game[] };
export type Progress = { done: number; total: number | null };

export type State = "bad" | "improve" | "unknown" | "good";
export type PartId = "disk" | "gpu" | "memory" | "cpu" | "screen" | "programs" | "power" | "errors" | "crashes";
export type Link = "amd-driver" | "nvidia-driver" | "intel-driver" | "screen-settings";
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

/** Uma medição ou mudança em andamento em um jogo, e o que deu errado na última. */
export type Job = { what: "install" | "undo" | "measure" | "goal" | null; error: string };

/** Uma versão mais nova do RodaLeve, com o que mudou nela. */
export type News = { version: string; notes: string };

export const version = () => invoke<string>("version");
export const findUpdate = () => invoke<News | null>("find_update");
/** Baixa, instala e fecha o RodaLeve, que abre de novo sozinho. */
export const update = () => invoke<void>("update");
export const guard = () => invoke<Guard>("guard");
export const setGuard = (on: boolean) => invoke<Guard>("set_guard", { on });
export const setAutoLight = (on: boolean) => invoke<Guard>("set_auto_light", { on });
export const chooseCare = (exe: string, care: Care | null) => invoke<Guard>("choose_care", { exe, care });
export const markGame = (exe: string, isGame: boolean | null) => invoke<Guard>("mark_game", { exe, isGame });
export const onGuard = (then: () => void) => listen("guard", then);
export const openAmd = () => invoke<void>("open_amd");
export const exam = () => invoke<Exam | null>("exam");
export const monster = () => invoke<Monster>("monster");
export const turnOn = (tunings: string[], games: GameId[]) =>
  invoke<Changed>("turn_on", { tunings, games });
export const turnOff = () => invoke<Changed>("turn_off");
export const openLink = (link: Link) => invoke<void>("open_link", { link });
export const view = () => invoke<View>("view");
export const install = (game: GameId, level: Level) => invoke<View>("install", { game, level });
export const undo = (game: GameId) => invoke<View>("undo", { game });
export const setGoal = (game: GameId, goal: number) => invoke<View>("set_goal", { game, goal });
export const skip = (game: GameId) => invoke<View>("skip", { game });
export const measure = (game: GameId) => invoke<View>("measure", { game });
export const openUpscaler = () => invoke<void>("open_upscaler");
export const onProgress = (then: (progress: Progress) => void) =>
  listen<Progress>("download", (event) => then(event.payload));

export const levels: { id: Level; name: string; about: string }[] = [
  { id: "light", name: "Leve", about: "Perde um pouco de beleza." },
  { id: "lighter", name: "Mais leve", about: "Tudo no mínimo e imagem menos nítida." },
  {
    id: "lightest",
    name: "O mais leve",
    about: "Abaixo do mínimo do menu do jogo. Fica feio, mas alivia muito.",
  },
  {
    id: "supernova",
    name: "Supernova",
    about: "Corta tudo o que sobrou. A imagem fica bem feia, e é o mais rápido que dá.",
  },
];
/** Os níveis que mudam algo neste jogo. */
export const levelsOf = (game: Game) => levels.slice(0, levels.findIndex((level) => level.id === game.floor) + 1);
export const levelName = (id: Level) => levels.find((level) => level.id === id)!.name;
