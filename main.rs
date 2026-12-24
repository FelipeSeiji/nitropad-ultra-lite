#![no_std]
#![no_main]
extern crate alloc;
use alloc::{ffi::CString, string::String, vec::Vec};
use core::ffi::CStr;
type P = *mut i8;
type S = *const i8;
const NIL: P = core::ptr::null_mut();
extern "C" {
    fn malloc(n: usize) -> P;
    fn free(p: P);
    fn abort() -> !;
    fn snprintf(p: P, n: usize, f: S, ...) -> i32;
}
mod runtime {
    use super::*;
    use core::alloc::{GlobalAlloc, Layout};
    struct Heap;
    extern "C" {
        fn realloc(ptr: P, n: usize) -> P;
        fn aligned_alloc(a: usize, n: usize) -> P;
    }
    unsafe impl GlobalAlloc for Heap {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            if l.align() <= 16 {
                malloc(l.size()).cast()
            } else {
                aligned_alloc(l.align(), l.pad_to_align().size()).cast()
            }
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            if l.align() <= 16 {
                return realloc(p.cast(), n).cast();
            }
            let v = self.alloc(Layout::from_size_align(n, l.align()).unwrap());
            if !v.is_null() {
                core::ptr::copy_nonoverlapping(p, v, n.min(l.size()));
                self.dealloc(p, l)
            }
            v
        }
        unsafe fn dealloc(&self, p: *mut u8, _: Layout) {
            free(p.cast())
        }
    }
    #[global_allocator]
    static A: Heap = Heap;
    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        unsafe { abort() }
    }
    #[no_mangle]
    extern "C" fn rust_eh_personality() {}
}
fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}
use core::{mem, slice, str};
fn num(n: usize) -> String {
    let mut b = [0i8; 32];
    unsafe {
        snprintf(b.as_mut_ptr(), 32, c"%zu".as_ptr(), n);
        copy(b.as_ptr())
    }
}
unsafe fn copy(p: S) -> String {
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}
fn cat(parts: &[&str]) -> String {
    parts.concat()
}
fn conf<'a>(cfg: &'a str, k: &str, def: &'a str) -> &'a str {
    cfg.lines()
        .filter_map(|x| x.split_once('='))
        .find(|(a, _)| *a == k)
        .map_or(def, |(_, b)| b.trim_ascii())
}
fn int(cfg: &str, k: &str, def: usize) -> usize {
    conf(cfg, k, "").parse().unwrap_or(def)
}
include!("io.rs");
include!("document.rs");
include!("ui.rs");
include!("events.rs");
