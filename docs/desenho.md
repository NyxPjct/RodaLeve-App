# RodaLeve: desenho da primeira versão

Aprovado na conversa em 2026-12-28. "RodaLeve" é um nome provisório.

## Para que serve

Quem tem um PC fraco instala um "modo leve" dentro do jogo com um clique. Ele fica no jogo e deve
continuar valendo nos servidores do FiveM e do ArcaneMP. Grátis e de código aberto.

## O que faz

1. Analisa o PC e diz o que esperar de cada jogo.
2. Instala o modo leve, em três níveis, com gráficos abaixo do que o menu do jogo oferece.
3. Roda em resolução menor e amplia a imagem: por dentro do jogo no GTA V, FiveM e Hogwarts Legacy;
   por fora, com o Magpie, nos outros.
4. Mede os quadros por segundo antes e depois.
5. Desfaz tudo com um clique.

## O que não faz

- Não promete "qualquer jogo liso em qualquer PC".
- Não altera arquivos do jogo, não entra no processo dele e não contorna anti-cheat.
- Não mexe em jogo aberto, porque ele regrava as configurações ao fechar.

## Abordagens

| Abordagem | Por que sim ou não |
|---|---|
| Mod de arquivos do jogo | O ArcaneMP recusa mods postos à mão desde a versão 1.18, e o Pure Mode do FiveM bloqueia arquivos modificados. |
| DLL dentro do jogo | Pode ser barrada por anti-cheat e dar punição. |
| **Configurações do próprio jogo** (escolhida) | São arquivos do usuário, que o jogo já lê e grava. |

## Onde ficam as configurações

| Jogo | Arquivos | Fonte |
|---|---|---|
| GTA V (Legacy) | `Documentos\Rockstar Games\GTA V\settings.xml` | guias da comunidade |
| FiveM | `%APPDATA%\CitizenFX\gta5_settings.xml` | código do FiveM, `VidBehavior.cpp` |
| Hogwarts Legacy | `%LOCALAPPDATA%\Hogwarts Legacy\Saved\Config\WindowsNoEditor\{GameUserSettings,Engine}.ini` | guias da comunidade |
| ArcaneMP | Os mesmos arquivos em `%LOCALAPPDATA%\Hogwarts Legacy\ArcaneMP\Saved`, e `SaveGames\<conta>\SavedUserOptions.sav` | linha de comando do jogo em registros de queda publicados |

## Regras

- **Desfazer é sagrado.** Antes de mudar, guarda uma cópia do arquivo e o valor antigo de cada item. Se o
  arquivo não mudou desde então, volta a cópia exata. Se mudou, volta só os itens do modo leve e
  preserva o resto, como volume e legendas.
- Trocar de nível parte sempre do original, e uma troca interrompida ainda pode ser desfeita.
- O original nunca é jogado fora sem ter voltado para o jogo.
- Nenhum nível deixa mais pesado um item que a pessoa já tinha aliviado.
- Nos arquivos `GameUserSettings.ini`, só muda itens que já existem.
- Downloads (Magpie e PresentMon) têm versão fixa e conferência SHA-256.

## O que ainda não foi provado

- O ganho real em cada jogo.
- No ArcaneMP, se a cópia dos ajustes no `.sav` vale mais que o `.ini`. Uma fonte só diz isso, então o modo leve muda as duas.
- O nome `AMD_FSR2_Performance`. Só `AMD_FSR2_Quality` e `DLSS_Performance` apareceram em arquivos reais.
- A tabela do `SamplingMode` do GTA V vem de uma só fonte (fivelaunch.help).
