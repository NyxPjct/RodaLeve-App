<script lang="ts">
  import { onMount } from "svelte";
  import {
    chooseMic,
    chooseVoice,
    hearVoice,
    installCable,
    onProgress,
    onVoice,
    openLink,
    removeCable,
    setVoice,
    voice as load,
    type Progress,
    type Voice,
    type VoiceKind,
  } from "./api";

  let { onstate }: { onstate: (on: boolean) => void } = $props();

  const kinds: { id: VoiceKind; name: string; about: string }[] = [
    { id: "deep", name: "Grave", about: "Mais grossa, de locutor" },
    { id: "monster", name: "Monstro", about: "Gigante e rosnando" },
    { id: "man", name: "Masculina", about: "Engrossa uma voz fina" },
    { id: "woman", name: "Feminina", about: "Afina uma voz grossa" },
    { id: "high", name: "Fina", about: "Um pouco mais aguda" },
    { id: "squirrel", name: "Esquilo", about: "Bem fina, de desenho" },
    { id: "robot", name: "Robô", about: "Fala em um tom só" },
    { id: "radio", name: "Rádio", about: "Rádio de polícia" },
    { id: "cave", name: "Caverna", about: "Eco de lugar enorme" },
    { id: "normal", name: "Normal", about: "A sua, sem efeito" },
  ];
  /** De quanto em quanto tempo pergunta como está, em milissegundos: com a voz passando e sem. */
  const FAST = 200;
  const SLOW = 2000;

  let voice = $state<Voice | null>(null);
  let busy = $state<"change" | "install" | "remove" | null>(null);
  let progress = $state<Progress | null>(null);
  let error = $state("");
  /** Muda quando a pessoa faz algo, para uma leitura atrasada não apagar o resultado. */
  let changes = 0;

  let passing = $derived(voice?.live || voice?.hearing);
  let tone = $derived(voice?.tone ?? 0);
  let plain = $derived(voice?.kind === "normal");
  const steps = (tone: number) =>
    tone === 0
      ? "no meio"
      : `${Math.abs(tone)} ${Math.abs(tone) === 1 ? "ponto" : "pontos"} mais ${tone > 0 ? "fina" : "grossa"}`;

  function show(next: Voice) {
    voice = next;
    onstate(next.on);
  }

  async function refresh() {
    const before = changes;
    try {
      const next = await load();
      if (before === changes) show(next);
    } catch (reason) {
      error = String(reason);
    }
  }

  async function run(action: () => Promise<Voice>, what: typeof busy = "change") {
    busy = what;
    progress = null;
    error = "";
    changes += 1;
    try {
      const next = await action();
      changes += 1;
      show(next);
    } catch (reason) {
      changes += 1;
      error = String(reason);
      await refresh();
    } finally {
      busy = null;
    }
  }

  onMount(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let closed = false;
    async function round() {
      await refresh();
      if (!closed) timer = setTimeout(round, passing ? FAST : SLOW);
    }
    void round();
    const stops = [onVoice(() => void refresh()), onProgress((now) => (progress = now))];
    return () => {
      closed = true;
      clearTimeout(timer);
      for (const stop of stops) void stop.then((off) => off());
      if (voice?.hearing) void hearVoice(false).catch(() => {});
    };
  });

  const choose = (kind: VoiceKind, tone: number) => run(() => chooseVoice(kind, tone));
  const go = (link: "cable" | "mic-settings") =>
    openLink(link).catch((reason) => {
      error = String(reason);
    });
</script>

<header>
  <h2>Modificador de voz</h2>
  <p>
    Nos jogos com microfone, os outros ouvem a sua voz mudada. Vale também no Discord. Funciona no próprio PC, sem
    internet, e gasta muito pouco.
  </p>
</header>

{#if error}<p class="notice error" role="alert">{error}</p>{/if}

{#if voice}
  {#if !voice.cable}
    <section class="install" aria-labelledby="install">
      <h3 id="install">{voice.restart ? "Falta reiniciar o PC" : "Falta o microfone virtual"}</h3>
      {#if voice.restart}
        <p>
          O microfone virtual aparece depois que o PC reinicia. Se o Windows perguntou e você não deixou instalar, é só
          instalar de novo.
        </p>
      {:else}
        <p>
          É por ele que o jogo ouve a voz mudada. Instala uma vez só: clique no botão e responda “Sim” quando o Windows
          perguntar. Em alguns PCs, é preciso reiniciar depois.
        </p>
      {/if}
      <div class="row">
        <button class={{ main: !voice.restart }} disabled={busy !== null} onclick={() => run(installCable, "install")}>
          {busy === "install"
            ? progress && progress.done !== progress.total
              ? "Baixando…"
              : "Instalando…"
            : voice.restart
              ? "Instalar de novo"
              : "Instalar microfone virtual"}
        </button>
        <button class="link" onclick={() => go("cable")}>www.vb-cable.com</button>
      </div>
      <p class="weak">
        O microfone virtual é o VB-CABLE, da VB-Audio. Ele é grátis e vive de doações: se gostar, dá para doar no site
        deles.
      </p>
    </section>
  {/if}

  <section class={["now", { on: voice.on, live: passing }]} aria-label="Situação">
    <div class="state" role="status">
      {#if voice.on && voice.live}
        <p class="big">No ar</p>
        <p>Um programa está ouvindo a sua voz mudada.</p>
      {:else if voice.on}
        <p class="big">Ligado</p>
        <p>Abra o jogo e fale. O seu microfone só abre quando um programa quer ouvir.</p>
      {:else if voice.hearing}
        <p class="big">Só você ouve</p>
        <p>Use fone de ouvido, para o som não voltar para o microfone.</p>
      {:else}
        <p class="big">Desligado</p>
        <p>Os jogos ouvem a sua voz de verdade.</p>
      {/if}
    </div>
    <div class="row">
      <button
        class={{ main: !voice.on }}
        disabled={busy !== null || (!voice.on && !voice.cable)}
        onclick={() => run(() => setVoice(!voice?.on))}
      >
        {voice.on ? "Desligar modificador" : "Ligar modificador"}
      </button>
      <button disabled={busy !== null} onclick={() => run(() => hearVoice(!voice?.hearing))}>
        {voice.hearing ? "Parar de me ouvir" : "Ouvir a minha voz"}
      </button>
    </div>
    <div
      class={["level", { quiet: !passing }]}
      role="meter"
      aria-label="Volume da sua fala"
      aria-valuemin="0"
      aria-valuemax="100"
      aria-valuenow={Math.round(voice.level * 100)}
    >
      <span style:transform="scaleX({passing ? Math.sqrt(voice.level) : 0})"></span>
    </div>
  </section>

  {#if voice.problem}
    <p class="notice error" role="alert">
      {voice.problem}
      {#if voice.problem.includes("bloqueado")}
        <button class="link" onclick={() => go("mic-settings")}>Abrir ajustes do microfone</button>
      {/if}
    </p>
  {/if}

  <fieldset disabled={busy === "install" || busy === "remove"}>
    <legend>Escolha a voz</legend>
    <div class="voices">
      {#each kinds as kind (kind.id)}
        <label class={{ picked: voice.kind === kind.id }}>
          <input
            type="radio"
            name="voice"
            value={kind.id}
            checked={voice.kind === kind.id}
            onchange={() => choose(kind.id, tone)}
          />
          <strong>{kind.name}</strong>
          <span>{kind.about}</span>
        </label>
      {/each}
    </div>
  </fieldset>

  <div class="fine">
    <label for="tone">Ajuste fino: <strong>{steps(tone)}</strong></label>
    <div class="slide">
      <span aria-hidden="true">Grossa</span>
      <input
        id="tone"
        type="range"
        min="-12"
        max="12"
        step="1"
        value={tone}
        disabled={plain}
        aria-valuetext={steps(tone)}
        onchange={(event) => choose(voice!.kind, event.currentTarget.valueAsNumber)}
      />
      <span aria-hidden="true">Fina</span>
    </div>
  </div>

  <div class="mic">
    <label for="mic">Seu microfone de verdade</label>
    <select
      id="mic"
      disabled={busy !== null}
      value={voice.mic ?? ""}
      onchange={(event) => {
        const mic = event.currentTarget.value || null;
        void run(() => chooseMic(mic));
      }}
    >
      <option value="">O que o Windows usa{!voice.mic && voice.using ? `: ${voice.using}` : ""}</option>
      {#each voice.mics as mic (mic.id)}<option value={mic.id}>{mic.name}</option>{/each}
      {#if voice.mic && !voice.mics.some((mic) => mic.id === voice?.mic)}
        <option value={voice.mic}>O que você escolheu, desligado agora</option>
      {/if}
    </select>
  </div>

  <section aria-labelledby="how">
    <h3 id="how">No jogo</h3>
    <ul class="how">
      <li>Ligue o modificador antes de abrir o jogo. Com o jogo já aberto, talvez ele precise ser aberto de novo.</li>
      <li>
        No jogo e no Discord, deixe o microfone em “Padrão”. Se ele só mostrar uma lista, escolha “CABLE Output”.
      </li>
      <li>A voz sai um pouquinho atrasada, menos de um décimo de segundo.</li>
      <li>Ao desligar ou fechar o programa, os jogos voltam para o seu microfone de verdade.</li>
    </ul>
  </section>

  {#if voice.cable}
    <details>
      <summary>Sobre o microfone virtual</summary>
      <p>
        É o VB-CABLE, da VB-Audio, grátis e mantido por doações.
        <button class="link" onclick={() => go("cable")}>www.vb-cable.com</button>
      </p>
      <button disabled={busy !== null} onclick={() => run(removeCable, "remove")}>
        {busy === "remove" ? "Tirando…" : "Tirar o microfone virtual do PC"}
      </button>
    </details>
  {/if}
{/if}

<style>
  header,
  section {
    display: grid;
    gap: 0.75rem;
  }
  header p,
  .install p,
  .how {
    max-width: 46rem;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.75rem 1rem;
  }
  .install {
    padding: 1.25rem;
    border-radius: 0.75rem;
    background: #ffe0b8;
    color: #3d1a00;
  }
  .install .weak {
    color: inherit;
  }
  .now {
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 1rem 1.5rem;
    padding: 1.25rem;
    border-radius: 0.75rem;
    background: var(--campo);
  }
  .now.live {
    background: #0b2e22;
    color: #e3efe2;
  }
  .live button {
    border-color: #ffc46b;
    background: none;
    color: #ffc46b;
  }
  .live button:hover:enabled {
    background: #164a38;
  }
  .state {
    display: grid;
    gap: 0.25rem;
  }
  .big {
    font-size: 1.5rem;
    font-weight: 740;
    font-stretch: 85%;
    line-height: 1.25;
    color: var(--mata);
  }
  .live .big {
    color: #ffc46b;
  }
  .now:not(.on):not(.live) .big {
    color: var(--fraco);
  }
  .level {
    grid-column: 1 / -1;
    height: 0.625rem;
    border-radius: 0.3125rem;
    overflow: hidden;
    background: #ffffff2e;
  }
  .level.quiet {
    background: var(--linha);
    opacity: 0.6;
  }
  .level span {
    display: block;
    height: 100%;
    background: #ff9d5c;
    transform-origin: left;
    transition: transform 0.12s linear;
  }
  legend,
  .fine label,
  .mic label {
    font-weight: 640;
  }
  legend {
    margin-bottom: 0.625rem;
    font-size: 1.25rem;
    font-weight: 680;
  }
  .voices {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(12rem, 1fr));
    gap: 0.625rem;
  }
  .voices label {
    display: grid;
    padding: 0.75rem 1rem;
    border: 1px solid var(--linha);
    border-radius: 0.625rem;
    line-height: 1.35;
    cursor: pointer;
  }
  .voices label:hover {
    border-color: var(--mata);
  }
  .voices label:has(:focus-visible) {
    outline: 3px solid var(--quadro);
    outline-offset: 2px;
  }
  .voices .picked {
    border-color: var(--mata);
    background: var(--mata);
    color: #fff;
  }
  .voices strong {
    font-size: 1.1875rem;
    font-weight: 720;
    font-stretch: 85%;
  }
  .voices span {
    font-size: 0.9375rem;
    color: var(--fraco);
  }
  .voices .picked span {
    color: #d5e6d8;
  }
  .voices input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }
  .fine,
  .mic {
    display: grid;
    gap: 0.5rem;
    max-width: 32rem;
  }
  .slide {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 0.75rem;
    color: var(--fraco);
  }
  input[type="range"] {
    width: 100%;
    height: 2rem;
    accent-color: var(--mata);
  }
  select {
    min-height: 2.5rem;
    padding: 0 0.75rem;
    border: 1px solid var(--mata);
    border-radius: 0.5rem;
    background: #fff;
    color: var(--texto);
    font: inherit;
  }
  .how {
    display: grid;
    gap: 0.375rem;
    padding-left: 1.125rem;
    list-style: disc;
  }
  .link {
    min-height: 0;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font-weight: 600;
    text-decoration: underline;
  }
  details > * + * {
    margin-top: 0.75rem;
  }
  summary {
    font-weight: 640;
    color: var(--mata);
    cursor: pointer;
  }
  @media (max-width: 60rem) {
    .now {
      grid-template-columns: 1fr;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .level span {
      transition: none;
    }
  }
</style>
