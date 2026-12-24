extern "C" {
    fn g_free(p: P);
    fn g_file_get_contents(path: S, buf: *mut P, len: *mut usize, error: P) -> i32;
    fn g_file_set_contents_full(path: S, data: S, n: isize, flags: i32, mode: i32, error: P)
        -> i32;
    fn g_convert(s: S, n: isize, to: S, from: S, read: P, written: *mut usize, err: P) -> P;
    fn g_spawn_sync(
        cwd: S,
        argv: *const S,
        env: P,
        flags: i32,
        setup: P,
        data: P,
        out: *mut P,
        err: P,
        status: *mut i32,
        error: P,
    ) -> i32;
    fn g_spawn_async(
        cwd: S,
        argv: *const S,
        env: P,
        flags: i32,
        setup: P,
        data: P,
        pid: P,
        error: P,
    ) -> i32;
    fn g_mkdir_with_parents(s: S, mode: i32) -> i32;
    fn g_filename_from_uri(s: S, h: P, e: P) -> P;
    fn dlopen(name: S, mode: i32) -> P;
    fn dlsym(lib: P, s: S) -> P;
    fn dlclose(lib: P) -> i32;
    fn realpath(s: S, r: P) -> P;
    fn getenv(s: S) -> P;
    fn access(s: S, m: i32) -> i32;
    fn puts(s: S) -> i32;
    fn statx(fd: i32, path: S, flags: i32, mask: u32, buf: *mut [u64; 32]) -> i32;
    fn read(fd: i32, p: P, n: usize) -> isize;
    fn isatty(fd: i32) -> i32;
    fn g_unichar_tolower(ch: u32) -> u32;
}
fn run(args: &[&str], wait: bool) -> (i32, String) {
    unsafe {
        let a: Vec<_> = args.iter().map(|v| c(v)).collect();
        let mut ptr: Vec<_> = a.iter().map(|v| v.as_ptr()).collect();
        ptr.push(NIL);
        let mut out = NIL;
        let mut status = 0;
        if !wait {
            return (
                if g_spawn_async(NIL, ptr.as_ptr(), NIL, 4, NIL, NIL, NIL, NIL) != 0 {
                    0
                } else {
                    -1
                },
                String::new(),
            );
        }
        let ok = g_spawn_sync(
            NIL,
            ptr.as_ptr(),
            NIL,
            4,
            NIL,
            NIL,
            &mut out,
            NIL,
            &mut status,
            NIL,
        );
        let mut s = copy(out);
        g_free(out);
        if s.ends_with('\n') {
            s.pop();
        }
        (
            if ok == 0 || status & 127 != 0 {
                -1
            } else {
                status >> 8
            },
            s,
        )
    }
}
fn dlg(a: &[&str]) -> (i32, String) {
    let mut args = alloc::vec!["kdialog", "--title", "NitroPad Ultra Lite"];
    args.extend_from_slice(a);
    run(&args, true)
}
fn ask(label: &str, def: &str) -> Option<String> {
    let (r, s) = dlg(&["--inputbox", label, def]);
    (r == 0).then_some(s)
}
fn alert(s: &str) {
    dlg(&["--msgbox", s]);
}
fn spawn(path: &str) {
    if run(&["/proc/self/exe", "--", path], false).0 != 0 {
        alert("Erro ao abrir janela.")
    }
}
fn exists(path: &str) -> bool {
    unsafe { access(c(path).as_ptr(), 0) == 0 }
}
fn real(path: &str) -> String {
    unsafe {
        let p = realpath(c(path).as_ptr(), NIL);
        if p.is_null() {
            return path.into();
        }
        let s = copy(p);
        free(p);
        s
    }
}
// Linux statx ABI: inode, size and nanosecond modification timestamp.
fn stamp(path: &str) -> [u64; 4] {
    let mut b = [0u64; 32];
    unsafe { statx(-100, c(path).as_ptr(), 0, 0x7ff, &mut b) };
    [b[4], b[5], b[14], b[15]]
}
fn write(path: &str, data: &[u8]) -> bool {
    unsafe {
        g_file_set_contents_full(
            c(path).as_ptr(),
            data.as_ptr().cast(),
            data.len() as isize,
            3,
            0o600,
            NIL,
        ) != 0
    }
}
fn read_data<T>(path: &str, f: impl FnOnce(&[u8]) -> Option<T>) -> Option<T> {
    unsafe {
        let mut p = NIL;
        let mut len = 0;
        if g_file_get_contents(c(path).as_ptr(), &mut p, &mut len, NIL) == 0 {
            return None;
        }
        let v = f(slice::from_raw_parts(p.cast(), len));
        g_free(p);
        v
    }
}
fn convert(b: &[u8], to: &str, from: &str) -> Option<Vec<u8>> {
    unsafe {
        let mut len = 0;
        let p = g_convert(
            b.as_ptr().cast(),
            b.len() as isize,
            c(to).as_ptr(),
            c(from).as_ptr(),
            NIL,
            &mut len,
            NIL,
        );
        if p.is_null() {
            return None;
        }
        let r = slice::from_raw_parts(p.cast(), len).to_vec();
        g_free(p);
        Some(r)
    }
}
// Use a Rust-owned buffer for document contents so UTF-8 can be edited in place.
fn read_doc(path: &str) -> Option<Vec<u8>> {
    extern "C" {
        fn open(s: S, flags: i32) -> i32;
        fn close(fd: i32) -> i32;
        fn __errno_location() -> *mut i32;
    }
    struct Handle(i32);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                close(self.0);
            }
        }
    }
    unsafe {
        let fd = open(c(path).as_ptr(), 0x80000);
        if fd < 0 {
            return None;
        }
        let _guard = Handle(fd);
        let mut v = Vec::<u8>::new();
        v.try_reserve_exact((stamp(path)[1] as usize).min(128 * 1024 * 1024) + 8192)
            .ok()?;
        loop {
            if v.len() == v.capacity() {
                v.try_reserve(4096).ok()?
            }
            let n = read(
                fd,
                v.as_mut_ptr().add(v.len()).cast(),
                v.capacity() - v.len(),
            );
            if n < 0 {
                if *__errno_location() == 4 {
                    continue;
                }
                return None;
            }
            if n == 0 {
                return Some(v);
            }
            v.set_len(v.len() + n as usize)
        }
    }
}
fn decode(mut bytes: Vec<u8>, forced: &str) -> Option<(String, String, usize, bool)> {
    let mut b = &bytes[..];
    let mut enc = forced.to_ascii_uppercase();
    let mut bom = false;
    for (mark, name) in [
        (&b"\xef\xbb\xbf"[..], "UTF-8"),
        (&b"\xff\xfe"[..], "UTF-16LE"),
        (&b"\xfe\xff"[..], "UTF-16BE"),
    ] {
        if b.starts_with(mark) && (enc.is_empty() || enc == name) {
            b = &b[mark.len()..];
            enc = name.into();
            bom = true;
            break;
        }
    }
    let validated = enc.is_empty() && str::from_utf8(b).is_ok();
    if enc.is_empty() {
        enc = if validated {
            "UTF-8".into()
        } else {
            unsafe {
                let lib = dlopen(c"libuchardet.so.0".as_ptr(), 2);
                if lib.is_null() {
                    return None;
                }
                macro_rules! symbol {
                    ($name:literal,$ty:ty) => {{
                        let ptr = dlsym(lib, $name.as_ptr());
                        if ptr.is_null() {
                            dlclose(lib);
                            return None;
                        }
                        mem::transmute::<P, $ty>(ptr)
                    }};
                }
                let create = symbol!(c"uchardet_new", unsafe extern "C" fn() -> P);
                let feed = symbol!(
                    c"uchardet_handle_data",
                    unsafe extern "C" fn(P, S, usize) -> i32
                );
                let end = symbol!(c"uchardet_data_end", unsafe extern "C" fn(P));
                let get = symbol!(c"uchardet_get_charset", unsafe extern "C" fn(P) -> S);
                let delete = symbol!(c"uchardet_delete", unsafe extern "C" fn(P));
                let h = create();
                if h.is_null() {
                    dlclose(lib);
                    return None;
                }
                feed(h, b.as_ptr().cast(), b.len());
                end(h);
                let s = copy(get(h));
                delete(h);
                dlclose(lib);
                s
            }
        }
    }
    let mut s = if enc == "UTF-8" {
        let prefix = bytes.len() - b.len();
        if prefix != 0 {
            bytes.drain(..prefix);
        }
        // Auto-detection already checked these exact bytes.
        if validated {
            unsafe { String::from_utf8_unchecked(bytes) }
        } else {
            String::from_utf8(bytes).ok()?
        }
    } else {
        String::from_utf8(convert(b, "UTF-8", &enc)?).ok()?
    };
    if s.contains('\0') {
        return None;
    }
    let mut bytes = s.into_bytes();
    let eol = normalize(&mut bytes, true);
    if bytes.capacity().saturating_sub(bytes.len()) > 65536 {
        bytes.shrink_to(bytes.len() + 8192);
    }
    // normalize changes ASCII delimiters only.
    s = unsafe { String::from_utf8_unchecked(bytes) };
    Some((s, enc, eol, bom))
}
// Paste keeps standalone CRs, while opening a file normalizes them to LF.
fn normalize(bytes: &mut Vec<u8>, file: bool) -> usize {
    let Some(first) = bytes.iter().position(|&x| x == 13) else {
        return 0;
    };
    let mut eol = 1;
    let mut j = first;
    for i in first..bytes.len() {
        let mut b = bytes[i];
        if b == 13 {
            if bytes.get(i + 1) == Some(&10) {
                eol = 2;
                continue;
            }
            if file {
                b = 10
            }
        }
        bytes[j] = b;
        j += 1;
    }
    bytes.truncate(j);
    eol
}
fn encode(s: &str, enc: &str, eol: usize, bom: bool) -> Option<Vec<u8>> {
    if enc != "UTF-8" && !bom && eol == 0 {
        return convert(s.as_bytes(), enc, "UTF-8");
    }
    let extra = if eol == 2 { count_bytes::<true>(s) } else { 0 };
    let mut v = Vec::with_capacity(s.len() + extra + 3);
    if bom {
        v.extend_from_slice(&[239, 187, 191]);
    }
    if eol == 0 {
        v.extend_from_slice(s.as_bytes());
    } else {
        for b in s.bytes() {
            if b == 10 {
                v.push(13);
                if eol == 1 {
                    continue;
                }
            }
            v.push(b)
        }
    }
    if enc == "UTF-8" {
        Some(v)
    } else {
        convert(&v, enc, "UTF-8")
    }
}
