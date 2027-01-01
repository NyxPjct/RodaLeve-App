<script lang="ts">
  import { readKeys, setKey, type Voice } from "./api";
  import { read, show } from "./keys";
  import { explain, words } from "./language.svelte";

  /** `what`: uma voz, `toggle` ou `next`. `name`: o que o atalho faz. */
  let {
    what,
    name,
    saved,
    onvoice,
    empty = words().key.create,
  }: { what: string; name: string; saved: string | undefined; onvoice: (voice: Voice) => void; empty?: string } =
    $props();

  let reading = $state(false);
  let error = $state.raw<unknown>(null);

  async function start() {
    error = null;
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
      error = reason;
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
    {reading ? words().key.press : saved ? show(saved) : empty}
  </button>
  {#if saved && !reading}
    <button class="link remove" aria-label={words().key.removeOf(name)} onclick={() => keep(null)}>{words().key.remove}</button>
  {/if}
  {#if error}<span class="error" role="alert">{explain(error)}</span>{/if}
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
