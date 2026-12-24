# NitroPad Ultra Lite

Editor de texto para Linux x86-64 escrito em Rust. A interface usa X11 ou XWayland, Cairo e Pango. O editor não utiliza GTK. Os diálogos usam o KDialog do KDE sob demanda. Não é necessário iniciar um serviço do NitroPad.

[Baixar para Linux x86-64](https://github.com/FelipeSeiji/nitropad-ultra-lite/releases/latest) · [Medições de recursos](navegacao.md)

Para instalar, extraia o ZIP da versão publicada, abra a pasta NitroPad no terminal e execute `./instalar.sh`. Se você clonou o repositório, execute `./build.sh` antes de instalar.

## Abrir e instalar

Abra o menu de aplicativos e procure NitroPad Ultra Lite. Outra opção é executar `~/.local/bin/nitropad`. Para reinstalar a partir deste diretório, execute `./instalar.sh` sem sudo. O instalador não troca o editor padrão e preserva as preferências locais.

```sh
nitropad
nitropad notas.txt
nitropad --jump 12 --tab-width 2 notas.txt
nitropad --codeset WINDOWS-1252 legado.txt
printf 'Olá, mundo!\n' | nitropad -
```

O editor reconhece UTF-8, BOM UTF-8/UTF-16 e usa uchardet como heurística para outros textos. Se a detecção errar, use Arquivo → Abrir com codificação e informe o nome da codificação. Confira os acentos antes de salvar. Uma única convenção LF, CRLF ou CR é usada por documento. Arquivos com terminações misturadas são normalizados. O editor recusa texto que continue contendo NUL após a conversão.

## Teclas

| Ação | Atalho |
|---|---|
| Nova janela, abrir, salvar, salvar como | Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S |
| Fechar o documento, sair da janela | Ctrl+W, Ctrl+Q |
| Desfazer, refazer | Ctrl+Z, Ctrl+Y ou Ctrl+Shift+Z |
| Selecionar tudo, recortar, copiar, colar | Ctrl+A, Ctrl+X, Ctrl+C, Ctrl+V |
| Buscar, repetir, voltar | Ctrl+F, F3, Shift+F3 |
| Substituição com confirmação | Ctrl+H ou Ctrl+R |
| Substituir tudo | Buscar → Substituir tudo |
| Ir à linha | Ctrl+J |
| Aumentar ou reduzir a fonte | Ctrl+ ou Ctrl− |
| Recuar ou remover recuo de bloco | Tab ou Shift+Tab |
| Largura de tabulação | Ctrl+Tab |
| Fixar janela acima das demais | Ctrl+T, sujeito ao gerenciador de janelas |
| Prévia, imprimir | Ctrl+Shift+P, Ctrl+P |
| Recarregar preferências | F5 |

O menu Arquivo mostra estatísticas do documento e, quando houver, da seleção. A contagem de caracteres usa pontos de código Unicode. Uma letra com acento combinante pode contar como dois. O menu Buscar alterna a diferenciação de maiúsculas. Use Esc para desfazer a seleção e limpar os destaques. Solte arquivos na janela para abri-los em outras janelas.

## Personalização

Abra Opções → Editar preferências. O arquivo ativo é `~/.config/nitropad/nitropad.conf`. Salve e pressione F5 na janela original. O tema escuro usa as cores configuradas, e o claro possui uma paleta própria. As dimensões iniciais valem na próxima abertura.

- Use seis dígitos hexadecimais nas cores. Escolha a família e o tamanho de fonte no formato Pango, como `fonte=DejaVu Sans Mono 13`.
- `tab=4` aceita de 1 a 32. `espacos=1` substitui a tabulação por espaços na inserção. `recuo=1` repete a indentação ao criar uma linha.
- `historico_mib=32` configura o orçamento aproximado do histórico. A última alteração sempre é mantida. Zero remove o limite. Desfazer e refazer não gravam o histórico em disco.
- `tecla.f=buscar` associa uma ação a Ctrl+F. Exemplos de ações incluem abrir, salvar, como, stats, buscar, next, prev, replace, allrep, undo, redo, jump, wrap, numbers e light.
- `emacs=1` habilita atalhos opcionais, incluindo Ctrl+A/E, Ctrl+B/F, Ctrl+P/N e Ctrl+X seguido de Ctrl+S para gravar.

## Dados, impressão e limites

A gravação usa substituição consistente e durável do GLib. O editor avisa se observar mudança na identidade, tamanho ou data do arquivo. Evite edições simultâneas. Substituição atômica pode mudar a identidade do arquivo e separar links físicos. O documento fica na memória e o custo aumenta com o número de linhas. Substituir tudo pode exigir cópias do texto para permitir desfazer.

A prévia e a impressão geram um PDF A4 com Cairo e Pango. A prévia abre o PDF temporário com o visualizador do sistema. O PDF pode permanecer no diretório temporário após a leitura. Imprimir envia o PDF ao destino padrão do CUPS após confirmação. Arquivos grandes, fontes alternativas e diálogos podem consumir mais memória que a janela principal. A cópia via X11 é limitada a 16 MiB por seleção.

## Compilar

Execute `./build.sh` com rustc 1.85, GCC e GNU binutils com suporte a strip --strip-section-headers. A compilação acessa as bibliotecas compartilhadas do Linux diretamente. Requer X11, Cairo, Pango, PangoCairo, GLib, GObject e uchardet. Para os diálogos, instale kdialog. Para imprimir, instale o cliente CUPS (lp). A prévia usa xdg-open e um visualizador de PDF. A interface e a estrutura statx usam a ABI Linux x86-64. O binário não requer o compilador para executar.

## Versão otimizada

O binário Linux x86-64 usa glibc 2.36 ou posterior e a compilação requer um linker com suporte a `-z pack-relative-relocs`. A biblioteca libuchardet é carregada sob demanda para detectar codificações. Consulte a [comparação atual de navegação e colagem](navegacao.md) e a [verificação anterior do PDF](verificacao.md). A autonomia desta versão ainda não foi medida.

## Licença

O NitroPad Ultra Lite é distribuído sob a [licença MIT](LICENSE).
