fn setting(cfg: &mut String, key: &str, val: &str) {
    let mut out = String::new();
    for s in cfg.lines() {
        if s.split_once('=').map(|x| x.0) != Some(key) {
            out.push_str(s);
            out.push('\n')
        }
    }
    out.push_str(key);
    out.push('=');
    out.push_str(val);
    out.push('\n');
    *cfg = out
}
fn config(path: &str) -> String {
    read_data(path, |b| {
        str::from_utf8(b)
            .ok()
            .filter(|s| !s.contains('\0'))
            .map(String::from)
    })
    .unwrap_or_else(|| include_str!("nitropad.conf").into())
}
include!("pdf.rs");
impl Ui {
    unsafe fn settings(&mut self, m: &mut Doc) {
        let cfg = &self.cfg;
        self.emacs = int(cfg, "emacs", 0);
        self.wrap = int(cfg, "quebra", 1) != 0;
        self.indent = int(cfg, "recuo", 1) != 0;
        self.numbers = int(cfg, "numeros", 1) != 0;
        self.spaces = int(cfg, "espacos", 0) != 0;
        self.light = int(cfg, "claro", 0) != 0;
        self.font = conf(cfg, "fonte", "Monospace 12").into();
        self.tab = int(cfg, "tab", 4).clamp(1, 32);
        self.margin = int(cfg, "margem", 18).min(100) as i32;
        m.limit = int(cfg, "historico_mib", 32).min(4096) * 1048576;
        self.apply()
    }
    unsafe fn persist(&mut self) {
        self.cfg = config(&self.file);
        for (k, v) in [
            ("quebra", self.wrap),
            ("numeros", self.numbers),
            ("recuo", self.indent),
            ("espacos", self.spaces),
            ("claro", self.light),
        ] {
            setting(&mut self.cfg, k, if v { "1" } else { "0" })
        }
        setting(&mut self.cfg, "tab", &num(self.tab));
        setting(&mut self.cfg, "fonte", &self.font);
        if !write(&self.file, self.cfg.as_bytes()) {
            alert("Não foi possível gravar preferências.")
        }
        self.apply()
    }
    unsafe fn msg(&self, to: Id, win: Id, kind: &str, args: [Id; 5], mask: i64) {
        let mut e = [0; 24];
        e[0] = 33;
        e[3] = self.d as Id;
        e[4] = win;
        e[5] = self.atom(kind);
        e[6] = 32;
        for i in 0..5 {
            e[7 + i] = args[i]
        }
        XSendEvent(self.d, to, 0, mask, &mut e);
    }
    unsafe fn cmd(&mut self, m: &mut Doc, k: &str) -> bool {
        match k {
            "sair" => return !m.confirm(),
            "novo" => spawn(""),
            "abrir" | "abrirenc" => {
                let (r, p) = dlg(&["--getopenfilename", &m.path]);
                if r == 0 && !p.is_empty() {
                    let mut enc = String::new();
                    if k == "abrirenc" {
                        let Some(v) = ask("Codificação de leitura", "UTF-8") else { return true };
                        enc = v
                    }

                    if m.confirm() && m.load(&p, &enc) {
                        self.first = 0;
                        self.skip = 0;
                        self.horiz = 0
                    }
                }
            }
            "fechar" => {
                if m.confirm() {
                    m.load("", "");
                }
            }
            "salvar" | "como" => {
                m.save(k == "como");
            }
            "enc" => {
                if let Some(s) = ask("Codificação de saída (UTF-8, ISO-8859-1, WINDOWS-1252…)", &m.enc) {
                    let t = s.to_ascii_uppercase();
                    if !t.is_empty() && !t.contains('/') && convert("A".as_bytes(), &t, "UTF-8").is_some() {
                        m.enc = t;
                        m.bom = false;
                        m.changed_format()
                    } else {
                        alert("Codificação inválida.")
                    }
                }
            }
            "eol" => {
                if let Some(s) = ask("Fim de linha (LF, CR ou CRLF)", EOLS[m.eol]) {
                    if let Some(i) = EOLS.iter().position(|&v| v == s.to_ascii_uppercase()) {
                        m.eol = i;
                        m.changed_format()
                    }
                }
            }
            "stats" => {
                let (a, b) = m.sel();
                let mut s = cat(&["Documento\n", &stats(&m.s)]);
                if a != b {
                    s.push_str("\n\nSeleção\n");
                    s.push_str(&stats(&m.s[a..b]))
                }
                alert(&s)
            }
            "print" | "preview" => print_doc(m, k == "preview"),
            "undo" | "redo" => m.history(k == "redo"),
            "copy" | "cut" => {
                let (a, b) = m.sel();
                if a != b {
                    if b - a > 16 * 1024 * 1024 {
                        alert("Seleção maior que o limite da transferência X11. Copie em partes.");
                        return true;
                    }

                    self.copy = m.s[a..b].into();
                    XSetSelectionOwner(self.d, self.clip, self.w, 0);
                    if k == "cut" {
                        m.edit("")
                    }
                }
            }
            "paste" if !self.copy.as_bytes().contains(&13) && XGetSelectionOwner(self.d,self.clip)==self.w => m.edit(&self.copy),
            "paste" => XConvertSelection(self.d, self.clip, self.atom("UTF8_STRING"), self.atom("NITROPAD_PASTE"), self.w, 0),
            "all" => {
                m.go(0, false);
                m.pos = m.s.len()
            }
            "del" | "back" => {
                if m.pos == m.anchor {
                    m.anchor = if k == "del" { next(&m.s, m.pos) } else { prev(&m.s, m.pos) }
                }
                m.edit("")
            }
            "jump" => {
                if let Some(v) = ask("Ir à linha", &num(m.line(m.pos) + 1)) {
                    if let Ok(n) = v.parse::<usize>() {
                        m.go(m.start(n.clamp(1, m.lines.len()) - 1), false)
                    }
                }
            }
            "case" => m.case = !m.case,
            "buscar" | "prev" | "next" | "replace" | "allrep" => {
                if !matches!(k, "prev" | "next") || m.query.is_empty() {
                    let (a, b) = m.sel();
                    let Some(q) = ask("Localizar", if a != b && b - a < 200 { &m.s[a..b] } else { &m.query }) else { return true };
                    if q.is_empty() {
                        return true;
                    }
                    m.query = q;
                }

                if matches!(k, "replace" | "allrep") {
                    let Some(v) = ask("Substituir por", &m.rep) else { return true };
                    m.rep = v;

                    if k == "allrep" {
                        let n = m.replace_all();
                        alert(&cat(&[&num(n), " substituições."]))
                    } else {
                        let mut from = 0;
                        let mut found = false;
                        while let Some((x, y)) = m.find(from, m.s.len(), false) {
                            found = true;
                            m.go(x, false);
                            m.pos = y;
                            self.reveal(m);
                            self.draw(m);
                            match dlg(&["--yesnocancel", "Substituir esta ocorrência?"]).0 {
                                0 => {
                                    m.edit(&m.rep.clone());
                                    from = m.pos
                                }
                                1 => from = y,
                                _ => break,
                            }
                        }
                        if !found {
                            alert("Nenhuma ocorrência.")
                        }
                    }
                } else if !m.search(k == "prev") {
                    alert("Nenhuma ocorrência.")
                }
            }
            "font" | "tab" | "wrap" | "indent" | "numbers" | "light" | "spaces" | "zoom+" | "zoom-" => {
                match k {
                    "font" => {
                        if let Some(f) = ask("Família e tamanho da fonte", &self.font) {
                            if !f.is_empty() {
                                self.font = f
                            }
                        }
                    }
                    "zoom+" | "zoom-" => {
                        let (f, n) = self.font.rsplit_once(' ').unwrap_or((&self.font, "12"));
                        let sz = n.parse::<i32>().unwrap_or(12).saturating_add(if k == "zoom+" { 1 } else { -1 }).clamp(6, 60);
                        self.font = cat(&[f, " ", &num(sz as usize)])
                    }
                    "tab" => {
                        if let Some(s) = ask("Largura da tabulação (1 a 32)", &num(self.tab)) {
                            self.tab = s.parse::<usize>().unwrap_or(self.tab).clamp(1, 32)
                        }
                    }
                    "wrap" => self.wrap = !self.wrap,
                    "indent" => self.indent = !self.indent,
                    "numbers" => self.numbers = !self.numbers,
                    "light" => self.light = !self.light,
                    _ => self.spaces = !self.spaces,
                }
                self.persist()
            }
            "top" => {
                self.top = !self.top;
                self.msg(XDefaultRootWindow(self.d), self.w, "_NET_WM_STATE", [self.top as Id, self.atom("_NET_WM_STATE_ABOVE"), 0, 1, 0], (1 << 19) | (1 << 20))
            }
            "config" => spawn(&self.file),
            "reload" => {
                self.cfg = config(&self.file);
                self.settings(m)
            }
            "about" => alert("NitroPad Ultra Lite 1.0\nEditor em Rust · X11 / XWayland\nPango e Cairo"),
            "help" => alert("Ctrl+S salva · Ctrl+F busca · F3 repete\nCtrl+H substitui · Ctrl+J vai à linha\nCtrl+Tab ajusta tabulação · Ctrl+T fixa a janela\nCtrl + ou − altera a fonte · F5 recarrega preferências\nShift + setas seleciona · Tab recua blocos"),
            _ => (),
        }

        true
    }

    unsafe fn handle(&mut self, m: &mut Doc, e: &mut Event) -> bool {
        let state = e[10] as u32;
        let shift = state & 1 != 0;
        let ctrl = state & 4 != 0;
        let mut sym = 0;
        let mut b = [0i8; 128];
        let mut status = 0;
        let len = if self.ic.is_null() {
            XLookupString(e, b.as_mut_ptr(), 128, &mut sym, NIL)
        } else {
            Xutf8LookupString(self.ic, e, b.as_mut_ptr(), 128, &mut sym, &mut status)
        };
        // Ordinary text needs neither key-name lookup nor shortcut parsing.
        if !self.prefix
            && self.menu == 5
            && !ctrl
            && state & 8 == 0
            && len > 0
            && len <= 128
            && status != -1
        {
            if let Ok(t) = str::from_utf8(slice::from_raw_parts(b.as_ptr().cast(), len as usize)) {
                if !t.chars().any(char::is_control) {
                    m.edit(t);
                    self.goal = -1;
                    return true;
                }
            }
        }
        let key = copy(XKeysymToString(sym));
        let ks = key.strip_prefix("KP_").unwrap_or(&key);
        let mut k = ks.to_ascii_lowercase();
        if self.menu < 5 {
            self.menu = 5;
            if ks == "Escape" {
                return true;
            }
        }
        if self.emacs != 0 {
            if self.prefix {
                if k.starts_with("control_") || k.starts_with("shift_") {
                    return true;
                }
                self.prefix = false;
                let cmd = match (k.as_str(), ctrl) {
                    ("f" | "v", true) | ("d", false) => "abrir",
                    ("s", _) => "salvar",
                    ("w", true) => "como",
                    ("c", true) => "sair",
                    ("k", false) => "fechar",
                    ("u", false) => "undo",
                    ("h", false) => "all",
                    _ => "",
                };
                return self.cmd(m, cmd);
            }
            if ctrl {
                match k.as_str() {
                    "x" => {
                        self.prefix = true;
                        return true;
                    }
                    "s" => return self.cmd(m, "buscar"),
                    "r" => return self.cmd(m, "prev"),
                    "w" => return self.cmd(m, "cut"),
                    "y" => return self.cmd(m, "paste"),
                    "underscore" => return self.cmd(m, "undo"),
                    _ => (),
                }
            }
            if state & 8 != 0 {
                match k.as_str() {
                    "percent" => return self.cmd(m, "replace"),
                    "g" => return self.cmd(m, "jump"),
                    _ => (),
                }
            }
        }
        if ctrl && ks == "Insert" {
            return self.cmd(m, "copy");
        }
        if shift && ks == "Insert" {
            return self.cmd(m, "paste");
        }
        if shift && ks == "Delete" {
            return self.cmd(m, "cut");
        }
        if state & 8 != 0 && !ctrl {
            self.menu = match k.as_str() {
                "a" => 0,
                "e" => 1,
                "b" => 2,
                "o" => 3,
                "j" => 4,
                _ => 5,
            };
            return true;
        }
        if ctrl && self.emacs == 1 {
            k = match k.as_str() {
                "a" => "home",
                "e" => "end",
                "b" => "left",
                "f" => "right",
                "p" => "up",
                "n" => "down",
                "d" => "delete",
                "h" => "backspace",
                _ => &k,
            }
            .into()
        }
        let action = if ctrl {
            match k.as_str() {
                "s" if shift => "como",
                "s" => "salvar",
                "o" => "abrir",
                "n" => "novo",
                "q" => "sair",
                "w" => "fechar",
                "a" => "all",
                "x" => "cut",
                "c" => "copy",
                "v" => "paste",
                "z" if shift => "redo",
                "z" => "undo",
                "y" => "redo",
                "p" if shift => "preview",
                "p" => "print",
                "f" => "buscar",
                "r" | "h" => "replace",
                "j" => "jump",
                "g" if shift => "prev",
                "g" => "next",
                "t" => "top",
                "tab" => "tab",
                "plus" | "equal" | "add" => "zoom+",
                "minus" | "subtract" => "zoom-",
                _ => "",
            }
        } else {
            match k.as_str() {
                "f3" if shift => "prev",
                "f3" => "next",
                "f5" => "reload",
                _ => "",
            }
        };
        let mapped = if ctrl {
            conf(&self.cfg, &cat(&["tecla.", &k]), action)
        } else {
            action
        };
        if !mapped.is_empty() {
            return self.cmd(m, &String::from(mapped));
        }
        let (a, z) = m.sel();
        let ln = m.line(m.pos);
        let mut pos = m.pos;
        match k.as_str() {
            "left" | "right" => {
                let left = k == "left";
                if !shift && a != z {
                    pos = if left { a } else { z }
                } else if ctrl && self.emacs == 0 {
                    if left {
                        while pos > 0 && !word(m.s[..pos].chars().next_back().unwrap()) {
                            pos = prev(&m.s, pos)
                        }
                        while pos > 0 && word(m.s[..pos].chars().next_back().unwrap()) {
                            pos = prev(&m.s, pos)
                        }
                    } else {
                        while pos < m.s.len() && word(m.s[pos..].chars().next().unwrap()) {
                            pos = next(&m.s, pos)
                        }
                        while pos < m.s.len() && !word(m.s[pos..].chars().next().unwrap()) {
                            pos = next(&m.s, pos)
                        }
                    }
                } else {
                    pos = if left {
                        prev(&m.s, pos)
                    } else {
                        next(&m.s, pos)
                    }
                }
                m.go(pos, shift)
            }
            "home" | "end" => {
                let home = k == "home";
                m.go(
                    match (home, ctrl && self.emacs == 0) {
                        (true, true) => 0,
                        (false, true) => m.s.len(),
                        (true, false) => m.start(ln),
                        _ => m.end(ln),
                    },
                    shift,
                )
            }
            "up" | "down" | "prior" | "next" | "page_up" | "page_down" => {
                let up = matches!(k.as_str(), "up" | "prior" | "page_up");
                let page = !matches!(k.as_str(), "up" | "down");
                let height = self.line(m, ln);
                let [x, y, _, ch] = cursor(self.l, m.pos - m.start(ln));
                if self.goal < 0 {
                    self.goal = x
                }
                let mut n = ln;
                let mut yy =
                    y + ch / 2 + (if up { -1 } else { 1 }) * if page { self.area() } else { ch };
                let mut h = height;
                while yy < 0 && n > 0 {
                    n -= 1;
                    yy += self.line(m, n)
                }
                while yy >= h && n + 1 < m.lines.len() {
                    yy -= h;
                    n += 1;
                    h = self.line(m, n)
                }
                self.line(m, n);
                let (mut idx, mut tr) = (0, 0);
                pango_layout_xy_to_index(
                    self.l,
                    self.goal * 1024,
                    yy.max(0) * 1024,
                    &mut idx,
                    &mut tr,
                );
                pos = m.start(n) + idx as usize;
                for _ in 0..tr {
                    pos = next(&m.s, pos)
                }
                m.go(pos.min(m.end(n)), shift);
                return true;
            }
            "backspace" => return self.cmd(m, "back"),
            "delete" => return self.cmd(m, "del"),
            "return" | "enter" => {
                let prefix = &m.s[m.start(m.line(a))..a];
                let ws = if self.indent {
                    &prefix[..prefix.bytes().take_while(|b| matches!(b, 32 | 9)).count()]
                } else {
                    ""
                };
                m.edit(&(String::from("\n") + ws))
            }
            "tab" | "iso_left_tab" => {
                let unit = if self.spaces {
                    " ".repeat(self.tab)
                } else {
                    "\t".into()
                };
                m.indent(shift, &unit)
            }
            "escape" => {
                m.high = false;
                m.go(pos, false)
            }
            _ if !ctrl && len > 0 && len <= 128 && status != -1 => {
                if let Ok(s) =
                    str::from_utf8(slice::from_raw_parts(b.as_ptr().cast(), len as usize))
                {
                    if !s.chars().any(char::is_control) {
                        m.edit(s)
                    }
                }
            }
            _ => (),
        }
        self.goal = -1;
        true
    }
}
unsafe fn selection(v: &Ui, e: &Event) {
    let d = v.d;
    let targets = XInternAtom(d, c"TARGETS".as_ptr(), 0);
    let utf = XInternAtom(d, c"UTF8_STRING".as_ptr(), 0);
    let mut res = [0; 24];
    res[0] = 31;
    res[3] = d as u64;
    res[4] = e[5];
    res[5] = e[6];
    res[6] = e[7];
    res[8] = e[9];
    let p = if e[8] == 0 { e[7] } else { e[8] };
    if e[7] == targets {
        XChangeProperty(d, e[5], p, 4, 32, 0, [targets, utf, 31].as_ptr().cast(), 3);
        res[7] = p
    } else if e[7] == utf || e[7] == 31 {
        // Split X11 property writes at the connection's request size.
        for (i, part) in v
            .copy
            .as_bytes()
            .chunks((XMaxRequestSize(d) as usize - 64) * 4)
            .enumerate()
        {
            XChangeProperty(
                d,
                e[5],
                p,
                e[7],
                8,
                if i == 0 { 0 } else { 2 },
                part.as_ptr().cast(),
                part.len() as i32,
            );
        }
        res[7] = p
    }
    XSendEvent(d, e[5], 0, 0, &mut res);
}
unsafe fn prop_bytes(d: P, w: Id, prop: Id, del: i32) -> (Id, Vec<u8>) {
    let (mut ty, mut fmt, mut n, mut left, mut p) = (0, 0, 0, 0, NIL);
    if XGetWindowProperty(
        d, w, prop, 0, 4194304, del, 0, &mut ty, &mut fmt, &mut n, &mut left, &mut p,
    ) != 0
        || p.is_null()
    {
        return (0, Vec::new());
    }
    let size = if fmt == 32 { 8 } else { fmt as usize / 8 };
    let data = if left == 0 {
        slice::from_raw_parts(p.cast(), n as usize * size).to_vec()
    } else {
        Vec::new()
    };
    XFree(p);
    (ty, data)
}
impl Ui {
    unsafe fn received(&mut self, m: &mut Doc, e: &Event) {
        let drop = e[5] == self.atom("XdndSelection");
        let mut ok = false;
        if e[7] != 0 {
            let (t, mut v) = prop_bytes(self.d, self.w, e[7], 1);
            if !drop && t == self.atom("INCR") {
                self.incr = true;
                self.paste.clear()
            } else if let Ok(s) = str::from_utf8(&v) {
                if !s.is_empty() && !s.contains('\0') {
                    if drop && e[6] == self.atom("text/uri-list") {
                        for uri in s.lines().filter(|l| l.starts_with("file:")) {
                            let p = g_filename_from_uri(c(uri).as_ptr(), NIL, NIL);
                            if !p.is_null() {
                                let path = copy(p);
                                g_free(p);
                                spawn(&path);
                                ok = true
                            }
                        }
                    } else {
                        normalize(&mut v,false);
                        m.edit(str::from_utf8_unchecked(&v));
                        ok = true
                    }
                }
            }
        }
        if drop {
            self.msg(
                self.drop_src,
                self.drop_src,
                "XdndFinished",
                [self.w, ok as Id, self.atom("XdndActionCopy"), 0, 0],
                0,
            )
        }
    }
    unsafe fn xdnd(&mut self, e: &Event) {
        let a = e[5];
        let src = e[7];
        let cp = self.atom("XdndActionCopy");
        if a == self.atom("XdndEnter") {
            self.drop_src = src;
            let offered: Vec<Id> = if e[8] & 1 != 0 {
                prop_bytes(self.d, src, self.atom("XdndTypeList"), 0)
                    .1
                    .chunks_exact(8)
                    .map(|b| Id::from_ne_bytes(b.try_into().unwrap()))
                    .collect()
            } else {
                e[9..12].to_vec()
            };
            self.drop_target = [
                "text/uri-list",
                "UTF8_STRING",
                "text/plain;charset=utf-8",
                "text/plain",
            ]
            .iter()
            .map(|s| self.atom(s))
            .find(|t| offered.contains(t))
            .unwrap_or(0)
        } else if a == self.atom("XdndPosition") {
            self.msg(
                src,
                src,
                "XdndStatus",
                [self.w, if self.drop_target != 0 { 3 } else { 2 }, 0, 0, cp],
                0,
            )
        } else if a == self.atom("XdndDrop") && self.drop_target != 0 {
            XConvertSelection(
                self.d,
                self.atom("XdndSelection"),
                self.drop_target,
                self.atom("NITROPAD_DND"),
                self.w,
                e[9],
            )
        }
    }
}
fn argument(args: &[String], k: &str) -> Option<String> {
    args.iter().enumerate().find_map(|(i, a)| {
        if a == k {
            args.get(i + 1).cloned()
        } else {
            a.strip_prefix(&(String::from(k) + "=")).map(String::from)
        }
    })
}
#[no_mangle]
unsafe extern "C" fn main(argc: i32, argv: *const S) -> i32 {
    setlocale(6, c"".as_ptr());
    let args: Vec<_> = slice::from_raw_parts(argv, argc as usize)
        .iter()
        .skip(1)
        .map(|p| copy(*p))
        .collect();
    if args
        .iter()
        .take_while(|a| a.as_str() != "--")
        .any(|s| s == "--version")
    {
        puts(c"NitroPad Ultra Lite 1.0".as_ptr());
        return 0;
    }
    if args
        .iter()
        .take_while(|a| a.as_str() != "--")
        .any(|s| s == "--help")
    {
        puts(c"nitropad [--codeset UTF-8] [--jump N] [--tab-width N] [arquivo | -]".as_ptr());
        return 0;
    }
    let mut path = String::new();
    let mut skip = false;
    let mut literal = false;
    for arg in &args {
        if literal {
            if path.is_empty() {
                path = arg.clone()
            } else {
                spawn(arg)
            }
            continue;
        }
        if arg == "--" {
            literal = true;
            continue;
        }
        if skip {
            skip = false;
            continue;
        }
        if matches!(arg.as_str(), "--jump" | "--codeset" | "--tab-width") {
            skip = true;
            continue;
        }
        if !arg.starts_with("--") {
            if path.is_empty() {
                path = arg.clone()
            } else {
                spawn(arg)
            }
        }
    }
    let root = copy(getenv(c"HOME".as_ptr())) + "/.config/nitropad";
    g_mkdir_with_parents(c(&root).as_ptr(), 0o700);
    let file = root + "/nitropad.conf";
    if !exists(&file) {
        write(&file, include_bytes!("nitropad.conf"));
    }
    let cfg = config(&file);
    let enc = argument(&args, "--codeset").unwrap_or_default();
    let mut m = Doc::default();
    if path.starts_with("file:") {
        let p = g_filename_from_uri(c(&path).as_ptr(), NIL, NIL);
        if p.is_null() {
            return 1;
        }
        path = copy(p);
        g_free(p)
    }
    if (path == "-" && !literal)
        || (args.is_empty() && isatty(0) == 0 && {
            let mut st = [0u64; 32];
            statx(0, c"".as_ptr(), 0x1000, 2, &mut st) == 0
                && matches!((st[3] >> 32) & 0xf000, 0x1000 | 0x8000)
        })
    {
        let mut v = Vec::new();
        let mut b = [0u8; 8192];
        loop {
            let n = read(0, b.as_mut_ptr().cast(), 8192);
            if n == 0 {
                break;
            }
            if n < 0 {
                return 1;
            }
            v.extend_from_slice(&b[..n as usize])
        }
        let Some((s, en, e, bom)) = decode(v, &enc) else {
            return 1;
        };
        m.s = s.into();
        m.enc = en;
        m.eol = e;
        m.bom = bom;
        m.index();
        if !m.s.is_empty() {
            m.changed_format()
        }
    } else if !m.load(&path, &enc) {
        return 1;
    }
    if let Some(n) = argument(&args, "--jump").and_then(|v| v.parse::<usize>().ok()) {
        m.go(m.start(n.clamp(1, m.lines.len()) - 1), false)
    }
    let d = XOpenDisplay(NIL);
    if d.is_null() {
        return 1;
    }
    let width = int(&cfg, "largura", 780).clamp(420, 4096) as i32;
    let height = int(&cfg, "altura", 520).clamp(410, 3000) as i32;
    let w = XCreateSimpleWindow(
        d,
        XDefaultRootWindow(d),
        0,
        0,
        width,
        height,
        0,
        0,
        0x111721,
    );
    let mut del = XInternAtom(d, c"WM_DELETE_WINDOW".as_ptr(), 0);
    XSetWMProtocols(d, w, &mut del, 1);
    XSelectInput(d, w, 1 | 4 | 8 | 256 | 32768 | 131072 | 2097152 | 4194304);
    XSetLocaleModifiers(c"".as_ptr());
    let im = XOpenIM(d, NIL, NIL, NIL);
    let ic = if im.is_null() {
        NIL
    } else {
        XCreateIC(
            im,
            c"inputStyle".as_ptr(),
            0x408u64,
            c"clientWindow".as_ptr(),
            w,
            c"focusWindow".as_ptr(),
            w,
            NIL,
        )
    };
    let surf = cairo_xlib_surface_create(d, w, XDefaultVisual(d, XDefaultScreen(d)), width, height);
    let cr = cairo_create(surf);
    let mut u = Ui {
        d,
        w,
        cr,
        surf,
        l: pango_cairo_create_layout(cr),
        small: pango_cairo_create_layout(cr),
        ic,
        width,
        height,
        cfg,
        file,
        font: String::new(),
        cols: [0; 7],
        margin: 0,
        lh: 0,
        tab: 4,
        wrap: true,
        numbers: true,
        indent: true,
        spaces: false,
        light: false,
        top: false,
        first: 0,
        skip: 0,
        horiz: 0,
        menu: 5,
        drag: false,
        rows: Vec::new(),
        copy: String::new(),
        clip: XInternAtom(d, c"CLIPBOARD".as_ptr(), 0),
        goal: -1,
        emacs: 0,
        prefix: false,
        last_title: String::new(),
        paste: Vec::new(),
        incr: false,
        drop_target: 0,
        drop_src: 0,
    };
    XChangeProperty(
        d,
        w,
        u.atom("XdndAware"),
        4,
        32,
        0,
        [5u64].as_ptr().cast(),
        1,
    );
    u.settings(&mut m);
    if let Some(n) = argument(&args, "--tab-width").and_then(|v| v.parse::<usize>().ok()) {
        u.tab = n.clamp(1, 32);
        u.apply()
    }
    XMapWindow(d, w);
    u.reveal(&m);
    let mut last = 0;
    let mut lastpos = usize::MAX;
    let mut pending = 0;
    loop {
        if pending > 0 && (pending >= 16 || XEventsQueued(d, 0) == 0) {
            u.reveal(&m);
            u.draw(&m);
            pending = 0
        }
        let mut e = [0; 24];
        XNextEvent(d, &mut e);
        if XFilterEvent(&mut e, 0) != 0 {
            continue;
        }
        let (x, y) = (e[8] as i32, (e[8] >> 32) as i32);
        let mut follow = false;
        match e[0] as i32 {
            33 if e[7] == del => {
                if m.confirm() {
                    break;
                }
            }
            33 => {
                u.xdnd(&e);
                continue;
            }
            17 => break,
            9 | 10 => {
                if !ic.is_null() {
                    if e[0] == 9 {
                        XSetICFocus(ic)
                    } else {
                        XUnsetICFocus(ic)
                    }
                }
                continue;
            }
            28 => {
                if u.incr && e[7] as i32 == 0 && e[5] == u.atom("NITROPAD_PASTE") {
                    let (_, data) = prop_bytes(d, w, e[5], 1);
                    if !data.is_empty() {
                        u.paste.extend_from_slice(&data);
                        continue;
                    }
                    u.incr = false;
                    normalize(&mut u.paste,false);
                    if let Ok(v) = str::from_utf8(&u.paste) {
                        if !v.contains('\0') {
                            m.edit(v)
                        }
                    }
                    u.paste = Vec::new();
                    follow = true
                } else {
                    continue;
                }
            }
            30 => {
                selection(&u, &e);
                continue;
            }
            31 => {
                u.received(&mut m, &e);
                follow = true
            }
            22 => {
                let (a, b) = (e[7] as i32, (e[7] >> 32) as i32);
                if (a, b) == (u.width, u.height) {
                    continue;
                }
                u.width = a;
                u.height = b;
                cairo_xlib_surface_set_size(surf, a, b);
                follow = true
            }
            12 => {
                if e[7] as i32 != 0 {
                    continue;
                }
            }
            2 => {
                let n = m.line(m.pos);
                let old = (m.rev,m.pos);
                let dirty=m.dirty();
                let rows = m.lines.len();
                let fast = pending == 0
                    && u.menu == 5
                    && !m.high
                    && !u.prefix
                    && m.pos == m.anchor
                    && e[10] & 12 == 0
                    && u.width > 440;
                if !u.handle(&mut m, &mut e) {
                    break;
                }
                if fast
                    && (m.rev,m.pos) != old
                    && m.dirty()==dirty && !m.high
                    && m.pos == m.anchor
                    && m.lines.len() == rows
                    && m.line(m.pos) == n
                    && XEventsQueued(d, 0) == 0
                {
                    if let Some(&(_, y, h)) = u.rows.iter().find(|r| r.0 == n) {
                        if u.line(&m, n) == h {
                            let caret = cursor(u.l, m.pos - m.start(n));
                            let [x, yy, _, ch] = caret;
                            if x >= u.horiz
                                && x - u.horiz < u.width - u.left() - 16
                                && y + yy >= 42
                                && y + yy + ch < u.height - 31
                            {
                                u.refresh(&m, n, y, h, caret);
                                continue;
                            }
                        }
                    }
                }
                pending += 1;
                continue;
            }
            4 => {
                u.goal = -1;
                let button = e[10] >> 32;
                if button == 4 || button == 5 {
                    u.scroll(&m, if button == 4 { -3 * u.lh } else { 3 * u.lh })
                } else if y < 40 {
                    let i = (x.max(0) / 80) as usize;
                    u.menu = if i < 5 && i != u.menu { i } else { 5 }
                } else if u.menu < 5 {
                    let i = u.menu;
                    let mx = u.mx();
                    u.menu = 5;
                    if x >= mx && x < mx + 249 && y >= 44 {
                        if let Some(s) = MENUS[i].1.lines().nth(((y - 44) / 27) as usize) {
                            if !u.cmd(&mut m, s.split_once('|').unwrap().1) {
                                break;
                            }
                            follow = true
                        }
                    }
                } else if x >= u.width - 12 {
                    u.first = ((y.max(0) as usize * m.lines.len()) / u.height.max(1) as usize)
                        .min(m.lines.len() - 1);
                    u.skip = 0
                } else if button == 1 {
                    let p = u.hit(&m, x, y);
                    m.go(p, e[10] & 1 != 0);
                    u.drag = true;
                    if p == lastpos && e[7].wrapping_sub(last) < 350 {
                        while m.anchor > 0 && word(m.s[..m.anchor].chars().next_back().unwrap()) {
                            m.anchor = prev(&m.s, m.anchor)
                        }
                        while m.pos < m.s.len() && word(m.s[m.pos..].chars().next().unwrap()) {
                            m.pos = next(&m.s, m.pos)
                        }
                    }
                    last = e[7];
                    lastpos = p;
                }
            }
            5 => {
                u.drag = false;
                continue;
            }
            6 if u.drag => {
                m.go(u.hit(&m, x, y), true);
                follow = true
            }
            _ => continue,
        }
        if follow || pending != 0 {
            u.reveal(&m);
            pending = 0
        }
        u.draw(&m)
    }
    0
}
