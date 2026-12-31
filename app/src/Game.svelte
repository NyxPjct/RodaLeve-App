<script lang="ts">
  import { install, levelName, levelsOf, undo, type Game, type GameId, type Job, type Level, type View } from "./api";
  import type { SvelteMap } from "svelte/reactivity";
  import Goal from "./Goal.svelte";
  import Second from "./Second.svelte";

  let { game, jobs, onview }: { game: Game; jobs: SvelteMap<GameId, Job>; onview: (view: View) => void } = $props();

  let chosen = $state<Level | null>(null);
  let busy = $derived(jobs.get(game.id)?.what ?? null);
  let error = $derived(jobs.get(game.id)?.error ?? "");

  /** O nível que a medição sem o modo leve indicou. Vale mais que a estimativa pelas peças. */
  let measured = $derived(!game.level && game.aim.step?.what === "next" ? game.aim.step.level : null);
  let recommended = $derived(measured ?? game.verdict?.level ?? "lighter");
  let level = $derived(chosen ?? game.level ?? recommended);

  const ratings = {
    good: "Deve rodar bem",
    fair: "Deve rodar com o modo leve",
    poor: "Vai rodar no limite, com travadas",
    unlikely: "Dificilmente vai rodar, e talvez nem abra",
    unknown: "Não dá para estimar. Meça para descobrir",
  };
  const servers: Record<string, string> = {
    fivem:
      "Fica no seu PC, então deve valer em todos os servidores. Servidor muito pesado continua pesado.",
    "gta-v": "Vale para o GTA V normal. O FiveM tem configurações próprias: instale nele também.",
    hogwarts: "Vale para o jogo normal. O ArcaneMP tem configurações próprias: instale nele também.",
    arcanemp:
      "Fica no seu PC, então deve valer em todos os servidores. Com muita gente por perto, quem segura é o processador e a memória: nos ajustes do ArcaneMP, deixe o detalhe da multidão no mínimo.",
  };

  async function run(what: Job["what"], action: () => Promise<View>) {
    const { id } = game;
    jobs.set(id, { what, error: "" });
    try {
      onview(await action());
      chosen = null;
      jobs.delete(id);
    } catch (reason) {
      jobs.set(id, { what: null, error: String(reason) });
    }
  }
</script>

<header>
  <h2>{game.name}</h2>
  {#if game.verdict}
    <p class="rating {game.verdict.rating}">{ratings[game.verdict.rating]}</p>
    {#each game.verdict.reasons as reason (reason)}
      <p class="weak">{reason}</p>
    {/each}
    <p class="weak">É uma estimativa pelas peças do PC. A medição mostra o resultado de verdade.</p>
  {/if}
</header>

{#if error}
  <p class="notice error" role="alert">{error}</p>
{/if}

{#if game.problem}
  <p class="notice error" role="alert">{game.problem}</p>
{:else if !game.found}
  <p class="notice">
    Não achei as configurações deste jogo. Se ele está instalado: Abra o jogo uma vez, feche e volte aqui.
    {#if game.level}As configurações originais continuam guardadas.{/if}
  </p>
{:else}
  <Goal {game} {busy} {run} />

  <section aria-labelledby="mode">
    <h3 id="mode">
      {game.level ? `Modo leve instalado: ${levelName(game.level)}` : "Modo leve"}{game.cap
        ? `, com limite de ${game.cap} quadros`
        : ""}
    </h3>
    {#if game.level && !game.holds}
      <p class="notice">
        O jogo trocou parte das configurações. Isso acontece quando você mexe nos gráficos pelo menu dele.
      </p>
    {/if}
    <fieldset disabled={busy !== null}>
      <legend class="weak">Escolha quanto quer aliviar</legend>
      <div class="levels" style:--colunas={levelsOf(game).length}>
        {#each levelsOf(game) as option (option.id)}
          <label class={{ on: level === option.id }}>
            <input
              type="radio"
              name="level"
              value={option.id}
              checked={level === option.id}
              onchange={() => (chosen = option.id)}
            />
            <span class="name">{option.name}</span>
            <span>{option.about}</span>
            {#if measured}
              {#if option.id === measured}<span class="tip">Indicado pela medição</span>{/if}
            {:else if option.id === game.verdict?.level}
              <span class="tip">Indicado para o seu PC</span>
            {/if}
          </label>
        {/each}
      </div>
    </fieldset>
    {#if game.open}
      <p>Feche o {game.name} para instalar ou desfazer. Ele regrava as configurações quando fecha.</p>
    {/if}
    <div class="actions">
      <button
        class="main"
        disabled={busy !== null || game.open || (game.holds && level === game.level)}
        onclick={() => run("install", () => install(game.id, level))}
      >
        {#if busy === "install"}Instalando…
        {:else if !game.level}Instalar modo leve
        {:else if level === game.level && !game.holds}Instalar de novo
        {:else}Trocar nível{/if}
      </button>
      {#if game.level}
        <button disabled={busy !== null || game.open} onclick={() => run("undo", () => undo(game.id))}>
          {busy === "undo" ? "Desfazendo…" : "Desfazer tudo"}
        </button>
      {/if}
    </div>
    <p class="weak">
      {servers[game.id] ?? "Muda só o que o menu do próprio jogo muda, então vale também nos servidores dele."}
    </p>
  </section>

  <section aria-labelledby="second">
    <h3 id="second">Um segundo do seu jogo</h3>
    <p class="weak">Cada risco é um quadro desenhado na tela. Quanto mais riscos, mais liso.</p>
    <Second label="Sem o modo leve" fps={game.measures.without} />
    <Second
      after
      label="Com o modo leve"
      note={game.measures.level ? `Nível: ${levelName(game.measures.level)}` : ""}
      fps={game.measures.with}
    />
    {#if game.gain !== null}
      <p class="gain">
        {#if game.gain > 0}{game.gain}% mais quadros por segundo
        {:else if game.gain < 0}{-game.gain}% menos quadros por segundo
        {:else}Mesma quantidade de quadros por segundo{/if}
      </p>
    {/if}
    {#if game.cap && game.measures.without && game.measures.with}
      <p>
        O jogo para em {game.cap} de propósito, para os quadros saírem no mesmo ritmo. Nas travadas, foi de
        {Math.round(game.measures.without.worst)} para {Math.round(game.measures.with.worst)}.
      </p>
    {/if}
    <p class="weak">
      {#if game.level && !game.measures.without}
        Para comparar com antes, desfaça e meça também sem o modo leve.
      {:else}
        Meça {game.level ? "" : "antes de instalar e depois, "}sempre no mesmo lugar do mapa.
      {/if}
    </p>
  </section>
{/if}

<style>
  header {
    display: grid;
    gap: 0.25rem;
  }
  .rating {
    font-size: 1.25rem;
    font-weight: 640;
    color: var(--mata);
  }
  .rating:is(.poor, .unlikely) {
    color: var(--alerta);
  }
  section {
    display: grid;
    gap: 1rem;
  }
  legend {
    margin-bottom: 0.5rem;
  }
  .levels {
    display: grid;
    grid-template-columns: repeat(var(--colunas), 1fr);
    border: 2px solid var(--mata);
    border-radius: 0.75rem;
    overflow: hidden;
  }
  label {
    position: relative;
    display: grid;
    align-content: start;
    gap: 0.125rem;
    padding: 0.875rem 1rem;
    cursor: pointer;
  }
  label + label {
    border-left: 1px solid var(--linha);
  }
  label:hover {
    background: #eaf2e6;
  }
  label.on {
    background: var(--mata);
    color: #fff;
  }
  label:focus-within:has(:focus-visible) {
    outline: 3px solid var(--quadro);
    outline-offset: -5px;
    border-radius: 0.75rem;
  }
  input {
    position: absolute;
    opacity: 0;
  }
  .name {
    font-size: 1.125rem;
    font-weight: 680;
  }
  .tip {
    margin-top: 0.375rem;
    font-weight: 640;
  }
  .gain {
    font-size: 1.5rem;
    font-weight: 720;
    font-stretch: 85%;
  }
  @media (max-width: 52rem) {
    .levels {
      grid-template-columns: 1fr;
    }
    label + label {
      border-top: 1px solid var(--linha);
      border-left: 0;
    }
  }
</style>
