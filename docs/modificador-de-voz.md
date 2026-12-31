# Modificador de voz: desenho

Pedido em 2026-12-31: mudar a voz em jogos que usam microfone.

## O caminho do som

Microfone de verdade → este programa → **CABLE Input** → **CABLE Output**, que o jogo vê como um microfone.

- Um programa comum não consegue criar um microfone no Windows: isso é trabalho de driver, e o Windows só aceita driver
  assinado. Por isso o microfone é o VB-CABLE, da VB-Audio, grátis e com a assinatura da Microsoft. Ele não vai dentro deste
  programa: é baixado do site da VB-Audio, em versão fixa e conferida, e instalado pelo instalador dela. A tela diz de quem é,
  onde fica a página e que ele vive de doações.
- Nada entra no jogo. Para ele, é um microfone como outro qualquer.

## O microfone tem que voltar

O pior defeito possível é a pessoa ficar sem microfone. As regras:

- Ligar troca o microfone principal do Windows pelo virtual e anota o que era antes de trocar.
- Desligar, sair, desligar o PC, instalar outra versão ou desinstalar devolve o de antes.
- Se o programa cair, o segundo programa, o mesmo que solta o que o vigia segura, devolve.
- Se a pessoa escolher outro microfone no Windows, a escolha dela fica.
- O instalador do VB-CABLE troca sozinho as caixas de som e o microfone principais. O programa anota quais eram e devolve.
- Com o modificador ligado, o programa abre com o Windows: sem ele, os jogos ouviriam um microfone vazio.

## Leve

- O microfone de verdade só abre quando algum programa está ouvindo o virtual, e fecha um minuto depois de ninguém ouvir.
- A conta toda é feita em pedaços de 10 milésimos de segundo, sem placa de vídeo.
- O atraso da conta é de 40 milésimos. Com o do Windows, fica abaixo de um décimo de segundo.
- Dois aparelhos nunca têm o relógio igual. O programa estica ou encolhe o som em até 2% para um acompanhar o outro sem
  estalo.

## As vozes

O tom e a garganta mudam separados. Só o tom deixaria uma voz grossa parecendo gravação lenta. Robô deixa a fala em um tom
só, Rádio corta os graves e os agudos, Caverna soma um eco e Monstro acrescenta um rosnado.

Não há voz de pessoa conhecida nem cópia da voz de alguém: serve para brincar, e não para se passar por outra pessoa.
