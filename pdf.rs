// A4 in points. Render one paragraph at a time with Unicode mappings from Pango.
#[repr(C)]
struct PdfLines {
    line: P,
    next: *const PdfLines,
}
extern "C" {
    fn cairo_pdf_surface_create(path: S, width: f64, height: f64) -> P;
    fn cairo_show_page(cr: P);
    fn cairo_status(cr: P) -> i32;
    fn cairo_destroy(cr: P);
    fn cairo_surface_finish(s: P);
    fn cairo_surface_status(s: P) -> i32;
    fn cairo_surface_destroy(s: P);
    fn g_object_unref(p: P);
    fn pango_layout_get_lines_readonly(l: P) -> *const PdfLines;
    fn pango_layout_line_get_pixel_extents(line: P, ink: P, logical: *mut [i32; 4]);
    fn pango_cairo_show_layout_line(cr: P, line: P);
}
unsafe fn render_pdf(m: &Doc, path: &str) -> bool {
    let surface = cairo_pdf_surface_create(c(path).as_ptr(), 595., 842.);
    let cr = cairo_create(surface);
    let l = pango_cairo_create_layout(cr);
    let f = pango_font_description_from_string(c"Monospace 10px".as_ptr());
    pango_layout_set_font_description(l, f);
    pango_font_description_free(f);
    pango_layout_set_wrap(l, 2);
    let mut y = 36;
    for s in m.s.split_terminator('\n') {
        layout(l, s, 523);
        let mut ptr = pango_layout_get_lines_readonly(l);
        while !ptr.is_null() {
            let line = (*ptr).line;
            let mut r = [0; 4];
            pango_layout_line_get_pixel_extents(line, NIL, &mut r);
            if y + r[3] > 806 {
                cairo_show_page(cr);
                y = 36;
            }
            cairo_move_to(cr, 36., (y - r[1]) as f64);
            pango_cairo_show_layout_line(cr, line);
            y += r[3];
            ptr = (*ptr).next;
        }
    }
    g_object_unref(l);
    cairo_show_page(cr);
    let ok = cairo_status(cr) == 0;
    cairo_destroy(cr);
    cairo_surface_finish(surface);
    let ok = ok && cairo_surface_status(surface) == 0;
    cairo_surface_destroy(surface);
    ok
}
fn print_doc(m: &Doc, preview: bool) {
    if !preview && dlg(&["--yesno", "Imprimir na impressora padrão?"]).0 != 0 {
        return;
    }
    let (r, path) = run(&["mktemp", "--suffix=.pdf"], true);
    if r != 0 {
        alert("Erro ao criar PDF.");
        return;
    }
    let ok = unsafe { render_pdf(m, &path) };
    let sent = ok && run(&[if preview { "xdg-open" } else { "lp" }, &path], true).0 == 0;
    if !preview || !sent {
        unsafe {
            extern "C" {
                fn unlink(path: S) -> i32;
            }
            unlink(c(&path).as_ptr());
        }
    }
    if !sent {
        alert(if !ok {
            "Erro ao criar PDF."
        } else if preview {
            "Erro ao abrir PDF."
        } else {
            "Confira o CUPS e a impressora padrão."
        })
    }
}
