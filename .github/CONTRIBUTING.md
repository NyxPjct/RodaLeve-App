# Como ajudar o Smoth RunVoice

Não precisa saber programar. O que mais ajuda é testar no seu PC e contar o que aconteceu.

## Contar um problema ou dar uma ideia

Abra uma [issue](https://github.com/NyxPjct/RodaLeve-App/issues/new/choose) e siga o modelo. Antes de colar o diário do programa, veja se ele não tem
o seu nome ou outra coisa que você não quer mostrar: as pastas do Windows costumam ter o nome do usuário.

Problema de segurança não vai em issue. Veja a [política de segurança](SECURITY.md).

## Mudar o código

Precisa de Rust e Node.js. O programa só funciona no Windows, mas quase todos os testes rodam também no Linux.

```bash
cargo test -p rodaleve-core
```

```bash
cd app && npm ci && npm test
```

- `crates/core` tem tudo o que não é tela. `app` tem a janela.
- Escreva um teste que falha antes de consertar um problema.
- Rode `cargo fmt` e `cargo clippy --all-targets -- -D warnings`.
- Os textos do programa são em português simples, sem palavra técnica quando dá para evitar.

## O que não entra

- Entrar no processo do jogo, mudar arquivos do jogo ou contornar antitrapaça.
- Trocar driver, fazer overclock, desligar antivírus ou serviços do Windows.
- Qualquer mudança no PC sem um jeito de desfazer.
- Número de ganho que não foi medido no PC da pessoa.

## Lançar uma versão

1. Mude a versão em `Cargo.toml`. É o único lugar.
2. Escreva o que mudou no topo do `CHANGELOG.md`, com o mesmo número.
3. Junte na `main`. O GitHub testa, monta o instalador e publica. O Smoth RunVoice de cada pessoa avisa sozinho.
