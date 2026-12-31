# Modo Monstro: desenho

O programa se chamava RodaLeve até a 0.6.0.

Pedido em 2026-12-28: transformar o PC inteiro, e não só um jogo.

## O que faz

1. **Examina peça por peça**: driver de vídeo, memória, disco, tela, processador e programas que mais gastam memória.
   Diz o que está bom, o que dá para melhorar e como.
2. **Turbina com um botão**: gravação de jogo em segundo plano desligada, modo de jogo ligado,
   transparência desligada, programas fora da inicialização e modo leve nos jogos encontrados.
   A pessoa vê e escolhe cada item antes.
3. **Descobre quem segura o FPS**: a medição passa a dizer se é a placa de vídeo, o processador ou um limite de FPS.
4. **Desfaz** com um botão.
5. **Vigia os jogos** (0.3): enquanto um jogo está na frente, os programas que gastam por trás esperam.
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
- **O jogo** não é tocado (0.5.1).
- **Navegador, torrent, Office e papel de parede animado**: só usam o que o jogo deixar livre. Nenhum programa para (0.5.1).
- **Nunca toca**: Windows, antivírus, antitrapaça, programa da placa de vídeo, o próprio jogo, o iniciador dele, lojas,
  nuvem e programa que não conhece (0.5.1).
- **Alt+Tab** solta tudo na hora.
- **Se o Smoth RunVoice cair**, um segundo programa, que só espera por isso, lê o registro gravado antes de cada mudança e
  solta tudo. Se os dois caírem, o Smoth RunVoice solta quando abrir de novo.
- **Nunca melhora os outros**: um programa que já esperava mais continua assim.
- **Se um programa recusar**, ele não insiste.

## O modo leve automático

O jogo lê os ajustes só quando abre e grava os dele quando fecha. Por isso o modo leve entra com o jogo fechado, e não no
momento em que ele abre: quando o Smoth RunVoice abre, quando um jogo fecha e a cada 30 segundos sem jogo aberto. Desfazer em um jogo
desliga o automático só nele.

## Supernova 5000 e Kaibam 777

Pedido em 2026-12-30: uma placa de vídeo e um processador virtuais, para o Smoth RunVoice ser um segundo computador dentro do PC.

Um programa não cria a força de uma placa ou de um processador. As duas peças são uma camada em cima das que existem. O jogo
continua vendo o nome verdadeiro delas, e a tela só mostra o que acontece de verdade.

- **Supernova 5000**: o modo leve desenha menos pontos e amplia o
  resto; em PC com duas placas, os jogos abrem na mais forte a partir da segunda vez. O ganho só aparece depois de medido.
- **Kaibam 777**: os programas segurados ficam nos núcleos econômicos ou, sem eles, em um quarto dos núcleos. Com menos de
  4 núcleos não há divisão. O jogo pode usar todos.
- **Só os segurados são confinados.** Prender o Discord ou um programa desconhecido em poucos núcleos poderia cortar a voz.
- **A fila da placa de vídeo é do Windows.** O Smoth RunVoice não muda a prioridade de ninguém nela (0.5.1).

## A meta de FPS (saiu na 0.7.0)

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

## O que a 0.5.1 tirou

Em 2026-12-30, chegou um relato de jogo fechando depois de muito tempo aberto, placa de vídeo travando e aparelhos
desconectando. A causa não foi provada: faltam os registros daquele PC. Saiu tudo o que podia forçar a máquina:

- **Guia da RX 580 com limite de energia no máximo, memória mais rápida e Chill desligado.** Esquenta a placa e puxa mais
  da fonte. É a suspeita mais forte, porque explica os dois sintomas.
- **Segurar programa desconhecido.** Medido no Windows, com o processador cheio, um programa segurado ficou até 5,5
  segundos sem rodar. O de um controle ou fone pode perder o aparelho assim.
- **Parar partes do navegador.** Uma delas usa a placa de vídeo.
- **Energia no máximo**, que valia até com o Smoth RunVoice fechado, e **sincronização com a tela desligada**.
- **Prioridade do jogo.** Medido, não atrasou os outros programas, mas o ganho não paga o risco.

O que o Smoth RunVoice ligou é desfeito quando a versão nova abre. O que a pessoa mudou no AMD Software, só ela desfaz.

O exame lê os registros do Windows, e o relatório leva isso a quem vai ajudar.

## O ArcaneMP e o Smoth RunVoice mais leve (0.6)

Em 2026-12-31, a pessoa contou que o ArcaneMP também travava e pediu o Modo Monstro nele, sem o Smoth RunVoice gastar processador
e memória.

**O Modo Monstro não valia no ArcaneMP.** O jogo roda dentro do `ArcaneMPLauncher.exe`, e o vigia ignorava todo programa
terminado em "launcher". Os ajustes dele também ficam em outra pasta. Agora ele é um jogo com página própria:

- **As pessoas por perto são o que mais pesa.** Em uma medição publicada por outro projeto, com 100 pessoas, deixar os
  personagens mais simples levou de 39 para 57 quadros. O modo leve faz isso só no ArcaneMP.
- **A segunda cópia dos ajustes** só muda se o formato for exatamente o conhecido. Ela nunca é apagada. Cada conta do jogo tem a
  sua, e cada uma volta ao que era dela.
- **O tecido das roupas não é desligado**: isso derruba o jogo ao se teletransportar.
- **Memória**: a mesma medição achou de 16,6 a 21 GB só do ArcaneMP. Com menos de 24 GB no PC, a página dele avisa.

**O Smoth RunVoice com o jogo aberto:**

- A janela é uma página da web e sai da memória depois de 10 segundos de jogo, menos no meio de uma medição, um download ou
  uma mudança.
- O vigia vê a cada segundo quem está na frente, que é uma pergunta barata. A lista de programas, que custa mais, só a cada
  5 segundos no primeiro minuto e a cada 30 depois.
- Nada é procurado no disco durante o jogo.
- Quem chama a janela no meio do jogo tem outros 10 segundos com ela, mesmo que o jogo continue na frente.

Medido em um Windows de verdade, com um ArcaneMP de mentira na frente: a 0.5.2 usava de 58 a 69 MB em 8 programas, e esta usa
4,5 MB em 2. De processador, a 0.5.2 já usava menos de 0,2%. O teste `app/teste-arcanemp.mjs` repete isso a cada versão.

**Por que o jogo caiu.** Os jogos da Unreal gravam cada queda na própria pasta. O exame lê o motivo, a duração, a placa usada e
a memória livre, e mais nada: o arquivo também tem conta e pastas da pessoa. Do Windows, passa a ler quando a memória do PC
acabou e quando um programa parou de responder. Memória virtual desligada ou pequena também aparece, porque aí o jogo fecha em
vez de ficar lento.

## A atualização por dentro

- O Smoth RunVoice pergunta ao GitHub qual é a última versão quando a janela abre. Sem internet, não incomoda.
- Só baixa quando a pessoa clica, só da página de versões do próprio repositório e só instala se o arquivo for igual ao que
  o GitHub registrou. Quem consegue publicar no repositório consegue publicar uma versão: a conta precisa de verificação
  em duas etapas.
- Não atualiza com um jogo aberto. Os ajustes e o que há para desfazer continuam.

## O menu com duas páginas (0.7)

Em 2026-12-31, a pessoa pediu para tirar do menu as páginas dos jogos e deixar só o Modo Monstro, com um modificador de voz
embaixo. Saíram a meta de FPS, a medição e o ampliador, que só existiam nelas, e com eles o PresentMon e o Magpie. O modo leve
continua: o Modo Monstro liga, o vigia repõe e o mesmo botão desfaz. Sem a medição para dizer quando descer um nível, um PC
muito abaixo do que o jogo pede já começa no mais leve que o jogo tem.

O desenho do modificador está em [modificador de voz](modificador-de-voz.md).
