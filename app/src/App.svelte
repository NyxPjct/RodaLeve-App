<script lang="ts">
  import { onMount } from "svelte";
  import { onGuard, view as load, type View } from "./api";
  import MonsterPage from "./Monster.svelte";
  import Update from "./Update.svelte";
  import VoicePage from "./Voice.svelte";

  let view = $state<View | null>(null);
  let page = $state<"monster" | "voice">("monster");
  let monsterOn = $state(false);
  let voiceOn = $state(false);
  let error = $state("");
  /** Muda quando a pessoa faz algo, para uma leitura atrasada não apagar o resultado. */
  let changes = 0;

  let pc = $derived(view?.pc);

  function show(next: View) {
    changes += 1;
    view = next;
  }

  async function refresh() {
    const before = changes;
    try {
      const next = await load();
      if (before === changes) view = next;
      error = "";
    } catch (reason) {
      error = String(reason);
    }
  }
  onMount(() => {
    void refresh();
    // O vigia pode ter colocado o modo leve em um jogo.
    const stop = onGuard(refresh);
    return () => void stop.then((off) => off());
  });
</script>

<svelte:window onfocus={refresh} />

<div class="app">
  <nav aria-label="Páginas">
    <h1>Smoth RunVoice</h1>
    <ul>
      <li>
        <button aria-current={page === "monster" ? "page" : undefined} onclick={() => (page = "monster")}>
          Modo Monstro
          <span>{monsterOn ? "Ligado" : "Seu PC inteiro"}</span>
        </button>
      </li>
      <li>
        <button aria-current={page === "voice" ? "page" : undefined} onclick={() => (page = "voice")}>
          Modificador de voz
          <span>{voiceOn ? "Ligado" : "Para jogos com microfone"}</span>
        </button>
      </li>
    </ul>
    <div class="foot">
      <Update />
      {#if pc}
        <p class="pc">
          Seu PC: {pc.gpu ?? "placa de vídeo não reconhecida"}{pc.vram_gb ? ` de ${pc.vram_gb} GB` : ""},
          {pc.ram_gb} GB de memória, {pc.cpu}
        </p>
      {:else if view}
        <p class="pc">Não consegui analisar este PC. O modo leve funciona mesmo assim.</p>
      {/if}
    </div>
  </nav>

  <main>
    {#if error}<p class="notice error" role="alert">{error}</p>{/if}
    {#if page === "monster" && view}
      <MonsterPage {view} onview={show} onstate={(on) => (monsterOn = on)} />
    {:else if page === "voice"}
      <VoicePage onstate={(on) => (voiceOn = on)} />
    {/if}
  </main>
</div>

<style>
  .app {
    display: grid;
    grid-template-columns: 16rem 1fr;
    min-height: 100vh;
  }
  nav {
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
    height: 100vh;
    padding: 1.5rem 1rem;
    overflow-y: auto;
  }
  h1 {
    padding-inline: 0.75rem;
    font-size: 1.5rem;
    font-weight: 780;
    font-stretch: 82%;
    color: var(--mata);
  }
  ul {
    display: grid;
    gap: 0.25rem;
  }
  nav button {
    width: 100%;
    padding: 0.625rem 0.75rem;
    border-color: transparent;
    color: var(--texto);
    line-height: 1.3;
    text-align: left;
  }
  nav button span {
    display: block;
    font-size: 0.9375rem;
    font-weight: 400;
    color: var(--fraco);
  }
  nav button[aria-current] {
    background: var(--folha);
  }
  .foot {
    display: grid;
    gap: 1rem;
    margin-top: auto;
    padding-inline: 0.75rem;
  }
  .pc {
    font-size: 0.9375rem;
    line-height: 1.4;
    color: var(--fraco);
  }
  main {
    display: grid;
    align-content: start;
    gap: 1.75rem;
    max-width: 74rem;
    padding: 2rem 2.5rem 3rem;
    background: var(--folha);
  }
  @media (max-width: 52rem) {
    .app {
      grid-template-columns: 1fr;
    }
    nav {
      position: static;
      height: auto;
      gap: 0.75rem;
    }
    ul {
      grid-template-columns: 1fr 1fr;
    }
    main {
      padding: 1.5rem 1.25rem;
    }
  }
</style>
