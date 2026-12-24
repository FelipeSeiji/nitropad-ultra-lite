# NitroPad Ultra Lite · correção de PDF e nova verificação

O PDF anterior exibia “teste”, mas pdftotext devolvia “WHVWH”. O editor agora usa Pango e Cairo para gerar o PDF diretamente, com mapeamento Unicode e paginação em A4. Prévia e impressão usam o mesmo gerador, acionado apenas quando solicitado. O editor processa um parágrafo por vez.

## Resultado funcional

- A extração via pdftotext reproduziu as palavras originais em cinco entradas, desconsiderando diferenças de espaço e quebra de linha. Foram verificados “teste”, texto com acentos, euro, grego e cirílico, 215 linhas distribuídas em quatro páginas, um parágrafo longo de duas páginas e um documento vazio.
- Em sessão X11 isolada, o KWin confirmou a propriedade de janela acima das demais ao ativar Ctrl+T e a removeu ao desativar.
- Com lp simulado, cancelar não enviou arquivo. Após confirmação simulada, a fila recebeu o PDF com “ação, teste €” e o temporário do editor foi removido. Não há destino padrão no CUPS. O teste não inclui impressão física.
- O diálogo real de busca foi testado. As demais respostas de diálogos foram simuladas. A prévia também foi aberta via xdg-open no MuPDF e conferida visualmente com acentos e símbolo do euro. O teste de arrastar e soltar usou uma URI local por Xdnd. As opções de aparência foram verificadas pela gravação da configuração. Não foram verificadas todas as fontes, impressoras ou combinações de atalhos.
- Além das 44 verificações abaixo, passaram quatro cenários de edição e gravação com UTF-8 com BOM, UTF-16, Latin-1 e recuo de várias linhas. O núcleo compilado separadamente passou por 5.000 edições com validação de linhas e 15.000 alterações comparadas com uma String de referência.

## Consumo

O executável passou de 69.640 para 73.736 bytes (+4 KiB). As bibliotecas gráficas utilizadas já eram dependências do editor.

| Linhas | Medida | Anterior | Corrigido |
|---:|---|---:|---:|
| 100 | PSS após editar (KiB) | 4278,00 | 4297,00 |
| 100 | Pico RSS antes de salvar (KiB) | 19344,00 | 19468,00 |
| 100 | CPU em repouso (ms) | 0,00 | 0,00 |
| 100 | CPU na edição (ms) | 46,64 | 50,94 |
| 100 | Pico RSS até salvar (KiB) | 19370,00 | 19470,00 |
| 250000 | PSS após editar (KiB) | 16017,00 | 16005,00 |
| 250000 | Pico RSS antes de salvar (KiB) | 31216,00 | 31136,00 |
| 250000 | CPU em repouso (ms) | 0,00 | 0,00 |
| 250000 | CPU na edição (ms) | 53,08 | 48,03 |
| 250000 | Pico RSS até salvar (KiB) | 41684,00 | 41700,00 |

Medianas de quatro execuções por versão e tamanho em Xvfb. A ordem anterior, corrigido, corrigido, anterior se repetiu duas vezes. Cada execução abriu um arquivo UTF-8 com CRLF, aguardou um segundo em repouso e recebeu 60 teclas no início do texto a cada 25 ms. A gravação foi conferida byte por byte. A CPU representa tempo das threads do processo, não duração da operação. O teste de recursos mede a edição, não a geração do PDF. Variações pequenas podem ser ruído. Notebook conectado à tomada, sem medição de autonomia.

[Dados das 16 execuções](consumo-pdf.csv)

## Registro de verificações da interface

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

SHA-256 do executável corrigido `2eb5640d325e1e436beca422a5d72586277393f35370aebb3416e1f953bd28a7`
