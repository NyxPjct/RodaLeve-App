import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** A receita de uma voz, como em `crates/core/src/voice/sound.rs`. */
export type Sound = {
  pitch: number;
  aim: number | null;
  lively: number;
  tune: boolean;
  tremor: number;
  throat: number;
  below: number;
  above: number;
  growl: number;
  whisper: number;
  synth: number;
  ring: number;
  ring_hz: number;
  crush: number;
  radio: number;
  low: number;
  high: number;
  drive: number;
  crowd: number;
  wave: number;
  wave_hz: number;
  chop: number;
  chop_hz: number;
  warm: number;
  bright: number;
  close: number;
  metal: number;
  echo: number;
  echo_ms: number;
  room: number;
  size: number;
};
/** Uma voz feita pela pessoa. `look`: a voz pronta de onde ela partiu. Sem `id`, ainda não foi guardada. */
export type Mine = { id: string; name: string; look: string; sound: Sound };
export type Language = "pt" | "en";
/** O que deu errado. As palavras de cada código estão em `words`. */
export type Problem = { code: string; detail: string | null };
export type Voice = {
  language: Language;
  on: boolean;
  /** A voz escolhida: uma pronta ou uma de `mine`. */
  voice: string;
  /** O ajuste fino dela, em meios-tons, de -12 a 12. */
  tone: number;
  favorites: string[];
  mine: Mine[];
  /** O atalho de cada voz, e os de `toggle` e `next`. */
  keys: Record<string, string>;
  /** Tira o barulho do microfone. */
  clean: boolean;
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
  /** A frase gravada para ouvir em cada voz. */
  phrase: "none" | "recording" | "ready" | "playing";
  problem: Problem | null;
};
export type Progress = { done: number; total: number | null };
/** Uma versão mais nova do SmoothVoicer, com o que mudou nela. */
export type News = { version: string; notes: string };

export const voice = () => invoke<Voice>("voice");
/** O volume da fala, de 0 a 1. */
export const level = () => invoke<number>("level");
export const setLanguage = (language: Language) => invoke<Voice>("set_language", { language });
export const setVoice = (on: boolean) => invoke<Voice>("set_voice", { on });
export const chooseVoice = (id: string) => invoke<Voice>("choose_voice", { id });
export const setTone = (tone: number) => invoke<Voice>("set_tone", { tone });
export const setFavorite = (id: string, on: boolean) => invoke<Voice>("set_favorite", { id, on });
export const setClean = (on: boolean) => invoke<Voice>("set_clean", { on });
export const chooseMic = (mic: string | null) => invoke<Voice>("choose_mic", { mic });
export const hearVoice = (on: boolean) => invoke<Voice>("hear_voice", { on });
export const recipe = (id: string) => invoke<Sound | null>("recipe", { id });
/** Ouve uma voz ainda sem guardar. `null`: volta para a escolhida. */
export const tryVoice = (sound: Sound | null) => invoke<void>("try_voice", { sound });
export const keepVoice = (mine: Mine) => invoke<Voice>("keep_voice", { mine });
export const forgetVoice = (id: string) => invoke<Voice>("forget_voice", { id });
export const recordPhrase = () => invoke<Voice>("record_phrase");
export const playPhrase = () => invoke<Voice>("play_phrase");
export const stopPhrase = () => invoke<Voice>("stop_phrase");
/** Enquanto a tela lê uma combinação, os atalhos não valem. */
export const readKeys = (on: boolean) => invoke<void>("read_keys", { on });
export const setKey = (what: string, key: string | null) => invoke<Voice>("set_key", { what, key });
export const installCable = () => invoke<Voice>("install_cable");
export const removeCable = () => invoke<Voice>("remove_cable");
export const openLink = (link: "cable" | "mic-settings" | "project") => invoke<void>("open_link", { link });
export const onVoice = (then: () => void) => listen("voice", then);

export const version = () => invoke<string>("version");
export const findUpdate = () => invoke<News | null>("find_update");
/** Baixa, instala e fecha o programa, que abre de novo sozinho. */
export const update = () => invoke<void>("update");
export const onProgress = (then: (progress: Progress) => void) =>
  listen<Progress>("download", (event) => then(event.payload));
