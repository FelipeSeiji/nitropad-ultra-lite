type Id = u64;
type Event = [u64; 24];
extern "C" {
    fn XOpenDisplay(s: S) -> P;
    fn XDefaultRootWindow(d: P) -> Id;
    fn XCreateSimpleWindow(
        d: P,
        r: Id,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        b: i32,
        border: Id,
        bg: Id,
    ) -> Id;
    fn XSelectInput(d: P, w: Id, m: i64);
    fn XStoreName(d: P, w: Id, s: S);
    fn XSetWMProtocols(d: P, w: Id, a: *mut Id, n: i32);
    fn XInternAtom(d: P, s: S, b: i32) -> Id;
    fn XMapWindow(d: P, w: Id);
    fn XEventsQueued(d: P, mode: i32) -> i32;
    fn XNextEvent(d: P, e: *mut Event);
    fn XKeysymToString(k: Id) -> S;
    fn XSetSelectionOwner(d: P, a: Id, w: Id, t: Id);
    fn XChangeProperty(d: P, w: Id, p: Id, t: Id, f: i32, m: i32, b: S, n: i32);
    fn XSendEvent(d: P, w: Id, b: i32, m: i64, e: *mut Event);
}
extern "C" {
    fn XDefaultVisual(d: P, screen: i32) -> P;
    fn XDefaultScreen(d: P) -> i32;
    fn XFlush(d: P);
    fn XFree(p: P);
    fn XMaxRequestSize(d: P) -> i64;
    fn XConvertSelection(d: P, sel: Id, target: Id, prop: Id, w: Id, time: Id);
    fn XGetWindowProperty(
        d: P,
        w: Id,
        a: Id,
        off: i64,
        len: i64,
        del: i32,
        t: Id,
        ty: *mut Id,
        format: *mut i32,
        n: *mut Id,
        left: *mut Id,
        p: *mut P,
    ) -> i32;
    fn XOpenIM(d: P, a: P, b: P, c: P) -> P;
    fn XCreateIC(im: P, ...) -> P;
    fn XSetICFocus(ic: P);
    fn XUnsetICFocus(ic: P);
    fn XFilterEvent(e: *mut Event, w: Id) -> i32;
    fn Xutf8LookupString(ic: P, e: *mut Event, b: P, n: i32, k: *mut Id, status: *mut i32) -> i32;
    fn XLookupString(e: *mut Event, b: P, n: i32, k: *mut Id, status: P) -> i32;
    fn XSetLocaleModifiers(s: S) -> S;
    fn setlocale(cat: i32, s: S) -> S;
    fn cairo_xlib_surface_create(d: P, w: Id, visual: P, width: i32, height: i32) -> P;
    fn cairo_xlib_surface_set_size(s: P, w: i32, h: i32);
    fn cairo_surface_flush(s: P);
    fn cairo_create(s: P) -> P;
    fn cairo_set_source_rgb(cr: P, r: f64, g: f64, b: f64);
    fn cairo_rectangle(cr: P, x: f64, y: f64, w: f64, h: f64);
    fn cairo_fill(cr: P);
    fn cairo_move_to(cr: P, x: f64, y: f64);
    fn cairo_clip(cr: P);
    fn cairo_reset_clip(cr: P);
    fn pango_cairo_create_layout(cr: P) -> P;
    fn pango_cairo_show_layout(cr: P, l: P);
    fn pango_layout_set_text(l: P, s: S, len: i32);
    fn pango_layout_set_width(l: P, w: i32);
    fn pango_layout_set_wrap(l: P, m: i32);
    fn pango_layout_get_pixel_size(l: P, w: *mut i32, h: *mut i32);
    fn pango_layout_get_cursor_pos(l: P, index: i32, strong: *mut [i32; 4], weak: P);
    fn pango_layout_xy_to_index(l: P, x: i32, y: i32, i: *mut i32, t: *mut i32) -> i32;
    fn pango_font_description_from_string(s: S) -> P;
    fn pango_font_description_free(p: P);
    fn pango_layout_set_font_description(l: P, f: P);
    fn pango_tab_array_new(n: i32, p: i32) -> P;
    fn pango_tab_array_set_tab(a: P, i: i32, align: i32, v: i32);
    fn pango_layout_set_tabs(l: P, a: P);
    fn pango_tab_array_free(a: P);
}
extern "C" {
    fn XGetSelectionOwner(d: P, selection: Id) -> Id;
}
