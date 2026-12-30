<script lang="ts">
  import type { Exam, PartId, State } from "./api";

  let { exam, on, named }: { exam: Exam | null; on: boolean; named: boolean } = $props();

  const words: Record<State, string> = {
    bad: "arrume primeiro",
    improve: "dá para melhorar",
    unknown: "não lida",
    good: "boa",
  };
  const state = (id: PartId): State => exam?.parts.find((part) => part.id === id)?.state ?? "unknown";
  /** As peças que o vigia liga por cima das de verdade. */
  const names: Partial<Record<PartId, string>> = { gpu: "Supernova 5000", cpu: "Kaibam 777" };
  const extra = (id: PartId) => (named && names[id]) || "";
  // Sem a leitura da placa-mãe, desenha dois encaixes sem dizer se há pente.
  let slots = $derived((exam?.slots.length ? exam.slots : [null, null]).slice(0, 8));
  let known = $derived(Boolean(exam?.slots.length));
</script>

{#snippet spot(id: PartId, part: string, x: number, y: number, w: number, h: number, labelY: number)}
  <a href="#peca-{id}" class={["spot", state(id)]} aria-label="{part}{extra(id) && ` com ${extra(id)}`}: {words[state(id)]}">
    <rect class="hit" x={x - 6} y={y - 6} width={w + 12} height={h + 12} />
    {#if id === "memory"}
      {#each slots as slot, index (index)}
        <rect
          class={["shape", { empty: known && !slot }]}
          x={x + (index * w) / slots.length}
          {y}
          width={Math.min(12, w / slots.length - 4)}
          height={h}
          rx="2"
        />
      {/each}
    {:else if id === "gpu"}
      <rect class="shape" {x} {y} width={w} height={h} rx="5" />
      {#each [0.2, 0.5, 0.8] as at (at)}
        <circle class="line" cx={x + w * at} cy={y + h / 2} r="17" />
        <circle class="line" cx={x + w * at} cy={y + h / 2} r="4" />
      {/each}
    {:else if id === "cpu"}
      <rect class="shape" {x} {y} width={w} height={h} rx="4" />
      <rect class="line" x={x + 14} y={y + 14} width={w - 28} height={h - 28} rx="2" />
    {:else}
      <rect class="shape" {x} {y} width={w} height={h} rx="4" />
    {/if}
    {#if id === "disk"}
      <path class="line" d="M{x + 10} {y + h - 12}h{w - 20}" />
    {:else if id === "programs"}
      <path class="line" d="M{x} {y + 12}h{w}" />
    {/if}
    <text {x} y={labelY}>{extra(id) || part}</text>
  </a>
{/snippet}

<svg viewBox="0 0 560 340" class={{ on }} role="group" aria-label="Desenho do seu PC">
  <rect class="case" x="8" y="8" width="356" height="324" rx="10" />
  <path class="trace" pathLength="1" d="M150 92H204M112 124V160M92 124V146H40V296H68M246 158V180M304 212H346V142H382" />
  {@render spot("cpu", "Processador", 74, 48, 76, 76, 40)}
  {@render spot("memory", "Memória", 210, 48, 72, 104, 40)}
  {@render spot("gpu", "Placa de vídeo", 74, 186, 230, 52, 178)}
  {@render spot("disk", "Disco", 74, 274, 84, 44, 266)}
  <path class="case" d="M462 212V250M426 252H498" />
  {@render spot("screen", "Tela", 388, 72, 150, 140, 62)}
  {@render spot("programs", "Programas", 404, 118, 84, 62, 110)}
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    max-width: 35rem;
    height: auto;
  }
  .case,
  .trace,
  .line {
    fill: none;
    stroke-width: 2;
  }
  .case {
    stroke: #4d7d69;
  }
  .trace {
    stroke: #3a6956;
    stroke-width: 3;
    stroke-linejoin: round;
  }
  .on .trace {
    stroke: #ff9d5c;
    stroke-dasharray: 1;
    animation: energize 1.4s ease-out;
  }
  @keyframes energize {
    from {
      stroke-dashoffset: 1;
    }
    to {
      stroke-dashoffset: 0;
    }
  }
  .hit {
    fill: transparent;
  }
  .spot {
    --tom: #cfe6d2;
    outline: none;
  }
  .improve {
    --tom: #ffc46b;
  }
  .bad {
    --tom: #ff8a5c;
  }
  .unknown {
    --tom: #8fb3a2;
  }
  .shape {
    fill: color-mix(in srgb, var(--tom) 26%, #0b2e22);
    stroke: var(--tom);
    stroke-width: 2.5;
  }
  .bad .shape {
    fill: color-mix(in srgb, var(--tom) 55%, #0b2e22);
  }
  .unknown .shape,
  .shape.empty {
    fill: #0b2e22;
    stroke-dasharray: 5 4;
  }
  .line {
    stroke: var(--tom);
  }
  .spot:hover .shape {
    stroke-width: 4;
  }
  .spot:focus-visible .hit {
    stroke: #fff;
    stroke-width: 3;
  }
  text {
    fill: #f1f8ee;
    font-size: 15px;
    font-weight: 600;
  }
  @media (prefers-reduced-motion: reduce) {
    .on .trace {
      animation: none;
    }
  }
</style>
