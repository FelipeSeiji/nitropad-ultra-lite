#![no_std]
#![no_main]
mod adaptive;
mod batch;
use core::ffi::c_void;
use core::{
    arch::{asm, global_asm},
    ffi::CStr,
};

mod x;
global_asm!(
    ".global _start",
    "_start:",
    "mov rdi,rsp",
    "call start",
    "ud2"
);
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    msg(b"NitroPad: erro interno\n");
    exit(1)
}
unsafe fn sys(n: usize, a: usize, b: usize, c: usize) -> isize {
    let r: isize;
    asm!("syscall",inlateout("rax") n=>r,in("rdi") a,in("rsi") b,in("rdx") c,out("rcx") _,out("r11") _,options(nostack));
    r
}
fn exit(code: usize) -> ! {
    unsafe {
        sys(60, code, 0, 0);
        core::hint::unreachable_unchecked()
    }
}
fn send(fd: usize, mut bytes: &[u8]) {
    while !bytes.is_empty() {
        let n = unsafe { sys(1, fd, bytes.as_ptr() as _, bytes.len()) };
        if n <= 0 {
            exit(1)
        }
        bytes = &bytes[n as usize..]
    }
}
fn msg(b: &[u8]) {
    send(2, b)
}
struct File(usize);
impl Drop for File {
    fn drop(&mut self) {
        unsafe {
            sys(3, self.0, 0, 0);
        }
    }
}
impl File {
    fn open(path: &[u8]) -> Option<Self> {
        if path.last() != Some(&0) {
            return None;
        }
        let n = unsafe { sys(2, path.as_ptr() as _, 524288, 0) };
        (n >= 0).then(|| File(n as _))
    }
    fn get(&self, b: &mut [u8]) -> usize {
        unsafe { sys(0, self.0, b.as_mut_ptr() as _, b.len()).max(0) as _ }
    }
    fn exact(&self, mut b: &mut [u8]) -> Option<()> {
        while !b.is_empty() {
            let n = self.get(b);
            if n == 0 {
                return None;
            }
            b = &mut b[n..]
        }
        Some(())
    }
}
#[no_mangle]
unsafe extern "C" fn memcpy(p: *mut c_void, q: *const c_void, n: usize) -> *mut c_void {
    asm!("rep movsb",inout("rdi") p=>_,inout("rsi") q=>_,inout("rcx") n=>_,options(nostack));
    p
}
#[no_mangle]
unsafe extern "C" fn memset(p: *mut c_void, v: i32, n: usize) -> *mut c_void {
    asm!("rep stosb",inout("rdi") p=>_,in("al") v as u8,inout("rcx") n=>_,options(nostack));
    p
}
#[no_mangle]
unsafe extern "C" fn memmove(p: *mut c_void, q: *const c_void, n: usize) -> *mut c_void {
    if n != 0 && p as usize > q as usize {
        asm!("std","rep movsb","cld",inout("rdi") p.cast::<u8>().add(n-1)=>_,inout("rsi") q.cast::<u8>().add(n-1)=>_,inout("rcx") n=>_,options(nostack));
        p
    } else {
        memcpy(p, q, n)
    }
}
#[no_mangle]
unsafe extern "C" fn bcmp(p: *const c_void, q: *const c_void, n: usize) -> i32 {
    for i in 0..n {
        let d = p.cast::<u8>().add(i).read_volatile() as i32
            - q.cast::<u8>().add(i).read_volatile() as i32;
        if d != 0 {
            return d;
        }
    }
    0
}
#[no_mangle]
unsafe extern "C" fn memcmp(p: *const c_void, q: *const c_void, n: usize) -> i32 {
    bcmp(p, q, n)
}
#[no_mangle]
unsafe extern "C" fn strlen(p: *const i8) -> usize {
    let mut n = 0;
    while p.add(n).read_volatile() != 0 {
        n += 1
    }
    n
}
extern crate alloc;
use alloc::{
    ffi::CString,
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::{fmt::Write, mem, str};
fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}
fn num(i: usize) -> String {
    i.to_string()
}
fn cat(parts: &[&str]) -> String {
    parts.concat()
}
include!("os.rs");
include!("io.rs");
include!("document.rs");
include!("ui.rs");
include!("actions.rs");
include!("pdf.rs");
fn conf<'a>(cfg: &'a str, k: &str, def: &'a str) -> &'a str {
    cfg.lines()
        .filter_map(|x| x.split_once('='))
        .find(|(a, _)| *a == k)
        .map_or(def, |(_, b)| b.trim_ascii())
}
fn int(cfg: &str, k: &str, def: usize) -> usize {
    conf(cfg, k, "").parse().unwrap_or(def)
}
include!("events.rs");
// Precompiled alloc can reference unwinding symbols even with panic=abort.
#[no_mangle]
extern "C" fn rust_eh_personality() -> ! {
    exit(1)
}
#[no_mangle]
extern "C" fn _Unwind_Resume(_: *mut c_void) -> ! {
    exit(1)
}
