# Guia de teste em um PC real

O Smoth RunVoice foi testado sem os jogos e sem o PC de ninguém. Este teste mostra se ele funciona no seu.

## Preparar

1. Instale o Smoth RunVoice. O Windows pode avisar que não conhece o programa, porque ele não tem assinatura
   paga. Clique em **Mais informações** e em **Executar assim mesmo**.
2. Abra o jogo uma vez, entre no mapa e feche.

## Testar o Modo Monstro

1. Abra o Smoth RunVoice e espere o exame. Confira se as peças estão certas.
2. Abra o jogo, pare em um lugar movimentado e olhe quantos quadros por segundo ele faz, no contador do próprio jogo ou da
   loja.
3. Feche o jogo, veja o que está marcado e clique em **Ligar Modo Monstro**.
4. Abra o jogo, volte ao mesmo lugar e olhe de novo.
5. Clique em **Voltar tudo ao que era** e confira a aba Inicializar do Gerenciador
   de Tarefas.

## Testar o vigia

1. Com o Modo Monstro ligado, deixe a janela do Smoth RunVoice aberta. Abra também o navegador, com algumas abas.
2. Abra o jogo. Dez segundos depois, a janela do Smoth RunVoice fecha sozinha. O ícone continua perto do relógio.
3. Jogue uns minutos, volte ao Windows com Alt+Tab e confira se o navegador funciona.
4. Feche o jogo e abra o Smoth RunVoice pelo ícone. A **Última partida** diz o que foi segurado.
5. Com o jogo na frente, feche o Smoth RunVoice à força no Gerenciador de Tarefas. O navegador tem que voltar sozinho.
6. Se algum programa fez falta, abra **Escolher o que fazer com cada programa** e marque **Deixar em paz**.

## Testar no ArcaneMP

1. Abra o ArcaneMP, entre em um servidor e feche. Assim ele cria os ajustes dele.
2. No Modo Monstro, veja se **Modo leve no ArcaneMP** está marcado como feito. Se não estiver, marque e ligue.
3. Nos ajustes do ArcaneMP, deixe o detalhe da multidão no mínimo e a geração de quadros desligada.
4. Jogue em um lugar com gente. Depois, a **Última partida** tem que dizer ArcaneMP.

## Testar o modificador de voz

1. Em **Modificador de voz**, ponha o fone, clique em **Ouvir a minha voz** e fale. Troque de voz enquanto fala.
2. Clique em **Instalar microfone virtual** e responda **Sim**. Se o aviso continuar, reinicie o PC.
3. Clique em **Ligar modificador** e abra o Discord. No teste de microfone dele, a sua voz tem que sair mudada.
4. Abra um jogo com microfone e peça para alguém ouvir. A tela do programa mostra **No ar**.
5. Desligue o modificador. O teste do Discord tem que voltar à sua voz de verdade.
6. Ligue de novo, reinicie o PC e confira se o microfone continua funcionando.

## Testar a atualização

1. Quando sair versão nova, o canto de baixo, à esquerda, mostra **Versão X pronta**.
2. Feche os jogos e clique em **Atualizar agora**. O Smoth RunVoice fecha, instala e abre de novo sozinho.
3. Confira se o número da versão mudou e se o Modo Monstro continua ligado.

## Se o jogo fechar, a tela apagar ou um aparelho desconectar

1. Abra o Smoth RunVoice e clique em **Examinar de novo**. Leia **Quedas do jogo**, se aparecer, e **Erros anotados pelo Windows**.
2. Clique em **Copiar relatório** e guarde o texto.
3. Clique em **Voltar tudo ao que era**, saia do Smoth RunVoice pelo ícone perto do relógio, reinicie o PC e jogue o mesmo
   tempo sem ele. Se acontecer de novo, a causa não é o Smoth RunVoice: comece pela temperatura, pela fonte e pelo driver.

## O que anotar

- Se o vigia reconheceu o jogo e o que ele segurou.
- O que a Supernova 5000 e o Kaibam 777 mostram: quantos núcleos e quantos pontos da tela.
- Em notebook com duas placas, se na segunda vez o jogo abriu na mais forte.
- O que o exame errou sobre as peças.
- Placa de vídeo, processador e memória.
- Quadros por segundo antes e depois, na média e nos piores momentos.
- Qual voz você usou, em qual jogo, e o que os outros ouviram.
- Se o modo leve continuou valendo dentro de um servidor do FiveM ou do ArcaneMP.
- No Hogwarts Legacy, se o menu de gráficos mostra o FSR ligado.
- Qualquer mensagem de erro. O diário fica em `%LOCALAPPDATA%\io.github.rodaleve\rodaleve.log`.
