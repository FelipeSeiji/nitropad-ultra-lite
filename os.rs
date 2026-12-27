// Linux x86-64. All access to the allocator is confined to the GUI thread.
use core::alloc::{GlobalAlloc, Layout};
unsafe fn map(size: usize, prot: usize, flags: usize, fd: usize) -> *mut u8 {
    let r: isize;
    asm!("syscall",inlateout("rax")9usize=>r,in("rdi")0usize,in("rsi")size,in("rdx")prot,in("r10")flags,in("r8")fd,in("r9")0usize,out("rcx")_,out("r11")_,options(nostack));
    if r < 0 {
        core::ptr::null_mut()
    } else {
        r as _
    }
}
struct Pages;
unsafe impl dlmalloc::Allocator for Pages {
    fn alloc(&self, size: usize) -> (*mut u8, usize, u32) {
        (unsafe { map(size, 3, 34, usize::MAX) }, size, 0)
    }
    fn remap(&self, _: *mut u8, _: usize, _: usize, _: bool) -> *mut u8 {
        core::ptr::null_mut()
    }
    fn free_part(&self, p: *mut u8, old: usize, new: usize) -> bool {
        self.free(p.wrapping_add(new), old - new)
    }
    fn free(&self, p: *mut u8, n: usize) -> bool {
        unsafe { sys(11, p as _, n, 0) == 0 }
    }
    fn can_release_part(&self, _: u32) -> bool {
        true
    }
    fn allocates_zeros(&self) -> bool {
        true
    }
    fn page_size(&self) -> usize {
        4096
    }
}
static mut HEAP: dlmalloc::Dlmalloc<Pages> = dlmalloc::Dlmalloc::new_with_allocator(Pages);
struct Heap;
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        (*core::ptr::addr_of_mut!(HEAP)).malloc(l.size(), l.align())
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        (*core::ptr::addr_of_mut!(HEAP)).free(p, l.size(), l.align())
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        (*core::ptr::addr_of_mut!(HEAP)).realloc(p, l.size(), l.align(), n)
    }
}
#[global_allocator]
static A: Heap = Heap;
static mut ENV: usize = 0;
fn getenv(key: &[u8]) -> &'static [u8] {
    unsafe {
        let mut ptr = ENV as *const *const i8;
        while !(*ptr).is_null() {
            if let Some(s) = CStr::from_ptr(*ptr).to_bytes_with_nul().strip_prefix(key) {
                return s;
            }
            ptr = ptr.add(1)
        }
        &[]
    }
}
fn home() -> String {
    let b = getenv(b"HOME=");
    String::from_utf8_lossy(b.strip_suffix(&[0]).unwrap_or(b)).into_owned()
}
fn stat(path: &str) -> Option<[u64; 18]> {
    let mut s = [0u64; 18];
    (unsafe { sys(4, c(path).as_ptr() as _, s.as_mut_ptr() as _, 0) } == 0).then_some(s)
}
fn exists(path: &str) -> bool {
    stat(path).is_some()
}
fn stamp(path: &str) -> [u64; 4] {
    let s = stat(path).unwrap_or_default();
    [s[1], s[6], s[11], s[12]]
}
fn real(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let mut p = [0u8; 4096];
    if let Some(f) = File::open(c(path).as_bytes_with_nul()) {
        let n = unsafe {
            sys(
                89,
                c(&format!("/proc/self/fd/{}", f.0)).as_ptr() as _,
                p.as_mut_ptr() as _,
                p.len(),
            )
        };
        if n > 0 && (n as usize) < p.len() {
            if let Ok(v) = str::from_utf8(&p[..n as usize]) {
                return v.into();
            }
        }
    }
    path.into()
}
fn read_all(fd: usize) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    // Linux x86_64 fstat. Treat size as a hint only (pipes, /proc, growing files).
    let mut info = [0u64; 18];
    if unsafe { sys(5, fd, info.as_mut_ptr() as _, 0) } == 0
        && info[3] & 0o170000 == 0o100000
        && info[6] > 8192
    {
        let _ = data.try_reserve_exact((info[6] as usize).min(256 << 20));
    }
    let mut b = [0u8; 8192];
    loop {
        let n = unsafe { sys(0, fd, b.as_mut_ptr() as _, b.len()) };
        if n == 0 {
            return Some(data);
        }
        if n < 0 {
            return None;
        }
        data.extend_from_slice(&b[..n as usize])
    }
}
fn read_doc(path: &str) -> Option<Vec<u8>> {
    let f = File::open(c(path).as_bytes_with_nul())?;
    read_all(f.0)
}
fn read_data<T>(path: &str, cb: impl FnOnce(&[u8]) -> Option<T>) -> Option<T> {
    cb(&read_doc(path)?)
}
fn save_bytes(fd: usize, mut b: &[u8]) -> bool {
    while !b.is_empty() {
        let n = unsafe { sys(1, fd, b.as_ptr() as _, b.len()) };
        if n <= 0 {
            return false;
        }
        b = &b[n as usize..]
    }
    true
}
fn random() -> u64 {
    let mut r = 0u64;
    unsafe {
        sys(318, &mut r as *mut _ as _, 8, 0);
    }
    r
}
fn write(path: &str, data: &[u8]) -> bool {
    let dir = path.rsplit_once('/').map_or(".", |v| v.0);
    let tmp = c(&format!("{dir}/.nitropad-{:x}", random()));
    let original = stat(path);
    let path = c(path);
    unsafe {
        if original.is_some_and(|s| s[3] & 0xf000 != 0x8000)
            || original.is_some() && sys(21, path.as_ptr() as _, 2, 0) != 0
        {
            return false;
        }
        let fd = sys(2, tmp.as_ptr() as _, 0xc1, 0o600);
        if fd < 0 {
            return false;
        }
        let f = File(fd as _);
        let ok = save_bytes(f.0, data)
            && original.is_none_or(|s| sys(91, f.0, s[3] as usize & 511, 0) == 0)
            && sys(74, f.0, 0, 0) == 0
            && sys(82, tmp.as_ptr() as _, path.as_ptr() as _, 0) == 0;
        if !ok {
            sys(87, tmp.as_ptr() as _, 0, 0);
        } else if let Some(d) = File::open(c(dir).as_bytes_with_nul()) {
            sys(74, d.0, 0, 0);
        }
        ok
    }
}
// Launch with explicit argv. No shell interpolation. Reap synchronous children.
fn process(args: &[&str], wait: bool, capture: bool) -> Option<Vec<u8>> {
    unsafe {
        let a: Vec<_> = args.iter().map(|s| c(s)).collect();
        let mut v: Vec<usize> = a.iter().map(|s| s.as_ptr() as usize).collect();
        v.push(0);
        let mut pipe = [0i32; 2];
        if capture && sys(22, pipe.as_mut_ptr() as _, 0, 0) != 0 {
            return None;
        }
        let pid = sys(57, 0, 0, 0);
        if pid == 0 {
            if !wait {
                let second = sys(57, 0, 0, 0);
                if second != 0 {
                    exit(if second < 0 { 1 } else { 0 })
                }
            }
            if capture {
                sys(3, pipe[0] as _, 0, 0);
                sys(33, pipe[1] as _, 1, 0);
                sys(3, pipe[1] as _, 0, 0);
            }
            sys(59, v[0], v.as_ptr() as _, ENV);
            exit(127)
        }
        if capture {
            sys(3, pipe[1] as _, 0, 0);
        }
        let out = if capture {
            let f = File(pipe[0] as _);
            read_all(f.0)?
        } else {
            Vec::new()
        };
        if pid < 0 {
            return None;
        }
        let mut status = 0i32;
        let result: isize;
        asm!("syscall",inlateout("rax")61usize=>result,in("rdi")pid,in("rsi")&mut status,in("rdx")0usize,in("r10")0usize,out("rcx")_,out("r11")_,options(nostack));
        (result == pid && status == 0).then_some(out)
    }
}
fn spawn(path: &str) {
    process(&["/proc/self/exe", "--", path], false, false);
}
