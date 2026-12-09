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
}

#[link(name = "custom_plugin", kind = "raw-dylib")]
extern "system" {
    fn PluginMagic(x: i32) -> i32;
}

#[no_mangle]
pub extern "C" fn start() -> ! {
    unsafe {
        let val = PluginMagic(133);
        let mut w = 0u32;
        if val == 1337 {
            let msg = b"plugin_val=1337\n";
            WriteFile(GetStdHandle(-11i32 as u32), msg.as_ptr(), msg.len() as u32, &mut w, null_mut());
            ExitProcess(0);
        } else {
            let msg = b"plugin_val=bad\n";
            WriteFile(GetStdHandle(-11i32 as u32), msg.as_ptr(), msg.len() as u32, &mut w, null_mut());
            ExitProcess(1);
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
