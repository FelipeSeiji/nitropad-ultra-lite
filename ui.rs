const MENUS:[(&str,&str);5]=[
("Arquivo","Novo   Ctrl+N|novo\nAbrir…   Ctrl+O|abrir\nAbrir com codificação…|abrirenc\nSalvar   Ctrl+S|salvar\nSalvar como…   Ctrl+Shift+S|como\nCodificação de saída…|enc\nFim de linha|eol\nEstatísticas|stats\nVisualizar impressão|preview\nImprimir…   Ctrl+P|print\nFechar documento   Ctrl+W|fechar\nSair   Ctrl+Q|sair"),
("Editar","Desfazer   Ctrl+Z|undo\nRefazer   Ctrl+Y|redo\nRecortar   Ctrl+X|cut\nCopiar   Ctrl+C|copy\nColar   Ctrl+V|paste\nExcluir|del\nSelecionar tudo   Ctrl+A|all"),
("Buscar","Localizar…   Ctrl+F|buscar\nPróxima   F3|next\nAnterior   Shift+F3|prev\nSubstituir…   Ctrl+H|replace\nSubstituir tudo…|allrep\nDiferenciar maiúsculas|case\nIr à linha…   Ctrl+J|jump"),
("Opções","Fonte…|font\nQuebra de linha|wrap\nNúmeros de linha|numbers\nRecuo automático|indent\nEspaços em vez de tab|spaces\nLargura da tabulação|tab\nSempre no topo   Ctrl+T|top\nTema claro / escuro|light\nEditar preferências|config\nRecarregar   F5|reload"),
("Ajuda","Atalhos|help\nSobre o NitroPad|about")];
const EOLS: [&str; 3] = ["LF", "CR", "CRLF"];
include!("font.rs");
include!("screen.rs");
struct Ui {
    screen: Screen,
    cfg: String,
    file: String,
    font: String,
    margin: i32,
    tab: usize,
    wrap: bool,
    numbers: bool,
    indent: bool,
    spaces: bool,
    light: bool,
    top: bool,
    first: usize,
    skip: usize,
    horiz: i32,
    menu: usize,
    drag: bool,
    goal: i32,
    emacs: usize,
    prefix: bool,
    rows: Vec<(usize, usize)>,
    hover: usize,
    last_click: (usize, u64),
    last_title: String,
}
impl Ui {
    unsafe fn apply(&mut self) {
        for (i, k) in [
            "fundo", "barra", "texto", "suave", "destaque", "selecao", "linha",
        ]
        .iter()
        .enumerate()
        {
            let def = conf(include_str!("nitropad.conf"), k, "000000");
            self.screen.cols[i] = if self.light {
                [
                    0xfaf9f5, 0xe7ebf1, 0x1a2030, 0x556071, 0x006854, 0xb9ddff, 0xeff3f6,
                ][i]
            } else {
                u32::from_str_radix(conf(&self.cfg, k, def).trim_start_matches('#'), 16)
                    .unwrap_or(0)
            }
        }
        let small = conf(&self.cfg, "interface", "Sans 10");
        if small != self.screen.small.name {
            self.screen.small = Font::new(small)
        }
        if self.font != self.screen.body.name {
            self.screen.body = Font::new(&self.font)
        }
    }
    fn gutter(&self) -> i32 {
        if self.numbers {
            56
        } else {
            0
        }
    }
    fn left(&self) -> i32 {
        self.gutter() + self.margin
    }
    fn width(&self) -> i32 {
        (self.screen.x.w - self.left() - self.margin - 8).max(10)
    }
    fn capacity(&self) -> usize {
        ((self.screen.x.h - 2 * self.screen.height() - 12) / (self.screen.body.h as i32)).max(1)
            as usize
    }
    fn advance(&mut self, x: i32, ch: char) -> i32 {
        if ch == '\t' {
            let size = (self.tab * self.screen.body.cw) as i32;
            size - x % size
        } else {
            self.screen.body.glyph(ch).width as i32
        }
    }
    fn span(&mut self, s: &str) -> i32 {
        let mut x = 0i32;
        for ch in s.chars() {
            x = x.saturating_add(self.advance(x, ch)).min(1_000_000_000)
        }
        x
    }
    // A visual row stores source byte boundaries. The line index remains logical.
    fn row(&mut self, m: &Doc, p: usize) -> (usize, usize) {
        let end = m.end(m.line(p));
        if self.wrap {
            let mut x = 0;
            let w = self.width();
            for (i, ch) in m.s[p..end].char_indices() {
                x += self.advance(x, ch);
                if i > 0 && x > w {
                    return (p + i, p + i);
                }
            }
        }
        (end, end + 1)
    }
    fn row_start(&mut self, m: &Doc, pos: usize) -> usize {
        let mut a = m.start(m.line(pos));
        if !self.wrap {
            return a;
        }
        while a < pos {
            let (_, n) = self.row(m, a);
            if n > pos {
                break;
            }
            a = n
        }
        a
    }
    fn step(&mut self, m: &Doc, p: usize, up: bool) -> usize {
        if up {
            if p == 0 {
                return 0;
            }
            return self.row_start(m, prev(&m.s, p));
        }
        let (_, n) = self.row(m, p);
        if n > m.s.len() {
            p
        } else {
            n
        }
    }
    fn reveal(&mut self, m: &Doc) {
        let cur = self.row_start(m, m.pos);
        let mut first = self.first.min(m.s.len());
        while !m.s.is_char_boundary(first) {
            first -= 1
        }
        self.first = self.row_start(m, first).min(cur);
        let mut a = self.first;
        for _ in 1..self.capacity() {
            if a >= cur {
                break;
            }
            a = self.step(m, a, false)
        }
        if a < cur {
            self.first = cur;
            for _ in 1..self.capacity() {
                if self.first == 0 {
                    break;
                }
                self.first = self.step(m, self.first, true)
            }
        }
        if self.wrap {
            self.horiz = 0
        } else {
            let col = self.span(&m.s[cur..m.pos]);
            self.horiz = self.horiz.min(col).max(col - self.width() + 4).max(0)
        }
    }
    fn index_at(&mut self, m: &Doc, p: usize, x: i32) -> usize {
        let (end, next) = self.row(m, p);
        let mut off = 0;
        if complex(&m.s[p..end]) {
            let runs = self.screen.body.shape(&m.s[p..end], self.tab);
            for g in &runs {
                if x < g.x + g.advance {
                    let i = p + g.idx;
                    return if (x - g.x >= g.advance / 2) ^ g.rtl {
                        crate::next(&m.s, i)
                    } else {
                        i
                    };
                }
            }
            return runs.last().filter(|g| g.rtl).map_or(end, |g| p + g.idx);
        }
        for (i, ch) in m.s[p..end].char_indices() {
            let w = self.advance(off, ch);
            if x < off + w / 2 {
                return p + i;
            }
            off += w
        }
        if end == next && end > p {
            prev(&m.s, end)
        } else {
            end
        }
    }
    fn vertical(&mut self, m: &mut Doc, up: bool, page: bool, shift: bool) {
        let mut a = self.row_start(m, m.pos);
        if self.goal < 0 {
            self.goal = self.span(&m.s[a..m.pos])
        }
        for _ in 0..if page { self.capacity() } else { 1 } {
            a = self.step(m, a, up)
        }
        m.go(self.index_at(m, a, self.goal), shift)
    }
    fn menu_layout(&mut self) -> [i32; 6] {
        let mut v = [0; 6];
        for (i, (name, _)) in MENUS.iter().enumerate() {
            v[i + 1] = v[i] + self.screen.small.width(name) + 24
        }
        v
    }
    fn draw(&mut self, m: &Doc) {
        self.draw_rows(m, None);
    }
    fn draw_rows(&mut self, m: &Doc, old_line: Option<usize>) {
        let colors = self.screen.cols;
        let (w, h) = (self.screen.x.w, self.screen.x.h);
        let bh = self.screen.height();
        let lh = self.screen.body.h as i32;
        let cap = self.capacity();
        let left = self.left();
        let gutter = self.gutter();
        let line = m.line(m.pos);
        let title = format!(
            "{}{}  —  NitroPad Ultra Lite",
            if m.dirty() { "● " } else { "" },
            if m.path.is_empty() {
                "Sem título"
            } else {
                m.path.rsplit('/').next().unwrap_or("")
            }
        );
        if title != self.last_title {
            self.screen.x.title(title.as_bytes());
            self.last_title = title
        }
        let buttons = self.menu_layout();
        if old_line.is_none() {
            let mut bar = Band::new(w, bh as usize, colors[1]);
            for (i, (name, _)) in MENUS.iter().enumerate() {
                if self.menu == i {
                    bar.rect(buttons[i], buttons[i + 1] - buttons[i], colors[5])
                }
                bar.text(&mut self.screen.small, buttons[i] + 12, name, colors[2]);
            }
            bar.show(&mut self.screen.x, 0, 0);
            drop(bar);
            self.screen.small.release();
        }
        let mut y = bh + 6;
        self.screen.x.fill(0, bh, w, 6, colors[0]);
        let mut p = self.first;
        let (a, b) = m.sel();
        self.rows.clear();
        let mut band = Band::new(w, lh as usize, colors[0]);
        for _ in 0..cap {
            if p > m.s.len() {
                break;
            }
            let (end, n) = self.row(m, p);
            let ln = m.line(p);
            self.rows.push((p, end));
            if old_line.is_some_and(|old| ln != old && ln != line) {
                y += lh;
                p = n;
                continue;
            }
            band.pixels
                .fill(if ln == line { colors[6] } else { colors[0] });
            let mut pos = left - self.horiz;
            let mut hit = if m.high { m.find(p, end, false) } else { None };
            let mut cursor = None;
            if complex(&m.s[p..end]) {
                let runs = self.screen.body.shape(&m.s[p..end], self.tab);
                for g in &runs {
                    let i = p + g.idx;
                    if i == m.pos {
                        cursor = Some(pos + g.x + if g.rtl { g.advance } else { 0 })
                    }
                    if i >= a && i < b {
                        band.rect(pos + g.x, g.advance, colors[5])
                    } else if m.high && m.find(i, end, false).is_some_and(|(k, _)| k == i) {
                        band.rect(pos + g.x, g.advance, colors[5])
                    }
                }
                for g in &runs {
                    self.screen.body.paint(&mut band, g, pos, colors[2])
                }
                if let Some(last) = runs.iter().max_by_key(|g| g.idx) {
                    pos += last.x + if last.rtl { 0 } else { last.advance }
                }
            } else {
                for (i, ch) in m.s[p..end].char_indices() {
                    if pos >= w {
                        break;
                    }
                    let idx = p + i;
                    let width = self.advance(pos + self.horiz - left, ch);
                    if idx == m.pos {
                        cursor = Some(pos)
                    }
                    if let Some((_, z)) = hit {
                        if idx >= z {
                            hit = m.find(idx, end, false)
                        }
                    }
                    if pos + width > left {
                        let sel = idx >= a && idx < b;
                        let highlighted = hit.is_some_and(|(i, j)| idx >= i && idx < j);
                        if sel || highlighted {
                            band.rect(pos, width, if sel { colors[5] } else { colors[4] })
                        }
                        if ch != '\t' {
                            band.put(
                                pos,
                                self.screen.body.glyph(ch),
                                if highlighted && !sel {
                                    colors[0]
                                } else {
                                    colors[2]
                                },
                            )
                        }
                    }
                    pos += width;
                }
            }
            if end == m.pos && n != end {
                cursor = Some(pos)
            }
            if let Some(x) = cursor {
                band.rect(x, 2, colors[4])
            }
            if gutter > 0 {
                band.rect(0, gutter, colors[0]);
                if p == m.start(ln) {
                    let label = num(ln + 1);
                    let cw = self.screen.small.width(&label);
                    band.text(
                        &mut self.screen.small,
                        gutter - cw - 7,
                        &label,
                        if ln == line { colors[4] } else { colors[3] },
                    );
                }
            }
            band.show(&mut self.screen.x, 0, y);
            y += lh;
            p = n;
        }
        drop(band);
        self.screen.body.release();
        self.screen.x.fill(0, y, w, h - y - bh, colors[0]);
        let total = m.line_count().max(1);
        let rail = (h - 2 * bh).max(1);
        let thumb = (rail * self.rows.len() as i32 / (total.min(1_000_000_000) as i32))
            .clamp(8, rail.max(8));
        let top = bh + ((rail - thumb) as i64 * m.line(self.first) as i64 / total as i64) as i32;
        self.screen.x.fill(w - 5, top, 4, thumb, colors[3]);
        let col = m.s[m.start(line)..m.pos].chars().count() + 1;
        let sel = if a < b {
            format!("    {} selecionados", m.s[a..b].chars().count())
        } else {
            String::new()
        };
        let s = format!(
            "Ln {}    Col {}{}      {} linhas     {}{}    {}     Tab {}{}",
            line + 1,
            col,
            sel,
            total,
            m.enc,
            if m.bom { " BOM" } else { "" },
            EOLS[m.eol],
            self.tab,
            if self.prefix { "    Ctrl+X" } else { "" }
        );
        self.screen.bar(0, h - bh, w, &s, 3, 1);
        if self.menu < 5 {
            let mx = buttons[self.menu].min((w - 302).max(0));
            let menu = MENUS[self.menu].1;
            let row_h = bh.min(((h - bh) / menu.lines().count() as i32).max(14));
            self.screen.x.fill(
                mx,
                bh,
                302,
                menu.lines().count() as i32 * row_h + 2,
                colors[3],
            );
            for (i, item) in menu.lines().enumerate() {
                let (label, cmd) = item.split_once('|').unwrap();
                let checked = match cmd {
                    "case" => m.case,
                    "wrap" => self.wrap,
                    "numbers" => self.numbers,
                    "indent" => self.indent,
                    "spaces" => self.spaces,
                    "top" => self.top,
                    "light" => self.light,
                    _ => false,
                };
                let mut band = Band::new(
                    300,
                    row_h as usize,
                    if self.hover == i {
                        colors[5]
                    } else {
                        colors[1]
                    },
                );
                if checked {
                    band.text(&mut self.screen.small, 5, "✓", colors[4]);
                }
                band.text(&mut self.screen.small, 23, label, colors[2]);
                band.show(&mut self.screen.x, mx + 1, bh + i as i32 * row_h)
            }
        }
        self.screen.x.flush();
        self.screen.body.release();
        self.screen.small.release();
        unsafe {
            (*core::ptr::addr_of_mut!(HEAP)).trim(0);
        }
    }
}
