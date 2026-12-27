impl X {
    pub fn own(&mut self) {
        self.req(&[22 | 4 << 16, self.win, self.clipboard, 0]);
        self.flush()
    }
    pub fn paste(&mut self) {
        if self.waiting == 0 {
            self.dropping = false;
            self.waiting = 1;
            self.req(&[
                24 | 6 << 16,
                self.win,
                self.clipboard,
                self.utf,
                self.prop,
                0,
            ]);
            self.flush()
        }
    }
    fn selection(&mut self, e: &[u8], bytes: &[u8]) {
        if num(e, 8) != self.win || num(e, 16) != self.clipboard {
            return;
        }
        let who = num(e, 12);
        let target = num(e, 20);
        let mut prop = num(e, 24);
        if prop == 0 {
            prop = target
        }
        if target == self.targets {
            self.req(&[18 | 8 << 16, who, prop, 4, 32, 2, self.targets, self.utf])
        } else if target == self.utf {
            self.property(who, prop, self.utf, bytes);
        } else {
            prop = 0
        }
        self.req(&[
            25 | 11 << 16,
            who,
            0,
            31,
            num(e, 4),
            who,
            self.clipboard,
            target,
            prop,
            0,
            0,
        ]);
        self.flush()
    }
    fn property(&mut self, win: u32, key: u32, ty: u32, b: &[u8]) {
        for (i, part) in b.chunks(128 * 1024).enumerate() {
            let n = part.len().div_ceil(4);
            self.req(&[
                18 | if i > 0 { 512 } else { 0 } | ((6 + n) as u32) << 16,
                win,
                key,
                ty,
                8,
                part.len() as u32,
            ]);
            self.flush();
            send(self.fd.0, part);
            send(self.fd.0, &[0; 3][..4 * n - part.len()])
        }
    }
    fn get_prop(&mut self) {
        self.waiting = 2;
        self.req(&[20 | 256 | 6 << 16, self.win, self.prop, 0, 0, 4194304])
    }
    fn receive(&mut self, e: &[u8]) -> Option<Event> {
        let len = num(e, 4) as usize * 4;
        let n = num(e, 16) as usize;
        self.waiting = 0;
        let start = self.incoming.len();
        if len + start > 16777216 || n > len || num(e, 12) != 0 || num(e, 8) == self.atoms[11] {
            let mut left = len;
            let mut temp = [0; 4096];
            while left > 0 {
                let k = left.min(4096);
                self.fd.exact(&mut temp[..k])?;
                left -= k;
            }
            self.incoming.clear();
            self.inc = num(e, 8) == self.atoms[11];
            if self.inc {
                self.waiting = 1;
                return None;
            }
            return Some(Event::Failure);
        }
        self.incoming.resize(start + len, 0);
        self.fd.exact(&mut self.incoming[start..])?;
        self.incoming.truncate(start + n);
        if self.inc && n > 0 {
            self.waiting = 1;
            return None;
        }
        self.inc = false;
        let mut data = mem::take(&mut self.incoming);
        if self.dropping {
            self.client(
                self.dropper,
                self.dropper,
                self.atoms[8],
                0,
                [self.win, 1, self.atoms[10], 0, 0],
            )
        }
        if data.contains(&0) {
            return Some(Event::Failure);
        }
        normalize(&mut data, false);
        Some(match String::from_utf8(data) {
            Ok(s) if self.dropping => Event::Drop(s),
            Ok(s) => Event::Paste(s),
            _ => Event::Failure,
        })
    }
}
