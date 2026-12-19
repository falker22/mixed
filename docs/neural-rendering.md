# Neural Rendering (AMD) — passe aberto ativo

Desligado por padrão, sem custo desligado. `CLANCY_NR=1` (ou o interruptor
no launcher) liga o passe; `CLANCY_NR_SCALE=50|75|100` (padrão 75) é a
escala do modelo. O passe roda **antes do upscaler**, como o runtime
aberto foi desenhado.

**Dentro do jogo (menu Home/F10, aba de upscaling):** "Neural Rendering
(AMD, runtime aberto)" liga/desliga ao vivo e "Escala do modelo"
troca 50/75/100, os dois do próximo dispatch, sem reiniciar e sem
sessão nova. O launcher manda no estado inicial de cada abertura; o
menu manda durante a sessão. Sem o pacote `nr\`, a linha mostra
indisponível com o motivo e a imagem não muda; pacote colocado com o
jogo aberto só entra na próxima abertura (a sonda é lembrada). Sessão
que falhou ao subir pode ser tentada de novo desligando e ligando.

## Os três runtimes (correção de premissa, 18/12/2026)

- **lmxxf / Mochizuki C ABI** (`LmxxfNrGetApi`, ABI 1, negociação por
  `struct_size`; lmxxf MIT, mochizuki0323/DLSSNR-AMD MIT, host OpenNR
  GPL-3.0): é contra ela que a Mixed fala, e é ela que roda.
- **Daniel 0.9.0** (o instalado no PC do Fernando, via AMDNR
  0.3.5.8.32): proprietário, sem ABI publicada, licença proíbe embutir
  em outro launcher. Nunca chamado daqui. Uma build anterior já tinha
  sonda e handshake, mas nenhum passe — por isso ele não era usável.
- **AMDNR 0.3.5.8.32**: C-ABI própria citada nas releases, fonte ainda
  não publicada. Sem header, compatibilidade não se assume.

## Como o passe entra

No dispatch do FSR, a lista do título é cortada em duas partes
(`crates/clancy-gpu/src/list.rs`, mesmo mecanismo dos cortes por espera):

1. Parte produtora: `PrepareFrame` + `RecordInputs` com cor, motion
   vectors e depth (depth só no mochizuki; o lmxxf recebe o FrameInfo
   até os campos de depth, como o header manda).
2. A fila submete a produtora, chama `EnqueueHip` na fila gráfica do
   host e só então submete a consumidora (`crates/clancy-gpu/src/queue.rs`).
3. Parte consumidora: `RecordOutputs` + dispatch do FSR lendo o
   `private_output` do job como cor. `Retire` depois da submissão da
   consumidora.

Qualquer recusa — sem pacote, sem modelo, ABI diferente, chamada
recusada — mantém a cor normal e anota o porquê no log. Sessão que não
sobe desliga o NR no processo. Falha de enqueue usa o fallback de saída
zerada do runtime (`ZERO_OUTPUT_FALLBACK`).

## O pacote opcional `nr\`

Ao lado do launcher (ou em `CLANCY_NR_PATH`):

```
nr\MochizukiNrRuntime.dll        (ou LmxxfNrRuntime.dll)
nr\dlssnr-amd\dlssnr.bin         (ou dlssnr-small.bin)
nr\dlssnr-amd\...                (shaders do pacote)
```

O modelo é da NVIDIA: nunca redistribuído, nunca baixado pela Mixed. O
jogador extrai da própria `nvngx_dlssnr.dll` (310.8.0 ou 310.9.16).

## Como testar

1. Montar o pacote acima, ligar o interruptor no launcher (escala 75).
2. Log esperado: `neural rendering: package ready`, depois
   `session ready; the pass runs before the upscaler` e
   `first frame prepared`. Recusa aparece como
   `PrepareFrame refused (...)` ou `off for this process`, com a imagem
   normal.
3. A/B no mesmo ponto, sem limite de FPS: screenshot com NR desligado e
   ligado (75, depois 50 e 100) e frame time médio + 1% low de cada um,
   com o `play.log` guardado.

## Critério de ficar

Ligado só se, medido no PC do Fernando (RX 9070 XT, 1440p), o custo a
75% ficar dentro do orçamento combinado e a imagem for preferida lado a
lado. NR não é lossless: é decisão visual dele. Compilação do motor é
prova do Actions; comportamento, do PC dele.
