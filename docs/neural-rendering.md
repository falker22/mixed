# Neural Rendering (AMD) — passe aberto ativo

Desligado por padrão, sem custo desligado. `MIXED_NR=1` (ou o interruptor
no launcher) liga o passe; `MIXED_NR_SCALE=50|75|100` (padrão 75) é a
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

Ao lado do launcher (ou em `MIXED_NR_PATH`):

```
nr\MochizukiNrRuntime.dll        (ou LmxxfNrRuntime.dll)
nr\dlssnr-amd\dlssnr.bin         (ou dlssnr-small.bin)
nr\dlssnr-amd\...                (shaders do pacote)
```

O modelo é da NVIDIA: nunca redistribuído, nunca baixado pela Mixed. O
jogador extrai da própria `nvngx_dlssnr.dll` (310.8.0 ou 310.9.16).

**Preparador no launcher** (Avançado, seção NR; `nrpkg.rs`): estado por
peça (runtime ok/falta, shaders ok/falta com contagem, modelo ok/falta),
a pasta `nr\dlssnr-amd\shaders\` é criada ao abrir a seção (build 27),
botão primário **Baixar runtime NR (página oficial)** que cria a pasta e
abre a página oficial do OpenNR Installer, botão **Importar sua
nvngx_dlssnr.dll**, botão **Abrir pasta nr\dlssnr-amd** (cria antes de
abrir) e **Criar/reparar pasta nr**, que puxa peças soltas já ao lado do
launcher (DLL, `.pak`, modelo extraído, pasta `dlssnr-amd` solta) sem
sobrescrever nada e deixa `nr\README-NR.txt` com links oficiais,
licenças e passos. **Sem download
direto, declarado na tela**: as releases oficiais do
mochizuki0323/DLSSNR-AMD (MIT) trazem as rotas add-on, sem a DLL de ABI
pública; o lmxxf (MIT) não publica releases no GitHub e o `.pak` dele
carrega pesos; a DLL + shaders são compilados pelo host OpenNR
(GPL-3.0) e instalados pelo OpenNR Installer (MIT; host GPL-3.0) a partir de um dataset
mutável que também carrega pesos e o runtime Daniel — fonte assim não
entra como download pinado da Mixed. Caminho guiado: instalar o runtime
mochizuki pelo OpenNR Installer num jogo qualquer e copiar só
`MochizukiNrRuntime.dll` + `dlssnr-amd\shaders\` para o `nr\` daqui
(nunca o modelo que o instalador baixa); modelo extraído com
`model-tools\dlssnr_extract_model.exe` do pacote Windows oficial do
mochizuki, saída em `nr\dlssnr-amd` (gera `dlssnr.bin` e, da 310.9.16,
`dlssnr-small.bin`). Se uma fonte oficial publicar a DLL ABI + shaders
como asset de release, o download pinado por SHA-256 entra reusando o
padrão de `deps.rs`.

**Importar a DLL do usuário** (botão na seção NR): copia a
`nvngx_dlssnr.dll` do próprio PC para `nr\import\` depois de conferir
nome, PE 64-bit e versão do arquivo (310.8.x ou 310.9.x, lida do
`VS_FIXEDFILEINFO`); outra versão é recusada em palavras, e uma DLL
solta ao lado do launcher é importada pelo Preparar nas mesmas
condições. **A Mixed não extrai o modelo, declarado**: o formato do
contêiner dos pesos dentro da DLL não é documentado para nós, e um
extrator inventado arriscaria um modelo errado/corrompido. A extração
continua da ferramenta oficial (`dlssnr_extract_model.exe`), rodada
pelo usuário com entrada `nr\import\nvngx_dlssnr.dll` e saída
`nr\dlssnr-amd` (passos no `nr\README-NR.txt`); a cópia importada fica
só no PC do usuário — nunca baixada, enviada nem redistribuída.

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
