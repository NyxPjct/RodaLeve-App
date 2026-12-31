<script lang="ts">
  import { openAmd } from "./api";

  let {
    card,
    laptop,
    two,
  }: {
    card: string;
    /** `null`: o exame ainda não disse se é um notebook. */
    laptop: boolean | null;
    /** Tem também uma placa econômica, e o Windows pode abrir o jogo nela. */
    two: boolean;
  } = $props();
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
  <ol aria-labelledby="card">
    <li>
      <h4>Volte a placa ao ajuste de fábrica</h4>
      <p>
        Em Desempenho, abra Ajuste e escolha o padrão. Até a versão 0.5.0, este guia dizia para subir o limite de
        energia e a memória da placa. Isso esquenta mais, puxa mais energia e pode travar o jogo ou desligar o PC. Se
        você fez, desfaça: o Smoth RunVoice não consegue mudar isso por você.
      </p>
    </li>
    <li>
      <h4>Limite os quadros à sua tela</h4>
      <p>
        Em Jogos, abra Gráficos e ligue o Radeon Chill, com o mínimo e o máximo iguais à taxa da sua tela, como 60. A
        placa para de desenhar quadros que a tela nem mostra e trabalha mais fria. Vale até no GTA V e no FiveM.
      </p>
    </li>
    {#if laptop}
      <li>
        <h4>Deixe o notebook respirar</h4>
        <p>
          Jogue em mesa dura, nunca na cama ou no sofá, com as saídas de ar livres. Em Desempenho, abra Métricas e jogue
          uns 15 minutos. Se a placa passar de 85 °C, leve a um técnico para limpar e trocar a pasta térmica.
        </p>
      </li>
      <li>
        <h4>Jogue na tomada</h4>
        <p>
          Use o carregador original. Na bateria, a placa perde força, e com um carregador fraco o notebook pode
          desligar ou perder aparelhos no meio do jogo.
        </p>
      </li>
      {#if two}
        <li>
          <h4>Confira se o jogo abriu nela</h4>
          <p>
            Com o jogo aberto, aperte Ctrl + Shift + Esc e, no Gerenciador de Tarefas, vá em Desempenho. A {card} tem que
            estar trabalhando bastante. A outra trabalha um pouco, porque costuma levar a imagem até a tela. Não
            desative nenhuma: a tela pode ficar preta.
          </p>
        </li>
      {/if}
    {:else}
      <li>
        <h4>Veja se ela está quente</h4>
        <p>
          Em Desempenho, abra Métricas e jogue uns 15 minutos. Se passar de 85 °C, ela precisa de limpeza. Se continuar,
          de pasta térmica nova.
        </p>
      </li>
      {#if laptop === false}
        <li>
          <h4>Confira a fonte e os cabos</h4>
          <p>
            Em PC de mesa, fora da tomada, encaixe bem o cabo de energia da placa, direto da fonte e sem adaptador. Se a
            tela apaga ou o PC desliga no meio do jogo, a fonte é uma das primeiras suspeitas. Em notebook, não abra: use
            o carregador original e deixe as saídas de ar livres.
          </p>
        </li>
      {/if}
    {/if}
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
