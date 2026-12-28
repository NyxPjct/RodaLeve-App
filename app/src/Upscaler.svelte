<script lang="ts">
  import { onMount } from "svelte";
  import { onProgress, openUpscaler, type Progress } from "./api";

  let busy = $state(false);
  let error = $state("");
  let progress = $state<Progress | null>(null);

  onMount(() => {
    const stop = onProgress((now) => (progress = now));
    return () => void stop.then((off) => off());
  });

  async function open() {
    busy = true;
    error = "";
    try {
      await openUpscaler();
    } catch (reason) {
      error = String(reason);
    } finally {
      busy = false;
      progress = null;
    }
  }
</script>

<header>
  <h2>Outros jogos</h2>
  <p>
    O jogo roda pequeno, que é mais leve, e o ampliador estica a imagem para a tela toda. Funciona em
    quase todo jogo que abre em janela.
  </p>
</header>

{#if error}
  <p class="notice error" role="alert">{error}</p>
{/if}

<ol>
  <li>No menu do jogo, escolha o modo janela e uma resolução menor, como 1280x720.</li>
  <li>Abra o ampliador e deixe ele aberto.</li>
  <li>Volte para o jogo e aperte <kbd>Alt + Shift + A</kbd>. Aperte de novo para voltar ao normal.</li>
</ol>

<div class="actions">
  <button class="main" disabled={busy} onclick={open}>{busy ? "Abrindo…" : "Abrir ampliador"}</button>
  {#if busy && progress}
    <label>
      Baixando o Magpie, só na primeira vez
      <progress value={progress.done} max={progress.total ?? undefined}></progress>
    </label>
  {/if}
</div>

<p class="weak">
  O ampliador é o Magpie, um programa gratuito e de código aberto. Ele só copia a imagem da janela, sem
  entrar no jogo. Em jogos competitivos, confira antes se as regras permitem.
</p>

<style>
  header {
    display: grid;
    gap: 0.75rem;
    max-width: 44rem;
  }
  ol {
    display: grid;
    gap: 0.75rem;
    max-width: 44rem;
    padding-left: 1.5rem;
  }
  li::marker {
    font-weight: 720;
    color: var(--mata);
  }
  kbd {
    font: inherit;
    font-weight: 700;
  }
  label {
    display: grid;
    flex: 1;
  }
  p {
    max-width: 44rem;
  }
</style>
