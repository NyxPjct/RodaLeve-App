# RodaLeve

Programa gratuito e de código aberto que tira de um PC fraco tudo o que ele tem para jogar. Para Windows 10 e 11.

**[Baixar o RodaLeve](https://github.com/NyxPjct/RodaLeve-App/releases/latest/download/RodaLeve-instalador.exe)**, ou veja
[todas as versões](https://github.com/NyxPjct/RodaLeve-App/releases). O Windows pode avisar que não conhece o programa,
porque ele não tem assinatura paga: clique em **Mais informações** e em **Executar assim mesmo**. Depois disso, ele se
atualiza por dentro.

- **Modo Monstro**: examina o PC peça por peça, diz o que arrumar primeiro e prepara o Windows e os jogos
  com um clique.
- **Vigia dos jogos**: percebe que um jogo abriu, qualquer um, e segura os programas que gastam por trás. Quando
  você sai do jogo, tudo volta ao normal.
- **Supernova 5000 e Kaibam 777**: a placa de vídeo e o processador virtuais do RodaLeve. São uma camada em cima
  das peças de verdade: tiram o máximo delas para o jogo, e não criam força nova.
- **Leve de verdade**: com o jogo aberto, a janela do RodaLeve sai da memória sozinha. Só o vigia continua.
- **Modo leve automático**: deixa o jogo mais leve antes de ele abrir e coloca de volta se o jogo trocar.
- **Meta de FPS**: você escolhe quantos quadros por segundo quer e mede. O RodaLeve vê se quem segura é a placa de
  vídeo, o processador ou um limite de FPS, escolhe o próximo ajuste e coloca quando o jogo fecha.
- **Atualização por dentro**: avisa quando sai versão nova e instala com um clique.

Outro clique desfaz tudo.

| Jogo | O que o RodaLeve faz | Servidores |
|---|---|---|
| FiveM | Muda as configurações do FiveM | Deve valer em todos, ainda não testado |
| GTA V (Legacy) | Muda as configurações do GTA V | GTA V normal |
| ArcaneMP | Muda as configurações do ArcaneMP, que são separadas das do Hogwarts Legacy | Deve valer em todos, ainda não testado |
| Hogwarts Legacy | Muda as configurações do jogo | Jogo normal |
| Jogos feitos na Unreal | Muda as mesmas opções do menu do jogo, depois que ele abriu uma vez | Deve valer em todos, ainda não testado |
| Qualquer jogo | O vigia segura o que gasta por trás. O [Magpie](https://github.com/Blinue/Magpie) amplia uma janela pequena | Vale em todos |

O GTA V Enhanced ainda não é compatível.

## O que esperar

- A Supernova 5000 não vira uma placa mais cara. Quem desenha o jogo continua sendo a placa do seu PC.
- A imagem fica mais feia. É daí que vem o ganho.
- Um PC muito abaixo do mínimo do jogo continua sem rodar bem. O RodaLeve avisa antes.
- Um servidor pesado continua pesado.
- A meta é um alvo, não uma promessa. Quando não há mais o que cortar, o RodaLeve diz isso e qual peça segura.
- O botão **Medir agora** mostra o ganho real no seu PC.
- Ele ainda foi pouco testado em PCs de verdade. [Conte como foi no seu](https://github.com/NyxPjct/RodaLeve-App/issues/new/choose).

## O que ele muda no seu PC

**Nos jogos:** só os arquivos de configuração na pasta do seu usuário. No Hogwarts Legacy e no ArcaneMP, ele
também cria o `Engine.ini` se não existir. No ArcaneMP, muda também a segunda cópia que o jogo guarda dos ajustes. Ele guarda uma cópia antes de mexer, em
`%LOCALAPPDATA%\io.github.rodaleve\jogos\originais`. Não altera os arquivos do jogo nem entra nele
enquanto roda.

**No Windows**, só o que você deixar marcado no Modo Monstro, e só para o seu usuário: gravação de jogos da
Xbox, Modo de Jogo, transparência, programas que abrem sozinhos e o próprio
RodaLeve abrindo com o Windows, para o vigia funcionar. Ele não troca driver, não faz overclock e não desliga
antivírus nem serviços. Em PC com duas placas de vídeo, pede ao Windows para abrir cada jogo na mais forte.

**Nos programas abertos**, só enquanto o jogo está na frente: navegador, torrent, Office e outros que sabidamente gastam
por trás esperam a vez, em poucos núcleos do processador. Com a memória quase cheia, sai dela o que eles não estão
usando. Nada é fechado nem parado, e um segundo programa pequeno solta tudo se o RodaLeve cair. Ele não toca no jogo, no
Windows, no antivírus, no antitrapaça, no programa da placa de vídeo nem em programa que não conhece. Você escolhe o que
fazer com cada um.

**No exame**, ele lê os erros que o Windows anotou e as quedas que os jogos da Unreal gravaram nos últimos 7 dias. De cada
queda, só usa o motivo, a duração, a placa e a memória livre. Isso só sai do PC se você copiar o relatório e mandar para
alguém.

Para desfazer, clique em **Voltar tudo ao que era**, no Modo Monstro. O desinstalador também oferece isso.

O medidor é o [PresentMon](https://github.com/GameTechDev/PresentMon), da Intel. Ele precisa da permissão
de administrador do Windows. O PresentMon e o Magpie são baixados das páginas oficiais, em versão fixa e
conferida.

**Na internet**, ele só fala com o GitHub: para ver se há versão nova quando abre e para baixar o que você pedir. Não
envia dados seus nem do seu PC. Os detalhes estão na [política de segurança](.github/SECURITY.md).

## Como testar

Siga o [guia de teste](docs/teste.md). O que mudou em cada versão está nas [novidades](CHANGELOG.md).

## Para desenvolver

O [guia de quem quer ajudar](.github/CONTRIBUTING.md) diz como testar, mudar o código e lançar uma versão. O instalador do
Windows sai com este comando, dentro de `app`:

```bash
npx tauri build
```

Fora do GitHub Actions, defina `GITHUB_REPOSITORY=NyxPjct/RodaLeve-App` antes de montar, para o programa saber onde
procurar versão nova.

Licença: [GPL-3.0 ou posterior](LICENSE).
