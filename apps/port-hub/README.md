# Port Hub

Uma janela só para os ports de PC feitos sobre o larp: **VODKA**, **Whiskey**, **Sherex AMD**, **San AMD-Enhanced**, **Clancy**, **AURA** (AMD e NVIDIA GTX 16) e qualquer outro que você adicionar pela pasta.

O Port Hub não traz nada do jogo, de nenhum port nem da NVIDIA. Ele baixa cada port da página oficial no GitHub e confere o SHA-256 publicado. Os arquivos da NVIDIA ele não baixa: só confere a assinatura de um arquivo que você já tem.

## Páginas

| Página | O que faz |
|---|---|
| **Ports** | Procura ports já instalados (Área de Trabalho, Downloads, Documentos, `C:\Games`) e adiciona um port pela pasta. Mostra a versão mais nova de cada port e instala numa pasta nova e vazia (as atualizações ficam com o launcher de cada port). Também instala o AMDNR com `Dxgi = false` e **confere o `Dxgi` toda vez que abre um port**. |
| **Renderização neural** | Mostra o AMDNR de cada port, encontra o NeuralHub e baixa o instalador oficial dele (só com o SHA-256 publicado). Confere o `nvngx_dlssnr.dll` que você escolher: precisa da assinatura digital válida da NVIDIA e da versão 310.8 ou mais nova. Tem links opcionais para o DLSS, o Ray Reconstruction e a geração de quadros no TechPowerUp. |
| **Saves** | Faz backup de cada save e copia o progresso de um port para outro. Também tem o **Unificar saves**: o save mudado por último vai para os outros ports do mesmo formato, sempre com backup antes. O larp 1.3 e o AURA usam o formato `saves`; VODKA, forks e Clancy usam `storage`. |
| **Desempenho** | **Qual port usar neste PC:** pela placa de vídeo e pelo que os logs mediram. Mostra a última vez que cada port rodou: placa vista pelo jogo, FPS médio, 10% piores e travadas. Avisa quando o jogo viu uma placa NVIDIA num PC AMD (o disfarce do AMDNR). |
| **PC** | Confere o arquivo de paginação e mostra os programas pesados abertos (navegador, OBS). |

## Onde ficam as coisas

- `porthub.ini`, ao lado do `PortHub.exe`: as pastas dos ports.
- `PortHub-dados\backups`: os backups de saves.
- `PortHub-dados\downloads`: o instalador do NeuralHub.

## Por que o `Dxgi = false`

Com `Dxgi = true`, o AMDNR (OptiScaler) faz o jogo achar que a placa é uma NVIDIA. Aí a VODKA e os forks usam os caminhos de NVIDIA, e os shaders substitutos deles travam a placa AMD (erro `0x887A0005`/`0x887A0006`). Isso foi visto numa RX 9070 XT em dezembro de 2026. Com `Dxgi = false`, a renderização neural continua funcionando.

Licença: GPL-3.0-ou-posterior. Partes vêm do launcher do Clancy: o AMDNR, o leitor de INI, o seletor de pasta e o download com conferência.
