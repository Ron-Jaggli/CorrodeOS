#![no_std]
#![no_main]

#[no_mangle]
pub static _fltused: i32 = 0;

#[no_mangle]
pub extern "C" fn __chkstk() {}

use core::ffi::c_void;
use core::ptr::{null, null_mut};
use core::sync::atomic::{AtomicU32, Ordering};

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetStdHandle(which: u32) -> isize;
    fn WriteFile(file: isize, buf: *const u8, len: u32, written: *mut u32, ov: *mut c_void) -> i32;
    fn ExitProcess(code: u32) -> !;
    fn CreateThread(sa: *mut c_void, stack: usize, start: extern "system" fn(usize) -> u32, param: usize, flags: u32, tid: *mut u32) -> isize;
    fn ExitThread(code: u32) -> !;
    fn WaitForSingleObject(h: isize, ms: u32) -> u32;
    fn WaitForMultipleObjects(count: u32, handles: *const isize, wait_all: i32, ms: u32) -> u32;
    fn GetExitCodeThread(h: isize, code: *mut u32) -> i32;
    fn CloseHandle(h: isize) -> i32;
    fn InitializeCriticalSection(cs: *mut [u64; 5]);
    fn EnterCriticalSection(cs: *mut [u64; 5]);
    fn LeaveCriticalSection(cs: *mut [u64; 5]);
    fn DeleteCriticalSection(cs: *mut [u64; 5]);
    fn CreateEventW(sa: *mut c_void, manual: i32, initial: i32, name: *const u16) -> isize;
    fn SetEvent(h: isize) -> i32;
    fn TlsAlloc() -> u32;
    fn TlsSetValue(slot: u32, val: usize) -> i32;
    fn TlsGetValue(slot: u32) -> usize;
    fn TlsFree(slot: u32) -> i32;
}

static mut CS: [u64; 5] = [0; 5];
static mut SHARED_SUM: u32 = 0;
static EVENT: AtomicU32 = AtomicU32::new(0);
static TLS_SLOT: AtomicU32 = AtomicU32::new(0);
static TLS_OK: AtomicU32 = AtomicU32::new(1);

fn print(s: &[u8]) {
    let mut w = 0u32;
    unsafe { WriteFile(GetStdHandle(-11i32 as u32), s.as_ptr(), s.len() as u32, &mut w, null_mut()) };
}

fn print_u32(mut v: u32) {
    let mut buf = [0u8; 16];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    print(&buf[i..]);
}

extern "system" fn worker(param: usize) -> u32 {
    let slot = TLS_SLOT.load(Ordering::Acquire);
    let expected = param * 100 + 7;
    unsafe {
        TlsSetValue(slot, expected);
        WaitForSingleObject(EVENT.load(Ordering::Acquire) as isize, 5000);
        if TlsGetValue(slot) != expected {
            TLS_OK.store(0, Ordering::Release);
        }
        EnterCriticalSection(core::ptr::addr_of_mut!(CS));
        SHARED_SUM += param as u32;
        LeaveCriticalSection(core::ptr::addr_of_mut!(CS));
    }
    let exit_code = param as u32 + 10;
    if param == 4 {
        unsafe { ExitThread(exit_code) };
    }
    exit_code
}

#[no_mangle]
pub extern "C" fn start() -> ! {
    unsafe {
        InitializeCriticalSection(core::ptr::addr_of_mut!(CS));
        let slot = TlsAlloc();
        TLS_SLOT.store(slot, Ordering::Release);
        TlsSetValue(slot, 999);

        let ev = CreateEventW(null_mut(), 1, 0, null());
        EVENT.store(ev as u32, Ordering::Release);

        let mut handles = [0isize; 4];
        for i in 0..4usize {
            handles[i] = CreateThread(null_mut(), 0, worker, i + 1, 0, null_mut());
        }
        SetEvent(ev);
        WaitForMultipleObjects(4, handles.as_ptr(), 1, 10_000);

        let mut exit_sum = 0u32;
        for h in handles {
            let mut c = 0u32;
            GetExitCodeThread(h, &mut c);
            exit_sum += c;
            CloseHandle(h);
        }
        let main_tls = if TlsGetValue(slot) == 999 { 1 } else { 0 };
        let tls_ok = TLS_OK.load(Ordering::Acquire) & main_tls;
        let sum = SHARED_SUM;

        TlsFree(slot);
        CloseHandle(ev);
        DeleteCriticalSection(core::ptr::addr_of_mut!(CS));

        print(b"threads=4 sum=");
        print_u32(sum);
        print(b" tls_ok=");
        print_u32(tls_ok);
        print(b" exit_sum=");
        print_u32(exit_sum);
        print(b"\n");
        ExitProcess(if sum == 10 && tls_ok == 1 && exit_sum == 50 { 0 } else { 1 });
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
