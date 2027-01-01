<script lang="ts">
  import { onMount } from "svelte";
  import { findUpdate, onProgress, update, version, type News, type Progress } from "./api";

  let current = $state("");
  let news = $state<News | null>(null);
  let busy = $state<"search" | "download" | "install" | null>("search");
  let progress = $state<Progress | null>(null);
  /** O que a pessoa pediu e deu certo ou errado. */
  let answer = $state("");
  let error = $state("");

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
    answer = error = "";
    try {
      news = await findUpdate();
      if (!news) answer = "Você já está na versão mais nova.";
    } catch (reason) {
      error = String(reason);
    }
    busy = null;
  }

  async function install() {
    busy = "download";
    progress = null;
    error = "";
    try {
      await update();
      busy = "install";
    } catch (reason) {
      error = String(reason);
      busy = null;
    }
  }
</script>

<footer class={{ news }} aria-label="Versão do SmoothVoicer">
  {#if news}
    <strong>Versão {news.version} pronta</strong>
    {#if busy === "install"}
      <span role="status">Instalando. O SmoothVoicer fecha e abre de novo sozinho.</span>
    {:else}
      <button disabled={busy !== null} onclick={install}>{busy === "download" ? "Baixando…" : "Atualizar agora"}</button>
      {#if busy === "download" && progress}
        <progress aria-label="Download da atualização" value={progress.done} max={progress.total ?? undefined}
        ></progress>
      {/if}
    {/if}
    {#if news.notes.trim()}
      <details>
        <summary>O que mudou</summary>
        <p>{news.notes.trim()}</p>
      </details>
    {/if}
  {:else}
    <span>Versão {current}</span>
    <button class="link" disabled={busy !== null} onclick={search}>Procurar atualização</button>
    {#if answer}<span role="status">{answer}</span>{/if}
  {/if}
  {#if error}<span class="error" role="alert">{error}</span>{/if}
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
