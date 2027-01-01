/** Os atalhos de teclado, como o programa os guarda e como a pessoa os lê. */

const MODIFIERS = ["Control", "Alt", "Shift", "Meta"];
const NAMES: Record<string, string> = {
  control: "Ctrl",
  ctrl: "Ctrl",
  alt: "Alt",
  shift: "Shift",
  super: "Windows",
  arrowup: "seta para cima",
  arrowdown: "seta para baixo",
  arrowleft: "seta para a esquerda",
  arrowright: "seta para a direita",
  space: "Espaço",
  enter: "Enter",
  pageup: "Page Up",
  pagedown: "Page Down",
  numpadadd: "Num +",
  numpadsubtract: "Num -",
  numpadmultiply: "Num *",
  numpaddivide: "Num /",
  numpaddecimal: "Num ,",
  numpadenter: "Num Enter",
};
const ORDER = ["Ctrl", "Alt", "Shift", "Windows"];

/** `null`: só um Ctrl, Alt ou Shift, por enquanto. */
export function read(event: KeyboardEvent): string | null {
  if (MODIFIERS.includes(event.key) || !event.code) return null;
  const held = [
    event.ctrlKey && "Control",
    event.altKey && "Alt",
    event.shiftKey && "Shift",
    event.metaKey && "Super",
  ].filter(Boolean);
  return [...held, event.code].join("+");
}

/** "shift+control+KeyV" vira "Ctrl + Shift + V". */
export function show(key: string): string {
  const parts = key.split("+").map((part) => {
    const known = NAMES[part.toLowerCase()];
    return known ?? part.replace(/^(Key|Digit)/, "").replace(/^Numpad/, "Num ");
  });
  const held = ORDER.filter((name) => parts.includes(name));
  return [...held, ...parts.filter((part) => !ORDER.includes(part))].join(" + ");
}
