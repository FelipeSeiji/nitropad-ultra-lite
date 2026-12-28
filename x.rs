use super::*;
fn u16at(p: &[u8], i: usize) -> usize {
    u16::from_le_bytes([p[i], p[i + 1]]) as _
}
fn num(p: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(p[i..i + 4].try_into().unwrap())
}
fn put(p: &mut [u8], i: usize, n: u32) {
    p[i..i + 4].copy_from_slice(&n.to_le_bytes())
}
fn pair(a: i32, b: i32) -> u32 {
    a as u16 as u32 | (b as u32) << 16
}
fn auth<'a>(b: &mut &'a [u8]) -> Option<&'a [u8]> {
    let n = u16::from_be_bytes(b.get(..2)?.try_into().ok()?) as usize;
    let val = b.get(2..2 + n)?;
    *b = &b[2 + n..];
    Some(val)
}
fn cookie(env: &dyn Fn(&[u8]) -> &'static [u8], display: &[u8]) -> Option<[u8; 16]> {
    let mut path = [0; 4096];
    let mut name = env(b"XAUTHORITY=");
    if name.is_empty() {
        let home = env(b"HOME=");
        let n = home.len().checked_sub(1)?;
        path.get_mut(..n)?.copy_from_slice(&home[..n]);
        path.get_mut(n..n + 12)?.copy_from_slice(b"/.Xauthority");
        name = &path;
    }
    let f = File::open(name)?;
    let mut buf = [0; 16384];
    let n = f.get(&mut buf);
    let mut s = &buf[..n];
    while s.len() > 2 {
        s = &s[2..];
        auth(&mut s)?;
        let id = auth(&mut s)?;
        let kind = auth(&mut s)?;
        let key = auth(&mut s)?;
        if id == display && kind == b"MIT-MAGIC-COOKIE-1" {
            return key.try_into().ok();
        }
    }
    None
}
pub enum Event {
    Redraw,
    Key(u32, u32),
    Pointer(u8, i32, i32, u8),
    Close,
    Paste(String),
    Drop(String),
    Failure,
}
pub struct X {
    root: u32,
    atoms: [u32; 15],
    dropper: u32,
    inc: bool,
    incoming: Vec<u8>,
    dropping: bool,
    fd: File,
    win: u32,
    keys: [u32; 512],
    del: u32,
    clipboard: u32,
    utf: u32,
    targets: u32,
    prop: u32,
    waiting: u8,
    pub w: i32,
    pub h: i32,
    buf: Vec<u8>,
    used: usize,
}
impl X {
    pub fn connect(env: &dyn Fn(&[u8]) -> &'static [u8], w: i32, h: i32) -> Option<Self> {
        let d = env(b"DISPLAY=")
            .strip_prefix(b":")?
            .split(|&b| b == 0 || b == 46)
            .next()?;
        if d.is_empty() || d.len() > 8 || !d.iter().all(u8::is_ascii_digit) {
            return None;
        }
        let mut a = [0u8; 110];
        a[0] = 1;
        let path = b"/tmp/.X11-unix/X";
        a[2..2 + path.len()].copy_from_slice(path);
        a[2 + path.len()..2 + path.len() + d.len()].copy_from_slice(d);
        let sock = unsafe { sys(41, 1, 0x80001, 0) };
        if sock < 0 {
            return None;
        }
        let fd = File(sock as _);
        if unsafe { sys(42, fd.0, a.as_ptr() as _, a.len()) } < 0 {
            return None;
        }
        let mut hello = [0u8; 48];
        hello[0] = 108;
        hello[2] = 11;
        if let Some(key) = cookie(env, d) {
            hello[6] = 18;
            hello[8] = 16;
            hello[12..30].copy_from_slice(b"MIT-MAGIC-COOKIE-1");
            hello[32..].copy_from_slice(&key);
            send(fd.0, &hello)
        } else {
            send(fd.0, &hello[..12])
        }
        let mut head = [0; 8];
        fd.exact(&mut head)?;
        if head[0] != 1 {
            return None;
        }
        let mut b = vec![0; 32768];
        fd.exact(b.get_mut(..4 * u16at(&head, 6))?)?;
        let off = 32 + ((u16at(&b, 16) + 3) & !3) + 8 * b[21] as usize;
        if off + 40 > b.len() || b[off + 38] != 24 || b[22] != 0 {
            return None;
        }
        let win = num(&b, 4);
        let root = num(&b, off);
        let first = b[26];
        let count = b[27] - first + 1;
        let mut x = X {
            fd,
            win,
            keys: [0; 512],
            del: 0,
            clipboard: 0,
            utf: 0,
            targets: 0,
            prop: 0,
            waiting: 0,
            w,
            h,
            root,
            atoms: [0; 15],
            dropper: 0,
            inc: false,
            incoming: Vec::new(),
            dropping: false,
            buf: vec![0; 1024],
            used: 0,
        };
        x.clipboard = x.atom(b"CLIPBOARD")?;
        x.utf = x.atom(b"UTF8_STRING")?;
        x.targets = x.atom(b"TARGETS")?;
        x.prop = x.atom(b"NITROPAD")?;
        for (i, name) in [
            "_NET_WM_STATE",
            "_NET_WM_STATE_ABOVE",
            "XdndAware",
            "XdndEnter",
            "XdndPosition",
            "XdndStatus",
            "XdndDrop",
            "XdndSelection",
            "XdndFinished",
            "text/uri-list",
            "XdndActionCopy",
            "INCR",
            "_NET_WM_NAME",
            "WM_CLASS",
            "WM_PROTOCOLS",
        ]
        .iter()
        .enumerate()
        {
            x.atoms[i] = x.atom(name.as_bytes())?;
        }
        let protocols = x.atom(b"WM_PROTOCOLS")?;
        x.del = x.atom(b"WM_DELETE_WINDOW")?;
        send(x.fd.0, &[101, 0, 2, 0, first, count, 0, 0]);
        let mut reply = [0; 32];
        x.fd.exact(&mut reply)?;
        let len = num(&reply, 4) as usize * 4;
        x.fd.exact(b.get_mut(..len)?)?;
        for i in 0..count as usize {
            let k = first as usize + i;
            let off = i * 4 * reply[1] as usize;
            x.keys[k] = num(&b, off);
            x.keys[256 + k] = if reply[1] > 1 { num(&b, off + 4) } else { 0 };
        }
        x.req(&[
            1 | 10 << 16,
            win,
            root,
            0,
            pair(w, h),
            1 << 16,
            0,
            2050,
            0x111721,
            1 | 4 | 8 | 256 | 32768 | 131072 | 4194304,
        ]);
        x.req(&[18 | 7 << 16, win, protocols, 4, 32, 1, x.del]);
        x.req(&[18 | 7 << 16, win, x.atoms[2], 4, 32, 1, 5]);
        x.req(&[18 | 11 << 16, win, x.atoms[13], 31, 8, 18]);
        x.flush();
        send(x.fd.0, b"nitropad\0NitroPad\0\0\0");
        x.req(&[55 | 4 << 16, win + 1, win, 0]);
        x.req(&[8 | 2 << 16, win]);
        x.flush();
        Some(x)
    }
    fn atom(&self, name: &[u8]) -> Option<u32> {
        let mut b = [0; 32];
        b[0] = 16;
        b[2] = (2 + name.len().div_ceil(4)) as u8;
        b[4] = name.len() as u8;
        b[8..8 + name.len()].copy_from_slice(name);
        send(self.fd.0, &b[..4 * b[2] as usize]);
        self.fd.exact(&mut b)?;
        Some(num(&b, 8))
    }
    pub fn flush(&mut self) {
        send(self.fd.0, &self.buf[..self.used]);
        self.used = 0
    }
    fn req(&mut self, fields: &[u32]) {
        if self.used + fields.len() * 4 > self.buf.len() {
            self.flush()
        }
        for &v in fields {
            put(&mut self.buf, self.used, v);
            self.used += 4
        }
    }
    pub fn title(&mut self, text: &[u8]) {
        let text = &text[..text.len().min(4096)];
        for (a, t) in [(39, 31), (self.atoms[12], self.utf)] {
            self.property(self.win, a, t, text)
        }
    }
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.req(&[56 | 4 << 16, self.win + 1, 4, color]);
        self.req(&[70 | 5 << 16, self.win, self.win + 1, pair(x, y), pair(w, h)])
    }
    pub fn pixels(&mut self, x: i32, y: i32, w: i32, pix: &[u32]) {
        if w <= 0 || pix.is_empty() {
            return;
        }
        // The band already owns the pixels. Send directly, without a staging copy.
        let step = (32744 / (4 * w as usize)).max(1);
        for (j, part) in pix.chunks(w as usize * step.max(1)).enumerate() {
            let n = part.len() * 4;
            self.req(&[
                72 | 512 | ((6 + part.len() as u32) << 16),
                self.win,
                self.win + 1,
                pair(w, part.len() as i32 / w),
                pair(x, y + (j * step) as i32),
                24 << 8,
            ]);
            self.flush();
            send(self.fd.0, unsafe {
                core::slice::from_raw_parts(part.as_ptr().cast(), n)
            });
        }
    }
    fn client(&mut self, dest: u32, window: u32, atom: u32, mask: u32, values: [u32; 5]) {
        self.req(&[25 | 11 << 16, dest, mask, 33 | 32 << 8, window, atom]);
        self.req(&values);
        self.flush()
    }
    pub fn above(&mut self, on: bool) {
        self.client(
            self.root,
            self.win,
            self.atoms[0],
            (1 << 19) | (1 << 20),
            [on as u32, self.atoms[1], 0, 1, 0],
        )
    }
    pub fn event(&mut self, clip: &[u8]) -> Event {
        loop {
            self.flush();
            let mut e = [0; 32];
            if self.fd.exact(&mut e).is_none() {
                exit(1)
            }
            if matches!(e[0] & 127, 12 | 22) {
                batch::damage(
                    self.fd.0,
                    &mut e,
                    if adaptive::pressure() != 0 { 512 } else { 192 },
                );
                if e[0] & 127 == 22 {
                    self.w = (u16at(&e, 20) as i32).clamp(1, 8000);
                    self.h = (u16at(&e, 22) as i32).clamp(1, 8000);
                }
                return Event::Redraw;
            }
            let kind = e[0] & 127;
            match kind {
                0 => {
                    if self.waiting != 0 {
                        self.waiting = 0;
                        return Event::Failure;
                    }
                }
                1 if self.waiting == 2 => {
                    if let Some(v) = self.receive(&e) {
                        return v;
                    }
                }
                2 => {
                    let mods = e[28] as u32;
                    let k = e[1] as usize;
                    let mut sym = self.keys[k];
                    if ((mods & 1 != 0) ^ (mods & 2 != 0 && (97..=122).contains(&sym)))
                        && self.keys[k + 256] != 0
                        && mods & 4 == 0
                    {
                        sym = self.keys[k + 256]
                    }
                    return Event::Key(sym, mods);
                }
                4 | 5 | 6 => {
                    return Event::Pointer(
                        if kind == 6 {
                            0
                        } else if kind == 5 {
                            255
                        } else {
                            e[1]
                        },
                        u16at(&e, 24) as i16 as i32,
                        u16at(&e, 26) as i16 as i32,
                        e[28],
                    )
                }
                28 if self.inc && e[16] == 0 && num(&e, 8) == self.prop && self.waiting == 1 => {
                    self.get_prop()
                }
                30 => self.selection(&e, clip),
                31 if self.waiting == 1 && num(&e, 8) == self.win => {
                    if num(&e, 20) != self.prop {
                        self.waiting = 0;
                        return Event::Failure;
                    }
                    self.get_prop()
                }
                33 => {
                    let t = num(&e, 8);
                    let src = num(&e, 12);
                    if t == self.atoms[14] && src == self.del {
                        return Event::Close;
                    }
                    if t == self.atoms[3] {
                        self.dropper = src
                    }
                    if t == self.atoms[4] && src == self.dropper {
                        self.client(
                            src,
                            src,
                            self.atoms[5],
                            0,
                            [self.win, 3, 0, 0, self.atoms[10]],
                        )
                    }
                    if t == self.atoms[6] && src == self.dropper && self.waiting == 0 {
                        self.dropping = true;
                        self.waiting = 1;
                        self.req(&[
                            24 | 6 << 16,
                            self.win,
                            self.atoms[7],
                            self.atoms[9],
                            self.prop,
                            num(&e, 20),
                        ])
                    }
                }
                _ => (),
            }
        }
    }
}
include!("clipboard.rs");
