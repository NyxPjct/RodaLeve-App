/** Os controles de quem cria uma voz. Cada um mexe em uma ou mais medidas da receita. */
import type { Sound } from "./api";
import type { SliderId, Words } from "./words/pt";

export type Slider = {
  id: SliderId;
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
const part = (key: "growl" | "whisper" | "synth" | "echo" | "room" | "radio" | "below" | "above" | "crowd"): Slider => ({
  id: key,
  min: 0,
  max: 100,
  step: 1,
  get: (sound) => Math.round(sound[key] * 100),
  set: (sound, value) => ({ ...sound, [key]: value / 100 }),
});

export const groups: { id: keyof Words["groups"]; sliders: Slider[] }[] = [
  {
    id: "body",
    sliders: [
      {
        // Uma voz com alvo anda com o alvo; uma sem, com os meios-tons.
        id: "pitch", min: -24, max: 24, step: 1,
        get: (sound) => Math.round(sound.pitch + (sound.aim ? 12 * LETTERS(sound.aim / USUAL) : 0)),
        set: (sound, value) =>
          sound.aim
            ? { ...sound, pitch: 0, aim: Math.min(500, Math.max(60, USUAL * 2 ** (value / 12))) }
            : { ...sound, pitch: value },
      },
      {
        id: "throat", min: 75, max: 135, step: 1,
        get: (sound) => Math.round(sound.throat * 100),
        set: (sound, value) => ({ ...sound, throat: value / 100 }),
      },
      {
        id: "lively", min: 0, max: 200, step: 5,
        get: (sound) => Math.round(sound.lively * 100),
        set: (sound, value) => ({ ...sound, lively: value / 100 }),
      },
      {
        id: "warm", min: -12, max: 12, step: 1,
        get: (sound) => Math.round(sound.warm),
        set: (sound, value) => ({ ...sound, warm: value }),
      },
      {
        id: "bright", min: -12, max: 12, step: 1,
        get: (sound) => Math.round(sound.bright),
        set: (sound, value) => ({ ...sound, bright: value }),
      },
    ],
  },
  {
    id: "texture",
    sliders: [
      part("growl"),
      part("whisper"),
      {
        id: "tremor", min: 0, max: 30, step: 1,
        get: (sound) => Math.round(sound.tremor * 10),
        set: (sound, value) => ({ ...sound, tremor: value / 10 }),
      },
      part("synth"),
      part("below"),
      part("above"),
      part("crowd"),
    ],
  },
  {
    id: "place",
    sliders: [part("room"), part("echo"), part("radio")],
  },
];
