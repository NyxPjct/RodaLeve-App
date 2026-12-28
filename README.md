# RodaLeve

Programa gratuito e de código aberto que tira de um PC fraco tudo o que ele tem para jogar.

- **Modo Monstro**: examina o PC peça por peça, diz o que arrumar primeiro e prepara o Windows e os jogos
  com um clique.
- **Modo leve**: deixa um jogo mais leve que o mínimo do menu dele.
- **Medir agora**: mostra o FPS antes e depois, e se quem segura é a placa de vídeo, o processador ou um
  limite de FPS.

Outro clique desfaz tudo.

| Jogo | O que o RodaLeve faz | Servidores |
|---|---|---|
| FiveM | Muda as configurações do FiveM | Deve valer em todos, ainda não testado |
| GTA V (Legacy) | Muda as configurações do GTA V | GTA V normal |
| Hogwarts Legacy | Muda as configurações do jogo | Deve valer no ArcaneMP, ainda não testado |
| Outros jogos | Amplia uma janela pequena, com o [Magpie](https://github.com/Blinue/Magpie) | |

O GTA V Enhanced ainda não é compatível.

## O que esperar

- A imagem fica mais feia. É daí que vem o ganho.
- Um PC muito abaixo do mínimo do jogo continua sem rodar bem. O RodaLeve avisa antes.
- Um servidor pesado continua pesado.
- O botão **Medir agora** mostra o ganho real no seu PC.

## O que ele muda no seu PC

**Nos jogos:** só os arquivos de configuração na pasta do seu usuário. No Hogwarts Legacy, ele também cria o
`Engine.ini` se não existir. Ele guarda uma cópia antes de mexer, em
`%LOCALAPPDATA%\io.github.rodaleve\jogos\originais`. Não altera os arquivos do jogo nem entra nele
enquanto roda.

**No Windows**, só o que você deixar marcado no Modo Monstro, e só para o seu usuário: plano de energia,
gravação de jogos da Xbox, Modo de Jogo, transparência e programas que abrem sozinhos. Ele não troca
driver, não faz overclock e não desliga antivírus nem serviços.

Antes de desinstalar o RodaLeve, clique em **Voltar tudo ao que era**, no Modo Monstro.

O medidor é o [PresentMon](https://github.com/GameTechDev/PresentMon), da Intel. Ele precisa da permissão
de administrador do Windows. O PresentMon e o Magpie são baixados das páginas oficiais, em versão fixa e
conferida.

## Como testar

Siga o [guia de teste](docs/teste.md).

## Para desenvolver

Precisa de Rust e Node.js.

```bash
cargo test -p rodaleve-core
```

```bash
cd app && npm ci && npm test
```

O instalador do Windows sai com este comando, dentro de `app`:

```bash
npx tauri build
```

Licença: [GPL-3.0 ou posterior](LICENSE).
