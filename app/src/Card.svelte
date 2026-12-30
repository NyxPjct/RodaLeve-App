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
    <h3 id="card">{card} no talo</h3>
    <button onclick={open}>Abrir AMD Software</button>
  </div>
  <p>
    Estes ajustes ficam no programa da própria AMD, e só você pode fazer. Mude um por vez e meça o jogo depois de cada
    um.
  </p>
  {#if error}<p class="notice error" role="alert">{error}</p>{/if}
  <ol>
    <li>
      <h4>Veja se ela está quente</h4>
      <p>
        Em Desempenho, abra Métricas e jogue uns 15 minutos. Perto de 90 °C a placa diminui a própria velocidade.
        Nesse caso, limpar a poeira e trocar a pasta térmica devolve o FPS perdido.
      </p>
    </li>
    <li>
      <h4>Solte o limite de energia</h4>
      <p>
        Em Desempenho, abra Ajuste e escolha o ajuste manual. Ligue o ajuste de energia e suba o limite até o fim. A
        placa segura a velocidade alta por mais tempo e esquenta mais, então faça depois do passo 1.
      </p>
    </li>
    <li>
      <h4>Desligue o que segura o jogo</h4>
      <p>
        Em Jogos, abra Gráficos. Deixe o Radeon Chill desligado, porque ele baixa o FPS de propósito, e ligue o Radeon
        Anti-Lag, que faz o comando responder mais rápido. Se o Radeon Boost aparecer para o seu jogo, ligue também.
      </p>
    </li>
    <li>
      <h4>Se quiser ir além, suba a memória da placa</h4>
      <p>
        No mesmo ajuste manual, suba a memória de vídeo de 25 em 25 MHz e jogue entre um passo e outro. Se aparecerem
        riscos, cores erradas ou travamento, volte dois passos. Em uma RX 580 testada pelo TechPowerUp, subir memória
        e velocidade deu 6% a mais. A sua pode dar menos, e forçar demais pode desligar o PC no meio do jogo.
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
