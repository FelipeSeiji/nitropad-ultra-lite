use x::Event;
struct Screen {
    x: x::X,
    body: Font,
    small: Font,
    cols: [u32; 7],
    copy: String,
    dead: u32,
}
fn key_name(code: u32) -> String {
    match code {
        0xff51 => "Left",
        0xff52 => "Up",
        0xff53 => "Right",
        0xff54 => "Down",
        0xff50 => "Home",
        0xff57 => "End",
        0xff55 => "Prior",
        0xff56 => "Next",
        0xff08 => "BackSpace",
        0xff09 => "Tab",
        0xfe20 => "ISO_Left_Tab",
        0xff63 => "Insert",
        0xffff => "Delete",
        0xff0d | 0xff8d => "Return",
        0xff1b => "Escape",
        0xffbe => "F1",
        0xffc0 => "F3",
        0xffc2 => "F5",
        0xffe1 | 0xffe2 => "Shift_L",
        0xffe3 | 0xffe4 => "Control_L",
        43 | 0xffab => "plus",
        45 | 0xffad => "minus",
        61 => "equal",
        95 => "underscore",
        37 => "percent",
        _ => return char::from_u32(code).map_or(String::new(), |v| v.to_string()),
    }
    .into()
}
fn entries(text: &str) -> Vec<String> {
    let (dir, filter) = text.rsplit_once('/').unwrap_or((".", text));
    let dir = if dir.is_empty() { "/" } else { dir };
    let mut names = Vec::new();
    let fd = unsafe { sys(2, c(dir).as_ptr() as _, 65536 | 524288, 0) };
    if fd < 0 {
        return names;
    }
    let f = File(fd as _);
    let mut b = [0u8; 8192];
    loop {
        let n = unsafe { sys(217, f.0, b.as_mut_ptr() as _, b.len()) };
        if n <= 0 {
            break;
        }
        let mut i = 0;
        while i < n as usize {
            let len = u16::from_le_bytes([b[i + 16], b[i + 17]]) as usize;
            let e = &b[i..i + len];
            i += len;
            let Ok(name) = str::from_utf8(e[19..].split(|&c| c == 0).next().unwrap()) else {
                continue;
            };
            if name == "."
                || name.starts_with('.') && name != ".." && !filter.starts_with('.')
                || !name.starts_with(filter)
                || name.chars().any(char::is_control)
            {
                continue;
            }
            let p = format!("{}/{}", dir.trim_end_matches('/'), name);
            let mut val = if dir == "." && !text.contains('/') {
                name.to_string()
            } else {
                p
            };
            if e[18] == 4
                || matches!(e[18], 0 | 10) && stat(&val).is_some_and(|s| s[3] & 0xf000 == 0x4000)
            {
                val.push('/')
            }
            names.push(val)
        }
    }
    names.sort_unstable_by(|a, b| b.ends_with('/').cmp(&a.ends_with('/')).then(a.cmp(b)));
    names
}
impl Screen {
    fn character(&mut self, code: u32) -> Option<char> {
        if (0xfe50..=0xfe5b).contains(&code) {
            self.dead = code;
            return None;
        }
        let mut ch = match code {
            32..=126 | 160..=255 => char::from_u32(code)?,
            0x1000100..=0x110ffff => char::from_u32(code & 0xffffff)?,
            0xffb0..=0xffb9 => char::from_u32(48 + code - 0xffb0)?,
            0xffae => '.',
            0xffab => '+',
            0xffad => '-',
            0xffaa => '*',
            0xffaf => '/',
            _ => return None,
        };
        let pairs = match self.dead {
            0xfe50 => "aàeèiìoòuùAÀEÈIÌOÒUÙ `",
            0xfe51 => "aáeéiíoóuúAÁEÉIÍOÓUÚcçCÇ ´",
            0xfe52 => "aâeêiîoôuûAÂEÊIÎOÔUÛ ^",
            0xfe53 => "aãoõnñAÃOÕNÑ ~",
            0xfe57 => "aäeëiïoöuüAÄEËIÏOÖUÜ ¨",
            0xfe5b => "cçCÇ ¸",
            _ => "",
        };
        self.dead = 0;
        let mut it = pairs.chars();
        while let (Some(k), Some(v)) = (it.next(), it.next()) {
            if k == ch {
                ch = v;
                break;
            }
        }
        Some(ch)
    }
    fn height(&self) -> i32 {
        self.small.h as i32 + 12
    }
    fn bar(&mut self, x: i32, y: i32, w: i32, text: &str, fg: usize, bg: usize) {
        let mut b = Band::new(w, self.height() as usize, self.cols[bg]);
        b.text(&mut self.small, 10, text, self.cols[fg]);
        b.show(&mut self.x, x, y);
    }
    fn alert(&mut self, s: &str) {
        self.dlg(&["--msgbox", s]);
    }
    fn ask(&mut self, q: &str, default: &str) -> Option<String> {
        let (r, s) = self.dlg(&["--inputbox", q, default]);
        (r == 0).then_some(s)
    }
    fn dlg(&mut self, args: &[&str]) -> (i32, String) {
        let kind = args[0];
        let file = kind.contains("filename");
        let edit = file || kind == "--inputbox";
        let yes = kind.contains("yesno");
        let cancel = kind.ends_with("cancel");
        let label = match kind {
            "--getopenfilename" => "Abrir arquivo",
            "--getsavefilename" => "Salvar como",
            _ => args[1],
        };
        let mut val = if file {
            if args[1].is_empty() {
                format!("{}/", home())
            } else if kind == "--getopenfilename" {
                args[1]
                    .rsplit_once('/')
                    .map_or(String::new(), |(d, _)| format!("{d}/"))
            } else {
                args[1].into()
            }
        } else {
            args.get(2).copied().unwrap_or("").to_string()
        };
        let mut select = edit && !val.is_empty();
        let mut pos = val.len();
        let mut list = if file { entries(&val) } else { Vec::new() };
        let mut focus = None::<usize>;
        let mut offset = 0;
        let labels: &[&str] = if yes {
            if cancel {
                &["Sim", "Não", "Cancelar"]
            } else {
                &["Sim", "Não"]
            }
        } else if edit {
            &["Confirmar", "Cancelar"]
        } else {
            &["OK"]
        };
        loop {
            let h = self.height();
            let w = (self.x.w - 32).clamp(160, 570);
            let lines: Vec<_> = label.lines().collect();
            let count = if file {
                (self.x.h / h - 5).clamp(1, 9) as usize
            } else {
                0
            };
            let total = (lines.len() + count + edit as usize + 1) as i32 * h + 16;
            let x = (self.x.w - w) / 2;
            let y = ((self.x.h - total) / 2).max(0);
            self.x.fill(x - 2, y - 2, w + 4, total + 4, self.cols[4]);
            self.x.fill(x, y, w, total, self.cols[1]);
            let mut yy = y + 6;
            for line in &lines {
                self.bar(x, yy, w, line, 2, 1);
                yy += h
            }
            if edit {
                let mut display = val.clone();
                display.insert(pos, '|');
                let mut from = 0;
                while self.small.width(&display[from..=pos]) > w - 28 {
                    from = next(&display, from)
                }
                self.bar(
                    x + 6,
                    yy,
                    w - 12,
                    &display[from..],
                    2,
                    if select { 5 } else { 0 },
                );
                yy += h
            }
            let list_y = yy;
            if let Some(i) = focus {
                offset = offset.min(i).max((i + 1).saturating_sub(count))
            }
            for i in offset..offset + count {
                let name = list.get(i).map_or("", |p| {
                    p.strip_suffix('/')
                        .unwrap_or(p)
                        .rsplit('/')
                        .next()
                        .unwrap_or("")
                });
                let text = if list.get(i).is_some_and(|p| p.ends_with('/')) {
                    format!("▸ {name}/")
                } else {
                    format!("   {name}")
                };
                self.bar(
                    x + 6,
                    yy,
                    w - 12,
                    &text,
                    2,
                    if focus == Some(i) { 5 } else { 1 },
                );
                yy += h
            }
            let bw = w / labels.len() as i32;
            for (i, b) in labels.iter().enumerate() {
                self.bar(
                    x + i as i32 * bw + 4,
                    yy,
                    bw - 8,
                    b,
                    if i == 0 { 4 } else { 2 },
                    0,
                )
            }
            let mut result = None;
            let mut changed = false;
            match self.x.event(self.copy.as_bytes()) {
                Event::Close => result = Some(2),
                Event::Pointer(1, px, py, _) if px >= x && px < x + w => {
                    if py >= yy && py < yy + h {
                        result = Some(((px - x) / bw).min(labels.len() as i32 - 1))
                    } else if py >= list_y && py < yy {
                        let i = offset + ((py - list_y) / h) as usize;
                        if let Some(s) = list.get(i) {
                            val = s.clone();
                            pos = val.len();
                            changed = true;
                            select = false
                        }
                    }
                }
                Event::Pointer(button, _, _, _) if file && matches!(button, 4 | 5) => {
                    focus = None;
                    offset = if button == 4 {
                        offset.saturating_sub(3)
                    } else {
                        (offset + 3).min(list.len().saturating_sub(count))
                    }
                }
                Event::Paste(s) if edit => {
                    if select {
                        val.clear();
                        pos = 0
                    }
                    val.insert_str(pos, &s);
                    pos += s.len();
                    changed = true;
                    select = false
                }
                Event::Key(k, mods) => match k {
                    0xff1b => result = Some(2),
                    0xff0d | 0xff8d => result = Some(0),
                    115 | 83 | 121 if yes => result = Some(0),
                    110 | 78 if yes => result = Some(1),
                    0xff52 | 0xff54 | 0xff09 if file && !list.is_empty() => {
                        focus = Some(if k == 0xff52 {
                            focus.unwrap_or(1).saturating_sub(1)
                        } else {
                            focus.map_or(0, |v| v + 1).min(list.len() - 1)
                        });
                        select = false
                    }
                    97 if edit && mods & 4 != 0 => select = true,
                    118 if edit && mods & 4 != 0 => self.x.paste(),
                    0xff51 | 0xff53 | 0xff50 | 0xff57 if edit => {
                        pos = match k {
                            0xff51 => prev(&val, pos),
                            0xff53 => next(&val, pos),
                            0xff50 => 0,
                            _ => val.len(),
                        };
                        select = false;
                        focus = None
                    }
                    _ if edit && mods & 4 == 0 => {
                        let typed = self.character(k);
                        if typed.is_some() || k == 0xff08 || k == 0xffff {
                            if select {
                                val.clear();
                                pos = 0
                            } else if k == 0xff08 && pos > 0 {
                                let p = prev(&val, pos);
                                val.replace_range(p..pos, "");
                                pos = p
                            } else if k == 0xffff && pos < val.len() {
                                val.remove(pos);
                            }
                            if let Some(ch) = typed {
                                val.insert(pos, ch);
                                pos += ch.len_utf8()
                            }
                            select = false;
                            changed = true
                        }
                    }
                    _ => (),
                },
                _ => (),
            }
            if let Some(code) = result {
                if code == 0 && file {
                    if let Some(i) = focus {
                        val = list[i].clone()
                    }
                    if let Some(t) = val.strip_prefix("~/") {
                        val = format!("{}/{t}", home())
                    }
                    if val.is_empty()
                        || val.ends_with('/')
                        || stat(&val).is_some_and(|s| s[3] & 0xf000 == 0x4000)
                    {
                        if !val.is_empty() && !val.ends_with('/') {
                            val.push('/')
                        }
                        pos = val.len();
                        changed = true;
                        select = false
                    } else {
                        return (0, val);
                    }
                } else {
                    return (code, val);
                }
            }
            if changed && file {
                list = entries(&val);
                offset = 0;
                focus = None
            }
        }
    }
}
