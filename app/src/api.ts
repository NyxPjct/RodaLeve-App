import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type GameId = "fivem" | "gta-v" | "hogwarts";
export type Level = "light" | "lighter" | "lightest";
export type Rating = "good" | "fair" | "poor" | "unlikely" | "unknown";
/** `worst` é a média do 1% de quadros mais lentos. */
export type Fps = { average: number; worst: number; limit?: "gpu" | "cpu" | "cap" | null };

export type Game = {
  id: GameId;
  name: string;
  found: boolean;
  open: boolean;
  verdict: { rating: Rating; reasons: string[]; level: Level } | null;
  level: Level | null;
  holds: boolean;
  measures: { without: Fps | null; with: Fps | null; level: Level | null };
  gain: number | null;
  /** Algo impede de mexer neste jogo. */
  problem: string | null;
};
export type Pc = { ram_gb: number; cpu: string; gpu: string | null; vram_gb: number | null };
export type View = { pc: Pc | null; games: Game[] };
export type Progress = { done: number; total: number | null };

export type State = "bad" | "improve" | "unknown" | "good";
export type PartId = "disk" | "gpu" | "memory" | "cpu" | "screen" | "programs";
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
/** `slots`: encaixes de memória da placa-mãe, com `null` nos vazios. */
export type Exam = { parts: Part[]; slots: (Stick | null)[] };
export type Tuning = { id: string; name: string; about: string; done: boolean; suggested: boolean };
export type Monster = { on: boolean; tunings: Tuning[]; problem: string | null };
export type Changed = { view: View; monster: Monster; problems: string[] };

export const exam = () => invoke<Exam | null>("exam");
export const monster = () => invoke<Monster>("monster");
export const turnOn = (tunings: string[], games: GameId[]) =>
  invoke<Changed>("turn_on", { tunings, games });
export const turnOff = () => invoke<Changed>("turn_off");
export const openLink = (link: Link) => invoke<void>("open_link", { link });
export const view = () => invoke<View>("view");
export const install = (game: GameId, level: Level) => invoke<View>("install", { game, level });
export const undo = (game: GameId) => invoke<View>("undo", { game });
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
    about: "Abaixo do mínimo do menu do jogo. Fica feio, mas é o que mais alivia.",
  },
];
export const levelName = (id: Level) => levels.find((level) => level.id === id)!.name;
