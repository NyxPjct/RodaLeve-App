import type { Event, Exam, Guard, Monster, State, View } from "./api";

export const states: Record<State, string> = {
  bad: "Arrume primeiro",
  improve: "Dá para melhorar",
  unknown: "Não consegui ler",
  good: "Está bom",
};

const kinds: Record<Event["kind"], string> = {
  card: "a placa de vídeo parou de responder",
  power: "o PC desligou de repente",
  part: "uma peça avisou que errou",
  "blue-screen": "o Windows caiu em tela azul",
  device: "o programa de um aparelho caiu",
  crash: "programa fechou com erro",
};

/** O que ajuda a achar a causa de um travamento, sem nome da pessoa nem pasta dela. */
export function report(version: string, view: View, exam: Exam | null, monster: Monster | null, guard: Guard | null) {
  const { pc } = view;
  const last = guard?.last;
  const tunings = monster?.tunings.filter((t) => t.done && !t.id.startsWith("inicio:")).map((t) => t.name) ?? [];
  const light = view.games.filter((game) => game.level).map((game) => `${game.name} (${game.level})`);
  return [
    `RodaLeve ${version}`,
    pc
      ? `PC: ${pc.gpu ?? "placa não reconhecida"}, ${pc.cpu}, ${pc.ram_gb} GB de memória`
      : "PC: não consegui analisar",
    "",
    "Peças:",
    ...(exam?.parts.map((part) => `- ${part.name}: ${states[part.state]}. ${part.found}`) ?? ["- sem exame"]),
    "",
    "Erros anotados pelo Windows em 7 dias:",
    ...(exam?.events.length
      ? exam.events.slice(0, 60).map(({ kind, when, what }) => {
          const time = new Date(when);
          const day = Number.isNaN(time.getTime()) ? when : time.toLocaleString("pt-BR");
          return `- ${day}: ${kinds[kind]}${what ? `: ${what}` : ""}`;
        })
      : ["- nenhum lido"]),
    "",
    `Vigia: ${guard?.on ? "ligado" : "desligado"}`,
    last
      ? `Última partida: ${last.name}, ${last.minutes} min. Segurou ${last.held.join(", ") || "nada"}.`
      : "Última partida: nenhuma",
    `Ajustes ligados: ${tunings.join(", ") || "nenhum"}`,
    `Modo leve: ${light.join(", ") || "nenhum jogo"}`,
  ].join("\n");
}
