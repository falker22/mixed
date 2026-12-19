# Neural Rendering (AMD) — estado e plano

Desligado por padrão. `CLANCY_NR=1` liga a sonda; o passe ainda não está
ligado, então a imagem não muda.

## O que existe hoje (fatia 1, plumbing)

- `crates/clancy-gpu/src/nr.rs`: toggle `CLANCY_NR`, sonda do pacote
  opcional `nr\` ao lado do executável (ou `CLANCY_NR_PATH`), log honesto do
  que achou: sem pacote, sem backend, sem modelo, ou pronto.
- Backend esperado: DLSSNR-AMD de mochizuki0323 (MIT), como
  `nr\dlssnr_amd.dll`, pacote separado — nada dele entra neste repo.
- Modelo: é da NVIDIA. Nunca redistribuído, nunca baixado. O usuário extrai
  da própria `nvngx_dlssnr.dll` e coloca o `.bin` em `nr\`.

## Guias já disponíveis na árvore

Ray Reconstruction (`crates/clancy-gpu/src/dlssd.rs`) já reúne depth,
motion vectors e G-buffer por frame, com fallback declarado. O passe NR
consome os mesmos guias; não precisa de captura nova.

## Fatias seguintes

1. **Carregamento**: LoadLibrary do backend, handshake de versão, recusa
   limpa com log se a ABI não bater. A versão do NR instalada no PC do
   Fernando ainda não foi informada — é o primeiro dado antes desta fatia.
2. **Passe**: dispatch neural sobre a cor pós-upscaler, antes do frame
   generation, escalas 50/75/100%, fallback pra imagem sem NR em qualquer
   falha, custo por frame no log.
3. **Launcher**: toggle na página de qualidade, estado do pacote visível,
   medição A/B no mesmo ponto (frame time real separado do FPS com FG).

## Critério de ficar

Ligado só se, medido no PC do Fernando (RX 9070 XT, 1440p), o custo a 75%
ficar dentro do orçamento combinado e a imagem for preferida lado a lado.
NR não é lossless: é decisão visual dele.
