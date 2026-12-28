<script lang="ts">
  import type { Fps } from "./api";

  // Um segundo do jogo: cada risco é um quadro desenhado.
  let { label, note = "", fps, after = false }: { label: string; note?: string; fps: Fps | null; after?: boolean } =
    $props();
  const id = $props.id();
  let frames = $derived(fps ? Math.min(240, Math.max(1, Math.round(fps.average))) : 0);
</script>

<div class={["second", { after }]} role="group" aria-labelledby={id}>
  <p><span {id}>{label}</span>{#if note}<small class="weak">{note}</small>{/if}</p>
  <svg viewBox="0 0 1000 40" preserveAspectRatio="none" aria-hidden="true">
    {#each { length: frames } as _, i (i)}
      <rect x={(i * 1000) / frames} y="0" width={Math.min(9, 550 / frames)} height="40" />
    {/each}
  </svg>
  {#if fps}
    <p class="value">
      <strong>{Math.round(fps.average)}</strong> por segundo
      <span class="weak">Nas travadas: {Math.round(fps.worst)}</span>
    </p>
  {:else}
    <p class="value weak">Ainda não medido</p>
  {/if}
</div>

<style>
  .second {
    display: grid;
    grid-template-columns: 11.5rem 1fr 13rem;
    align-items: center;
    gap: 1.25rem;
  }
  svg {
    display: block;
    width: 100%;
    height: 2.5rem;
    border-radius: 0.25rem;
    background: #dbe6d7;
  }
  rect {
    fill: var(--quadro-antes);
  }
  .after rect {
    fill: var(--quadro);
  }
  p {
    line-height: 1.3;
  }
  small {
    display: block;
    font-size: 0.9375rem;
  }
  .value {
    line-height: 1.2;
  }
  strong {
    font-size: 1.75rem;
    font-weight: 760;
    font-stretch: 82%;
    font-variant-numeric: tabular-nums;
  }
  .value span {
    display: block;
    font-size: 0.9375rem;
  }
  @media (max-width: 60rem) {
    .second {
      grid-template-columns: 1fr auto;
      gap: 0.25rem 1rem;
    }
    svg {
      grid-column: 1 / -1;
      grid-row: 2;
    }
  }
</style>
