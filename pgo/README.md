# PGO na Mixed — caminho pronto, perfil nenhum inventado

PGO é um ciclo em duas fases com o PC do Fernando no meio: instrumentar
no CI, treinar jogando de verdade, fundir e recompilar. O runner não tem
jogo nem GPU. Perfil gerado sem treino real otimiza os caminhos errados:
não fazer.

## Fase 1 — instrumentar (CI, manual)

Workflow `mixed-build.yml`, input `pgo_mode=instrument` (default `off`;
push continua `off`). Builda só `-p clancy` (genérico + AVX2) com
`RUSTFLAGS=-Cprofile-generate=<abs>`, `--target x86_64-pc-windows-msvc`,
target-dirs separados e feature `pgo-instrument` (flush do perfil antes
do `TerminateProcess` normal, que pula o atexit do LLVM). Artefato
`mixed-pgo-instrument-<variante>` com stamp: commit, variante, rustc.

Nota: o app do GitHub não modifica workflows; a parte do workflow pode
precisar de push do próprio Fernando.

## Fase 2 — treinar (PC do Fernando)

Copiar o `clancy-avx2.exe` instrumentado por cima do `bin\` da instalação
real (backup do original), mantendo `D3D12\`, `fsr\`, `data\` e cache
quente. `LLVM_PROFILE_FILE=<pasta>\pgo-%p.profraw`. Sessões variadas
(cidade dirigindo, a pé, interior, menus), **sem cap de FPS** — com cap o
perfil otimiza esperar — nas settings reais, 2–3 sessões de 10–20 min,
saindo pelo fechamento normal. Devolver os `.profraw` grandes da sessão
(os de probe do launcher são pequenos: descartar).

## Fase 3 — usar (CI, manual)

`pgo_mode=use` com `pgo/raw/*.profraw` + stamp no repo. O CI instala
`llvm-tools-preview` da mesma toolchain, funde com `llvm-profdata merge
--sparse`, mostra o resumo e builda o pacote normal com
`-Cprofile-use` + `-pgo-warn-missing-function`. Stamp divergente
(commit/variante/rustc) falha alto, nunca silencioso. O primeiro ciclo
builda também o AVX2 puro do mesmo commit pra A/B no mesmo lugar.

## Critério

Ganho esperado é só CPU (HLE, tradução, preparing); em cena GPU-bound,
~zero. Fica só se o A/B mesmo-lugar mostrar ganho sem regressão. Perfil
envelhece a cada commit: refrescar por release candidate ou mudança
grande de motor, não por commit. O perfil contém nomes de função do
código aberto; nada do jogo, nada pessoal.
