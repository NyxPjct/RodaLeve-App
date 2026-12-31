<script lang="ts">
  import { levelName, measure, setGoal, skip, type Game, type Job, type Limit, type View } from "./api";

  let {
    game,
    busy,
    run,
  }: { game: Game; busy: Job["what"]; run: (what: Job["what"], action: () => Promise<View>) => void } = $props();

  const usual = [30, 45, 60, 75, 90, 120, 144, 165, 240];
  let goals = $derived([...new Set([...usual, game.aim.goal])].sort((a, b) => a - b));
  let step = $derived(game.aim.step);
  /** A medição que vale para o que está instalado agora. */
  let fps = $derived(
    !game.level ? game.measures.without : game.measures.level === game.level ? game.measures.with : null,
  );
  let share = $derived((value: number) => Math.min(100, (value / game.aim.goal) * 100));

  const holding: Record<Limit, string> = {
    gpu: "A placa de vídeo está no limite.",
    cpu: "O processador está no limite.",
    cap: "Algo limita o FPS, e não é falta de força.",
  };
  const advice: Record<Limit, string> = {
    gpu: "Só uma meta menor ou uma placa mais forte passam disto.",
    cpu: "Gráfico mais leve não ajuda mais. Feche programas e prefira servidores menos cheios.",
    cap: "Veja a sincronização vertical e o limite de FPS no menu do jogo.",
  };
  let tune = $derived(
    step?.what === "next" &&
      `nível ${levelName(step.level)}${step.cap ? `, com limite de ${step.cap} quadros para o ritmo não oscilar` : ""}`,
  );
</script>

<section aria-labelledby="goal">
  <h3 id="goal">Meta da Supernova 5000</h3>
  <label class="goal">
    Quero
    <select
      value={String(game.aim.goal)}
      disabled={busy !== null}
      onchange={(event) => {
        const goal = Number(event.currentTarget.value);
        run("goal", () => setGoal(game.id, goal));
      }}
    >
      {#each goals as goal (goal)}<option value={String(goal)}>{goal}</option>{/each}
    </select>
    quadros por segundo
  </label>

  {#if fps}
    <div class="track" aria-hidden="true">
      <div class="average" style:width="{share(fps.average)}%"></div>
      <div class="worst" style:left="{share(fps.worst)}%"></div>
    </div>
    <p>
      Na última medição: <strong>{Math.round(fps.average)}</strong> em média e
      <strong>{Math.round(fps.worst)}</strong> nos piores momentos.
      {#if fps.limit && step?.what !== "reached"}{holding[fps.limit]}{/if}
    </p>
  {/if}

  {#if step?.what === "reached"}
    <p class="done">Meta batida, sem quedas grandes.</p>
  {:else if step?.what === "capped"}
    <p>{advice.cap}</p>
  {:else if step?.what === "floor"}
    <p>
      A Supernova já cortou tudo o que este jogo deixa. {step.limit ? advice[step.limit] : ""}
    </p>
  {:else if tune && game.aim.status === "waiting"}
    <div class="notice next">
      <p>
        {game.open ? `Feche o ${game.name} e a Supernova coloca sozinha:` : "A Supernova está colocando:"}
        {tune}. Depois abra o jogo e meça de novo.
      </p>
      <button disabled={busy !== null} onclick={() => run("goal", () => skip(game.id))}>Não mudar</button>
    </div>
  {:else if tune && game.aim.status === "applied"}
    <p class="done">Entrou: {tune}. Abra o jogo e meça de novo, no mesmo lugar do mapa.</p>
  {:else if tune && game.aim.status === "failed"}
    <p class="notice error">Não consegui colocar: {tune}. Instale pela lista de níveis, mais abaixo, para ver o motivo.</p>
  {:else if tune}
    <p>Para chegar na meta, comece pelo {tune}.</p>
  {:else if !fps}
    <p class="weak">
      Meça com o jogo aberto, em um lugar pesado do mapa. A Supernova descobre quem segura o FPS, escolhe o ajuste e
      coloca quando o jogo fechar.
    </p>
  {/if}

  <div class="actions">
    <button class="main" disabled={busy !== null} onclick={() => run("measure", () => measure(game.id))}>
      {busy === "measure" ? "Medindo…" : "Medir agora"}
    </button>
    {#if busy === "measure"}
      <p role="status">
        Quando o Windows pedir permissão, responda Sim e volte para o jogo em até 15 segundos. Fique nele por mais 30.
        Depois esta janela fecha, e o resultado aparece aqui quando você abrir de novo.
      </p>
    {/if}
  </div>
</section>

<style>
  section {
    display: grid;
    gap: 0.875rem;
  }
  .goal {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.5rem;
    font-size: 1.25rem;
  }
  select {
    padding: 0.125rem 0.5rem;
    border: 2px solid var(--mata);
    border-radius: 0.5rem;
    background: var(--folha);
    color: var(--mata);
    font: inherit;
    font-size: 1.75rem;
    font-weight: 740;
    font-stretch: 85%;
  }
  .track {
    position: relative;
    height: 1.25rem;
    border-radius: 0.25rem;
    border-right: 4px solid var(--mata);
    background: #dbe6d7;
  }
  .average {
    height: 100%;
    border-radius: 0.25rem 0 0 0.25rem;
    background: var(--quadro);
  }
  .worst {
    position: absolute;
    top: -0.25rem;
    bottom: -0.25rem;
    width: 3px;
    margin-left: -3px;
    background: var(--texto);
  }
  .done {
    font-weight: 640;
    color: var(--mata);
  }
  .next {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.75rem;
  }
  .next p {
    flex: 1 1 20rem;
  }
</style>
