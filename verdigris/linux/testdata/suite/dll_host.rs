#![no_std]
#![no_main]

#[no_mangle]
pub static _fltused: i32 = 0;

use core::ffi::c_void;
use core::ptr::null_mut;

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetStdHandle(which: u32) -> isize;
    fn WriteFile(file: isize, buf: *const u8, len: u32, written: *mut u32, ov: *mut c_void) -> i32;
    fn ExitProcess(code: u32) -> !;
    fn LoadLibraryA(name: *const u8) -> usize;
    fn GetProcAddress(hmod: usize, name: *const u8) -> usize;
    fn FreeLibrary(hmod: usize) -> i32;
}

fn print(s: &[u8]) {
    let mut w = 0u32;
    unsafe { WriteFile(GetStdHandle(-11i32 as u32), s.as_ptr(), s.len() as u32, &mut w, null_mut()) };
}

fn print_i32(v: i32) {
    let mut n = v as u32;
    let mut buf = [0u8; 16];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    print(&buf[i..]);
}

#[no_mangle]
pub extern "C" fn start() -> ! {
    unsafe {
        let hmod = LoadLibraryA(b"helper.dll\0".as_ptr());
        if hmod == 0 {
            print(b"dll_ok=0\n");
            ExitProcess(1);
        }
        let add_p = GetProcAddress(hmod, b"helper_add\0".as_ptr());
        let att_p = GetProcAddress(hmod, b"helper_attached\0".as_ptr());
        if add_p == 0 || att_p == 0 {
            print(b"dll_ok=0 missing\n");
            ExitProcess(2);
        }
        let add_fn: extern "C" fn(i32, i32) -> i32 = core::mem::transmute(add_p);
        let att_fn: extern "C" fn() -> u32 = core::mem::transmute(att_p);
        let sum = add_fn(20, 22);
        let attached = att_fn();
        FreeLibrary(hmod);

        print(b"dll_ok=1 sum=");
        print_i32(sum);
        print(b" attached=");
        print_i32(attached as i32);
        print(b"\n");
        ExitProcess(if sum == 142 && attached == 1 { 0 } else { 3 });
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
