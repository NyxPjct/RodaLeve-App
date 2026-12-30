<script lang="ts">
  import { levelName, type Game, type Guard, type View } from "./api";

  let { guard, view, strong }: { guard: Guard; view: View; strong: boolean } = $props();

  let gpu = $derived(view.pc?.gpu ?? "sua placa de vídeo");
  let cpu = $derived(view.pc?.cpu ?? "seu processador");
  let working = $derived(guard.on && guard.playing && !guard.playing.away ? guard.playing.name : null);
  const status = (off: string, ready: string) =>
    !guard.on ? `${off}. Ligue o vigia` : working ? `Trabalhando no ${working}` : `${ready}, esperando um jogo`;
  const list = new Intl.ListFormat("pt-BR");
  /** Jogos que desenham a mesma parte da tela, juntos. */
  let smaller = $derived(
    [...new Set(view.games.flatMap((game) => game.pixels ?? []))].map((pixels) => ({
      pixels,
      names: list.format(view.games.filter((game) => game.pixels === pixels).map((game) => game.name)),
    })),
  );
  /** Em que ponto está a meta de um jogo já medido. */
  function progress({ aim: { goal, step, status } }: Game) {
    if (step?.what === "reached") return `meta de ${goal} quadros por segundo batida.`;
    if (step?.what === "floor") return `no máximo que o jogo deixa, sem chegar em ${goal} quadros por segundo.`;
    if (step?.what !== "next") return null;
    if (status === "waiting") return `o nível ${levelName(step.level)} entra quando você fechar o jogo.`;
    if (status === "applied") return `entrou o nível ${levelName(step.level)}. Falta medir de novo.`;
    return null;
  }
  let aims = $derived(view.games.flatMap((game) => ({ game, text: progress(game) })).filter((aim) => aim.text));
  let measured = $derived(view.games.filter((game) => game.gain !== null));
  let { total, shared } = $derived(guard.cores);
  let free = $derived(total - shared);

  /** Uma linha até 8 núcleos, duas ou mais acima disso. */
  let columns = $derived(total <= 4 ? total : total <= 8 ? 4 : Math.ceil(total / Math.ceil(total / 8)));
  let rows = $derived(Math.ceil(total / (columns || 1)));
</script>

<section aria-labelledby="pieces">
  <h3 id="pieces">As peças virtuais do RodaLeve</h3>
  <div class={["pair", { on: guard.on, working }]}>
    <article aria-labelledby="supernova">
      <svg viewBox="0 0 400 130" aria-hidden="true">
        <rect class="body" x="34" y="22" width="340" height="82" rx="8" />
        <path class="body" d="M34 14v104M34 104h-10M84 104v12h150v-12" />
        {#each [96, 204, 312] as x (x)}
          <circle class="body" cx={x} cy="63" r="32" />
          <g class="fan">
            {#each { length: 8 } as _, blade (blade)}
              <path d="M{x} 63l6 -28h-12z" transform="rotate({blade * 45} {x} 63)" />
            {/each}
          </g>
        {/each}
      </svg>
      <div class="about">
        <h4 id="supernova">Supernova 5000</h4>
        <p class="status">{status("Desligada", "Pronta")}</p>
        <p>Placa de vídeo virtual, em cima da {gpu}.</p>
        <ul>
          <li>Os programas segurados vão para o fim da fila da placa. O jogo é desenhado primeiro.</li>
          {#each smaller as { pixels, names } (pixels)}
            <li>{names}: desenha {pixels}% dos pontos da tela e amplia para a tela toda.</li>
          {:else}
            <li>No modo leve “Mais leve”, desenha menos pontos da tela e amplia o resto.</li>
          {/each}
          {#if view.pc?.two_gpus}
            <li>
              {strong
                ? "Das suas duas placas, os jogos abrem sempre na mais forte, a partir da segunda vez."
                : "Este PC tem duas placas de vídeo. Ligue “Jogos na placa forte” mais abaixo."}
            </li>
          {/if}
          {#each aims as { game, text } (game.id)}
            <li>{game.name}: {text}</li>
          {/each}
          {#each measured as game (game.id)}
            <li>
              Medido no {game.name}: {Math.abs(game.gain ?? 0)}%
              {(game.gain ?? 0) < 0 ? "menos" : "mais"} quadros por segundo.
            </li>
          {:else}
            {#if !aims.length}
              <li>
                O ganho no seu PC ainda não foi medido. Na página do jogo, escolha a meta de quadros por segundo e meça: ela
                ajusta o jogo até onde ele deixa.
              </li>
            {/if}
          {/each}
        </ul>
      </div>
    </article>

    <article aria-labelledby="kaibam">
      <svg viewBox="0 0 400 130" aria-hidden="true">
        <rect class="body" x="100" y="11" width="200" height="108" rx="6" />
        {#each { length: 9 } as _, pin (pin)}
          <path class="body" d="M{112 + pin * 22} 11v-7M{112 + pin * 22} 119v7" />
        {/each}
        {#each { length: total } as _, core (core)}
          <rect
            class={core < free ? "core" : "core others"}
            x={110 + (core % columns) * (180 / columns)}
            y={21 + Math.floor(core / columns) * (88 / rows)}
            width={180 / columns - 5}
            height={88 / rows - 5}
            rx="3"
          />
        {/each}
      </svg>
      <div class="about">
        <h4 id="kaibam">Kaibam 777</h4>
        <p class="status">{status("Desligado", "Pronto")}</p>
        <p>Processador virtual, em cima do {cpu}.</p>
        <ul>
          {#if shared > 0}
            <li>
              Os programas segurados só usam {shared} dos {total} núcleos. {free === 1
                ? "O outro fica livre"
                : `Os outros ${free} ficam livres`} deles.
            </li>
          {:else if total > 0}
            <li>São só {total} núcleos, poucos para separar. O jogo passa na frente em todos.</li>
          {/if}
          <li>O jogo passa na frente dos outros programas e nunca entra no modo econômico do Windows.</li>
          <li>Com a memória quase cheia, tira dela o que os programas segurados não estão usando.</li>
        </ul>
      </div>
    </article>
  </div>
  <p class="weak">
    Elas tiram o máximo das peças que você já tem. Força nova elas não criam: quem desenha o jogo continua sendo a
    {gpu}.
  </p>
</section>

<style>
  section {
    display: grid;
    gap: 1rem;
  }
  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1.5rem;
  }
  article {
    --tom: #8fb3a2;
    display: grid;
    grid-template-rows: auto 1fr;
    border-radius: 0.75rem;
    overflow: hidden;
    background: var(--campo);
  }
  .on article {
    --tom: #ffc46b;
  }
  svg {
    display: block;
    width: 100%;
    height: 8.5rem;
    background: #0b2e22;
  }
  .body {
    fill: none;
    stroke: var(--tom);
    stroke-width: 2.5;
    stroke-linejoin: round;
  }
  .fan,
  .core {
    fill: var(--tom);
  }
  .fan {
    opacity: 0.55;
  }
  .working .fan,
  .working .core {
    fill: #ff9d5c;
    opacity: 1;
  }
  .pair .others {
    fill: none;
    stroke: #8fb3a2;
    stroke-width: 1.5;
  }
  .about {
    display: grid;
    align-content: start;
    gap: 0.5rem;
    padding: 1rem 1.25rem 1.25rem;
  }
  h4 {
    margin: 0;
    font-size: 1.75rem;
    font-weight: 780;
    font-stretch: 75%;
    line-height: 1.1;
  }
  .status {
    font-weight: 640;
    color: var(--mata);
  }
  ul {
    display: grid;
    gap: 0.375rem;
    padding-left: 1.125rem;
    list-style: disc;
  }
  li::marker {
    color: var(--mata);
  }
  p:not(.status) {
    max-width: 44rem;
  }
  @media (max-width: 68rem) {
    .pair {
      grid-template-columns: 1fr;
    }
  }
</style>
