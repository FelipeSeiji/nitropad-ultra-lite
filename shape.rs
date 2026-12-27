// Only invoke bidi reordering and OpenType shaping for nontrivial runs.
// Source offsets remain UTF-8 byte positions, including in RTL runs.
fn complex(s: &str) -> bool {
    s.len() < 65536
        && !s.is_ascii()
        && s.chars().any(
            |c| matches!(c as u32,0x300..=0x36f|0x590..=0x1fff|0x200c..=0x200f|0x2e80..=0x1ffff),
        )
}
struct Placed {
    idx: usize,
    x: i32,
    advance: i32,
    rtl: bool,
    dx: i32,
    dy: i32,
    id: u16,
    font: usize,
}
impl Font {
    fn at(&self, i: usize) -> &FontFile {
        if i == 0 {
            &self.source
        } else {
            &self.extra[i - 1]
        }
    }
    fn lookup(&mut self, ch: char) -> usize {
        if ch.is_ascii()
            || self
                .source
                .face()
                .is_some_and(|f| f.glyph_index(ch).is_some())
        {
            return 0;
        }
        for (i, f) in self.extra.iter().enumerate() {
            if f.face().is_some_and(|t| t.glyph_index(ch).is_some()) {
                return i + 1;
            }
        }
        if self.extra.len() < 10 && !self.missing.contains(&ch) {
            if let Some(f) = match_font(&format!(":charset={:x}", ch as u32)) {
                if f.face().is_some_and(|t| t.glyph_index(ch).is_some()) {
                    self.extra.push(f);
                    return self.extra.len();
                }
            }
            if self.missing.len() < 128 {
                self.missing.push(ch)
            }
        }
        0
    }
    fn shape(&mut self, s: &str, tab: usize) -> Vec<Placed> {
        use rustybuzz::{shape, Direction, Face, UnicodeBuffer};
        let bidi = unicode_bidi::ParagraphBidiInfo::new(s, None);
        let (_, runs) = bidi.visual_runs(0..s.len());
        let mut result = Vec::new();
        let mut pen = 0i32;
        for run in runs {
            let rtl = bidi.levels[run.start].is_rtl();
            let mut segments = Vec::new();
            let mut prev = None;
            let mut start = run.start;
            for (off, ch) in s[run.clone()].char_indices() {
                let idx = run.start + off;
                let f = if ch == '\t' {
                    usize::MAX
                } else if matches!(ch as u32, 0x300..=0x36f | 0x200c | 0x200d | 0xfe0f) {
                    prev.filter(|v| *v != usize::MAX).unwrap_or(0)
                } else {
                    self.lookup(ch)
                };
                if let Some(old) = prev {
                    if old != f || ch == '\t' {
                        segments.push((start..idx, old));
                        start = idx
                    }
                }
                prev = Some(f);
            }
            if let Some(last) = prev {
                segments.push((start..run.end, last))
            }
            if rtl {
                segments.reverse()
            }
            for (range, font) in segments {
                if font == usize::MAX {
                    let w = (self.cw * tab) as i32;
                    let advance = w - pen % w;
                    result.push(Placed {
                        idx: range.start,
                        x: pen,
                        advance,
                        rtl,
                        dx: 0,
                        dy: 0,
                        id: 0,
                        font,
                    });
                    pen += advance;
                    continue;
                }
                let face = Face::from_face(self.at(font).face().unwrap());
                let units = face.units_per_em();
                let scaled =
                    |n: i32| ((n as i64 * self.px as i64 + units as i64 / 2) / units as i64) as i32;
                let mut buf = UnicodeBuffer::new();
                buf.push_str(&s[range.clone()]);
                buf.set_direction(if rtl {
                    Direction::RightToLeft
                } else {
                    Direction::LeftToRight
                });
                buf.guess_segment_properties();
                let out = shape(&face, &[], buf);
                for (info, pos) in out.glyph_infos().iter().zip(out.glyph_positions()) {
                    let advance = scaled(pos.x_advance);
                    result.push(Placed {
                        idx: range.start + info.cluster as usize,
                        x: pen,
                        advance,
                        rtl,
                        dx: scaled(pos.x_offset),
                        dy: scaled(pos.y_offset),
                        id: info.glyph_id as u16,
                        font,
                    });
                    pen += advance;
                }
            }
        }
        result
    }
    fn paint(&self, b: &mut Band, g: &Placed, left: i32, fg: u32) {
        if g.font == usize::MAX {
            return;
        }
        let face = self.at(g.font).face().unwrap();
        let id = ttf_parser::GlyphId(g.id);
        if face.glyph_bounding_box(id).is_none() {
            return;
        }
        let scale = self.px as f32 / face.units_per_em() as f32;
        let width = self.px * 3;
        let mut o = Outline {
            r: Rasterizer::new(width, self.h),
            at: point(0., 0.),
            start: point(0., 0.),
            scale,
            base: (self.h as f32 + self.px as f32 * 0.7) * 0.5 - g.dy as f32,
            offset: self.px as f32,
        };
        face.outline_glyph(id, &mut o);
        let mut alpha = vec![0; width * self.h];
        o.r.for_each_pixel(|i, v| alpha[i] = (v * 255.) as u8);
        b.put(
            left + g.x + g.dx - self.px as i32,
            &Glyph {
                ch: ' ',
                width,
                alpha,
            },
            fg,
        )
    }
}
