/** A língua da tela. Quem guarda a escolha é o programa: aqui fica só a que está valendo. */
import type { Language, Problem } from "./api";
import { en } from "./words/en";
import { pt, type Words } from "./words/pt";

const all: Record<Language, Words> = { pt, en };

// Até o programa responder, a do Windows.
let current = $state<Language>(navigator.language.startsWith("pt") ? "pt" : "en");

export const words = (): Words => all[current];
export const language = (): Language => current;

export function speak(language: Language) {
  current = language;
  document.documentElement.lang = language === "pt" ? "pt-BR" : language;
}

/** O que deu errado, em palavras. */
export function explain(reason: unknown): string {
  const known = typeof reason === "object" && reason !== null && "code" in reason;
  const { code, detail } = known ? (reason as Problem) : { code: "other", detail: String(reason) };
  const problems: Record<string, string> = words().problems;
  return (problems[code] ?? words().problems.other).replace("{}", () => detail ?? code);
}

/** As novidades vêm nas duas línguas, uma embaixo da outra. As de antes da 1.1.0 só têm a primeira. */
export function notesIn(language: Language, notes: string): string {
  const [portuguese = "", english] = notes.split(/^### English\s*$/m);
  // A tela mostra o texto puro, sem os asteriscos do negrito.
  return (language === "en" ? (english ?? portuguese) : portuguese).replaceAll("**", "").trim();
}
