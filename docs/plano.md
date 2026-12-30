# RodaLeve: plano da primeira versão

**Arquitetura:** `crates/core` (Rust, sem tela, testado no Linux) e `app/` (Tauri 2 + Svelte 5).

- [x] **1. Modo leve e desfazer** — `edit.rs` (XML do GTA e INI da Unreal, preservando codificação e o
      resto do arquivo), `games.rs` (arquivos e níveis de cada jogo), `light.rs` (`apply`, `undo`, `level`).
      Testes: valores exatos por nível; desfazer devolve o arquivo byte a byte; desfazer depois de o jogo
      regravar preserva outros itens; trocar de nível parte do original; UTF-16; arquivo ausente ou
      protegido; falha no meio não perde o original.
- [x] **2. Análise do PC** — `hardware.rs` (memória, processador, placa por DXGI) e `verdict.rs`.
      Testes: PC bom, abaixo do mínimo, vídeo integrado, placa desconhecida.
- [x] **3. Medidor e ampliador** — `download.rs`, `fps.rs` (PresentMon, média e 1% piores) e `upscale.rs`
      (configuração do Magpie). Testes: CSV nas duas versões, CSV vazio, configuração gerada.
- [x] **4. Telas** — PC, jogos, níveis, medição e ampliador. Testes dos fluxos e fotos em 1366x768.
- [x] **5. Instalador** — NSIS, GitHub Actions, README e guia de teste em PC real.

**Atenção na revisão:** pasta Documentos no OneDrive, arquivo somente leitura, jogo aberto, app fechado no
meio da troca, configurações em UTF-16.
