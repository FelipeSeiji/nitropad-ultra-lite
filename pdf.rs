// A4, Type 0 CID font and searchable Unicode text. Only retain one page's
// commands at a time. The DejaVu font is embedded from the local system.
struct Pdf {
    fd: File,
    offset: usize,
    objects: Vec<usize>,
}
impl Pdf {
    fn bytes(&mut self, b: &[u8]) -> Option<()> {
        if !save_bytes(self.fd.0, b) {
            return None;
        }
        self.offset += b.len();
        Some(())
    }
    fn emit(&mut self, s: &str) -> Option<()> {
        self.bytes(s.as_bytes())
    }
    fn object(&mut self, n: usize, body: &str, stream: Option<&[u8]>) -> Option<()> {
        if self.objects.len() <= n {
            self.objects.resize(n + 1, 0)
        }
        self.objects[n] = self.offset;
        self.emit(&format!("{n} 0 obj\n<< {body}"))?;
        if let Some(data) = stream {
            self.emit(&format!(" /Length {} >>\nstream\n", data.len()))?;
            self.bytes(data)?;
            self.emit("\nendstream\n")?
        } else {
            self.emit(" >>\n")?
        }
        self.emit("endobj\n")
    }
    fn page(&mut self, index: usize, s: &str) -> Option<()> {
        let obj = 9 + index * 2;
        self.object(obj,&format!("/Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R",obj+1),None)?;
        self.object(obj + 1, "", Some(s.as_bytes()))
    }
    fn render(&mut self, text: &str, tab: usize) -> Option<()> {
        let font = FontFile::open(MONO)?;
        let face = font.face()?;
        self.emit("%PDF-1.5\n")?;
        self.object(1, "/Type /Catalog /Pages 2 0 R", None)?;
        self.object(3,"/Type /Font /Subtype /Type0 /BaseFont /DejaVuSansMono /Encoding /Identity-H /DescendantFonts [4 0 R] /ToUnicode 7 0 R",None)?;
        self.object(4,"/Type /Font /Subtype /CIDFontType2 /BaseFont /DejaVuSansMono /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 5 0 R /DW 602 /CIDToGIDMap 8 0 R",None)?;
        self.object(5,"/Type /FontDescriptor /FontName /DejaVuSansMono /Flags 33 /FontBBox [-600 -400 1300 1200] /ItalicAngle 0 /Ascent 928 /Descent -236 /CapHeight 729 /StemV 80 /FontFile2 6 0 R",None)?;
        self.object(
            6,
            &format!("/Length1 {}", font.len),
            Some(unsafe { core::slice::from_raw_parts(font.data, font.len) }),
        )?;
        let mut ids = alloc::collections::BTreeMap::new();
        let mut chars = Vec::new();
        let mut out = String::new();
        let mut row = 0;
        let mut col = 0;
        let mut pages = 0;
        for ch in text.chars().chain(core::iter::once('\n')) {
            let repeat = if ch == '\t' { tab - col % tab } else { 1 };
            for _ in 0..repeat {
                if col >= 86 || ch == '\n' {
                    if col == 0 {
                        if row == 0 {
                            out.push_str("BT /F1 10 Tf 13 TL 36 795 Td\n")
                        }
                        out.push_str("<")
                    }
                    out.push_str("> Tj T*\n");
                    row += 1;
                    col = 0;
                    if row >= 59 {
                        out.push_str("ET");
                        self.page(pages, &out)?;
                        pages += 1;
                        row = 0;
                        out.clear()
                    }
                    if ch == '\n' {
                        break;
                    }
                }
                if col == 0 {
                    if row == 0 {
                        out.push_str("BT /F1 10 Tf 13 TL 36 795 Td\n")
                    }
                    out.push('<')
                }
                let ch = if ch == '\t' { ' ' } else { ch };
                let id = *ids.entry(ch).or_insert_with(|| {
                    chars.push(ch);
                    chars.len()
                });
                if id > 65535 {
                    return None;
                }
                write!(out, "{id:04X}").ok()?;
                col += 1
            }
        }
        if row > 0 {
            out.push_str("ET");
            self.page(pages, &out)?;
            pages += 1
        }
        let mut kids = String::new();
        for i in 0..pages {
            write!(kids, "{} 0 R ", 9 + i * 2).ok()?;
        }
        self.object(
            2,
            &format!("/Type /Pages /Count {pages} /Kids [{kids}]"),
            None,
        )?;
        let mut cmap=String::from("/CIDInit /ProcSet findresource begin\n12 dict begin begincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /NitroPad def /CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
        let mut gids = vec![0, 0];
        for (i, chunk) in chars.chunks(90).enumerate() {
            writeln!(cmap, "{} beginbfchar", chunk.len()).ok()?;
            for (j, &ch) in chunk.iter().enumerate() {
                let id = i * 90 + j + 1;
                write!(cmap, "<{id:04X}> <").ok()?;
                for unit in ch.encode_utf16(&mut [0; 2]) {
                    write!(cmap, "{unit:04X}").ok()?
                }
                cmap.push_str(">\n");
                gids.extend_from_slice(
                    &face
                        .glyph_index(ch)
                        .unwrap_or(ttf_parser::GlyphId(0))
                        .0
                        .to_be_bytes(),
                )
            }
            cmap.push_str("endbfchar\n")
        }
        cmap.push_str("endcmap CMapName currentdict /CMap defineresource pop end end");
        self.object(7, "", Some(cmap.as_bytes()))?;
        self.object(8, "", Some(&gids))?;
        let xref = self.offset;
        let count = self.objects.len();
        self.emit(&format!("xref\n0 {count}\n0000000000 65535 f \n"))?;
        for i in 1..count {
            self.emit(&format!("{:010} 00000 n \n", self.objects[i]))?
        }
        self.emit(&format!(
            "trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
        ))
    }
}
fn print_doc(screen: &mut Screen, m: &Doc, preview: bool, tab: usize) {
    if !preview && screen.dlg(&["--yesno", "Imprimir na impressora padrão?"]).0 != 0 {
        return;
    }
    let path = format!("/tmp/nitropad-{:016x}.pdf", random());
    let name = c(&path);
    let fd = unsafe { sys(2, name.as_ptr() as _, 193, 0o600) };
    if fd < 0 {
        screen.alert("Falha ao criar o PDF.");
        return;
    }
    let ok = Pdf {
        fd: File(fd as _),
        offset: 0,
        objects: Vec::new(),
    }
    .render(&m.s, tab)
    .is_some();
    let sent = ok
        && process(
            &[
                if preview {
                    "/usr/bin/xdg-open"
                } else {
                    "/usr/bin/lp"
                },
                &path,
            ],
            true,
            false,
        )
        .is_some();
    if !preview || !sent {
        unsafe {
            sys(87, name.as_ptr() as _, 0, 0);
        }
    }
    if !sent {
        screen.alert(if !ok {
            "Falha no PDF. Verifique a fonte DejaVu Sans Mono."
        } else if preview {
            "Não foi possível abrir o PDF."
        } else {
            "Verifique o CUPS e a impressora."
        })
    }
}
