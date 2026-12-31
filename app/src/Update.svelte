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

<section class={{ news }} aria-label="Versão do Smoth RunVoice">
  {#if news}
    <h2>Versão {news.version} pronta</h2>
    {#if news.notes.trim()}
      <details>
        <summary>O que mudou</summary>
        <p class="notes">{news.notes.trim()}</p>
      </details>
    {/if}
    {#if busy === "install"}
      <p role="status">Instalando. O Smoth RunVoice fecha e abre de novo sozinho.</p>
    {:else}
      <button class="main" disabled={busy !== null} onclick={install}>
        {busy === "download" ? "Baixando…" : "Atualizar agora"}
      </button>
      {#if busy === "download" && progress}
        <progress aria-label="Download da atualização" value={progress.done} max={progress.total ?? undefined}
        ></progress>
      {/if}
    {/if}
  {:else}
    <p>Versão {current}</p>
    <button class="plain" disabled={busy !== null} onclick={search}>Procurar atualização</button>
    {#if answer}<p role="status">{answer}</p>{/if}
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  section {
    display: grid;
    justify-items: start;
    gap: 0.25rem;
    font-size: 0.9375rem;
    line-height: 1.4;
    color: var(--fraco);
  }
  .news {
    gap: 0.625rem;
    padding: 0.875rem;
    margin-inline: -0.375rem;
    border-radius: 0.625rem;
    background: #ffe0b8;
    color: #3d1a00;
  }
  h2 {
    font-size: 1.1875rem;
    font-weight: 740;
    letter-spacing: 0;
  }
  .news .main {
    width: 100%;
  }
  .plain {
    min-height: 1.75rem;
    padding: 0;
    border: 0;
    text-decoration: underline;
    text-underline-offset: 0.2em;
  }
  .plain:hover:enabled {
    background: none;
    text-decoration-thickness: 2px;
  }
  summary {
    cursor: pointer;
  }
  .notes {
    max-height: 12rem;
    margin-top: 0.375rem;
    overflow-y: auto;
    white-space: pre-line;
  }
  .error {
    color: #6f1509;
  }
</style>
