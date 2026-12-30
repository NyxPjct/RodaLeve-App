# Modo Monstro: desenho

Pedido em 2026-12-28: transformar o PC inteiro, e não só um jogo.

## O que faz

1. **Examina peça por peça**: driver de vídeo, memória, disco, tela, processador e programas que mais gastam memória.
   Diz o que está bom, o que dá para melhorar e como.
2. **Turbina com um botão**: energia no máximo, gravação de jogo em segundo plano desligada, modo de jogo ligado,
   transparência desligada, programas fora da inicialização e modo leve nos jogos encontrados.
   A pessoa vê e escolhe cada item antes.
3. **Descobre quem segura o FPS**: a medição passa a dizer se é a placa de vídeo, o processador ou um limite de FPS.
4. **Desfaz** com um botão.
5. **Vigia os jogos** (0.3): enquanto um jogo está na frente, ele fica com a força do PC.
6. **Coloca o modo leve sozinho** (0.3) nos jogos que sabe ajustar.

## Limites

- Não cria potência que a peça não tem, e a tela diz isso.
- Só muda ajustes do usuário, sem permissão de administrador. Não troca driver, não faz overclock, não desliga
  antivírus nem serviços do Windows, não muda arquivo de jogo aberto nem entra nele.
- Taxa de atualização da tela e driver: só aponta e abre a página certa. Uma troca automática pode deixar a tela preta.

## Desfazer

O valor antigo é gravado antes da mudança. Ao desfazer, volta só o que ainda está como o Modo Monstro deixou: se a pessoa
trocou depois, a escolha dela fica.

## O vigia

Pedido em 2026-12-29: com qualquer jogo aberto, toda a prioridade vai para ele e o que suga o PC para.

- **Reconhece o jogo**, nesta ordem: o que a pessoa disse, os nomes conhecidos, os que nunca são jogos, a pasta da loja
  e, por último, tela cheia por 3 segundos.
- **O jogo** fica acima do normal, e não em prioridade alta ou tempo real, que atrasam som, mouse e rede.
- **Navegador**: as partes sem janela param. A janela só fica em segundo plano, porque o Windows espera por janela parada
  e a espera trava o jogo.
- **Nuvem, lojas, torrent e quem gasta muito**: só usam o que o jogo deixar livre. A nuvem nunca para, porque o Windows
  espera por ela quando o jogo lê a pasta Documentos.
- **Nunca toca**: Windows, antivírus, antitrapaça, programa da placa de vídeo, o próprio jogo e o iniciador dele. A loja
  que abriu o jogo (Epic, EA, Ubisoft) só espera a vez, sem parar.
- **Alt+Tab** solta tudo na hora, menos a prioridade do jogo.
- **Se o RodaLeve cair**, um segundo programa, que só espera por isso, lê o registro gravado antes de cada mudança e
  solta tudo. Se os dois caírem, o RodaLeve solta quando abrir de novo.
- **Nunca piora o jogo nem melhora os outros**: um jogo que já passava mais na frente continua assim.
- **Se um programa recusar**, ele não insiste.

## O modo leve automático

O jogo lê os ajustes só quando abre e grava os dele quando fecha. Por isso o modo leve entra com o jogo fechado, e não no
momento em que ele abre: quando o RodaLeve abre, quando um jogo fecha e a cada 30 segundos sem jogo. Desfazer em um jogo
desliga o automático só nele.

## Supernova 5000 e Kaibam 777

Pedido em 2026-12-30: uma placa de vídeo e um processador virtuais, para o RodaLeve ser um segundo computador dentro do PC.

Um programa não cria a força de uma placa ou de um processador. As duas peças são uma camada em cima das que existem. O jogo
continua vendo o nome verdadeiro delas, e a tela só mostra o que acontece de verdade.

- **Supernova 5000**: os programas segurados vão para o fim da fila da placa; o modo leve desenha menos pontos e amplia o
  resto; em PC com duas placas, os jogos abrem na mais forte a partir da segunda vez. O ganho só aparece depois de medido.
- **Kaibam 777**: os programas segurados ficam nos núcleos econômicos ou, sem eles, em um quarto dos núcleos. Com menos de
  4 núcleos não há divisão. O jogo pode usar todos e nunca entra no modo econômico.
- **Só os segurados são confinados.** Prender o Discord ou um programa desconhecido em poucos núcleos poderia cortar a voz.
- **O jogo não ganha prioridade máxima na placa**, porque isso pode travar quem transmite a tela.

## A meta de FPS

Pedido em 2026-12-30: fazer o jogo desenhar mais rápido, sem queda nem travada.

Nenhum programa garante zero queda: depende da peça, do jogo e do servidor. O que dá para fazer é medir e ajustar até a
meta ou até o fim do que o jogo deixa, dizendo em qual dos dois parou.

- **Bateu a meta**: média de pelo menos 97% dela, e os piores momentos (1% dos quadros) de pelo menos 70%.
- **Placa no limite**: um nível mais leve; dois, se falta mais da metade.
- **Processador no limite**: vai direto para "O mais leve", que corta distância e quantidade de coisas. Se já está nele,
  para: desenhar menos pontos não ajuda o processador, só deixa feio.
- **Sobra de 10%**: liga o limite de quadros do próprio jogo, igual à meta. Um FPS parado em 60 parece mais liso que um que
  vai de 90 a 45. O GTA V e o FiveM não têm esse limite.
- **O ajuste entra com o jogo fechado**, porque o jogo regrava os dele quando fecha. A pessoa vê antes e pode recusar.
- **Sem o modo leve instalado**, a medição só indica por onde começar.
- **Nível Supernova**: só no Hogwarts Legacy e nos jogos da Unreal. No GTA V e no FiveM, "O mais leve" já é o fundo.

Ficou de fora: gerar quadros falsos, entrar no jogo, baixar a resolução da tela e prioridade máxima na placa.

## A atualização por dentro

- O RodaLeve pergunta ao GitHub qual é a última versão quando a janela abre. Sem internet, não incomoda.
- Só baixa quando a pessoa clica, só da página de versões do próprio repositório e só instala se o arquivo for igual ao que
  o GitHub registrou. Quem consegue publicar no repositório consegue publicar uma versão: a conta precisa de verificação
  em duas etapas.
- Não atualiza com um jogo aberto. Os ajustes e o que há para desfazer continuam.
