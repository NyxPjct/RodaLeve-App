<script lang="ts">
  import { openAmd } from "./api";

  let { card }: { card: string } = $props();
  let error = $state("");
  const open = () =>
    openAmd().then(
      () => (error = ""),
      (reason) => (error = String(reason)),
    );
</script>

<section aria-labelledby="card">
  <div class="line">
    <h3 id="card">Cuidados com a {card}</h3>
    <button onclick={open}>Abrir AMD Software</button>
  </div>
  <p>
    Para jogar por horas sem a placa travar. Estes ajustes ficam no programa da própria AMD, e só você pode fazer.
  </p>
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
  <ol>
    <li>
      <h4>Volte a placa ao ajuste de fábrica</h4>
      <p>
        Em Desempenho, abra Ajuste e escolha o padrão. Até a versão 0.5.0, este guia dizia para subir o limite de
        energia e a memória da placa. Isso esquenta mais, puxa mais da fonte e pode travar o jogo ou desligar o PC. Se
        você fez, desfaça: o RodaLeve não consegue mudar isso por você.
      </p>
    </li>
    <li>
      <h4>Limite os quadros à sua tela</h4>
      <p>
        Em Jogos, abra Gráficos e ligue o Radeon Chill, com o mínimo e o máximo iguais à taxa da sua tela, como 60. A
        placa para de desenhar quadros que a tela nem mostra e trabalha mais fria. Vale até no GTA V e no FiveM.
      </p>
    </li>
    <li>
      <h4>Veja se ela está quente</h4>
      <p>
        Em Desempenho, abra Métricas e jogue uns 15 minutos. Se passar de 85 °C, limpe a poeira. Se continuar, troque a
        pasta térmica.
      </p>
    </li>
    <li>
      <h4>Confira a fonte e os cabos</h4>
      <p>
        Com o PC fora da tomada, encaixe bem o cabo de energia da placa, direto da fonte e sem adaptador. Se a tela
        apaga ou o PC desliga no meio do jogo, a fonte é uma das primeiras suspeitas.
      </p>
    </li>
  </ol>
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
  section > p {
    max-width: 48rem;
  }
  ol {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(24rem, 100%), 1fr));
    gap: 1.25rem 2.5rem;
    padding-left: 1.5rem;
  }
  li::marker {
    font-weight: 740;
    color: var(--mata);
  }
  h4 {
    margin: 0;
    font-size: 1.0625rem;
    font-weight: 680;
    line-height: 1.5;
  }
</style>
