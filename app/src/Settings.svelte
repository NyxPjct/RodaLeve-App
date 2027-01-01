<script lang="ts">
  import { chooseMic, openLink, setClean, setLanguage, type Language, type Voice } from "./api";
  import Key from "./Key.svelte";
  import { explain, words } from "./language.svelte";

  let {
    voice,
    busy,
    onvoice,
    onremove,
  }: { voice: Voice; busy: boolean; onvoice: (voice: Voice) => void; onremove: () => void } = $props();

  /** Cada uma escrita nela mesma. */
  const LANGUAGES: [Language, string][] = [
    ["pt", "Português (Brasil)"],
    ["en", "English"],
  ];

  let text = $derived(words().settings);
  let error = $state.raw<unknown>(null);
  let asking = $state(false);
  let gone = $derived(voice.mic !== null && !voice.mics.some((mic) => mic.id === voice.mic));

  async function change(doing: Promise<Voice>) {
    error = null;
    try {
      onvoice(await doing);
    } catch (reason) {
      error = reason;
    }
  }
</script>

<div class="page">
  <h2>{text.title}</h2>
  {#if error}<p class="error" role="alert">{explain(error)}</p>{/if}

  <section aria-labelledby="language-title">
    <h3 id="language-title">{text.language}</h3>
    <div class="row">
      {#each LANGUAGES as [id, name] (id)}
        <button
          class="pick"
          lang={id === "pt" ? "pt-BR" : id}
          aria-pressed={voice.language === id}
          onclick={() => change(setLanguage(id))}>{name}</button
        >
      {/each}
    </div>
  </section>

  <section aria-labelledby="mic-title">
    <h3 id="mic-title">{text.mic}</h3>
    <label>
      {text.yourMic}
      <select value={voice.mic ?? ""} onchange={(event) => change(chooseMic(event.currentTarget.value || null))}>
        <option value="">{text.windowsMic}</option>
        {#each voice.mics as mic (mic.id)}<option value={mic.id}>{mic.name}</option>{/each}
        {#if gone}<option value={voice.mic}>{text.goneMic}</option>{/if}
      </select>
    </label>
    {#if voice.using}<p>{text.using(voice.using)}</p>{/if}
    <label class="switch">
      <input
        type="checkbox"
        role="switch"
        checked={voice.clean}
        onchange={(event) => change(setClean(event.currentTarget.checked))}
      />
      <span>{text.clean}<small>{text.cleanAbout}</small></span>
    </label>
  </section>

  <section aria-labelledby="keys-title">
    <h3 id="keys-title">{text.keys}</h3>
    <p>{text.keysAbout}</p>
    <dl>
      <div>
        <dt>{text.toggle}</dt>
        <dd><Key what="toggle" name={text.toggle} saved={voice.keys.toggle} {onvoice} /></dd>
      </div>
      <div>
        <dt>{text.next}</dt>
        <dd><Key what="next" name={text.next} saved={voice.keys.next} {onvoice} /></dd>
      </div>
    </dl>
  </section>

  <section aria-labelledby="game-title">
    <h3 id="game-title">{text.game}</h3>
    <p>{text.gameMic}</p>
    <p>{text.gameBack}</p>
  </section>

  {#if voice.cable}
    <section aria-labelledby="cable-title">
      <h3 id="cable-title">{text.cable}</h3>
      <p>
        {text.cableAbout.before}
        <button class="link" onclick={() => openLink("cable")}>VB-CABLE</button>{text.cableAbout.after}
      </p>
      <div class="row">
        {#if asking}
          <button disabled={busy} onclick={onremove}>{busy ? text.removing : text.reallyRemove}</button>
          <button disabled={busy} onclick={() => (asking = false)}>{text.keep}</button>
        {:else}
          <button onclick={() => (asking = true)}>{text.remove}</button>
        {/if}
      </div>
    </section>
  {/if}

  <section aria-labelledby="about-title">
    <h3 id="about-title">{text.about}</h3>
    <p>
      {text.aboutText.before}
      <button class="link" onclick={() => openLink("project")}>{text.aboutText.link}</button>{text.aboutText.after}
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
  .pick[aria-pressed="true"] {
    border-color: var(--dente);
    background: var(--dente);
    color: var(--garganta);
  }
</style>
