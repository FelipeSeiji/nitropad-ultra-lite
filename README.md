# NitroPad Rust 1.1.2 • Linux x86-64

## Renderização adaptativa em v1.1.2

O editor envia faixas de pixels diretamente ao X11. Ao mover o cursor sem seleção nem rolagem, redesenha as linhas anterior e atual. Também agrupa eventos de redimensionamento.

[Baixar pacote Linux x86-64](https://github.com/FelipeSeiji/nitropad-ultra-lite/releases/download/v1.1.2/NitroPad-Rust-linux-x86_64.tar.gz) · [Releases](https://github.com/FelipeSeiji/nitropad-ultra-lite/releases)

Se clonou o repositório, execute `./build.sh` antes de instalar.

Extraia o pacote e execute `./nitropad`. A interface é única. Para adicionar ao menu de aplicativos, execute `./instalar.sh` sem sudo. Instala em ~/.local/bin/nitropad-rust e compartilha as preferências com o original. Para compilar a partir dos fontes, use `cargo build --release --locked` nesta pasta com Rust estável, linker e acesso às dependências do Cargo. O executável fica em target/x86_64-unknown-linux-gnu/release/.

O editor usa Rust, chamadas diretas ao Linux e o protocolo X11. Requer X11 local ou XWayland e fontes DejaVu Sans e DejaVu Sans Mono. Usa fc-match para localizar outras fontes. Enter confirma e Esc cancela nos diálogos internos. A prévia abre um PDF pelo xdg-open e a impressão usa lp do CUPS. A prévia pode deixar um PDF temporário em /tmp. Impressão física não verificada.

## RAM observada

RSS em KiB do processo no Linux com Xvfb. Cada documento ASCII tinha linhas de 49 bytes incluindo LF. Após abrir, inseri abc e uma quebra no início e salvei. Amostras de /proc/PID/smaps_rollup em repouso, sem incluir o servidor gráfico ou programas externos. Não representam picos nem um limite.

| Documento | Ao abrir | Após edição e gravação |
|---|---:|---:|
| Vazio | 720 | — |
| 4 KiB | 724 | 724 |
| 32 KiB | 724 | 776 |
| 64 KiB | 796 | 800 |
| 128 KiB | 860 | 864 |
| 256 KiB | 988 | 996 |
| 1 MiB | 1876 | 1944 |
| 4 MiB | 5168 | 9396 |
| Amostra com vários alfabetos | 1128 | — |

Histórico extenso, fontes adicionais, alfabetos complexos, buscas e arquivos grandes podem elevar o consumo acima de 1 MiB.

## Compatibilidade

Detecção por BOM, UTF-8 e chardetng. Confira acentos antes de salvar e use Abrir com codificação quando necessário. O conjunto de codificações de encoding_rs difere do GLib. Finais mistos são normalizados. A entrada direta pelo X11 não oferece IME completo. A área de transferência externa tem limite de 16 MiB. A composição de texto na tela pode diferir do PDF, que usa DejaVu Sans Mono. A compatibilidade integral com todos os ambientes do original não foi validada.

```sh
./nitropad
./nitropad notas.txt
./nitropad --jump 12 --tab-width 2 notas.txt
./nitropad --codeset WINDOWS-1252 legado.txt
printf 'Olá, mundo!\n' | ./nitropad -
```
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

- Use seis dígitos hexadecimais nas cores. Escolha a família e o tamanho de fonte com nome e tamanho, como `fonte=DejaVu Sans Mono 13`.
- `tab=4` aceita de 1 a 32. `espacos=1` substitui a tabulação por espaços na inserção. `recuo=1` repete a indentação ao criar uma linha.
- `historico_mib=32` configura o orçamento aproximado do histórico. A última alteração sempre é mantida. Zero remove o limite. Desfazer e refazer não gravam o histórico em disco.
- `tecla.f=buscar` associa uma ação a Ctrl+F. Exemplos de ações incluem abrir, salvar, como, stats, buscar, next, prev, replace, allrep, undo, redo, jump, wrap, numbers e light.
- `emacs=1` habilita atalhos opcionais, incluindo Ctrl+A/E, Ctrl+B/F, Ctrl+P/N e Ctrl+X seguido de Ctrl+S para gravar.
