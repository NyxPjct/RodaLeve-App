import type { Crash, Event, Exam, Guard, Monster, State, View, Voice } from "./api";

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
  hang: "programa parou de responder",
  memory: "a memória do PC acabou",
};

const causes: Record<Crash["cause"], string> = {
  memory: "faltou memória no PC",
  "video-memory": "faltou memória na placa de vídeo",
  card: "a placa de vídeo parou de responder",
  other: "motivo desconhecido",
};
const gb = (mb: number) => (mb / 1024).toLocaleString("pt-BR", { maximumFractionDigits: 1 });
const crash = ({ game, when, cause, minutes, card, free_mb, total_mb }: Crash) =>
  [
    `- ${new Date(when).toLocaleString("pt-BR")}: ${game}`,
    causes[cause],
    minutes !== null && `depois de ${minutes} min`,
    card && `na ${card}`,
    free_mb !== null && total_mb !== null && `com ${gb(free_mb)} GB livres de ${Math.round(total_mb / 1024)} GB`,
  ]
    .filter(Boolean)
    .join(", ");

/** O que ajuda a achar a causa de um travamento, sem nome da pessoa nem pasta dela. */
export function report(
  version: string,
  view: View,
  exam: Exam | null,
  monster: Monster | null,
  guard: Guard | null,
  voice: Voice | null,
) {
  const { pc } = view;
  const last = guard?.last;
  const tunings = monster?.tunings.filter((t) => t.done && !t.id.startsWith("inicio:")).map((t) => t.name) ?? [];
  const light = view.games.filter((game) => game.level).map((game) => `${game.name} (${game.level})`);
  const short = view.games
    .filter((game) => game.found && game.verdict?.reasons.length)
    .map((game) => `- ${game.name}: ${game.verdict!.reasons.join(" ")}`);
  return [
    `Smoth RunVoice ${version}`,
    pc
      ? `PC: ${pc.gpu ?? "placa não reconhecida"}, ${pc.cpu}, ${pc.ram_gb} GB de memória`
      : "PC: não consegui analisar",
    "",
    "Peças:",
    ...(exam?.parts.map((part) => `- ${part.name}: ${states[part.state]}. ${part.found}`) ?? ["- sem exame"]),
    "",
    "O que falta para os jogos:",
    ...(short.length ? short : ["- nada nos que ele conhece"]),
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
    "Quedas que os jogos anotaram em 7 dias:",
    ...(exam?.crashes.length ? exam.crashes.slice(0, 20).map(crash) : ["- nenhuma"]),
    "",
    `Vigia: ${guard?.on ? "ligado" : "desligado"}`,
    last
      ? `Última partida: ${last.name}, ${last.minutes} min. Segurou ${last.held.join(", ") || "nada"}.`
      : "Última partida: nenhuma",
    `Ajustes ligados: ${tunings.join(", ") || "nenhum"}`,
    `Modo leve: ${light.join(", ") || "nenhum jogo"}`,
    `Modificador de voz: ${voice?.on ? "ligado" : "desligado"}, microfone virtual ${voice?.cable ? "instalado" : "não instalado"}`,
    ...(voice?.problem ? [`Problema na voz: ${voice.problem}`] : []),
  ].join("\n");
}
