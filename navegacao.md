# NitroPad Ultra Lite · colagem, memória e navegação

A versão anterior inclui a correção de PDF. O executável passou de 73.736 para 69.640 bytes (−5,6%). Os dois binários foram compilados com os mesmos parâmetros.

- A colagem local reutiliza o texto somente quando o X11 confirma que a janela ainda é dona da seleção e não há CR para converter. Na transferência entre janelas, o editor normaliza CRLF no próprio buffer.
- A abertura de UTF-8 evita uma segunda validação dos mesmos bytes. Após normalizar o arquivo, o editor pode liberar capacidade excedente acima de 64 KiB.
- A contagem de caracteres e de quebras de linha usa SSE2, disponível na arquitetura x86-64. A movimentação dentro da linha visível pode redesenhar só a linha e o indicador de posição.

## Teste comparativo

| Linhas | Medida | Anterior | Atual | Variação |
|---:|---|---:|---:|---:|
| 100 | PSS após digitar (KiB) | 4263,00 | 4297,00 | +0,80% |
| 100 | Pico RSS até digitar (KiB) | 19312,00 | 19528,00 | +1,12% |
| 100 | CPU em repouso (ms) | 0,00 | 0,00 | — |
| 100 | CPU na digitação (ms) | 44,79 | 45,50 | +1,58% |
| 100 | CPU ao mover o cursor (ms) | 207,58 | 36,75 | -82,30% |
| 100 | Pico RSS até colar (KiB) | 19390,00 | 19574,00 | +0,95% |
| 100 | CPU na colagem (ms) | 2,06 | 0,92 | -55,20% |
| 250000 | PSS após digitar (KiB) | 16023,00 | 15757,00 | -1,66% |
| 250000 | Pico RSS até digitar (KiB) | 31152,00 | 30918,00 | -0,75% |
| 250000 | CPU em repouso (ms) | 0,00 | 0,00 | — |
| 250000 | CPU na digitação (ms) | 52,88 | 47,35 | -10,46% |
| 250000 | CPU ao mover o cursor (ms) | 185,34 | 39,08 | -78,92% |
| 250000 | Pico RSS até colar (KiB) | 73632,00 | 52968,00 | -28,06% |
| 250000 | CPU na colagem (ms) | 51,20 | 27,16 | -46,96% |

Medianas de quatro execuções por versão e tamanho no mesmo Xvfb, alternando anterior, atual, atual, anterior duas vezes. Arquivos UTF-8 com acentos e CRLF. Um segundo de repouso, 60 teclas (a, b, c, Backspace), 60 movimentos alternados para esquerda e direita na mesma linha, com intervalo de 18 ms. Depois de copiar todo o texto, o editor o colou ao fim da mesma janela. O arquivo salvo foi comparado byte a byte com o resultado esperado.

A PSS distribui a memória compartilhada entre processos. O pico RSS (VmHWM) é cumulativo desde o início do processo e inclui abertura e seleção. A CPU é o tempo das threads do editor em /proc, sem servidor gráfico, automação ou gerenciador de janelas. Variações pequenas e tarefas de poucos milissegundos são sensíveis a ruído. Os dados não medem energia ou autonomia. O notebook estava na tomada.

[Dados das 16 execuções](consumo-navegacao.csv) · [Verificação anterior do PDF](verificacao.md)

## Testes funcionais

Os quatro cenários de codificação e recuo passaram, assim como os 44 itens abaixo. Além disso, foram testados colagem entre duas janelas com mudança de proprietário (1.040.000 bytes), desfazer, Ctrl+T no KWin e extração de cinco PDFs incluindo texto multilíngue e paginação. O teste de impressão usou uma fila simulada. A busca usou KDialog real e os demais diálogos receberam respostas simuladas. Não houve impressão física.

O núcleo foi testado separadamente com 5.000 edições e 15.000 alterações do buffer. A contagem vetorizada foi confrontada com contagens de referência em prefixos UTF-8 de comprimentos diferentes.

```text
OK busca e F3
OK Shift F3
OK substituição confirmada
OK diferenciar maiúsculas e substituir tudo
OK ir à linha
OK estatísticas e seleção
OK recortar
OK colar
OK Tab Shift+Tab
OK Ctrl Shift Z
OK CRLF
OK saída Latin1
OK salvar como
OK abrir
OK abrir com codificação
OK fechar documento
OK sair
OK quebra=0
OK numeros=0
OK recuo=0
OK espacos=1
OK claro=1
OK espaços, largura de tab e recuo desligado
OK fonte e zoom +
OK zoom -
OK F5 e atalho personalizado
OK Emacs
OK ajuda e sobre
OK pedido de confirmação de impressão
OK prévia PDF
OK cancelar saída com pendências
OK proteção contra alterações externas
OK stdin
OK Tab literal
OK solicitação de ficar acima
OK desativar acima
OK soltar URI com espaço
OK editar preferências
OK seleção e exclusão
OK não recriar arquivo removido
OK largura via linha de comando
OK roda do mouse
OK rolagem e clique
OK KDialog real e busca
```

SHA-256 anterior `2eb5640d325e1e436beca422a5d72586277393f35370aebb3416e1f953bd28a7`

SHA-256 atual `11e76d0a2c1728efc138545908091494d376a0247ef308bc9427899697619c21`
