/** Os controles de quem cria uma voz. Cada um mexe em uma ou mais medidas da receita. */
import type { Sound } from "./api";

export type Slider = {
  id: string;
  name: string;
  /** O que há em cada ponta. */
  ends: [string, string];
  min: number;
  max: number;
  step: number;
  get: (sound: Sound) => number;
  set: (sound: Sound, value: number) => Sound;
};

const LETTERS = Math.log2;
/** O tom de quem ainda não falou: entre um homem e uma mulher. */
const USUAL = 150;

/** De 0 a 100, em uma medida que vai de 0 a 1. */
const part = (key: "growl" | "whisper" | "synth" | "echo" | "room" | "radio" | "below" | "above" | "crowd", name: string, ends: [string, string] = ["Nada", "Muito"]): Slider => ({
  id: key,
  name,
  ends,
  min: 0,
  max: 100,
  step: 1,
  get: (sound) => Math.round(sound[key] * 100),
  set: (sound, value) => ({ ...sound, [key]: value / 100 }),
});

export const groups: { name: string; sliders: Slider[] }[] = [
  {
    name: "Corpo",
    sliders: [
      {
        // Uma voz com alvo anda com o alvo; uma sem, com os meios-tons.
        id: "pitch", name: "Tom", ends: ["Grosso", "Fino"], min: -24, max: 24, step: 1,
        get: (sound) => Math.round(sound.pitch + (sound.aim ? 12 * LETTERS(sound.aim / USUAL) : 0)),
        set: (sound, value) =>
          sound.aim
            ? { ...sound, pitch: 0, aim: Math.min(500, Math.max(60, USUAL * 2 ** (value / 12))) }
            : { ...sound, pitch: value },
      },
      {
        id: "throat", name: "Garganta", ends: ["Gigante", "Miúda"], min: 75, max: 135, step: 1,
        get: (sound) => Math.round(sound.throat * 100),
        set: (sound, value) => ({ ...sound, throat: value / 100 }),
      },
      {
        id: "lively", name: "Ânimo", ends: ["Um tom só", "Exagerado"], min: 0, max: 200, step: 5,
        get: (sound) => Math.round(sound.lively * 100),
        set: (sound, value) => ({ ...sound, lively: value / 100 }),
      },
      {
        id: "warm", name: "Graves", ends: ["Menos", "Mais"], min: -12, max: 12, step: 1,
        get: (sound) => Math.round(sound.warm),
        set: (sound, value) => ({ ...sound, warm: value }),
      },
      {
        id: "bright", name: "Agudos", ends: ["Menos", "Mais"], min: -12, max: 12, step: 1,
        get: (sound) => Math.round(sound.bright),
        set: (sound, value) => ({ ...sound, bright: value }),
      },
    ],
  },
  {
    name: "Textura",
    sliders: [
      part("growl", "Rosnado"),
      part("whisper", "Ar", ["Nada", "Só sussurro"]),
      {
        id: "tremor", name: "Tremor", ends: ["Nada", "Muito"], min: 0, max: 30, step: 1,
        get: (sound) => Math.round(sound.tremor * 10),
        set: (sound, value) => ({ ...sound, tremor: value / 10 }),
      },
      part("synth", "Máquina"),
      part("below", "Voz grossa junto"),
      part("above", "Voz fina junto"),
      part("crowd", "Mais gente junto"),
    ],
  },
  {
    name: "Lugar",
    sliders: [part("room", "Sala", ["Seca", "Catedral"]), part("echo", "Eco"), part("radio", "Rádio")],
  },
];
