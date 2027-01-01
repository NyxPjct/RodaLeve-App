<script lang="ts">
  import { onMount } from "svelte";
  import { findUpdate, onProgress, update, version, type News, type Progress } from "./api";
  import { explain, language, notesIn, words } from "./language.svelte";

  let text = $derived(words().update);

  let current = $state("");
  let news = $state<News | null>(null);
  let busy = $state<"search" | "download" | "install" | null>("search");
  let progress = $state<Progress | null>(null);
  /** A pessoa procurou, e não há versão mais nova. */
  let newest = $state(false);
  let error = $state.raw<unknown>(null);
  let notes = $derived(notesIn(language(), news?.notes ?? ""));

  onMount(() => {
    version().then(
      (now) => (current = now),
      () => {},
    );
    // Procura sozinho ao abrir. Sem internet, não incomoda.
    findUpdate()
      .then(
        (found) => (news = found),
        () => {},
      )
      .finally(() => (busy = null));
    const stop = onProgress((now) => (progress = now));
    return () => void stop.then((off) => off());
  });

  async function search() {
    busy = "search";
    newest = false;
    error = null;
    try {
      news = await findUpdate();
      newest = !news;
    } catch (reason) {
      error = reason;
    }
    busy = null;
  }

  async function install() {
    busy = "download";
    progress = null;
    error = null;
    try {
      await update();
      busy = "install";
    } catch (reason) {
      error = reason;
      busy = null;
    }
  }
</script>

<footer class={{ news }} aria-label={text.label}>
  {#if news}
    <strong>{text.ready(news.version)}</strong>
    {#if busy === "install"}
      <span role="status">{text.installing}</span>
    {:else}
      <button disabled={busy !== null} onclick={install}>{busy === "download" ? text.downloading : text.install}</button>
      {#if busy === "download" && progress}
        <progress aria-label={text.progress} value={progress.done} max={progress.total ?? undefined}></progress>
      {/if}
    {/if}
    {#if notes}
      <details>
        <summary>{text.notes}</summary>
        <p>{notes}</p>
      </details>
    {/if}
  {:else}
    <span>{text.version(current)}</span>
    <button class="link" disabled={busy !== null} onclick={search}>{text.search}</button>
    {#if newest}<span role="status">{text.newest}</span>{/if}
  {/if}
  {#if error}<span class="error" role="alert">{explain(error)}</span>{/if}
</footer>

<style>
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem 1rem;
    padding: 0.625rem 1.25rem;
    font-size: 0.9375rem;
    color: var(--fraco);
  }
  .news {
    gap: 0.5rem 1rem;
    background: var(--ouro);
    color: var(--garganta);
  }
  strong {
    font: 760 1.25rem/1 "Anybody Variable", sans-serif;
  }
  .news button {
    border-color: var(--garganta);
    background: var(--garganta);
    color: var(--dente);
  }
  .news button:hover:enabled {
    background: var(--bochecha);
  }
  .link {
    font-weight: 400;
  }
  progress {
    width: 10rem;
    accent-color: var(--garganta);
  }
  details {
    position: relative;
  }
  summary {
    cursor: pointer;
  }
  details p {
    position: absolute;
    right: 0;
    bottom: 2rem;
    width: min(30rem, 50vw);
    max-height: 50vh;
    padding: 1rem;
    border-radius: 0.5rem;
    overflow-y: auto;
    background: var(--dente);
    white-space: pre-line;
  }
</style>
