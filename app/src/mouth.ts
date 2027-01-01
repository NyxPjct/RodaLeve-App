/** As linhas de uma boca com lábios, em um desenho de 200 por 130. */
import type { Lips } from "./cast";

const X = 100;
const Y = 58;
/** Quanto o queixo desce na boca toda aberta, para uma boca de 60 de meia largura. */
const DROP = 44;

const n = (x: number) => Math.round(x * 10) / 10;

export type Shape = {
  outer: string;
  inner: string;
  gloss: string;
  /** Onde ficam os dentes de cima e o fundo da boca. */
  teeth: number;
  floor: number;
  corner: number;
  wide: number;
  chin: number;
};

/** `open`: de 0, fechada, a 1. */
export function shape({ wide = 58, top = 14, low = 18, bow = 5, smile = 0 }: Lips, open: number): Shape {
  const drop = open * DROP * Math.sqrt(wide / 60);
  const lift = open * 7;
  // Aberta, a boca estreita um pouco.
  const w = wide * (1 - 0.1 * open);
  const corner = Y - smile;
  const roof = Y - lift;
  const floor = Y + drop;
  const chin = floor + low;
  const sides = (right: number) => X + right * w;
  const outer = [
    `M${n(sides(-1))} ${n(corner)}`,
    `C${n(sides(-0.72))} ${n(corner - top * 0.35)} ${n(sides(-0.46))} ${n(roof - top)} ${n(sides(-0.2))} ${n(roof - top)}`,
    `C${n(sides(-0.1))} ${n(roof - top)} ${n(sides(-0.06))} ${n(roof - top + bow)} ${n(X)} ${n(roof - top + bow)}`,
    `C${n(sides(0.06))} ${n(roof - top + bow)} ${n(sides(0.1))} ${n(roof - top)} ${n(sides(0.2))} ${n(roof - top)}`,
    `C${n(sides(0.46))} ${n(roof - top)} ${n(sides(0.72))} ${n(corner - top * 0.35)} ${n(sides(1))} ${n(corner)}`,
    `C${n(sides(0.84))} ${n(corner + low * 0.5 + drop * 0.8)} ${n(sides(0.46))} ${n(chin)} ${n(X)} ${n(chin)}`,
    `C${n(sides(-0.46))} ${n(chin)} ${n(sides(-0.84))} ${n(corner + low * 0.5 + drop * 0.8)} ${n(sides(-1))} ${n(corner)}Z`,
  ].join("");
  const inner = [
    `M${n(sides(-0.9))} ${n(corner + 0.5)}`,
    `C${n(sides(-0.5))} ${n(roof + 1)} ${n(sides(-0.2))} ${n(roof - 1)} ${n(X)} ${n(roof + 2)}`,
    `C${n(sides(0.2))} ${n(roof - 1)} ${n(sides(0.5))} ${n(roof + 1)} ${n(sides(0.9))} ${n(corner + 0.5)}`,
    `C${n(sides(0.7))} ${n(floor * 0.8 + corner * 0.2 + 2)} ${n(sides(0.36))} ${n(floor + 3)} ${n(X)} ${n(floor + 3)}`,
    `C${n(sides(-0.36))} ${n(floor + 3)} ${n(sides(-0.7))} ${n(floor * 0.8 + corner * 0.2 + 2)} ${n(sides(-0.9))} ${n(corner + 0.5)}Z`,
  ].join("");
  const shine = floor + 3 + low * 0.38;
  const gloss = `M${n(sides(-0.34))} ${n(shine - 1)}Q${n(sides(-0.12))} ${n(shine + 3.5)} ${n(sides(0.1))} ${n(shine + 3)}`;
  return { outer, inner, gloss, teeth: roof, floor, corner, wide: w, chin };
}
