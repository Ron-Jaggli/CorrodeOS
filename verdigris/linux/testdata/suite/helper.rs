#![no_std]
#![no_main]

#[no_mangle]
pub static _fltused: i32 = 0;

use core::sync::atomic::{AtomicU32, Ordering};

static ATTACHED: AtomicU32 = AtomicU32::new(0);

#[no_mangle]
pub extern "C" fn helper_add(a: i32, b: i32) -> i32 {
    a + b + 100
}

#[no_mangle]
pub extern "C" fn helper_attached() -> u32 {
    ATTACHED.load(Ordering::Acquire)
}

#[no_mangle]
pub extern "system" fn DllMain(_inst: usize, reason: u32, _reserved: usize) -> i32 {
    match reason {
        1 => {
            ATTACHED.fetch_add(1, Ordering::AcqRel);
        }
        0 => {
            ATTACHED.fetch_sub(1, Ordering::AcqRel);
        }
        _ => {}
    }
    1
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
