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
- **Nunca toca**: Windows, antivírus, antitrapaça, programa da placa de vídeo, o próprio jogo e quem o abriu.
- **Alt+Tab** solta tudo na hora, menos a prioridade do jogo.
- **Se o RodaLeve cair**, o registro gravado antes de cada mudança diz o que soltar quando ele abrir de novo.
- **Se um programa recusar**, ele não insiste.

## O modo leve automático

O jogo lê os ajustes só quando abre e grava os dele quando fecha. Por isso o modo leve entra com o jogo fechado, e não no
momento em que ele abre: quando o RodaLeve abre, quando um jogo fecha e a cada 30 segundos sem jogo. Desfazer em um jogo
desliga o automático só nele.
