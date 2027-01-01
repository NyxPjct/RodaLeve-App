# Como ajudar o SmoothVoicer

Não precisa saber programar. O que mais ajuda é testar no seu PC e contar o que aconteceu.

## Contar um problema ou dar uma ideia

Abra uma [issue](https://github.com/NyxPjct/SmoothVoicer/issues/new/choose) e siga o modelo. Antes de colar o diário do programa, veja se ele não tem
o seu nome ou outra coisa que você não quer mostrar: as pastas do Windows costumam ter o nome do usuário.

Problema de segurança não vai em issue. Veja a [política de segurança](SECURITY.md).

## Mudar o código

Precisa de Rust e Node.js. O programa só funciona no Windows, mas quase todos os testes rodam também no Linux.

```bash
cargo test -p smoothvoicer-core
```

```bash
cd app && npm ci && npm test
```

- `crates/core` tem tudo o que não é tela. `app` tem a janela.
- Escreva um teste que falha antes de consertar um problema.
- Rode `cargo fmt` e `cargo clippy --all-targets -- -D warnings`.
- Os textos do programa são simples, sem palavra técnica quando dá para evitar. Ficam em `app/src/words`: `pt.ts` em
  português e `en.ts` em inglês. Mude sempre os dois. Um teste acusa frase escrita fora deles.

## O que não entra

- Entrar no processo do jogo, mudar arquivos do jogo ou contornar antitrapaça.
- Copiar a voz de uma pessoa de verdade.
- Mandar a voz de quem usa para a internet.
- Qualquer mudança no PC sem um jeito de desfazer.

## Lançar uma versão

1. Mude a versão em `Cargo.toml`. É o único lugar.
2. Escreva o que mudou no topo do `CHANGELOG.md`, com o mesmo número: em português e, embaixo de `### English`, em inglês.
   O app mostra o texto puro, então não use negrito.
3. Junte na `main`. O GitHub testa, monta o instalador e publica. O SmoothVoicer de cada pessoa avisa sozinho.
