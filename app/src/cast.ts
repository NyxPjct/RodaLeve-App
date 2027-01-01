/** O elenco: o nome, a cor e a boca de cada voz pronta. O som delas está em `crates/core/src/voice/cast.rs`. */

const garganta = "#2b0716";
const dente = "#fff4e4";
const batom = "#e5123f";
const lingua = "#ff5d73";
const ouro = "#ffc53d";
const menta = "#7ee2c1";
const enxague = "#3db5f2";
const chiclete = "#ffb3d1";

export type Group = "people" | "creatures" | "machines" | "places";
export type Teeth = "row" | "gap" | "fangs" | "sharp" | "buck" | "few" | "one" | "gold" | "none";
/** O que há em volta dos lábios. */
export type Extra =
  | "beard"
  | "bubbles"
  | "drool"
  | "finger"
  | "fork"
  | "gloss"
  | "metal"
  | "mic"
  | "milk"
  | "mole"
  | "moustache"
  | "smoke"
  | "sparkle"
  | "stitches"
  | "stubble"
  | "tusks"
  | "wart"
  | "whiskers"
  | "wrinkles";
/** Uma boca com lábios. As medidas são de um desenho de 200 por 130. */
export type Lips = {
  kind: "lips";
  color: string;
  /** Metade da largura. */
  wide?: number;
  /** A altura de cada lábio. */
  top?: number;
  low?: number;
  /** O quanto o meio do lábio de cima afunda. */
  bow?: number;
  /** Os cantos sobem. Abaixo de zero, descem. */
  smile?: number;
  teeth?: Teeth;
  extras?: Extra[];
};
/** Uma boca que não tem lábios. */
export type Thing = {
  kind: "robot" | "helmet" | "screen" | "pixels" | "choir" | "walkie" | "phone" | "megaphone" | "board" | "cave" | "arch" | "fan" | "sheet";
};
export type Look = Lips | Thing;
export type Role = {
  id: string;
  name: string;
  about: string;
  group: Group;
  /** A cor do fundo e a do que se escreve nele. */
  ground: string;
  ink: string;
  /** A largura (50 a 150) e o peso (100 a 900) do nome: a letra tem o corpo da voz. */
  width: number;
  weight: number;
  look: Look;
};

const dark = garganta;
const light = dente;

export const cast: Role[] = [
  {
    id: "sexy-man", name: "Masculina sexy", about: "Grave, com um sopro, bem perto do ouvido", group: "people",
    ground: batom, ink: light, width: 88, weight: 820,
    look: { kind: "lips", color: "#7d0a26", wide: 64, top: 17, low: 23, bow: 5, smile: 3, teeth: "row", extras: ["stubble", "gloss"] },
  },
  {
    id: "soft-woman", name: "Feminina suave", about: "Macia e calma, quase cochichando", group: "people",
    ground: chiclete, ink: dark, width: 62, weight: 340,
    look: { kind: "lips", color: batom, wide: 56, top: 20, low: 25, bow: 9, smile: 2, teeth: "row", extras: ["gloss", "mole"] },
  },
  {
    id: "announcer", name: "Locutor", about: "Encorpada e animada, de comercial", group: "people",
    ground: ouro, ink: dark, width: 140, weight: 900,
    look: { kind: "lips", color: "#c5381f", wide: 72, top: 12, low: 17, bow: 4, smile: 8, teeth: "row", extras: ["mic"] },
  },
  {
    id: "woman", name: "Feminina", about: "Uma voz de mulher, do dia a dia", group: "people",
    ground: dente, ink: dark, width: 78, weight: 560,
    look: { kind: "lips", color: lingua, wide: 58, top: 16, low: 20, bow: 7, smile: 5, teeth: "row", extras: ["gloss"] },
  },
  {
    id: "man", name: "Masculina", about: "Uma voz de homem, do dia a dia", group: "people",
    ground: enxague, ink: dark, width: 104, weight: 720,
    look: { kind: "lips", color: "#b4493a", wide: 58, top: 10, low: 14, bow: 3, smile: 2, teeth: "row", extras: ["beard"] },
  },
  {
    id: "husky-woman", name: "Feminina rouca", about: "Arranhada, de quem cantou a noite toda", group: "people",
    ground: lingua, ink: dark, width: 84, weight: 700,
    look: { kind: "lips", color: "#6e0726", wide: 62, top: 19, low: 22, bow: 8, smile: -2, teeth: "row", extras: ["smoke"] },
  },
  {
    id: "deep", name: "Grave", about: "A sua voz, mais grossa", group: "people",
    ground: "#15305c", ink: light, width: 130, weight: 900,
    look: { kind: "lips", color: "#e2725b", wide: 70, top: 20, low: 27, bow: 4, smile: -2, teeth: "row" },
  },
  {
    id: "high", name: "Fina", about: "A sua voz, mais aguda", group: "people",
    ground: menta, ink: dark, width: 50, weight: 260,
    look: { kind: "lips", color: batom, wide: 40, top: 9, low: 11, bow: 5, smile: 3, teeth: "row" },
  },
  {
    id: "kid", name: "Criança", about: "Pequena e cheia de energia", group: "people",
    ground: "#ffdd7a", ink: dark, width: 92, weight: 640,
    look: { kind: "lips", color: "#f0657a", wide: 42, top: 9, low: 11, bow: 4, smile: 9, teeth: "gap", extras: ["milk"] },
  },
  {
    id: "baby", name: "Bebê", about: "De fralda, mas já falando", group: "people",
    ground: "#bfe8ff", ink: dark, width: 110, weight: 480,
    look: { kind: "lips", color: "#ff8a9c", wide: 28, top: 10, low: 13, bow: 6, smile: 2, teeth: "one", extras: ["drool"] },
  },
  {
    id: "grandpa", name: "Vovô", about: "Trêmula, cheia de histórias", group: "people",
    ground: "#5fbfa3", ink: dark, width: 96, weight: 460,
    look: { kind: "lips", color: "#b8604f", wide: 50, top: 7, low: 10, bow: 2, smile: 3, teeth: "few", extras: ["moustache"] },
  },
  {
    id: "grandma", name: "Vovó", about: "Fininha e trêmula, oferecendo bolo", group: "people",
    ground: "#f7a07a", ink: dark, width: 82, weight: 420,
    look: { kind: "lips", color: "#c2185b", wide: 46, top: 10, low: 12, bow: 6, smile: 5, teeth: "row", extras: ["wrinkles"] },
  },
  {
    id: "whisper", name: "Sussurro", about: "Só ar, sem voz nenhuma", group: "people",
    ground: "#4d1029", ink: light, width: 72, weight: 160,
    look: { kind: "lips", color: lingua, wide: 44, top: 13, low: 16, bow: 6, teeth: "none", extras: ["finger"] },
  },
  {
    id: "monster", name: "Monstro", about: "Enorme e rosnando", group: "creatures",
    ground: "#0e7c66", ink: light, width: 150, weight: 900,
    look: { kind: "lips", color: "#073d37", wide: 84, top: 12, low: 15, bow: 1, smile: 8, teeth: "sharp" },
  },
  {
    id: "demon", name: "Demônio", about: "Três vozes saindo da mesma garganta", group: "creatures",
    ground: "#8e0018", ink: light, width: 112, weight: 880,
    look: { kind: "lips", color: "#1c0309", wide: 68, top: 15, low: 17, bow: 9, smile: 10, teeth: "fangs", extras: ["fork"] },
  },
  {
    id: "giant", name: "Gigante", about: "Lenta e funda, faz o chão tremer", group: "creatures",
    ground: "#f08a3c", ink: dark, width: 150, weight: 780,
    look: { kind: "lips", color: "#8a2a1c", wide: 108, top: 30, low: 38, bow: 6, smile: -3, teeth: "row" },
  },
  {
    id: "orc", name: "Orc", about: "Grossa, suja e brava", group: "creatures",
    ground: "#a7c83a", ink: dark, width: 126, weight: 900,
    look: { kind: "lips", color: "#4f6d17", wide: 68, top: 13, low: 22, bow: 2, smile: -7, teeth: "few", extras: ["tusks"] },
  },
  {
    id: "zombie", name: "Zumbi", about: "Arrastada, caindo aos pedaços", group: "creatures",
    ground: "#a9bda6", ink: dark, width: 76, weight: 800,
    look: { kind: "lips", color: "#4c5c48", wide: 62, top: 11, low: 14, bow: 3, smile: -5, teeth: "few", extras: ["stitches"] },
  },
  {
    id: "ghost", name: "Fantasma", about: "Ar frio e eco de casa vazia", group: "creatures",
    ground: "#1f3a6e", ink: light, width: 100, weight: 120, look: { kind: "sheet" },
  },
  {
    id: "witch", name: "Bruxa", about: "Aguda, arranhada e debochada", group: "creatures",
    ground: "#ff8a3d", ink: dark, width: 58, weight: 760,
    look: { kind: "lips", color: "#3f7d2b", wide: 62, top: 8, low: 10, bow: 5, smile: 13, teeth: "few", extras: ["wart"] },
  },
  {
    id: "goblin", name: "Duende", about: "Baixinho, rápido e encrenqueiro", group: "creatures",
    ground: "#d4e76a", ink: dark, width: 70, weight: 860,
    look: { kind: "lips", color: "#2f6b3a", wide: 76, top: 7, low: 9, bow: 2, smile: 16, teeth: "sharp" },
  },
  {
    id: "squirrel", name: "Esquilo", about: "Bem aguda, de desenho animado", group: "creatures",
    ground: "#f2b36b", ink: dark, width: 54, weight: 680,
    look: { kind: "lips", color: "#7a3b1d", wide: 34, top: 8, low: 9, bow: 8, smile: 7, teeth: "buck", extras: ["whiskers"] },
  },
  {
    id: "alien", name: "Alien", about: "De outro planeta, com várias línguas", group: "creatures",
    ground: "#14213f", ink: menta, width: 144, weight: 240,
    look: { kind: "lips", color: menta, wide: 52, top: 5, low: 6, bow: -3, smile: -4, teeth: "sharp" },
  },
  {
    id: "robot", name: "Robô", about: "De lata, em um tom só", group: "machines",
    ground: enxague, ink: dark, width: 120, weight: 800, look: { kind: "robot" },
  },
  {
    id: "cyborg", name: "Ciborgue", about: "Metade gente, metade máquina", group: "machines",
    ground: dente, ink: dark, width: 108, weight: 860,
    look: { kind: "lips", color: "#c43b3b", wide: 64, top: 14, low: 18, bow: 4, teeth: "row", extras: ["metal"] },
  },
  {
    id: "dark-lord", name: "Lorde de capacete", about: "Respira fundo atrás da máscara", group: "machines",
    ground: "#3a1420", ink: light, width: 116, weight: 760, look: { kind: "helmet" },
  },
  {
    id: "computer", name: "Computador", about: "Uma máquina falando no seu lugar", group: "machines",
    ground: menta, ink: dark, width: 90, weight: 400, look: { kind: "screen" },
  },
  {
    id: "arcade", name: "8 bits", about: "Saiu de um videogame antigo", group: "machines",
    ground: lingua, ink: dark, width: 150, weight: 620, look: { kind: "pixels" },
  },
  {
    id: "autotune", name: "Autotune", about: "Cada palavra cai em uma nota", group: "machines",
    ground: ouro, ink: dark, width: 98, weight: 900,
    look: { kind: "lips", color: "#7a1535", wide: 64, top: 15, low: 20, bow: 6, smile: 6, teeth: "gold", extras: ["sparkle"] },
  },
  {
    id: "choir", name: "Coro", about: "Você e mais um monte de você", group: "machines",
    ground: "#ffd9c2", ink: dark, width: 124, weight: 360, look: { kind: "choir" },
  },
  {
    id: "radio", name: "Rádio", about: "De viatura, com chiado", group: "places",
    ground: "#f08a3c", ink: dark, width: 94, weight: 820, look: { kind: "walkie" },
  },
  {
    id: "phone", name: "Telefone", about: "Uma ligação ruim, de madrugada", group: "places",
    ground: batom, ink: light, width: 74, weight: 600, look: { kind: "phone" },
  },
  {
    id: "megaphone", name: "Megafone", about: "Estourando no meio da rua", group: "places",
    ground: enxague, ink: dark, width: 134, weight: 900, look: { kind: "megaphone" },
  },
  {
    id: "stadium", name: "Estádio", about: "No alto-falante, com a torcida ouvindo", group: "places",
    ground: "#0e7c66", ink: light, width: 146, weight: 700, look: { kind: "board" },
  },
  {
    id: "cave", name: "Caverna", about: "O eco volta das pedras", group: "places",
    ground: "#8a4b32", ink: light, width: 122, weight: 820, look: { kind: "cave" },
  },
  {
    id: "church", name: "Catedral", about: "Sobe até o teto e demora a sumir", group: "places",
    ground: "#ffdd7a", ink: dark, width: 56, weight: 500, look: { kind: "arch" },
  },
  {
    id: "water", name: "Debaixo d'água", about: "Abafada e balançando", group: "places",
    ground: "#1f8fd0", ink: light, width: 102, weight: 540,
    look: { kind: "lips", color: "#ffb04d", wide: 34, top: 17, low: 19, bow: 2, smile: -4, teeth: "none", extras: ["bubbles"] },
  },
  {
    id: "fan", name: "Ventilador", about: "Falando na frente das pás", group: "places",
    ground: "#bfe8ff", ink: dark, width: 86, weight: 760, look: { kind: "fan" },
  },
  {
    id: "normal", name: "Normal", about: "A sua voz de verdade, sem efeito", group: "people",
    ground: "#ffe3d0", ink: dark, width: 100, weight: 500,
    look: { kind: "lips", color: "#c96a5c", wide: 54, top: 11, low: 15, bow: 4, smile: 1, teeth: "row" },
  },
];

const byId = new Map(cast.map((role) => [role.id, role]));
/** A voz pronta com este nome. Uma que esta versão não conhece aparece como a normal. */
export const roleOf = (id: string): Role => byId.get(id) ?? byId.get("normal")!;
