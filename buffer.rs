// Keep a contiguous UTF-8 view for Pango, search and saving. Space before
// the first byte lets edits near the start move only the shorter prefix.
#[derive(Default)]
struct Text {
    bytes: Vec<u8>,
    head: usize,
}
impl From<String> for Text {
    fn from(s: String) -> Self {
        Self {
            bytes: s.into_bytes(),
            head: 0,
        }
    }
}
impl core::ops::Deref for Text {
    type Target = str;
    fn deref(&self) -> &str {
        // Only replace() mutates the bytes, at checked character boundaries.
        unsafe { str::from_utf8_unchecked(&self.bytes[self.head..]) }
    }
}
impl Text {
    fn replace(&mut self, a: usize, b: usize, v: &str) {
        assert!(a <= b && self.is_char_boundary(a) && self.is_char_boundary(b));
        let end = self.bytes.len();
        let tail = self.len() - b;
        let old = self.head;
        let removed = b - a;
        let extra = v.len().saturating_sub(removed);
        let buf = &mut self.bytes;
        if a < tail && tail > 8192 && extra <= 4096 && old + removed <= v.len() + 8192 {
            if old < extra {
                buf.reserve(4096);
                buf.resize(end + 4096, 0);
                buf.copy_within(old + b..end, old + b + 4096);
                self.head += 4096;
            }
            self.head = self.head + removed - v.len();
            buf.copy_within(old..old + a, self.head);
        } else {
            let size = end - removed + v.len();
            if size > end {
                buf.resize(size, 0)
            }
            buf.copy_within(old + b..end, old + a + v.len());
            buf.truncate(size);
        }
        let p = self.head + a;
        buf[p..p + v.len()].copy_from_slice(v.as_bytes());
    }
}
