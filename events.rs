fn now() -> u64 {
    let mut d = [0u64; 2];
    unsafe {
        sys(228, 1, d.as_mut_ptr() as _, 0);
    }
    d[0] * 1000 + d[1] / 1000000
}
fn uri(path: &str) -> Option<String> {
    let mut b = path.strip_prefix("file://")?.as_bytes();
    if b.starts_with(b"localhost/") {
        b = &b[9..]
    }
    if !b.starts_with(b"/") {
        return None;
    }
    let mut v = Vec::new();
    while !b.is_empty() {
        if b[0] == 37 {
            let n = u8::from_str_radix(str::from_utf8(b.get(1..3)?).ok()?, 16).ok()?;
            if n == 0 {
                return None;
            }
            v.push(n);
            b = &b[3..]
        } else {
            v.push(b[0]);
            b = &b[1..]
        }
    }
    String::from_utf8(v).ok()
}
impl Ui {
    fn scroll(&mut self, m: &Doc, up: bool) {
        for _ in 0..3 {
            self.first = self.step(m, self.first, up)
        }
    }
    unsafe fn run(&mut self, m: &mut Doc) {
        let mut follow = true;
        let mut cursor_move = None;
        loop {
            if follow {
                self.reveal(m)
            }
            let changed = cursor_move.take().and_then(|(old, first, x)| {
                if (first, x) == (self.first, self.horiz) {
                    Some(old)
                } else {
                    None
                }
            });
            self.draw_rows(m, changed);
            follow = true;
            match self.screen.x.event(self.screen.copy.as_bytes()) {
                Event::Close => {
                    if m.confirm(&mut self.screen) {
                        break;
                    }
                }
                Event::Redraw => (),
                Event::Failure => self
                    .screen
                    .alert("Falha na transferência X11 ou seleção acima de 16 MiB."),
                Event::Paste(s) => m.edit(&s),
                Event::Drop(s) => {
                    for line in s.lines() {
                        if let Some(name) = uri(line) {
                            spawn(&name)
                        }
                    }
                }
                Event::Key(k, mods) => {
                    if (0xffe1..=0xffee).contains(&k) {
                        follow = false;
                        continue;
                    }
                    if self.menu < 5 {
                        let items = MENUS[self.menu].1;
                        let n = items.lines().count();
                        match k {
                            0xff51 | 0xff53 => {
                                self.menu = (self.menu + if k == 0xff51 { 4 } else { 1 }) % 5;
                                self.hover = 0;
                                continue;
                            }
                            0xff52 | 0xff54 => {
                                self.hover = (self.hover.min(n - 1)
                                    + if k == 0xff52 { n - 1 } else { 1 })
                                    % n;
                                continue;
                            }
                            0xff0d => {
                                let (_, cmd) = items
                                    .lines()
                                    .nth(self.hover.min(n - 1))
                                    .unwrap()
                                    .split_once('|')
                                    .unwrap();
                                self.menu = 5;
                                if !self.cmd(m, cmd) {
                                    break;
                                }
                                continue;
                            }
                            _ => (),
                        }
                    }
                    if k == 0xffbe {
                        self.cmd(m, "help");
                        continue;
                    }
                    if k == 0xff1b {
                        self.screen.dead = 0
                    }
                    let old = (m.line(m.pos), self.first, self.horiz);
                    let plain = matches!(k, 0xff51..=0xff54)
                        && mods == 0
                        && self.menu >= 5
                        && m.anchor == m.pos
                        && !m.high
                        && !self.prefix
                        && self.screen.dead == 0;
                    let rev = m.rev;
                    if !self.handle(m, k, mods) {
                        break;
                    }
                    if plain && m.rev == rev && m.anchor == m.pos && !m.high && self.menu >= 5 {
                        cursor_move = Some(old);
                    }
                }
                Event::Pointer(button, x, y, mods) => {
                    let bh = self.screen.height();
                    if button == 255 {
                        self.drag = false;
                        follow = false;
                        continue;
                    }
                    if button == 4 || button == 5 {
                        self.scroll(m, button == 4);
                        follow = false;
                        continue;
                    }
                    if button == 3 {
                        self.menu = 1;
                        self.hover = 0;
                        continue;
                    }
                    if button == 1 && y < bh {
                        let grid = self.menu_layout();
                        let i = (0..5)
                            .find(|&i| x >= grid[i] && x < grid[i + 1])
                            .unwrap_or(5);
                        self.menu = if i == self.menu { 5 } else { i };
                        self.hover = 0;
                        continue;
                    }
                    if self.menu < 5 {
                        let mx = self.menu_layout()[self.menu].min((self.screen.x.w - 302).max(0));
                        let items = MENUS[self.menu].1;
                        let row_h =
                            bh.min(((self.screen.x.h - bh) / items.lines().count() as i32).max(14));
                        let idx = ((y - bh) / row_h) as usize;
                        if x >= mx && x < mx + 302 && y >= bh {
                            if let Some(item) = items.lines().nth(idx) {
                                self.hover = idx;
                                if button == 1 {
                                    self.menu = 5;
                                    if !self.cmd(m, item.split_once('|').unwrap().1) {
                                        break;
                                    }
                                }
                                continue;
                            }
                        }
                        if button == 1 {
                            self.menu = 5
                        }
                        continue;
                    }
                    if button != 1 && !self.drag {
                        follow = false;
                        continue;
                    }
                    if x >= self.screen.x.w - 7 {
                        let ln = (((y - bh).max(0) as usize * m.line_count())
                            / ((self.screen.x.h - 2 * bh).max(1) as usize))
                            .min(m.line_count() - 1);
                        self.first = m.start(ln);
                        follow = false;
                        continue;
                    }
                    let row = (((y - bh - 6).max(0) as usize) / self.screen.body.h)
                        .min(self.rows.len().saturating_sub(1));
                    let Some(&(start, _)) = self.rows.get(row) else {
                        continue;
                    };
                    let p = self.index_at(m, start, x - self.left() + self.horiz);
                    self.goal = -1;
                    if button == 1 {
                        self.drag = true;
                        let time = now();
                        if self.last_click.0 == p && time - self.last_click.1 < 350 {
                            let mut a = p;
                            let mut b = p;
                            while a > 0 && word(m.s[..a].chars().next_back().unwrap()) {
                                a = prev(&m.s, a)
                            }
                            while b < m.s.len() && word(m.s[b..].chars().next().unwrap()) {
                                b = next(&m.s, b)
                            }
                            m.go(a, false);
                            m.go(b, true);
                            self.last_click = (0, 0);
                        } else {
                            m.go(p, mods & 1 != 0);
                            self.last_click = (p, time)
                        }
                    } else {
                        m.go(p, true)
                    }
                }
            }
        }
    }
}
#[no_mangle]
unsafe extern "C" fn start(stack: *const usize) -> ! {
    let argc = *stack;
    let args = stack.add(1) as *const *const i8;
    ENV = args.add(argc + 1) as usize;
    let mut paths = Vec::new();
    let mut jump = 1usize;
    let mut tab = None;
    let mut enc = String::new();
    let mut display: Option<&'static str> = None;
    let mut literal = false;
    let mut it = (1..argc).map(|i| {
        CStr::from_ptr(*args.add(i)).to_str().unwrap_or_else(|_| {
            msg(b"Esperado caminho UTF-8\n");
            exit(1)
        })
    });
    while let Some(s) = it.next() {
        if literal {
            paths.push(s);
            continue;
        }
        let (option, inline) = s.split_once('=').unwrap_or((s, ""));
        let mut argument = || {
            let value = if option.len() == s.len() {
                it.next().unwrap_or("")
            } else {
                inline
            };
            if value.is_empty() {
                msg(b"Falta valor para opcao. Consulte --help.\n");
                exit(1)
            }
            value
        };
        match option {
            "--" if s == "--" => literal = true,
            "--version" => {
                send(1, b"NitroPad Ultra Lite 1.1 Rust\n");
                exit(0)
            }
            "--help" => {
                send(
                    1,
                    b"nitropad [--display=:0] [--jump=N] [--tab-width=N] [--codeset=UTF-8] [arquivo... | -]\n",
                );
                exit(0)
            }
            "--jump" => jump = argument().parse().unwrap_or(1),
            "--tab-width" => {
                tab = Some(argument().parse::<usize>().unwrap_or_else(|_| {
                    msg(b"Largura de tabulacao invalida.\n");
                    exit(1)
                }))
            }
            "--codeset" => enc = argument().into(),
            "--display" => display = Some(argument()),
            _ => paths.push(s),
        }
    }
    let path = paths.first().copied().unwrap_or("");
    let path = uri(path).unwrap_or_else(|| path.into());
    for p in paths.iter().skip(1) {
        spawn(p)
    }
    let dir = format!("{}/.config", home());
    sys(83, c(&dir).as_ptr() as _, 0o700, 0);
    let dir = format!("{dir}/nitropad");
    sys(83, c(&dir).as_ptr() as _, 0o700, 0);
    let file = format!("{dir}/nitropad.conf");
    if !exists(&file) {
        write(&file, include_bytes!("nitropad.conf"));
    }
    let cfg = config(&file);
    let w = int(&cfg, "largura", 780).clamp(420, 4096) as i32;
    let h = int(&cfg, "altura", 520).clamp(410, 3000) as i32;
    let env = |key: &[u8]| {
        if key == b"DISPLAY=" {
            if let Some(value) = display {
                return value.as_bytes();
            }
        }
        getenv(key)
    };
    let Some(x) = x::X::connect(&env, w, h) else {
        msg(b"X11 local indisponivel.\n");
        exit(1)
    };
    let screen = Screen {
        x,
        body: Font::new(conf(&cfg, "fonte", "DejaVu Sans Mono 12")),
        small: Font::new(conf(&cfg, "interface", "Sans 10")),
        cols: [0; 7],
        copy: String::new(),
        dead: 0,
    };
    let mut u = Ui {
        screen,
        cfg,
        file,
        font: String::new(),
        margin: 0,
        tab: 4,
        wrap: false,
        numbers: false,
        indent: false,
        spaces: false,
        light: false,
        top: false,
        first: 0,
        skip: 0,
        horiz: 0,
        menu: 5,
        drag: false,
        goal: -1,
        emacs: 0,
        prefix: false,
        rows: Vec::new(),
        hover: 0,
        last_click: (0, 0),
        last_title: String::new(),
    };
    let mut m = Doc::default();
    u.settings(&mut m);
    let mut st = [0u64; 18];
    if !literal && path == "-"
        || argc == 1
            && sys(5, 0, st.as_mut_ptr() as _, 0) == 0
            && matches!(st[3] & 0xf000, 0x1000 | 0x8000)
    {
        let Some((s, en, e, bom)) = read_all(0).and_then(|v| decode(v, &enc)) else {
            exit(1)
        };
        m.s = s.into();
        m.enc = en;
        m.eol = e;
        m.bom = bom;
        m.index();
        if !m.s.is_empty() {
            m.changed_format()
        }
    } else if !m.load(&mut u.screen, &path, &enc) {
        exit(1)
    }
    m.go(m.start(jump.clamp(1, m.line_count()) - 1), false);
    if let Some(n) = tab {
        u.tab = n.clamp(1, 32)
    }
    u.run(&mut m);
    exit(0)
}
