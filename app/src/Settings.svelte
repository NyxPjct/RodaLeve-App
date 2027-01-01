<script lang="ts">
  import { chooseMic, openLink, setClean, type Voice } from "./api";
  import Key from "./Key.svelte";

  let {
    voice,
    busy,
    onvoice,
    onremove,
  }: { voice: Voice; busy: boolean; onvoice: (voice: Voice) => void; onremove: () => void } = $props();

  let error = $state("");
  let asking = $state(false);
  let gone = $derived(voice.mic !== null && !voice.mics.some((mic) => mic.id === voice.mic));

  async function change(doing: Promise<Voice>) {
    error = "";
    try {
      onvoice(await doing);
    } catch (reason) {
      error = String(reason);
    }
  }
</script>

<div class="page">
  <h2>Ajustes</h2>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <section aria-labelledby="mic-title">
    <h3 id="mic-title">Microfone</h3>
    <label>
      O seu microfone
      <select value={voice.mic ?? ""} onchange={(event) => change(chooseMic(event.currentTarget.value || null))}>
        <option value="">O que o Windows usa</option>
        {#each voice.mics as mic (mic.id)}<option value={mic.id}>{mic.name}</option>{/each}
        {#if gone}<option value={voice.mic}>O que você escolheu (desconectado)</option>{/if}
      </select>
    </label>
    {#if voice.using}<p>Valendo agora: {voice.using}.</p>{/if}
    <label class="switch">
      <input
        type="checkbox"
        role="switch"
        checked={voice.clean}
        onchange={(event) => change(setClean(event.currentTarget.checked))}
      />
      <span>Tirar o barulho do fundo<small>Teclado, ventilador e chiado somem enquanto você fala.</small></span>
    </label>
  </section>

  <section aria-labelledby="keys-title">
    <h3 id="keys-title">Atalhos</h3>
    <p>Funcionam com o jogo aberto. Cada voz também pode ter o seu, embaixo do nome dela.</p>
    <dl>
      <div>
        <dt>Ligar e desligar</dt>
        <dd><Key what="toggle" name="Ligar e desligar" saved={voice.keys.toggle} {onvoice} /></dd>
      </div>
      <div>
        <dt>Próxima favorita</dt>
        <dd><Key what="next" name="Próxima favorita" saved={voice.keys.next} {onvoice} /></dd>
      </div>
    </dl>
  </section>

  <section aria-labelledby="game-title">
    <h3 id="game-title">No jogo</h3>
    <p>
      Deixe o microfone do jogo ou do Discord em “Padrão”. Se ele não tiver essa opção, escolha “CABLE Output”. A voz
      mudada sai um pouquinho depois da sua: é o tempo de transformar.
    </p>
    <p>Ao desligar a voz ou sair do SmoothVoicer, o Windows volta para o seu microfone de verdade.</p>
  </section>

  {#if voice.cable}
    <section aria-labelledby="cable-title">
      <h3 id="cable-title">Microfone virtual</h3>
      <p>
        É o <button class="link" onclick={() => openLink("cable")}>VB-CABLE</button>, da VB-Audio, grátis e mantido por
        doações. Sem ele, os jogos não ouvem a voz mudada.
      </p>
      <div class="row">
        {#if asking}
          <button disabled={busy} onclick={onremove}>{busy ? "Tirando…" : "Tirar mesmo"}</button>
          <button disabled={busy} onclick={() => (asking = false)}>Deixar</button>
        {:else}
          <button onclick={() => (asking = true)}>Tirar do PC</button>
        {/if}
      </div>
    </section>
  {/if}

  <section aria-labelledby="about-title">
    <h3 id="about-title">Sobre</h3>
    <p>
      O SmoothVoicer é grátis e de <button class="link" onclick={() => openLink("project")}>código aberto</button>. A sua
      voz é transformada aqui no PC e não vai para a internet.
    </p>
  </section>
</div>

<style>
  .page {
    display: grid;
    gap: 2rem;
    max-width: 44rem;
    padding: 1rem 1.5rem 2rem;
  }
  h2 {
    font-size: 2rem;
    font-weight: 820;
    font-stretch: 115%;
  }
  section {
    display: grid;
    justify-items: start;
    gap: 0.75rem;
  }
  h3 {
    font-size: 1.25rem;
    font-weight: 720;
  }
  p,
  small {
    color: var(--fraco);
  }
  p button {
    color: var(--dente);
  }
  label {
    display: grid;
    gap: 0.375rem;
    width: 100%;
    font-weight: 600;
  }
  select {
    font-weight: 400;
  }
  small {
    display: block;
    font-size: 0.9375rem;
    font-weight: 400;
  }
  .switch {
    grid-template-columns: auto 1fr;
    align-items: start;
    gap: 0.875rem;
    cursor: pointer;
  }
  [role="switch"] {
    width: 3.25rem;
    height: 1.75rem;
    margin: 0.125rem 0 0;
    border-radius: 0.875rem;
    background: var(--bochecha);
    appearance: none;
  }
  [role="switch"]::before {
    content: "";
    display: block;
    width: 1.25rem;
    height: 1.25rem;
    margin: 0.25rem;
    border-radius: 0.625rem;
    background: var(--dente);
    transition: translate 0.15s;
  }
  [role="switch"]:checked {
    background: var(--ouro);
  }
  [role="switch"]:checked::before {
    translate: 1.5rem;
    background: var(--garganta);
  }
  dl {
    display: grid;
    gap: 0.5rem;
    width: 100%;
  }
  dl div {
    display: grid;
    grid-template-columns: 12rem 1fr;
    gap: 1rem;
  }
  dt {
    font-weight: 600;
  }
  dd {
    margin: 0;
  }
  .row {
    display: flex;
    gap: 0.75rem;
  }
</style>
