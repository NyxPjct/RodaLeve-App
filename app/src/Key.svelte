<script lang="ts">
  import { readKeys, setKey, type Voice } from "./api";
  import { read, show } from "./keys";

  /** `what`: uma voz, `toggle` ou `next`. `name`: o que o atalho faz. */
  let {
    what,
    name,
    saved,
    onvoice,
    empty = "Criar atalho",
  }: { what: string; name: string; saved: string | undefined; onvoice: (voice: Voice) => void; empty?: string } =
    $props();

  let reading = $state(false);
  let error = $state("");

  async function start() {
    error = "";
    reading = true;
    await readKeys(true).catch(() => {});
  }
  async function stop() {
    if (!reading) return;
    reading = false;
    await readKeys(false).catch(() => {});
  }
  async function keep(key: string | null) {
    reading = false;
    try {
      onvoice(await setKey(what, key));
    } catch (reason) {
      error = String(reason);
    }
  }
  function press(event: KeyboardEvent) {
    if (!reading) return;
    if (event.key === "Tab") return void stop();
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") return void stop();
    const key = read(event);
    if (key) void keep(key);
  }
  $effect(() => () => void stop());
</script>

<span class="key">
  <button class="link" aria-label="{name}: {saved ? show(saved) : empty}" onclick={start} onkeydown={press} onblur={stop}>
    {reading ? "Aperte as teclas…" : saved ? show(saved) : empty}
  </button>
  {#if saved && !reading}
    <button class="link remove" aria-label="Tirar o atalho: {name}" onclick={() => keep(null)}>Tirar</button>
  {/if}
  {#if error}<span class="error" role="alert">{error}</span>{/if}
</span>

<style>
  .key {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.25rem 0.75rem;
  }
  .remove {
    font-weight: 400;
    opacity: 0.8;
  }
  .error {
    flex-basis: 100%;
  }
</style>
