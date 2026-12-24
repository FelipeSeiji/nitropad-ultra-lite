# NitroPad Ultra Lite · otimização local

O executável passou de 77.832 para 73.736 bytes, redução de 5,3%. A nova versão reaproveita o buffer de leitura UTF-8, normaliza quebras de linha no próprio buffer, compacta o índice de linhas e evita atualizar todos os deslocamentos a cada tecla. A detecção com libuchardet é carregada sob demanda.

| Linhas | Medida | Anterior | Atual | Variação |
|---:|---|---:|---:|---:|
| 100 | RAM proporcional (KiB) | 4478,5 | 4308 | -3,8% |
| 100 | Pico RSS (KiB) | 20918 | 19462 | -7,0% |
| 100 | CPU em repouso (ms) | 0 | 0 | — |
| 100 | CPU na edição (ms) | 46,715 | 55,94 | +19,7% |
| 250000 | RAM proporcional (KiB) | 19851,5 | 16034,5 | -19,2% |
| 250000 | Pico RSS (KiB) | 50748 | 31180 | -38,6% |
| 250000 | CPU em repouso (ms) | 0 | 0 | — |
| 250000 | CPU na edição (ms) | 221,465 | 171,16 | -22,7% |

Cada valor é a mediana de duas execuções por versão em Xvfb, na ordem anterior, atual, atual, anterior. Os arquivos UTF-8 usavam acentos e CRLF. Após dois segundos de repouso, foram enviadas 60 teclas no início do documento, uma a cada 75 ms, repetindo a, b, c e Backspace. O arquivo salvo foi conferido integralmente, byte por byte.

A RAM proporcional (PSS) foi coletada após a edição. O pico residente (VmHWM) inclui a abertura e vai até antes de salvar. O tempo de CPU vem de /proc e cobre apenas as threads do editor. As amostras são curtas e sujeitas a variação. O computador estava na tomada. O teste não mede a autonomia da bateria.

Na repetição com 100 linhas e 400 teclas com intervalo de 15 ms, a mediana de CPU caiu de 434,80 para 362,87 ms (16,5%). O sentido da variação mudou em relação à rodada curta. Não há evidência de ganho consistente de CPU em documentos pequenos.
