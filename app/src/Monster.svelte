<script lang="ts">
  import { onMount } from "svelte";
  import { SvelteMap } from "svelte/reactivity";
  import {
    exam as examine,
    monster as load,
    openLink,
    turnOff,
    turnOn,
    version,
    voice as readVoice,
    type Changed,
    type Exam,
    type Guard,
    type Link,
    type Monster,
    type View,
  } from "./api";
  import Card from "./Card.svelte";
  import GuardPanel from "./Guard.svelte";
  import Pieces from "./Pieces.svelte";
  import { report, states } from "./report";
  import Xray from "./Xray.svelte";

  let {
    view,
    onview,
    onstate,
  }: { view: View; onview: (view: View) => void; onstate: (on: boolean) => void } = $props();

  let exam = $state<Exam | null>(null);
  let monster = $state<Monster | null>(null);
  let guard = $state<Guard | null>(null);
  /** Muda quando a pessoa faz algo, para uma leitura atrasada não apagar o resultado. */
  let changes = 0;
  let busy = $state<"exam" | "on" | "off" | null>("exam");
  let problems = $state<string[]>([]);
  /** Só o que a pessoa marcou ou desmarcou. */
  const picked = new SvelteMap<string, boolean>();

  /** Um programa que fechou com erro não segura o PC; placa, peça ou energia falhando vem antes de tudo. */
  let held = $derived(
    exam?.parts.filter(
      (p) => p.id !== "errors" && p.id !== "crashes" && (p.state === "bad" || p.state === "improve"),
    ).length ?? 0,
  );
  let failing = $derived(exam?.parts.some((p) => p.id === "errors" && p.state === "bad"));
  let crashed = $derived(exam?.parts.some((p) => p.id === "crashes"));
  let copied = $state(false);
  /** O relatório na tela, para copiar à mão quando o Windows não deixa. */
  let written = $state("");
  let tunings = $derived(monster?.tunings ?? []);
  let isStartup = (id: string) => id.startsWith("inicio:");
  let windows = $derived(tunings.filter((t) => !isStartup(t.id)));
  let startup = $derived(tunings.filter((t) => isStartup(t.id)));
  let games = $derived(view.games.filter((g) => g.found && !g.problem));
  /** Um registro estragado só impede o próprio jogo. */
  let broken = $derived(view.games.filter((g) => g.problem));
  let wanted = $derived({
    tunings: tunings.filter((t) => !t.done && (picked.get(t.id) ?? t.suggested)).map((t) => t.id),
    games: games.filter((g) => !g.level && (picked.get(g.id) ?? true)).map((g) => g.id),
  });

  /** As placas da família da RX 580, que aceitam os mesmos ajustes. */
  let card = $derived(/\bRX ?(4[678]0|5[789]0)\b/i.exec(view.pc?.gpu ?? "")?.[0]);
  /** Só notebook tem a parte da energia no exame. */
  let laptop = $derived(exam ? exam.parts.some((p) => p.id === "power") : null);
  let some = $derived(wanted.tunings.length + wanted.games.length > 0);

  const links: Partial<Record<Link, string>> = {
    "amd-driver": "Abrir página da AMD",
    "nvidia-driver": "Abrir página da NVIDIA",
    "intel-driver": "Abrir página da Intel",
    "screen-settings": "Abrir ajustes da tela",
  };

  function show(next: Monster) {
    monster = next;
    onstate(next.on);
  }

  async function reload() {
    const before = changes;
    try {
      const next = await load();
      if (before === changes) show(next);
    } catch (reason) {
      problems = [String(reason)];
    }
  }

  async function check() {
    busy = "exam";
    try {
      exam = await examine();
    } catch (reason) {
      problems = [String(reason)];
    } finally {
      busy = null;
    }
  }

  onMount(async () => {
    await reload();
    await check();
  });

  async function change(what: "on" | "off", action: () => Promise<Changed>) {
    busy = what;
    problems = [];
    changes += 1;
    try {
      const next = await action();
      changes += 1;
      onview(next.view);
      show(next.monster);
      problems = next.problems;
      picked.clear();
    } catch (reason) {
      problems = [String(reason)];
    } finally {
      busy = null;
    }
  }

  async function copy() {
    copied = false;
    written = "";
    const [now, voice] = await Promise.all([version().catch(() => "?"), readVoice().catch(() => null)]);
    const text = report(now, view, exam, monster, guard, voice);
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
    } catch {
      written = text;
    }
  }

  const open = (link: Link | null) =>
    link &&
    openLink(link).catch((reason) => {
      problems = [String(reason)];
    });
</script>

{#snippet option(id: string, name: string, about: string, done: boolean, suggested: boolean)}
  <li>
    <label class={{ done }}>
      <input
        type="checkbox"
        checked={done || (picked.get(id) ?? suggested)}
        disabled={done || busy === "on" || busy === "off"}
        onchange={(event) => picked.set(id, event.currentTarget.checked)}
      />
      <span class="name">{name}</span>
      {#if done || about}<span class="weak">{done ? "Já está assim." : about}</span>{/if}
    </label>
  </li>
{/snippet}

<section class="hero" aria-labelledby="title">
  <div class="words">
    <h2 id="title">Modo Monstro</h2>
    <p class="result" aria-live="polite">
      {#if busy === "exam" && !exam}Examinando o seu PC…
      {:else if !exam}Não consegui examinar este PC. Os ajustes abaixo funcionam mesmo assim.
      {:else if failing}O Windows anotou erros sérios neste PC
      {:else if crashed}Um jogo caiu nos últimos dias
      {:else if held === 0}Nada segurando o seu PC
      {:else if held === 1}1 coisa segura o seu PC
      {:else}{held} coisas seguram o seu PC{/if}
    </p>
    <p>
      {#if failing}Veja em “Erros anotados pelo Windows”, logo abaixo, antes de jogar de novo.
      {:else if crashed}Veja o motivo em “Quedas do jogo”, logo abaixo, antes de jogar de novo.
      {:else}Quando o jogo abre, os programas que gastam por trás esperam. O que nem assim resolver, o exame diz qual peça
        segura.{/if}
    </p>
    <div class="actions">
      {#if !monster?.on || some}<button
        class="power"
        disabled={busy === "on" || busy === "off" || Boolean(monster?.problem) || !some}
        onclick={() => change("on", () => turnOn(wanted.tunings, wanted.games))}
      >
        {#if busy === "on"}Ligando…{:else if monster?.on}Ligar o que falta{:else}Ligar Modo Monstro{/if}
      </button>{/if}
      {#if monster?.on}
        <button class="back" disabled={busy === "on" || busy === "off"} onclick={() => change("off", turnOff)}>
          {busy === "off" ? "Voltando…" : "Voltar tudo ao que era"}
        </button>
      {/if}
    </div>
  </div>
  <Xray {exam} on={monster?.on ?? false} named={guard?.on ?? false} />
</section>

{#if monster?.problem}
  <p class="notice error" role="alert">{monster.problem}</p>
{:else if problems.length}
  <div class="notice error" role="alert">
    {#each problems as problem, index (index)}<p>{problem}</p>{/each}
  </div>
{/if}
{#each broken as game (game.id)}
  <p class="notice error" role="alert">{game.name}: {game.problem}</p>
{/each}

{#if guard}
  <Pieces {guard} {view} strong={tunings.some((t) => t.id === "placa-forte" && t.done)} />
{/if}

<GuardPanel stamp={monster} onchange={reload} bind:guard />

{#if exam}
  <section aria-labelledby="parts">
    <div class="line">
      <h3 id="parts">Peças do PC</h3>
      <div class="actions">
        <button onclick={copy}>Copiar relatório</button>
        <button disabled={busy !== null} onclick={check}>
          {busy === "exam" ? "Examinando…" : "Examinar de novo"}
        </button>
      </div>
    </div>
    <p class="weak" role="status">
      {#if copied}Relatório copiado. Cole na conversa com quem vai ajudar.
      {:else if written}O Windows não deixou copiar. Selecione o texto e copie com Ctrl + C.
      {:else}O jogo travou? O relatório junta as peças, os erros e a última partida, sem o seu nome.{/if}
    </p>
    {#if written}<textarea aria-label="Relatório" readonly rows="12" value={written}></textarea>{/if}
    <ul class="parts" aria-labelledby="parts">
      {#each exam.parts as part (part.id)}
        <li id="peca-{part.id}" class={part.state}>
          <h4>{part.name}</h4>
          <p class="state">{states[part.state]}</p>
          <div>
            <p>{part.found}</p>
            {#if part.advice}<p class="advice">{part.advice}</p>{/if}
          </div>
          {#if part.link && part.state !== "good"}
            <button onclick={() => open(part.link)}>{links[part.link]}</button>
          {/if}
        </li>
      {/each}
    </ul>
  </section>
{/if}

{#if card}<Card {card} {laptop} two={view.pc?.two_gpus ?? false} />{/if}

<section aria-labelledby="tunings">
  <h3 id="tunings">O que o Modo Monstro liga</h3>
  <ul class="options">
    {#each windows as t (t.id)}{@render option(t.id, t.name, t.about, t.done, t.suggested)}{/each}
    {#each games as g (g.id)}
      {@render option(g.id, `Modo leve no ${g.name}`, "Usa o nível indicado para o seu PC.", g.level !== null, true)}
    {/each}
  </ul>
  {#if startup.length}
    <h4>Programas que abrem sozinhos com o Windows</h4>
    <p class="weak">
      Marque os que não precisam abrir sozinhos. Eles continuam instalados. Se não souber o que é, deixe
      desmarcado.
    </p>
    <ul class="options">
      {#each startup as t (t.id)}{@render option(t.id, t.name, t.about, t.done, t.suggested)}{/each}
    </ul>
  {/if}
</section>

<style>
  .hero {
    display: grid;
    grid-template-columns: minmax(17rem, 1fr) minmax(18rem, 1.15fr);
    align-items: center;
    gap: 2rem;
    margin: -2rem -2.5rem 0;
    padding: 2.25rem 2.5rem;
    background: #0b2e22;
    color: #e3efe2;
  }
  .words {
    display: grid;
    gap: 0.875rem;
  }
  h2 {
    font-size: 3.25rem;
    font-weight: 800;
    font-stretch: 75%;
    color: #fff;
  }
  .result {
    font-size: 1.25rem;
    font-weight: 680;
    line-height: 1.3;
    color: #ffc46b;
  }
  .power {
    min-height: 3.25rem;
    border-color: #ff9d5c;
    background: #ff9d5c;
    color: #2a1000;
    font-size: 1.125rem;
    font-weight: 740;
  }
  .power:hover:enabled {
    background: #ffb582;
  }
  .back {
    border-color: #8fb3a2;
    color: #fff;
  }
  .back:hover:enabled {
    background: #1b4a39;
  }
  .hero button:disabled {
    border-color: #4d7d69;
    background: transparent;
    color: #a9c6b6;
  }
  .hero :focus-visible {
    outline-color: #fff;
  }
  section:not(.hero) {
    display: grid;
    gap: 1rem;
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }
  h4 {
    margin: 0;
    font-size: 1.0625rem;
    font-weight: 680;
    line-height: 1.5;
  }
  textarea {
    width: 100%;
    padding: 0.75rem;
    border: 1px solid var(--mata);
    border-radius: 0.5rem;
    background: #fff;
    color: var(--texto);
    font: inherit;
  }
  .parts li {
    display: grid;
    grid-template-columns: 9.5rem 9.5rem 1fr auto;
    align-items: start;
    gap: 0.25rem 1rem;
    padding: 0.875rem 0;
    border-top: 1px solid var(--linha);
    scroll-margin-top: 1rem;
  }
  .parts li:target {
    background: var(--campo);
    box-shadow: -0.75rem 0 var(--campo), 0.75rem 0 var(--campo);
  }
  .state {
    font-weight: 640;
    color: var(--mata);
  }
  .bad .state {
    color: var(--alerta);
  }
  .improve .state {
    color: #8a4b00;
  }
  .unknown .state {
    color: var(--fraco);
  }
  .advice {
    font-weight: 600;
  }
  .options {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(19rem, 1fr));
    gap: 0.75rem 1.5rem;
  }
  label {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0 0.75rem;
    padding: 0.25rem 0;
    cursor: pointer;
  }
  label.done {
    cursor: default;
  }
  input {
    width: 1.25rem;
    height: 1.25rem;
    margin: 0.125rem 0 0;
    accent-color: var(--mata);
  }
  .name {
    font-weight: 640;
    overflow-wrap: anywhere;
  }
  label .weak {
    grid-column: 2;
  }
  @media (max-width: 68rem) {
    .hero {
      grid-template-columns: 1fr;
    }
    .parts li {
      grid-template-columns: 1fr auto;
    }
    .parts li > div,
    .parts li > button {
      grid-column: 1 / -1;
      justify-self: start;
    }
  }
  @media (max-width: 52rem) {
    .hero {
      margin: -1.5rem -1.25rem 0;
      padding: 1.5rem 1.25rem;
    }
  }
</style>
