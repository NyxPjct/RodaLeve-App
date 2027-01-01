<script lang="ts">
  import { untrack } from "svelte";
  import { level, openLink, type Problem, type Progress, type Voice } from "./api";
  import type { Role } from "./cast";
  import Key from "./Key.svelte";
  import { explain, words } from "./language.svelte";
  import Mouth from "./Mouth.svelte";

  type Props = {
    voice: Voice;
    role: Role;
    /** O nome, que em uma voz da pessoa é o que ela escolheu. */
    name: string;
    about: string;
    /** A pessoa está criando uma voz: aqui só dá para ouvir. */
    making: boolean;
    mine: boolean;
    busy: "change" | "install" | "remove" | null;
    progress: Progress | null;
    error: unknown;
    onvoice: (voice: Voice) => void;
    onturn: () => void;
    oninstall: () => void;
    onhear: () => void;
    onfavorite: () => void;
    ontone: (tone: number) => void;
    onrecord: () => void;
    onplay: () => void;
    onstop: () => void;
    onedit: () => void;
    onforget: () => void;
    onsettings: () => void;
    onlanguage: () => void;
  };
  let {
    voice, role, name, about, making, mine, busy, progress, error, onvoice, onturn, oninstall, onhear, onfavorite, ontone,
    onrecord, onplay, onstop, onedit, onforget, onsettings, onlanguage,
  }: Props = $props();

  /** A boca parada, e de quanto em quanto tempo ela acompanha a fala. */
  const REST = 0.14;
  const BEAT = 60;

  let open = $state(REST);
  let asking = $state(false);
  let speaking = $derived(voice.live || voice.hearing || voice.phrase === "recording" || voice.phrase === "playing");
  let favorite = $derived(voice.favorites.includes(voice.voice));
  let all = $derived(words());
  let text = $derived(all.stage);
  let problem = $derived(error ?? voice.problem);
  let blocked = $derived((problem as Problem | null)?.code === "mic-blocked");

  // A boca fala junto com a pessoa. Com a janela escondida, para.
  $effect(() => {
    if (!speaking) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let over = false;
    async function beat() {
      if (!document.hidden) {
        const loud = await level().catch(() => 0);
        if (over) return;
        open = Math.min(1, REST / 2 + 1.25 * Math.sqrt(loud));
      }
      timer = setTimeout(beat, BEAT);
    }
    void beat();
    return () => {
      over = true;
      clearTimeout(timer);
      open = REST;
    };
  });

  // Trocou de voz: a boca nova abre e fecha uma vez, como quem diz "sou eu".
  $effect(() => {
    void role.id;
    asking = false;
    if (untrack(() => speaking)) return;
    open = 0.75;
    const timer = setTimeout(() => (open = REST), 240);
    return () => clearTimeout(timer);
  });

  /** A largura da maior palavra do nome, em letras de tamanho 1: é ela que precisa caber no palco. */
  let longest = $derived(
    Math.max(...name.split(/\s+/).map((word) => word.length), 4) * (0.36 + 0.0034 * role.width + 0.00016 * role.weight),
  );
</script>

<section style:background={role.ground} style:color={role.ink} style:--ground={role.ground} style:--ink={role.ink} aria-label={text.label}>
  <header>
    <h1>SmoothVoicer</h1>
    {#if !making}
      <div class="corner">
        <button class="link" lang={voice.language === "pt" ? "en" : "pt-BR"} title={all.switchLanguage} onclick={onlanguage}>
          {all.otherLanguage}
        </button>
        <button class="link" onclick={onsettings}>{all.settings.title}</button>
      </div>
    {/if}
  </header>

  <div class="mouth"><Mouth look={role.look} {open} /></div>

  <div class="who">
    <h2 style:--longest={longest} style:font-stretch="{role.width}%" style:font-weight={role.weight}>{name}</h2>
    {#if !making}
      <button
        class="star"
        aria-pressed={favorite}
        aria-label={favorite ? text.removeFavorite : text.addFavorite}
        title={favorite ? text.removeFavorite : text.addFavorite}
        onclick={onfavorite}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M12 2.6l2.9 6 6.6.9-4.8 4.6 1.2 6.5L12 17.4l-5.9 3.2 1.2-6.5L2.5 9.5l6.6-.9Z" />
        </svg>
      </button>
    {/if}
    <p>
      {about}
      {#if mine && !making}
        <span class="own">
          {#if asking}
            <button class="link" onclick={onforget}>{text.reallyDelete}</button>
            <button class="link" onclick={() => (asking = false)}>{text.dontDelete}</button>
          {:else}
            <button class="link" onclick={onedit}>{text.edit}</button>
            <button class="link" onclick={() => (asking = true)}>{text.delete}</button>
          {/if}
        </span>
      {/if}
    </p>
  </div>

  {#if !making}
    <div class="tone">
      <label for="tone">{text.fineTune}</label>
      <input
        id="tone"
        type="range"
        min="-12"
        max="12"
        step="1"
        value={voice.tone}
        disabled={voice.voice === "normal"}
        aria-valuetext={text.tone(voice.tone)}
        onchange={(event) => ontone(event.currentTarget.valueAsNumber)}
      />
      <output for="tone">{text.tone(voice.tone)}</output>
    </div>
  {/if}

  <div class="try">
    {#if voice.phrase === "recording"}
      <button onclick={onstop}>{text.stopRecording}</button>
      <span role="status">{text.recording}</span>
    {:else if voice.phrase === "playing"}
      <button onclick={onstop}>{text.stop}</button>
    {:else}
      {#if voice.phrase === "ready"}
        <button disabled={busy !== null} onclick={onplay}>{text.play}</button>
      {/if}
      <button disabled={busy !== null} onclick={onrecord}>
        {voice.phrase === "ready" ? text.recordAnother : text.record}
      </button>
      <button disabled={busy !== null} aria-pressed={voice.hearing} onclick={onhear}>
        {voice.hearing ? text.stopHearing : text.hear}
      </button>
    {/if}
  </div>

  {#if !making}
    {#if problem}
      <p class="error" role="alert">
        {explain(problem)}
        {#if blocked}
          <button class="link" onclick={() => openLink("mic-settings")}>{text.openMicSettings}</button>
        {/if}
      </p>
    {/if}
    {#if voice.cable}
      <button class="power" aria-pressed={voice.on} disabled={busy !== null} onclick={onturn}>
        {voice.on ? text.turnOff : text.turnOn}
      </button>
      <p class="state" role="status">
        {#if voice.live}
          <strong>{text.live.title}</strong> {text.live.text}
        {:else if voice.on}
          <strong>{text.on.title}</strong> {text.on.text}
        {:else if voice.hearing}
          {text.hearing}
        {:else}
          {text.off}
        {/if}
      </p>
      <p class="shortcut">
        {text.shortcut}
        <Key what={voice.voice} {name} saved={voice.keys[voice.voice]} empty={text.createShortcut} {onvoice} />
      </p>
    {:else}
      <button class="power" disabled={busy !== null} onclick={oninstall}>
        {busy === "install"
          ? progress && progress.done !== progress.total
            ? text.downloading
            : text.installing
          : voice.restart
            ? text.installAgain
            : text.installCable}
      </button>
      <p class="state" role="status">
        {#if voice.restart}
          <strong>{text.restart.title}</strong> {text.restart.text}
        {:else}
          <strong>{text.missing.title}</strong> {text.missing.text}
          <button class="link" onclick={() => openLink("cable")}>{text.missing.donations}</button>.
        {/if}
      </p>
    {/if}
  {/if}
</section>

<style>
  section {
    container-type: inline-size;
    display: flex;
    flex-direction: column;
    gap: 0.875rem;
    min-height: 0;
    padding: 1rem 1.5rem 1.25rem;
    overflow: hidden auto;
    transition: background-color 0.22s;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.25rem 1rem;
    min-height: 2rem;
  }
  h1 {
    /* Na janela menor, cabe ao lado dos dois botões. */
    font-size: min(1.25rem, 4.6cqi);
    font-weight: 800;
    font-stretch: 112%;
  }
  .corner {
    display: flex;
    gap: 1rem;
  }
  .star {
    min-height: 0;
    padding: 0.25rem;
    border: 0;
  }
  .star svg {
    display: block;
    width: 2rem;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linejoin: round;
  }
  .star[aria-pressed="true"] svg {
    fill: currentColor;
  }
  .mouth {
    flex: 1 1 14rem;
    min-height: 7rem;
    margin-inline: -0.5rem;
  }
  .who {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: end;
    gap: 0.5rem;
  }
  .who p {
    grid-column: 1 / -1;
  }
  .own {
    display: inline-flex;
    gap: 0.875rem;
    margin-left: 0.5rem;
  }
  h2 {
    font-size: min(5.25rem, (100cqi - 3rem) / var(--longest));
    line-height: 0.92;
    overflow-wrap: anywhere;
  }
  .tone {
    display: grid;
    grid-template-columns: auto 1fr 7.5rem;
    align-items: center;
    gap: 0.75rem;
  }
  output {
    font-size: 0.9375rem;
    line-height: 1.2;
  }
  .try {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 0.625rem;
  }
  .power {
    min-height: 3.5rem;
    border: 0;
    border-radius: 1.75rem;
    font: 800 1.375rem/1 "Anybody Variable", sans-serif;
  }
  /* O avesso do palco: o texto com a cor do fundo, e o botão com a da letra. */
  .power,
  .try [aria-pressed="true"] {
    border-color: var(--ink);
    background: var(--ink);
    color: var(--ground);
  }
  .power:hover:enabled,
  .try [aria-pressed="true"]:hover {
    background: color-mix(in srgb, var(--ink) 86%, var(--ground));
  }
  .state {
    min-height: 1.5rem;
    font-size: 0.9375rem;
    line-height: 1.4;
  }
  .shortcut {
    display: flex;
    flex-wrap: wrap;
    gap: 0 0.5rem;
    font-size: 0.9375rem;
  }
</style>
