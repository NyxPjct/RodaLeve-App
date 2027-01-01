# Como as vozes funcionam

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
- Se o programa cair, um segundo programa, pequeno, devolve.
- Se a pessoa escolher outro microfone no Windows, a escolha dela fica.
- O instalador do VB-CABLE troca sozinho as caixas de som e o microfone principais. O programa anota quais eram e devolve.
- Com o modificador ligado, o programa abre com o Windows: sem ele, os jogos ouviriam um microfone vazio.

## Leve

- O microfone de verdade só abre quando algum programa está ouvindo o virtual, e fecha um minuto depois de ninguém ouvir.
- A conta toda é feita em pedaços de 10 milésimos de segundo, sem placa de vídeo.
- O atraso da conta é de 50 milésimos: 40 para achar o tom da voz e 10 para limpar o barulho. O do Windows vem por cima e
  muda de um PC para outro.
- Dois aparelhos nunca têm o relógio igual. O programa estica ou encolhe o som em até 2% para um acompanhar o outro sem
  estalo.

## As vozes

Cada voz é uma receita em `crates/core/src/voice/cast.rs`, com números que `sound.rs` explica. A cor e a boca dela ficam
em `app/src/cast.ts`, e o nome, em português e em inglês, em `app/src/words`.

- **O tom e a garganta mudam separados.** Só o tom deixaria uma voz grossa parecendo gravação lenta.
- **Voz de alguém tem um tom de chegada, e não uma distância.** O programa aprende em que tom a pessoa costuma falar e leva
  até lá. Assim, Masculina sexy chega ao mesmo lugar para uma voz grossa e para uma fina.
- **O resto são camadas**: rosnado, ar, uma segunda voz mais grossa ou mais fina, um tom só, eco, sala, rádio, tremor.
- **Trocar de voz não estala**: a de antes some aos poucos por baixo da nova.
- **O volume sai parecido em todas**, para ninguém tomar susto.

Quem cria uma voz mexe nessa mesma receita, pelos controles de `app/src/maker.ts`.

Não há voz de pessoa conhecida nem cópia da voz de alguém: serve para brincar, e não para se passar por outra pessoa.
