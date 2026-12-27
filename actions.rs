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
            self.screen.alert("Não foi possível gravar preferências.")
        }
        self.apply()
    }
    unsafe fn cmd(&mut self, m: &mut Doc, k: &str) -> bool {
        match k {
            "sair" => return !m.confirm(&mut self.screen),
            "novo" => spawn(""),
            "abrir" | "abrirenc" => {
                let (r, p) = self.screen.dlg(&["--getopenfilename", &m.path]);
                if r == 0 && !p.is_empty() {
                    let mut enc = String::new();
                    if k == "abrirenc" {
                        let Some(v) = self.screen.ask("Codificação de leitura", "UTF-8") else { return true };
                        enc = v
                    }

                    if m.confirm(&mut self.screen) && m.load(&mut self.screen,&p, &enc) {
                        self.first = 0;
                        self.skip = 0;
                        self.horiz = 0
                    }
                }
            }
            "fechar" => {
                if m.confirm(&mut self.screen) {
                    m.load(&mut self.screen,"", "");
                }
            }
            "salvar" | "como" => {
                m.save(&mut self.screen,k == "como");
            }
            "enc" => {
                if let Some(s) = self.screen.ask("Codificação de saída (UTF-8, ISO-8859-1, WINDOWS-1252…)", &m.enc) {
                    let t = s.to_ascii_uppercase();
                    if !t.is_empty() && !t.contains('/') && convert("A".as_bytes(), &t, "UTF-8").is_some() {
                        m.enc = t;
                        m.bom = false;
                        m.changed_format()
                    } else {
                        self.screen.alert("Codificação inválida.")
                    }
                }
            }
            "eol" => {
                if let Some(s) = self.screen.ask("Fim de linha (LF, CR ou CRLF)", EOLS[m.eol]) {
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
                self.screen.alert(&s)
            }
            "print" | "preview" => print_doc(&mut self.screen,m, k == "preview",self.tab),
            "undo" | "redo" => m.history(k == "redo"),
            "copy" | "cut" => {
                let (a, b) = m.sel();
                if a != b {
                    if b - a > 16 * 1024 * 1024 {
                        self.screen.alert("Seleção maior que o limite da transferência X11. Copie em partes.");
                        return true;
                    }

                    self.screen.copy = m.s[a..b].into();
                    self.screen.x.own();
                    if k == "cut" {
                        m.edit("")
                    }
                }
            }
            "paste"=>self.screen.x.paste(),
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
                if let Some(v) = self.screen.ask("Ir à linha", &num(m.line(m.pos) + 1)) {
                    if let Ok(n) = v.parse::<usize>() {
                        m.go(m.start(n.clamp(1, m.line_count()) - 1), false)
                    }
                }
            }
            "case" => m.case = !m.case,
            "buscar" | "prev" | "next" | "replace" | "allrep" => {
                if !matches!(k, "prev" | "next") || m.query.is_empty() {
                    let (a, b) = m.sel();
                    let Some(q) = self.screen.ask("Localizar", if a != b && b - a < 200 { &m.s[a..b] } else { &m.query }) else { return true };
                    if q.is_empty() {
                        return true;
                    }
                    m.query = q;
                }

                if matches!(k, "replace" | "allrep") {
                    let Some(v) = self.screen.ask("Substituir por", &m.rep) else { return true };
                    m.rep = v;

                    if k == "allrep" {
                        let n = m.replace_all();
                        self.screen.alert(&cat(&[&num(n), " substituições."]))
                    } else {
                        let mut from = 0;
                        let mut found = false;
                        while let Some((x, y)) = m.find(from, m.s.len(), false) {
                            found = true;
                            m.go(x, false);
                            m.pos = y;
                            self.reveal(m);
                            self.draw(m);
                            match self.screen.dlg(&["--yesnocancel", "Substituir esta ocorrência?"]).0 {
                                0 => {
                                    m.edit(&m.rep.clone());
                                    from = m.pos
                                }
                                1 => from = y,
                                _ => break,
                            }
                        }
                        if !found {
                            self.screen.alert("Nenhuma ocorrência.")
                        }
                    }
                } else if !m.search(k == "prev") {
                    self.screen.alert("Nenhuma ocorrência.")
                }
            }
            "font" | "tab" | "wrap" | "indent" | "numbers" | "light" | "spaces" | "zoom+" | "zoom-" => {
                match k {
                    "font" => {
                        if let Some(f) = self.screen.ask("Família e tamanho da fonte", &self.font) {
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
                        if let Some(s) = self.screen.ask("Largura da tabulação (1 a 32)", &num(self.tab)) {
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
                self.screen.x.above(self.top)
            }
            "config" => spawn(&self.file),
            "reload" => {
                self.cfg = config(&self.file);
                self.settings(m)
            }
            "about" => self.screen.alert("NitroPad Ultra Lite 1.1\nRust · X11 / XWayland"),
            "help" => self.screen.alert("Ctrl+S salva · Ctrl+F busca · F3 repete\nCtrl+H substitui · Ctrl+J vai à linha\nCtrl+Tab ajusta tabulação · Ctrl+T fixa a janela\nCtrl + ou − altera a fonte · F5 recarrega preferências\nShift + setas seleciona · Tab recua blocos"),
            _ => (),
        }

        true
    }

    unsafe fn handle(&mut self, m: &mut Doc, code: u32, state: u32) -> bool {
        let shift = state & 1 != 0;
        let ctrl = state & 4 != 0;
        let key = key_name(code);
        let ks = key.as_str();
        let mut k = key.to_ascii_lowercase();
        if self.menu < 5 {
            self.menu = 5;
            if code == 65307 {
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
                self.vertical(m, up, page, shift);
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
            _ if !ctrl && state & 8 == 0 => {
                if let Some(ch) = self.screen.character(code) {
                    m.edit(ch.encode_utf8(&mut [0; 4]))
                }
            }
            _ => (),
        }
        self.goal = -1;
        true
    }
}
