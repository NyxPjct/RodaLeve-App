<script lang="ts">
  import { onMount, untrack } from "svelte";
  import {
    chooseCare,
    guard as load,
    markGame,
    onGuard,
    setAutoLight,
    setGuard,
    type Care,
    type Guard,
    type GuardProgram,
  } from "./api";

  let {
    onchange,
    stamp,
    guard = $bindable(null),
  }: { onchange: () => void; stamp: unknown; guard: Guard | null } = $props();

  let error = $state("");
  let busy = $state(false);
  /** Muda quando a pessoa faz algo, para uma leitura atrasada não apagar o resultado. */
  let changes = 0;

  const cares: { id: Care; name: string }[] = [
    { id: "leave", name: "Deixar em paz" },
    { id: "slow", name: "Segurar" },
    { id: "stop", name: "Parar" },
  ];
  const size = (mb: number) =>
    mb >= 1024 ? `${(mb / 1024).toLocaleString("pt-BR", { maximumFractionDigits: 1 })} GB` : `${mb} MB`;
  const list = new Intl.ListFormat("pt-BR");
  const count = (total: number) => (total === 1 ? "1 programa segurado" : `${total} programas segurados`);

  let playing = $derived(guard?.playing);
  let last = $derived(guard?.last);

  async function refresh() {
    const before = changes;
    try {
      const next = await load();
      if (before !== changes) return;
      guard = next;
      error = "";
    } catch (reason) {
      error = String(reason);
    }
  }

  async function run(action: () => Promise<Guard>) {
    busy = true;
    changes += 1;
    try {
      guard = await action();
      error = "";
    } catch (reason) {
      error = String(reason);
    } finally {
      changes += 1;
      busy = false;
    }
  }

  onMount(() => {
    const stop = onGuard(() => void refresh());
    return () => void stop.then((off) => off());
  });
  // O botão grande do Modo Monstro também liga e desliga o vigia.
  $effect(() => {
    void stamp;
    untrack(() => void refresh());
  });

  async function toggle() {
    await run(() => setGuard(!guard?.on));
    onchange();
  }
  const choose = (program: GuardProgram, value: string) =>
    run(() => chooseCare(program.exe, value as Care));
</script>

<section aria-labelledby="guard">
  <div class="line">
    <h3 id="guard">Vigia dos jogos</h3>
    {#if guard}
      <button disabled={busy} onclick={toggle}>{guard.on ? "Desligar vigia" : "Ligar vigia"}</button>
    {/if}
  </div>

  {#if error}<p class="notice error" role="alert">{error}</p>{/if}

  {#if guard}
    <div class={["now", { on: guard.on, playing: playing && !playing.away }]} role="status">
      {#if !guard.on}
        <p class="big">Desligado</p>
        <p>Ligado, ele percebe quando qualquer jogo abre, passa a força do PC para ele e segura o resto.</p>
      {:else if playing?.away}
        <p class="big">{playing.name} aberto</p>
        <p>Você saiu do jogo, então os outros programas voltaram ao normal. Ao voltar, ele segura de novo.</p>
      {:else if playing}
        <p class="big">{playing.name} com toda a força</p>
        <p>
          {count(playing.held.length)}{playing.freed_mb
            ? ` e ${size(playing.freed_mb)} de memória para o jogo`
            : ""}.
        </p>
        {#if playing.held.length}
          <ul class="held">
            {#each playing.held as item, index (index)}
              <li>{item.name}, {item.how === "stop" ? "parado por trás" : "segurado"}</li>
            {/each}
          </ul>
        {/if}
      {:else}
        <p class="big">De olho</p>
        <p>
          Abra qualquer jogo normalmente. Pode fechar esta janela: o vigia continua perto do relógio.
        </p>
      {/if}
    </div>

    {#if last && !playing}
      <p>
        Última partida: {last.name}, {last.minutes < 1 ? "menos de 1 minuto" : `${last.minutes} min`}.
        {#if last.held.length}Segurou {list.format(last.held)}{last.freed_mb
            ? ` e deu ${size(last.freed_mb)} de memória para o jogo`
            : ""}.{:else}Não havia nada para segurar.{/if}
        <button class="link" disabled={busy} onclick={() => run(() => markGame(last.exe, false))}>
          {last.name} não é um jogo
        </button>
      </p>
    {/if}

    <label class="auto">
      <input
        type="checkbox"
        checked={guard.auto_light}
        disabled={busy || !guard.on}
        onchange={(event) => {
          const on = event.currentTarget.checked;
          void run(() => setAutoLight(on)).then(onchange);
        }}
      />
      <span>
        <strong>Modo leve automático.</strong>
        Já fica pronto antes de o jogo abrir. Vale no FiveM, no GTA V, no Hogwarts Legacy e nos jogos feitos na
        Unreal que você já abriu.
        {#if guard.lightened.length}Entrou sozinho em {list.format(guard.lightened)}.{/if}
      </span>
    </label>

    {#if guard.programs.length}
      <details>
        <summary>Escolher o que fazer com cada programa ({guard.programs.length})</summary>
        <p class="weak">
          Segurar: funciona só com o que o jogo não usar. Parar: congela o que trabalha por trás, e por isso o vídeo e
          a música do navegador param até você sair do jogo. Nada é fechado.
        </p>
        <ul class="programs">
          {#each guard.programs as program (program.exe)}
            <li>
              <span class="name">{program.name}</span>
              <span class="weak">{size(program.ram_mb)}</span>
              <select
                aria-label="O que fazer com {program.name}"
                disabled={busy}
                value={program.care}
                onchange={(event) => choose(program, event.currentTarget.value)}
              >
                {#each cares as care (care.id)}<option value={care.id}>{care.name}</option>{/each}
              </select>
              {#if program.care === "leave"}
                <button class="link" disabled={busy} onclick={() => run(() => markGame(program.exe, true))}>
                  É um jogo<span class="hidden">: {program.name}</span>
                </button>
              {/if}
            </li>
          {/each}
        </ul>
      </details>
    {/if}
  {/if}
</section>

<style>
  section {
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
  .now {
    display: grid;
    gap: 0.25rem;
    padding: 1rem 1.25rem;
    border-radius: 0.75rem;
    background: var(--campo);
  }
  .now.playing {
    background: #0b2e22;
    color: #e3efe2;
  }
  .big {
    font-size: 1.5rem;
    font-weight: 740;
    font-stretch: 85%;
    line-height: 1.25;
    color: var(--mata);
  }
  .playing .big {
    color: #ffc46b;
  }
  .now:not(.on) .big {
    color: var(--fraco);
  }
  .held {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem 1.25rem;
    margin-top: 0.5rem;
  }
  .link {
    min-height: 0;
    padding: 0;
    border: 0;
    background: none;
    color: var(--mata);
    font-weight: 600;
    text-decoration: underline;
  }
  .auto {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0.75rem;
    max-width: 48rem;
    cursor: pointer;
  }
  input {
    width: 1.25rem;
    height: 1.25rem;
    margin: 0.125rem 0 0;
    accent-color: var(--mata);
  }
  details {
    display: grid;
    gap: 0.75rem;
  }
  summary {
    padding: 0.375rem 0;
    font-weight: 640;
    color: var(--mata);
    cursor: pointer;
  }
  details .weak {
    max-width: 48rem;
  }
  .programs li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 5.5rem auto 5.5rem;
    align-items: center;
    gap: 0.25rem 1rem;
    padding: 0.5rem 0;
    border-top: 1px solid var(--linha);
  }
  .programs {
    margin-top: 0.75rem;
  }
  .name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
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
</style>
