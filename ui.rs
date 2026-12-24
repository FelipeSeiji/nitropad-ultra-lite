include!("x.rs");
const MENUS:[(&str,&str);5]=[
("Arquivo","Novo   Ctrl+N|novo\nAbrir…   Ctrl+O|abrir\nAbrir com codificação…|abrirenc\nSalvar   Ctrl+S|salvar\nSalvar como…   Ctrl+Shift+S|como\nCodificação de saída…|enc\nFim de linha|eol\nEstatísticas|stats\nVisualizar impressão|preview\nImprimir…   Ctrl+P|print\nFechar documento   Ctrl+W|fechar\nSair   Ctrl+Q|sair"),
("Editar","Desfazer   Ctrl+Z|undo\nRefazer   Ctrl+Y|redo\nRecortar   Ctrl+X|cut\nCopiar   Ctrl+C|copy\nColar   Ctrl+V|paste\nExcluir|del\nSelecionar tudo   Ctrl+A|all"),
("Buscar","Localizar…   Ctrl+F|buscar\nPróxima   F3|next\nAnterior   Shift+F3|prev\nSubstituir…   Ctrl+H|replace\nSubstituir tudo…|allrep\nDiferenciar maiúsculas|case\nIr à linha…   Ctrl+J|jump"),
("Opções","Fonte…|font\nQuebra de linha|wrap\nNúmeros de linha|numbers\nRecuo automático|indent\nEspaços em vez de tab|spaces\nLargura da tabulação|tab\nSempre no topo   Ctrl+T|top\nTema claro / escuro|light\nEditar preferências|config\nRecarregar   F5|reload"),
("Ajuda","Atalhos|help\nSobre o NitroPad|about")];
const EOLS: [&str; 3] = ["LF", "CR", "CRLF"];
struct Ui {
    d: P,
    w: Id,
    surf: P,
    cr: P,
    l: P,
    small: P,
    ic: P,
    width: i32,
    height: i32,
    cfg: String,
    file: String,
    font: String,
    cols: [u32; 7],
    margin: i32,
    lh: i32,
    tab: usize,
    wrap: bool,
    numbers: bool,
    indent: bool,
    spaces: bool,
    light: bool,
    top: bool,
    first: usize,
    skip: i32,
    horiz: i32,
    menu: usize,
    drag: bool,
    rows: Vec<(usize, i32, i32)>,
    copy: String,
    clip: Id,
    goal: i32,
    emacs: usize,
    prefix: bool,
    last_title: String,
    paste: Vec<u8>,
    incr: bool,
    drop_target: Id,
    drop_src: Id,
}
unsafe fn measure(l: P) -> (i32, i32) {
    let (mut w, mut h) = (0, 0);
    pango_layout_get_pixel_size(l, &mut w, &mut h);
    (w, h)
}
unsafe fn layout(l: P, s: &str, w: i32) {
    pango_layout_set_width(l, if w < 0 { -1 } else { w * 1024 });
    pango_layout_set_text(l, s.as_ptr().cast(), s.len() as i32)
}
unsafe fn cursor(l: P, i: usize) -> [i32; 4] {
    let mut r = [0; 4];
    pango_layout_get_cursor_pos(l, i as i32, &mut r, NIL);
    r.map(|x| x / 1024)
}
impl Ui {
    fn left(&self) -> i32 {
        self.margin + if self.numbers { 53 } else { 0 }
    }
    fn area(&self) -> i32 {
        (self.height - 82).max(30)
    }
    unsafe fn apply(&mut self) {
        for (i, k) in [
            "fundo", "barra", "texto", "suave", "destaque", "selecao", "linha",
        ]
        .iter()
        .enumerate()
        {
            let def = conf(include_str!("nitropad.conf"), k, "000000");
            self.cols[i] = if self.light {
                [
                    0xfaf9f5, 0xe7ebf1, 0x1a2030, 0x556071, 0x006854, 0xb9ddff, 0xeff3f6,
                ][i]
            } else {
                u32::from_str_radix(conf(&self.cfg, k, def).trim_start_matches('#'), 16)
                    .unwrap_or(0)
            }
        }
        for (l, name) in [
            (self.l, self.font.as_str()),
            (self.small, conf(&self.cfg, "interface", "Sans 10")),
        ] {
            let f = pango_font_description_from_string(c(name).as_ptr());
            pango_layout_set_font_description(l, f);
            pango_font_description_free(f)
        }
        layout(self.l, " ", -1);
        let (sw, h) = measure(self.l);
        self.lh = h.max(1);
        let tabs = pango_tab_array_new(1, 1);
        pango_tab_array_set_tab(tabs, 0, 0, sw.max(1) * self.tab as i32);
        pango_layout_set_tabs(self.l, tabs);
        pango_tab_array_free(tabs);
        pango_layout_set_wrap(self.l, 2);
    }
    unsafe fn color(&self, i: usize) {
        let a = self.cols[i];
        cairo_set_source_rgb(
            self.cr,
            (a >> 16 & 255) as f64 / 255.,
            (a >> 8 & 255) as f64 / 255.,
            (a & 255) as f64 / 255.,
        )
    }
    unsafe fn box_(&self, x: i32, y: i32, w: i32, h: i32, i: usize) {
        self.color(i);
        cairo_rectangle(self.cr, x as f64, y as f64, w as f64, h as f64);
        cairo_fill(self.cr)
    }
    unsafe fn show(&self, l: P, x: i32, y: i32, i: usize) {
        self.color(i);
        cairo_move_to(self.cr, x as f64, y as f64);
        pango_cairo_show_layout(self.cr, l)
    }
    unsafe fn label(&self, s: &str, x: i32, y: i32, i: usize) {
        layout(self.small, s, -1);
        self.show(self.small, x, y, i)
    }
    unsafe fn line(&self, m: &Doc, n: usize) -> i32 {
        layout(
            self.l,
            &m.s[m.start(n)..m.end(n)],
            if self.wrap {
                (self.width - self.left() - 18).max(20)
            } else {
                -1
            },
        );
        measure(self.l).1.max(self.lh)
    }
    unsafe fn scroll(&mut self, m: &Doc, delta: i32) {
        self.skip += delta;
        while self.skip < 0 && self.first > 0 {
            self.first -= 1;
            self.skip += self.line(m, self.first)
        }
        self.skip = self.skip.max(0);
        while self.skip > 0 {
            let h = self.line(m, self.first);
            if self.skip < h {
                break;
            }
            if self.first + 1 >= m.lines.len() {
                self.skip = (h - self.area()).max(0);
                break;
            }
            self.skip -= h;
            self.first += 1
        }
    }
    unsafe fn reveal(&mut self, m: &Doc) {
        let n = m.line(m.pos);
        self.first = self.first.min(m.lines.len() - 1);
        self.line(m, n);
        let [x, y, _, h] = cursor(self.l, m.pos - m.start(n));
        let max = (self.width - self.left() - 24).max(1);
        if self.wrap {
            self.horiz = 0
        } else {
            self.horiz = self.horiz.min(x).max(x - max).max(0)
        }
        if n < self.first || n > self.first + (self.area() / self.lh) as usize + 1 {
            self.first = n;
            self.skip = 0;
        }
        let mut rel = y - self.skip;
        for j in self.first..n {
            rel += self.line(m, j)
        }
        if rel < 0 {
            self.first = n;
            self.skip = y
        } else if rel + h > self.area() {
            self.scroll(m, rel + h - self.area())
        }
    }
    unsafe fn hit(&self, m: &Doc, x: i32, y: i32) -> usize {
        for &(n, yy, h) in &self.rows {
            if y < yy + h {
                self.line(m, n);
                let (mut i, mut t) = (0, 0);
                pango_layout_xy_to_index(
                    self.l,
                    (x - self.left() + self.horiz) * 1024,
                    (y - yy).max(0) * 1024,
                    &mut i,
                    &mut t,
                );
                let mut p = m.start(n) + i as usize;
                for _ in 0..t {
                    p = next(&m.s, p)
                }
                return p.min(m.end(n));
            }
        }
        m.s.len()
    }
    unsafe fn status(&self, m: &Doc, n: usize, selected: bool, h: i32) {
        let mut b = [0i8; 96];
        let suffix = if selected { c"   • seleção" } else { c"" };
        let len = snprintf(
            b.as_mut_ptr(),
            b.len(),
            c"Ln %zu   Col %zu%s".as_ptr(),
            n + 1,
            count_bytes::<false>(&m.s[m.start(n)..m.pos]) + 1,
            suffix.as_ptr(),
        );
        pango_layout_set_text(self.small, b.as_ptr(), len);
        self.show(self.small, 14, h - 24, 4);
    }
    unsafe fn refresh(&mut self, m: &Doc, n: usize, y: i32, h: i32, caret: [i32; 4]) {
        let left = self.left();
        let ox = left - self.horiz;
        cairo_rectangle(
            self.cr,
            0.,
            42.,
            self.width as f64,
            (self.height - 74).max(1) as f64,
        );
        cairo_clip(self.cr);
        cairo_rectangle(
            self.cr,
            (left - 4) as f64,
            y as f64,
            (self.width - left - 4) as f64,
            h as f64,
        );
        cairo_clip(self.cr);
        self.box_(left - 4, y, self.width - left - 4, h, 6);
        self.show(self.l, ox, y, 2);
        let [x, yy, _, ch] = caret;
        self.box_(ox + x, y + yy, 2, ch, 4);
        cairo_reset_clip(self.cr);
        self.box_(0, self.height - 31, (self.width - 210).max(210), 31, 1);
        self.status(m, n, false, self.height);
        cairo_surface_flush(self.surf);
        XFlush(self.d)
    }
    unsafe fn draw(&mut self, m: &Doc) {
        let (w, h) = (self.width, self.height);
        self.box_(0, 0, w, h, 0);
        self.box_(0, 0, w, 40, 1);
        for (i, (name, _)) in MENUS.iter().enumerate() {
            self.label(
                name,
                16 + 80 * i as i32,
                11,
                if i == self.menu { 4 } else { 2 },
            )
        }
        if w > 540 {
            self.label(
                if self.prefix {
                    "Ctrl+X …"
                } else {
                    "NITRO  /  PAD"
                },
                w - 116,
                11,
                4,
            )
        }
        self.box_(0, 40, w, 1, 5);
        let (a, b) = m.sel();
        let ln = m.line(m.pos);
        let left = self.left();
        let ox = left - self.horiz;
        self.rows.clear();
        let mut y = 49 - self.skip;
        cairo_rectangle(self.cr, 0., 42., w as f64, (h - 74).max(1) as f64);
        cairo_clip(self.cr);
        for n in self.first..m.lines.len() {
            if y >= h - 32 {
                break;
            }
            let height = self.line(m, n);
            self.rows.push((n, y, height));
            if ln == n {
                self.box_(0, y, w, height, 6)
            }
            let start = m.start(n);
            let end = m.end(n);
            if a < b && a <= end && b > start {
                let [x1, y1, _, hh] = cursor(self.l, a.max(start) - start);
                let [x2, y2, _, hh2] = cursor(self.l, b.min(end) - start);
                let x2 = if b > end { w - ox } else { x2 };
                if y1 == y2 {
                    self.box_(ox + x1.min(x2), y + y1, (x2 - x1).abs(), hh, 5)
                } else {
                    self.box_(ox + x1, y + y1, w - ox - x1, hh, 5);
                    if y2 > y1 + hh {
                        self.box_(left, y + y1 + hh, w, y2 - y1 - hh, 5)
                    }
                    self.box_(ox, y + y2, x2, hh2, 5)
                }
            }
            if m.high && !m.query.is_empty() && !m.query.contains('\n') {
                let mut seek = start;
                while let Some((lo, hi)) = m.find(seek, end, false) {
                    if (lo, hi) != (a, b) {
                        let [x1, y1, _, hh] = cursor(self.l, lo - start);
                        let [x2, y2, _, _] = cursor(self.l, hi - start);
                        if y1 == y2 {
                            self.box_(ox + x1, y + y1, x2 - x1, hh, 5);
                            self.box_(ox + x1, y + y1 + hh - 2, x2 - x1, 2, 4)
                        }
                    }
                    seek = hi
                }
            }
            self.show(self.l, ox, y, 2);
            if ln == n {
                let [x, yy, _, ch] = cursor(self.l, m.pos - start);
                self.box_(ox + x, y + yy, 2, ch, 4)
            }
            self.box_(0, y, left - 4, height, if ln == n { 6 } else { 0 });
            if self.numbers {
                self.label(&num(n + 1), 11, y + 1, if n == ln { 4 } else { 3 })
            }
            y += height
        }
        cairo_reset_clip(self.cr);
        let track = (h - 84).max(1);
        let count = m.lines.len();
        let thumb = (track * self.rows.len() as i32 / count as i32).clamp(10, track.max(10));
        self.box_(
            w - 7,
            46 + ((track as usize * self.first / count) as i32).min(track - thumb),
            4,
            thumb,
            5,
        );
        self.box_(0, h - 31, w, 31, 1);
        let name = if m.path.is_empty() {
            "Sem título"
        } else {
            m.path.rsplit('/').next().unwrap_or("")
        };
        let title = cat(&[
            if m.dirty() { "●  " } else { "" },
            name,
            "  —  NitroPad Ultra Lite",
        ]);
        if title != self.last_title {
            XStoreName(self.d, self.w, c(&title).as_ptr());
            let utf = self.atom("UTF8_STRING");
            XChangeProperty(
                self.d,
                self.w,
                self.atom("_NET_WM_NAME"),
                utf,
                8,
                0,
                title.as_ptr().cast(),
                title.len() as i32,
            );
            self.last_title = title;
        }
        self.status(m, ln, a != b, h);
        if w > 430 {
            self.label(
                &cat(&[
                    &m.enc,
                    "    ",
                    EOLS[m.eol],
                    "    Tab ",
                    &num(self.tab),
                    if self.wrap { "    ↵" } else { "" },
                ]),
                w - 206,
                h - 24,
                3,
            )
        }
        if self.menu < 5 {
            let x = self.mx();
            let lines = MENUS[self.menu].1.lines();
            let hh = lines.clone().count() as i32 * 27 + 10;
            self.box_(x - 1, 38, 251, hh + 2, 5);
            self.box_(x, 39, 249, hh, 1);
            for (i, s) in lines.enumerate() {
                let (label, k) = s.split_once('|').unwrap();
                let active = match k {
                    "indent" => self.indent,
                    "numbers" => self.numbers,
                    "case" => m.case,
                    "wrap" => self.wrap,
                    "top" => self.top,
                    "spaces" => self.spaces,
                    "light" => self.light,
                    _ => false,
                };
                self.label(
                    label,
                    x + 13,
                    49 + i as i32 * 27,
                    if active { 4 } else { 2 },
                );
                if active {
                    self.label("✓", x + 222, 49 + i as i32 * 27, 4)
                }
            }
        }
        cairo_surface_flush(self.surf);
        XFlush(self.d)
    }
    fn mx(&self) -> i32 {
        (self.menu as i32 * 80 + 6).min(self.width - 254).max(0)
    }
    unsafe fn atom(&self, s: &str) -> Id {
        XInternAtom(self.d, c(s).as_ptr(), 0)
    }
}
