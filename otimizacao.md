# NitroPad Ultra Lite · segunda otimização

O binário Linux x86-64 passou de 73.736 para 69.640 bytes (−5,6%). O histórico armazena o trecho removido e o tamanho do trecho inserido. Ao desfazer ou refazer, recupera o texto diretamente do documento. A edição perto do início de documentos grandes usa até 8 KiB de espaço livre à esquerda para evitar mover todo o texto a cada tecla. A barra de estado usa um buffer local e a conversão de quebras de linha calcula o espaço de saída antes de alocar memória.

## Inserção grande

Em um teste isolado do núcleo de edição, inserir 18.000.000 bytes UTF-8 em um documento vazio com histórico ativo reduziu o pico de RAM de 53.964 para 36.344 KiB (−32,7%). Mediana de duas execuções por versão, medida via wait4, incluindo o texto de entrada. O teste exclui a interface e a transferência pela área de transferência.

## Interface gráfica

| Linhas | Medida | Anterior | Atual | Variação |
|---:|---|---:|---:|---:|
| 100 | RAM proporcional (KiB) | 4281 | 4301 | +0,5% |
| 100 | Pico RSS antes de salvar (KiB) | 19374 | 19400 | +0,1% |
| 100 | CPU em repouso (ms) | 0 | 0 | — |
| 100 | CPU na edição (ms) | 56,415 | 52,175 | -7,5% |
| 100 | Pico RSS até salvar (KiB) | 19410 | 19400 | -0,1% |
| 250000 | RAM proporcional (KiB) | 15987,5 | 15994,5 | +0,0% |
| 250000 | Pico RSS antes de salvar (KiB) | 31034 | 31026 | -0,0% |
| 250000 | CPU em repouso (ms) | 0 | 0 | — |
| 250000 | CPU na edição (ms) | 186,42 | 52,045 | -72,1% |
| 250000 | Pico RSS até salvar (KiB) | 41332 | 41172 | -0,4% |

Cada valor é a mediana de duas execuções por versão em Xvfb, na ordem anterior, atual, atual, anterior. Os arquivos UTF-8 usavam acentos e CRLF. Após um segundo de repouso, foram enviadas 60 teclas no início do documento, uma a cada 25 ms, repetindo a, b, c e Backspace. O arquivo salvo foi conferido integralmente, byte por byte.

A RAM proporcional (PSS) foi coletada após a edição. O pico residente (VmHWM) inclui a abertura. O tempo de CPU vem de /proc e cobre apenas as threads do editor. Pequenas diferenças podem refletir ruído. O computador estava na tomada. A economia de CPU depende da posição do cursor e não permite estimar autonomia.

## Verificação funcional

Foram exercitados 5.000 ciclos de edição com verificação do índice de linhas, 15.000 alterações comparadas com uma String de referência, desfazer e refazer, busca, substituição, recuo, codificações, cópia e colagem. A cobertura é parcial.

[Medições da primeira otimização](otimizacao-anterior.md)
