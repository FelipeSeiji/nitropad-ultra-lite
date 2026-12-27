include!("buffer.rs");
use alloc::collections::VecDeque;
struct Edit {
    start: usize,
    old: String,
    // Length of the live text. Only the displaced text needs storage.
    live: usize,
    before: usize,
    after: usize,
}
#[derive(Default)]
struct Doc {
    s: Text,
    path: String,
    enc: String,
    eol: usize,
    bom: bool,
    stamp: [u64; 4],
    // Before the first edit, large documents need only one offset per 16 lines.
    sparse_count: usize,
    lines: Vec<u32>,
    high_bits: Vec<u32>,
    // From split onwards, line starts are distances from the end.
    // Only rebase offsets crossed by the edit position.
    split: usize,
    pos: usize,
    anchor: usize,
    undo: VecDeque<Edit>,
    redo: Vec<Edit>,
    rev: usize,
    saved: usize,
    serial: usize,
    cost: usize,
    limit: usize,
    high: bool,
    query: String,
    rep: String,
    case: bool,
    group: bool,
}
fn prev(s: &str, i: usize) -> usize {
    s[..i].char_indices().next_back().map_or(0, |x| x.0)
}
fn next(s: &str, i: usize) -> usize {
    i + s[i..].chars().next().map_or(0, char::len_utf8)
}
fn word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}
fn count_bytes<const LF: bool>(s: &str) -> usize {
    use core::arch::x86_64::*;
    let mut blocks = s.as_bytes().chunks_exact(16);
    let mut n = unsafe {
        let zero = _mm_setzero_si128();
        let mut sum = zero;
        for chunk in &mut blocks {
            let v = _mm_loadu_si128(chunk.as_ptr().cast());
            let mask = if LF {
                _mm_cmpeq_epi8(v, _mm_set1_epi8(10))
            } else {
                _mm_cmpgt_epi8(v, _mm_set1_epi8(-65))
            };
            sum = _mm_add_epi64(sum, _mm_sad_epu8(_mm_sub_epi8(zero, mask), zero));
        }
        (_mm_cvtsi128_si64(sum) + _mm_cvtsi128_si64(_mm_srli_si128::<8>(sum))) as usize
    };
    for &b in blocks.remainder() {
        n += if LF { b == 10 } else { b as i8 > -65 } as usize
    }
    n
}
fn stats(s: &str) -> String {
    let (mut words, mut inside) = (0, false);
    for c in s.chars() {
        let now = word(c);
        if now && !inside {
            words += 1;
        }
        inside = now;
    }
    cat(&[
        &num(count_bytes::<false>(s)),
        " caracteres · ",
        &num(words),
        " palavras · ",
        &num(1 + count_bytes::<true>(s)),
        " linhas",
    ])
}
impl Doc {
    fn index(&mut self) {
        let count = count_bytes::<true>(&self.s) + 1;
        if count >= 65536 && self.s.len() <= u32::MAX as usize {
            self.lines = Vec::with_capacity(count.div_ceil(16));
            self.lines.push(0);
            let mut line = 0;
            let mut prev = 0;
            for (i, b) in self.s.bytes().enumerate() {
                if b == 10 {
                    // Bound the work of a lookup even for irregular files.
                    if i - prev > 16384 {
                        return self.dense_index(count);
                    }
                    prev = i + 1;
                    line += 1;
                    if line % 16 == 0 {
                        self.lines.push(prev as u32);
                    }
                }
            }
            self.sparse_count = count;
            self.high_bits = Vec::new();
            return;
        }
        self.dense_index(count);
    }
    fn line_count(&self) -> usize {
        self.sparse_count.max(self.lines.len())
    }
    fn dense_index(&mut self, count: usize) {
        self.sparse_count = 0;
        self.lines = alloc::vec![0;count];
        if self.s.len() > u32::MAX as usize {
            self.high_bits.resize(count, 0);
        }
        let mut n = 1;
        for (i, b) in self.s.bytes().enumerate() {
            if b == 10 {
                let d = self.s.len() - 1 - i;
                self.lines[n] = d as u32;
                if !self.high_bits.is_empty() {
                    self.high_bits[n] = (d >> 32) as u32
                }
                n += 1;
            }
        }
        self.split = 1;
    }
    fn offset(&self, n: usize) -> usize {
        self.lines[n] as usize | ((self.high_bits.get(n).copied().unwrap_or(0) as usize) << 32)
    }
    fn store(&mut self, n: usize, d: usize) {
        self.lines[n] = d as u32;
        if !self.high_bits.is_empty() {
            self.high_bits[n] = (d >> 32) as u32
        }
    }
    fn start(&self, n: usize) -> usize {
        if self.sparse_count != 0 {
            let mut pos = self.lines[n / 16] as usize;
            for _ in 0..n % 16 {
                pos += self.s.as_bytes()[pos..]
                    .iter()
                    .position(|&b| b == 10)
                    .unwrap()
                    + 1;
            }
            return pos;
        }
        let d = self.offset(n);
        if n < self.split {
            d
        } else {
            self.s.len() - d
        }
    }
    fn line(&self, p: usize) -> usize {
        if self.sparse_count != 0 {
            let block = self.lines.partition_point(|&x| x as usize <= p) - 1;
            let start = self.lines[block] as usize;
            return block * 16 + count_bytes::<true>(&self.s[start..p]);
        }
        let (mut lo, mut hi) = (0, self.lines.len());
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if self.start(mid) <= p {
                lo = mid
            } else {
                hi = mid
            }
        }
        lo
    }
    fn end(&self, n: usize) -> usize {
        if n + 1 == self.line_count() {
            self.s.len()
        } else {
            self.start(n + 1) - 1
        }
    }
    fn sel(&self) -> (usize, usize) {
        (self.pos.min(self.anchor), self.pos.max(self.anchor))
    }
    fn go(&mut self, p: usize, extend: bool) {
        self.group = false;
        self.pos = p;
        if !extend {
            self.anchor = p
        }
    }
    fn raw(&mut self, a: usize, b: usize, v: &str) {
        if self.sparse_count != 0 {
            self.dense_index(self.sparse_count);
        }
        self.high = false;
        let i = self.line(a) + 1;
        let j = self.line(b) + 1;
        if self.s.len() - (b - a) + v.len() > u32::MAX as usize && self.high_bits.is_empty() {
            self.high_bits.resize(self.lines.len(), 0);
        }
        for n in self.split.min(i)..self.split.max(i) {
            self.store(n, self.s.len() - self.offset(n));
        }
        self.split = i;
        if i != j || v.as_bytes().contains(&10) {
            let count = count_bytes::<true>(v);
            fn shift(t: &mut Vec<u32>, i: usize, j: usize, n: usize) {
                let end = t.len();
                let new = end - (j - i) + n;
                if new > end {
                    t.resize(new, 0)
                }
                t.copy_within(j..end, i + n);
                t.truncate(new)
            }
            shift(&mut self.lines, i, j, count);
            if !self.high_bits.is_empty() {
                shift(&mut self.high_bits, i, j, count)
            }
            for (x, c) in v.bytes().enumerate() {
                if c == 10 {
                    self.store(self.split, a + x + 1);
                    self.split += 1
                }
            }
        }
        self.s.replace(a, b, v);
        self.go(a + v.len(), false)
    }
    fn edit(&mut self, v: &str) {
        let (a, b) = self.sel();
        if &self.s[a..b] == v {
            return;
        }
        let merge = self.group
            && a == b
            && v.len() <= 4
            && !v.contains('\n')
            && self
                .undo
                .back()
                .is_some_and(|x| x.start + x.live == a && x.live < 256 && x.old.is_empty());
        self.serial += 1;
        if merge {
            let e = self.undo.back_mut().unwrap();
            e.live += v.len();
            e.after = self.serial;
            self.cost += v.len()
        } else {
            self.undo.push_back(Edit {
                start: a,
                old: self.s[a..b].into(),
                live: v.len(),
                before: self.rev,
                after: self.serial,
            });
            self.cost += b - a + v.len() + mem::size_of::<Edit>()
        }
        self.redo.clear();
        self.rev = self.serial;
        self.raw(a, b, v);
        self.group = a == b && v.len() <= 4 && !v.contains('\n');
        while self.limit > 0 && self.cost > self.limit && self.undo.len() > 1 {
            let e = self.undo.pop_front().unwrap();
            self.cost -= e.old.len() + e.live + mem::size_of::<Edit>()
        }
    }
    fn history(&mut self, redo: bool) {
        let Some(mut e) = (if redo {
            self.redo.pop()
        } else {
            self.undo.pop_back()
        }) else {
            return;
        };
        let end = e.start + e.live;
        let displaced = self.s[e.start..end].into();
        self.raw(e.start, end, &e.old);
        e.live = e.old.len();
        e.old = displaced;
        let cost = e.old.len() + e.live + mem::size_of::<Edit>();
        if redo {
            self.rev = e.after;
            self.cost += cost;
            self.undo.push_back(e)
        } else {
            self.rev = e.before;
            self.cost -= cost;
            self.redo.push(e)
        }
    }
    fn dirty(&self) -> bool {
        self.saved != self.rev
    }
    fn changed_format(&mut self) {
        self.saved = usize::MAX;
        self.group = false;
    }
    fn save(&mut self, screen: &mut Screen, as_new: bool) -> bool {
        let mut path = self.path.clone();
        if as_new || path.is_empty() {
            let (r, p) = screen.dlg(&["--getsavefilename", &path]);
            if r != 0 || p.is_empty() {
                return false;
            }
            path = real(&p)
        }
        if exists(&path)
            && (path != self.path || stamp(&path) != self.stamp)
            && screen
                .dlg(&[
                    "--warningyesno",
                    "O destino já existe ou mudou no disco. Substituir?",
                ])
                .0
                != 0
        {
            return false;
        }
        if path == self.path
            && self.stamp != [0; 4]
            && !exists(&path)
            && screen.dlg(&["--yesno", "Arquivo removido. Recriar?"]).0 != 0
        {
            return false;
        }
        let ok = if self.enc == "UTF-8" && self.eol == 0 && !self.bom {
            write(&path, self.s.as_bytes())
        } else {
            let Some(data) = encode(&self.s, &self.enc, self.eol, self.bom) else {
                screen.alert("Texto incompatível com a codificação. Selecione UTF-8.");
                return false;
            };
            write(&path, &data)
        };
        if ok {
            self.path = path;
            self.stamp = stamp(&self.path);
            self.saved = self.rev;
            self.group = false
        } else {
            screen.alert("Falha ao gravar. O documento permanece aberto.")
        }
        ok
    }
    fn confirm(&mut self, screen: &mut Screen) -> bool {
        if !self.dirty() {
            return true;
        }
        match screen
            .dlg(&[
                "--warningyesnocancel",
                "Salvar alterações antes de continuar?",
            ])
            .0
        {
            0 => self.save(screen, false),
            1 => true,
            _ => false,
        }
    }
    fn load(&mut self, screen: &mut Screen, path: &str, enc: &str) -> bool {
        let path = real(path);
        let value = if path.is_empty() || !exists(&path) {
            Some((
                String::new(),
                if enc.is_empty() {
                    "UTF-8".into()
                } else {
                    enc.into()
                },
                0,
                false,
            ))
        } else {
            read_doc(&path).and_then(|b| decode(b, enc))
        };
        let Some((s, enc, eol, bom)) = value else {
            screen.alert("Não foi possível abrir o arquivo. Confira o acesso e a codificação.");
            return false;
        };
        *self = Doc {
            s: s.into(),
            enc,
            eol,
            bom,
            stamp: stamp(&path),
            path,
            limit: self.limit,
            query: mem::take(&mut self.query),
            rep: mem::take(&mut self.rep),
            case: self.case,
            ..Doc::default()
        };
        self.index();
        true
    }
    fn indent(&mut self, back: bool, unit: &str) {
        let (a, b) = self.sel();
        if a == b && !back {
            self.edit(unit);
            return;
        }
        let i = self.start(self.line(a));
        let j = self.end(self.line(if b > a { prev(&self.s, b) } else { b }));
        let mut out = String::new();
        for (n, t) in self.s[i..j].split('\n').enumerate() {
            if n > 0 {
                out.push('\n')
            }
            if back {
                if let Some(s) = t.strip_prefix('\t') {
                    out.push_str(s)
                } else {
                    out.push_str(
                        &t[t.bytes()
                            .take(unit.len().max(1))
                            .take_while(|&x| x == 32)
                            .count()..],
                    )
                }
            } else {
                out.push_str(unit);
                out.push_str(t)
            }
        }
        self.anchor = i;
        self.pos = j;
        self.edit(&out);
        if a != b {
            self.anchor = i
        }
    }
    fn find(&self, start: usize, end: usize, back: bool) -> Option<(usize, usize)> {
        let q = &self.query;
        if q.is_empty() {
            return None;
        }
        let sub = &self.s[start..end];
        if self.case {
            let off = if back { sub.rfind(q) } else { sub.find(q) }? + start;
            return Some((off, off + q.len()));
        }
        let check = |(i, _): (usize, char)| {
            let mut it = sub[i..].chars();
            for ch in q.chars() {
                if !it.next()?.to_lowercase().eq(ch.to_lowercase()) {
                    return None;
                }
            }
            Some((start + i, end - it.as_str().len()))
        };
        if back {
            sub.char_indices().rev().find_map(check)
        } else {
            sub.char_indices().find_map(check)
        }
    }
    fn search(&mut self, back: bool) -> bool {
        let (a, b) = self.sel();
        let hit = if back {
            self.find(0, a, true)
                .or_else(|| self.find(a, self.s.len(), true))
        } else {
            self.find(b, self.s.len(), false)
                .or_else(|| self.find(0, b, false))
        };
        if let Some((x, y)) = hit {
            self.high = true;
            self.go(x, false);
            self.pos = y;
            true
        } else {
            false
        }
    }
    fn replace_all(&mut self) -> usize {
        let mut out = String::new();
        let mut p = 0;
        let mut n = 0;
        while let Some((a, b)) = self.find(p, self.s.len(), false) {
            out.push_str(&self.s[p..a]);
            out.push_str(&self.rep);
            p = b;
            n += 1
        }
        if n > 0 {
            out.push_str(&self.s[p..]);
            self.go(0, false);
            self.pos = self.s.len();
            self.edit(&out);
            self.go(0, false)
        }
        n
    }
}
