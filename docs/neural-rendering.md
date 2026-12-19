# Neural Rendering (AMD) — estado e plano

Desligado por padrão. `CLANCY_NR=1` liga a sonda e o handshake;
`CLANCY_NR_SCALE=50|75|100` (padrão 75) é a escala do modelo que o passe
vai usar. O passe ainda não está ligado: a imagem não muda.

## Correção de premissa (18/12/2026)

Três runtimes dividem o nome DLSSNR-AMD, e só um tem ABI pública:

- **lmxxf / Mochizuki C ABI** (`LmxxfNrGetApi`, ABI 1, negociação por
  `struct_size`; lmxxf MIT, host OpenNR GPL-3.0): é contra ela que a
  Mixed fala. Pacote: `nr\MochizukiNrRuntime.dll` (ou
  `LmxxfNrRuntime.dll`) + `nr\dlssnr-amd\dlssnr.bin` /
  `dlssnr-small.bin` + shaders do pacote.
- **Daniel 0.9.0** (o instalado no PC do Fernando, via AMDNR
  0.3.5.8.32): proprietário, sem ABI publicada, licença proíbe embutir
  em outro launcher. Nunca chamado daqui; o caminho legítimo é rodar o
  AMDNR/NeuralHub por fora.
- **AMDNR 0.3.5.8.32**: C-ABI própria citada nas releases, fonte ainda
  não publicada (prometida pra v0.3.6). Sem header, compatibilidade não
  se assume.

A fatia 1 sondava `nr\dlssnr_amd.dll`, arquivo que não existe em nenhum
runtime. Corrigido.

## O que existe hoje (fatia 2)

- Sonda do layout real do pacote e log honesto de cada estado.
- Handshake: carrega a DLL só com `CLANCY_NR=1`, resolve
  `LmxxfNrGetApi`, pede ABI 1 no tamanho legado documentado (136) e só
  aceita status 0. Recusa = NR desligado, imagem intacta. A tabela de
  funções ainda não é usada: as duas variantes publicadas do header
  divergiram depois do prefixo legado.
- Modelo: é da NVIDIA. Nunca redistribuído, nunca baixado. O usuário
  extrai da própria `nvngx_dlssnr.dll` (310.8.0 ou 310.9.16).

## Bloqueio do passe ativo, com evidência

O runtime foi desenhado pra rodar **antes do upscaler**, escrevendo num
`private_output` que o SR consome, com a command list cortada em duas
metades e fences entre D3D12 e o device Vulkan próprio. O plano antigo
(dispatch pós-upscaler, antes do FG) diverge desse desenho. Antes de
codar o passe é preciso decidir onde a lista da Mixed corta com
segurança e fixar qual variante de header (lmxxf upstream × OpenNR)
casa com o pacote que o Fernando montar. Guias depth/motion já existem
via Ray Reconstruction (`dlssd.rs`); depth é opcional na ABI.

## Critério de ficar

Ligado só se, medido no PC do Fernando (RX 9070 XT, 1440p), o custo a
75% ficar dentro do orçamento combinado e a imagem for preferida lado a
lado. NR não é lossless: é decisão visual dele.
