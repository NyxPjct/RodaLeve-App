# Guia de teste em um PC real

O RodaLeve foi testado sem os jogos e sem o PC de ninguém. Este teste mostra se ele funciona no seu.

## Preparar

1. Instale o RodaLeve. O Windows pode avisar que não conhece o programa, porque ele não tem assinatura
   paga. Clique em **Mais informações** e em **Executar assim mesmo**.
2. Abra o jogo uma vez, entre no mapa e feche.

## Testar um jogo

1. Abra o jogo e pare em um lugar movimentado.
2. No RodaLeve, clique em **Medir agora**, responda **Sim** e volte para o jogo em até 15 segundos.
   Fique nele por mais 30.
3. Feche o jogo e clique em **Instalar modo leve**.
4. Abra o jogo, volte ao mesmo lugar e meça de novo.
5. Feche o jogo, clique em **Desfazer tudo** e confira se os gráficos voltaram.

## Testar a meta de FPS

1. Com o modo leve instalado, escolha a meta na página do jogo.
2. Abra o jogo, pare em um lugar pesado e meça.
3. Leia o que a Supernova 5000 vai mudar e feche o jogo. Em alguns segundos, a tela diz que entrou.
4. Abra o jogo, volte ao mesmo lugar e meça de novo. Repita até ela dizer que bateu a meta ou que não há mais o que
   cortar.

## Testar o Modo Monstro

1. Abra o RodaLeve e espere o exame. Confira se as peças estão certas.
2. Meça o jogo antes, como acima, com o modo leve desfeito.
3. Feche o jogo, veja o que está marcado e clique em **Ligar Modo Monstro**.
4. Meça de novo. A tela diz quem está segurando o FPS.
5. Clique em **Voltar tudo ao que era** e confira a aba Inicializar do Gerenciador
   de Tarefas.

## Testar o vigia

1. Com o Modo Monstro ligado, deixe a janela do RodaLeve aberta. Abra também o navegador, com algumas abas.
2. Abra o jogo. Dez segundos depois, a janela do RodaLeve fecha sozinha. O ícone continua perto do relógio.
3. Jogue uns minutos, volte ao Windows com Alt+Tab e confira se o navegador funciona.
4. Feche o jogo e abra o RodaLeve pelo ícone. A **Última partida** diz o que foi segurado.
5. Com o jogo na frente, feche o RodaLeve à força no Gerenciador de Tarefas. O navegador tem que voltar sozinho.
6. Se algum programa fez falta, abra **Escolher o que fazer com cada programa** e marque **Deixar em paz**.

## Testar no ArcaneMP

1. Abra o ArcaneMP, entre em um servidor e feche. Assim ele cria os ajustes dele.
2. No RodaLeve, abra a página **ArcaneMP** e veja se o modo leve está instalado. Se não estiver, instale.
3. Nos ajustes do ArcaneMP, deixe o detalhe da multidão no mínimo e a geração de quadros desligada.
4. Jogue em um lugar com gente. Depois, a **Última partida** tem que dizer ArcaneMP.

## Testar a atualização

1. Quando sair versão nova, o canto de baixo, à esquerda, mostra **Versão X pronta**.
2. Feche os jogos e clique em **Atualizar agora**. O RodaLeve fecha, instala e abre de novo sozinho.
3. Confira se o número da versão mudou e se o Modo Monstro continua ligado.

## Se o jogo fechar, a tela apagar ou um aparelho desconectar

1. Abra o RodaLeve e clique em **Examinar de novo**. Leia **Quedas do jogo**, se aparecer, e **Erros anotados pelo Windows**.
2. Clique em **Copiar relatório** e guarde o texto.
3. Clique em **Voltar tudo ao que era**, saia do RodaLeve pelo ícone perto do relógio, reinicie o PC e jogue o mesmo
   tempo sem ele. Se acontecer de novo, a causa não é o RodaLeve: comece pela temperatura, pela fonte e pelo driver.

## O que anotar

- Se o vigia reconheceu o jogo e o que ele segurou.
- O que a Supernova 5000 e o Kaibam 777 mostram: quantos núcleos, quantos pontos da tela e o ganho medido.
- Em notebook com duas placas, se na segunda vez o jogo abriu na mais forte.
- O que o exame errou sobre as peças.
- Placa de vídeo, processador e memória.
- Quadros por segundo antes e depois, na média e nos piores momentos.
- Se a meta foi batida e em qual nível.
- Se o modo leve continuou valendo dentro de um servidor do FiveM ou do ArcaneMP.
- No Hogwarts Legacy, se o menu de gráficos mostra o FSR ligado.
- Qualquer mensagem de erro. O diário fica em `%LOCALAPPDATA%\io.github.rodaleve\rodaleve.log`.
