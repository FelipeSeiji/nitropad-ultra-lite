// Cache small grayscale masks rather than a framebuffer for the entire window.
use ab_glyph_rasterizer::{point, Point, Rasterizer};
struct Outline {
    r: Rasterizer,
    at: Point,
    start: Point,
    scale: f32,
    base: f32,
    offset: f32,
}
impl Outline {
    fn xy(&self, x: f32, y: f32) -> Point {
        point(self.offset + x * self.scale, self.base - y * self.scale)
    }
}
impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.at = self.xy(x, y);
        self.start = self.at
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.xy(x, y);
        self.r.draw_line(self.at, p);
        self.at = p
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        let p = self.xy(x, y);
        self.r.draw_quad(self.at, self.xy(a, b), p);
        self.at = p
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        let p = self.xy(x, y);
        self.r.draw_cubic(self.at, self.xy(a, b), self.xy(c, d), p);
        self.at = p
    }
    fn close(&mut self) {
        self.r.draw_line(self.at, self.start);
        self.at = self.start
    }
}
struct FontFile {
    data: *mut u8,
    len: usize,
}
impl FontFile {
    fn open(path: &str) -> Option<Self> {
        let f = File::open(c(path).as_bytes_with_nul())?;
        let len = unsafe { sys(8, f.0, 0, 2) };
        if !(100..=100_000_000).contains(&len) {
            return None;
        }
        let data = unsafe { map(len as usize, 1, 2, f.0) };
        if data.is_null() {
            return None;
        }
        let result = Self {
            data,
            len: len as usize,
        };
        // Sparse font lookups should not trigger linear read-ahead.
        unsafe { sys(28, data as _, len as usize, 1); }
        result.face()?;
        result.release();
        Some(result)
    }
    fn face(&self) -> Option<ttf_parser::Face<'_>> {
        ttf_parser::Face::parse(
            unsafe { core::slice::from_raw_parts(self.data, self.len) },
            0,
        )
        .ok()
    }
    fn release(&self) {
        unsafe {
            sys(28, self.data as _, self.len, 4);
        }
    }
}
impl Drop for FontFile {
    fn drop(&mut self) {
        unsafe {
            sys(11, self.data as _, self.len, 0);
        }
    }
}
const MONO: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf";
const SANS: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
fn match_font(name: &str) -> Option<FontFile> {
    if let Some(f) = match name {
        "DejaVu Sans Mono" | "Monospace" => FontFile::open(MONO),
        "DejaVu Sans" | "Sans" => FontFile::open(SANS),
        _ => None,
    } {
        return Some(f);
    }
    let val = process(
        &["/usr/bin/fc-match", "-f", "%{file}", "--", name],
        true,
        true,
    )?;
    FontFile::open(str::from_utf8(&val).ok()?)
}
struct Glyph {
    ch: char,
    width: usize,
    alpha: Vec<u8>,
}
struct Font {
    extra: Vec<FontFile>,
    missing: Vec<char>,
    source: FontFile,
    fallback: Option<FontFile>,
    px: usize,
    h: usize,
    cw: usize,
    cache: Vec<Option<Glyph>>,
    name: String,
}
impl Font {
    fn new(name: &str) -> Self {
        let (family, sz) = name.rsplit_once(' ').unwrap_or((name, "12"));
        let px = (sz.parse::<usize>().unwrap_or(12).clamp(6, 60) * 4 + 1) / 3;
        let Some(source) = match_font(family)
            .or_else(|| FontFile::open(MONO))
            .or_else(|| match_font("monospace"))
        else {
            msg(b"Instale fontes DejaVu ou fontconfig.\n");
            exit(1)
        };
        let face = source.face().unwrap();
        let cw = (face
            .glyph_index('0')
            .and_then(|g| face.glyph_hor_advance(g))
            .unwrap_or(1024) as usize
            * px
            + face.units_per_em() as usize / 2)
            / face.units_per_em() as usize;
        source.release();
        let h = (px * 5 / 4 + 3).max(13);
        Self {
            extra: Vec::new(),
            missing: Vec::new(),
            source,
            px,
            h,
            cw: cw.max(3),
            cache: (0..256).map(|_| None).collect(),
            name: name.into(),
            fallback: None,
        }
    }
    fn glyph(&mut self, ch: char) -> &Glyph {
        let idx = (ch as usize) % 256;
        if !self.cache[idx].as_ref().is_some_and(|g| g.ch == ch) {
            let mut face = self.source.face().unwrap();
            if face.glyph_index(ch).is_none() {
                if self.fallback.is_none() {
                    self.fallback = FontFile::open(SANS)
                }
                if let Some(f) = &self.fallback {
                    if let Some(other) = f.face() {
                        face = other
                    }
                }
            }
            let id = face.glyph_index(ch).unwrap_or(ttf_parser::GlyphId(0));
            let scale = self.px as f32 / face.units_per_em() as f32;
            let width = ((face.glyph_hor_advance(id).unwrap_or(1024) as f32 * scale + 0.5)
                as usize)
                .clamp(1, self.px * 2);
            let mut o = Outline {
                r: Rasterizer::new(width, self.h),
                at: point(0., 0.),
                start: point(0., 0.),
                scale,
                offset: 0.,
                base: (self.h as f32 + self.px as f32 * 0.7) * 0.5,
            };
            face.outline_glyph(id, &mut o);
            let mut alpha = vec![0; width * self.h];
            o.r.for_each_pixel(|i, v| alpha[i] = (v * 255.) as u8);
            self.cache[idx] = Some(Glyph { ch, width, alpha });
            // Cache the raster, not the file pages used to build it.
            self.source.release();
            if let Some(f)=&self.fallback {f.release();}
        }
        self.cache[idx].as_ref().unwrap()
    }
    fn release(&self) {
        self.source.release();
        for f in &self.extra {
            f.release()
        }
        if let Some(f) = &self.fallback {
            f.release()
        }
    }
    fn width(&mut self, s: &str) -> i32 {
        s.chars().map(|ch| self.glyph(ch).width as i32).sum()
    }
}
// Independent short-lived row buffers avoid fragmentation of the document heap.
struct Pixels {
    ptr: *mut u32,
    len: usize,
}
impl Pixels {
    fn new(len: usize, bg: u32) -> Self {
        let ptr = unsafe { map(len * 4, 3, 34, usize::MAX) }.cast::<u32>();
        if ptr.is_null() {
            exit(1)
        }
        let mut data = Self { ptr, len };
        data.fill(bg);
        data
    }
}
impl core::ops::Deref for Pixels {
    type Target = [u32];
    fn deref(&self) -> &[u32] {
        unsafe { core::slice::from_raw_parts(self.ptr, self.len) }
    }
}
impl core::ops::DerefMut for Pixels {
    fn deref_mut(&mut self) -> &mut [u32] {
        unsafe { core::slice::from_raw_parts_mut(self.ptr, self.len) }
    }
}
impl Drop for Pixels {
    fn drop(&mut self) {
        unsafe {
            sys(11, self.ptr as _, self.len * 4, 0);
        }
    }
}
struct Band {
    pixels: Pixels,
    w: usize,
    h: usize,
}
impl Band {
    fn new(w: i32, h: usize, bg: u32) -> Self {
        let w = w.max(1) as usize;
        Self {
            pixels: Pixels::new(w * h, bg),
            w,
            h,
        }
    }
    fn rect(&mut self, x: i32, width: i32, bg: u32) {
        let left = x.clamp(0, self.w as i32) as usize;
        let right = (x + width).clamp(0, self.w as i32) as usize;
        if right > left {
            for row in self.pixels.chunks_exact_mut(self.w) {
                row[left..right].fill(bg)
            }
        }
    }
    fn put(&mut self, x: i32, g: &Glyph, fg: u32) {
        let y0 = self.h.saturating_sub(g.alpha.len() / g.width) / 2;
        for (y, row) in g.alpha.chunks_exact(g.width).enumerate().take(self.h) {
            for (j, &a) in row.iter().enumerate() {
                let xx = (x + j as i32) as usize;
                if xx >= self.w || a == 0 {
                    continue;
                }
                let p = &mut self.pixels[(y + y0) * self.w + xx];
                let a = a as u32;
                let b = 255 - a;
                let mix = |shift: u32| {
                    ((((fg >> shift) & 255) * a + ((*p >> shift) & 255) * b + 127) / 255) << shift
                };
                *p = mix(0) | mix(8) | mix(16)
            }
        }
    }
    fn text(&mut self, font: &mut Font, mut x: i32, s: &str, fg: u32) -> i32 {
        for ch in s.chars() {
            if x >= self.w as i32 {
                break;
            }
            let glyph = font.glyph(ch);
            self.put(x, glyph, fg);
            x += glyph.width as i32
        }
        x
    }
    fn show(&self, x: &mut x::X, left: i32, y: i32) {
        x.pixels(left, y, self.w as i32, &self.pixels)
    }
}

include!("shape.rs");
