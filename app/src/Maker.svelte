<script lang="ts">
  import { onMount } from "svelte";
  import { keepVoice, recipe, tryVoice, type Mine, type Sound, type Voice } from "./api";
  import { cast, roleOf, type Role } from "./cast";
  import { groups } from "./maker";

  /** `from`: a voz da pessoa que está sendo mudada, ou a voz pronta de onde a nova parte. */
  let {
    from,
    onrole,
    onname,
    onkeep,
    onclose,
  }: {
    from: Mine | string;
    onrole: (role: Role) => void;
    onname: (name: string) => void;
    onkeep: (voice: Voice) => void;
    onclose: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let base = $state(typeof from === "string" ? from : from.look);
  // svelte-ignore state_referenced_locally
  let name = $state(typeof from === "string" ? "" : from.name);
  // svelte-ignore state_referenced_locally
  let sound = $state.raw<Sound | null>(typeof from === "string" ? null : from.sound);
  let error = $state("");
  let busy = $state(false);

  $effect(() => onrole(roleOf(base)));
  $effect(() => onname(name.trim() || "Voz nova"));
  // O que a pessoa ouve acompanha os controles.
  $effect(() => {
    if (sound) tryVoice(sound).catch((reason) => (error = String(reason)));
  });
  onMount(() => {
    if (!sound) void start(base);
    return () => void tryVoice(null).catch(() => {});
  });

  async function start(id: string) {
    base = id;
    error = "";
    try {
      sound = await recipe(id);
    } catch (reason) {
      error = String(reason);
    }
  }
  async function keep(event: SubmitEvent) {
    event.preventDefault();
    if (!sound || busy) return;
    busy = true;
    error = "";
    try {
      const id = typeof from === "string" ? "" : from.id;
      onkeep(await keepVoice({ id, name: name.trim(), look: base, sound }));
    } catch (reason) {
      error = String(reason);
    }
    busy = false;
  }
</script>

<form onsubmit={keep} aria-label="Criar voz">
  <header>
    <h2>{typeof from === "string" ? "Criar voz" : "Mudar voz"}</h2>
    <p>Mexa nos controles e ouça ao lado, na sua voz ou com uma frase gravada.</p>
  </header>
  <div class="top">
    <label>
      Nome
      <input type="text" bind:value={name} maxlength="24" placeholder="Voz nova" required />
    </label>
    <label>
      Começar de
      <select value={base} onchange={(event) => start(event.currentTarget.value)}>
        {#each cast as role (role.id)}<option value={role.id}>{role.name}</option>{/each}
      </select>
    </label>
  </div>
  {#if sound}
    {#each groups as group (group.name)}
      <fieldset>
        <legend>{group.name}</legend>
        {#each group.sliders as slider (slider.id)}
          <label class="slider">
            <span class="title">{slider.name}</span>
            <input
              type="range"
              min={slider.min}
              max={slider.max}
              step={slider.step}
              value={slider.get(sound)}
              oninput={(event) => sound && (sound = slider.set(sound, event.currentTarget.valueAsNumber))}
            />
            <span class="ends" aria-hidden="true"><span>{slider.ends[0]}</span><span>{slider.ends[1]}</span></span>
          </label>
        {/each}
      </fieldset>
    {/each}
  {/if}
  <div class="end">
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <button class="main" disabled={busy || !sound}>Guardar voz</button>
    <button type="button" onclick={onclose}>Cancelar</button>
  </div>
</form>

<style>
  form {
    display: grid;
    align-content: start;
    gap: 1.5rem;
    padding: 1rem 1.5rem 0;
  }
  header {
    display: grid;
    gap: 0.5rem;
  }
  h2 {
    font-size: 2rem;
    font-weight: 820;
    font-stretch: 115%;
  }
  header p {
    color: var(--fraco);
  }
  .top {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1rem;
  }
  .top label {
    display: grid;
    gap: 0.375rem;
    font-weight: 600;
  }
  .top input,
  .top select {
    font-weight: 400;
  }
  fieldset {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(13rem, 1fr));
    gap: 1rem 1.5rem;
    min-width: 0;
    padding: 0;
    border: 0;
  }
  legend {
    padding: 0;
    margin-bottom: 0.625rem;
    font: 720 1.25rem/1 "Anybody Variable", sans-serif;
  }
  .slider {
    display: grid;
  }
  .slider input {
    color: var(--lingua);
  }
  .title {
    font-weight: 600;
  }
  .ends {
    display: flex;
    justify-content: space-between;
    font-size: 0.875rem;
    color: var(--fraco);
  }
  .end {
    position: sticky;
    bottom: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;
    margin-inline: -1.5rem;
    padding: 1rem 1.5rem;
    background: var(--garganta);
  }
  .error {
    flex-basis: 100%;
  }
</style>
