# NitroPad Ultra Lite e L3afpad

> Medição histórica da versão anterior. Veja os [resultados da otimização](otimizacao.md).

Teste local em Linux x86-64 com uma sessão gráfica Xvfb isolada. Os aplicativos foram executados um por vez e receberam o mesmo arquivo com 100 linhas de texto. Cada rodada teve oito blocos de 30 segundos, dois para cada combinação de aplicativo e tarefa. A segunda rodada inverteu a ordem.

Em cada segundo de uso, a automação digitou a, b, c e Backspace. Ao terminar cada bloco, salvou e conferiu o prefixo do arquivo. O tempo de abertura e o salvamento ficaram fora das estatísticas. PSS é a memória proporcional mediana do processo. A CPU é a soma do tempo das threads por dois blocos, excluindo o servidor gráfico, o KDialog e a automação. A fonte é /proc.

|Rodada|Aplicativo|Modo|PSS (KiB)|CPU em 60 s (ms)|Potência do notebook (W)|Energia (Wh)|
|---|---|---|---:|---:|---:|---:|
|1|nitropad|repouso|5011.5|0.0|12.316|0.2053|
|1|nitropad|digitação|5071|211.5|11.251|0.1875|
|1|l3afpad|repouso|13178|42.0|11.841|0.1973|
|1|l3afpad|digitação|13261|1054.1|11.528|0.1921|
|2|nitropad|repouso|5057|0.0|—|—|
|2|nitropad|digitação|5040.5|184.2|—|—|
|2|l3afpad|repouso|13109|40.4|—|—|
|2|l3afpad|digitação|13242|898.2|—|—|

A rodada 1 usou uma compilação intermediária, antes de ajustes nos atalhos Emacs, no destaque das buscas e no tratamento de argumentos. A rodada 2 usou a versão final. O carregador foi conectado durante a segunda rodada, então os dados de energia dessa rodada foram descartados.

A tensão e a corrente de BAT1 foram amostradas uma vez por segundo. A potência inclui tela, CPU, rede e os demais processos. A diferença entre programas é pequena diante da oscilação do sistema. Estes números não demonstram ganho de autonomia. A tela virtual não reproduz o custo de uma sessão real completa.

O executável NitroPad tem 77.832 bytes e o L3afpad instalado tem 106.216 bytes. Os tamanhos não incluem dependências compartilhadas nem o código-fonte.
