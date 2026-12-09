#![no_std]
#![no_main]

use core::ffi::c_void;
use core::ptr::null;
use core::ptr::null_mut;

#[repr(C)]
struct WndClassExA {
    cb_size: u32,
    style: u32,
    wnd_proc: extern "system" fn(usize, u32, usize, isize) -> isize,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: usize,
    h_icon: usize,
    h_cursor: usize,
    hbr_background: usize,
    lpsz_menu_name: *const u8,
    lpsz_class_name: *const u8,
    h_icon_sm: usize,
}

#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct PaintStruct {
    hdc: usize,
    f_erase: i32,
    rc_paint: Rect,
    f_restore: i32,
    f_inc_update: i32,
    rgb_reserved: [u8; 32],
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetStdHandle(which: u32) -> isize;
    fn WriteFile(file: isize, buf: *const u8, len: u32, written: *mut u32, ov: *mut c_void) -> i32;
    fn ExitProcess(code: u32) -> !;
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn RegisterClassExA(wc: *const WndClassExA) -> u16;
    fn CreateWindowExA(ex: u32, cls: *const u8, title: *const u8, style: u32, x: i32, y: i32, w: i32, h: i32, parent: usize, menu: usize, inst: usize, param: usize) -> usize;
    fn ShowWindow(hwnd: usize, cmd: i32) -> i32;
    fn UpdateWindow(hwnd: usize) -> i32;
    fn DefWindowProcA(hwnd: usize, msg: u32, wp: usize, lp: isize) -> isize;
    fn BeginPaint(hwnd: usize, ps: *mut PaintStruct) -> usize;
    fn EndPaint(hwnd: usize, ps: *const PaintStruct) -> i32;
    fn FillRect(hdc: usize, rc: *const Rect, brush: usize) -> i32;
    fn PostQuitMessage(code: i32);
}

#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> usize;
    fn DeleteObject(obj: usize) -> i32;
    fn SetTextColor(hdc: usize, color: u32) -> u32;
    fn SetBkMode(hdc: usize, mode: i32) -> i32;
    fn TextOutA(hdc: usize, x: i32, y: i32, s: *const u8, len: i32) -> i32;
}

static mut PAINTED: bool = false;

extern "system" fn wnd_proc(hwnd: usize, msg: u32, wp: usize, lp: isize) -> isize {
    const WM_PAINT: u32 = 0x000F;
    const WM_DESTROY: u32 = 0x0002;
    match msg {
        WM_PAINT => unsafe {
            let mut ps: PaintStruct = core::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            // COLORREF is 0x00BBGGRR -> (R=20, G=180, B=90)
            let br = CreateSolidBrush(0x005A_B414);
            let full = Rect { left: 0, top: 0, right: 64, bottom: 64 };
            FillRect(hdc, &full, br);
            DeleteObject(br);
            SetBkMode(hdc, 1);
            SetTextColor(hdc, 0x00FF_FFFF);
            TextOutA(hdc, 4, 24, b"OK".as_ptr(), 2);
            EndPaint(hwnd, &ps);
            PAINTED = true;
            0
        },
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcA(hwnd, msg, wp, lp) },
    }
}

#[no_mangle]
pub extern "C" fn start() -> ! {
    unsafe {
        let cls = b"VerdigrisGdiWnd\0".as_ptr();
        let wc = WndClassExA {
            cb_size: core::mem::size_of::<WndClassExA>() as u32,
            style: 0,
            wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: 0,
            h_icon: 0,
            h_cursor: 0,
            hbr_background: 0,
            lpsz_menu_name: null(),
            lpsz_class_name: cls,
            h_icon_sm: 0,
        };
        RegisterClassExA(&wc);
        let hwnd = CreateWindowExA(0, cls, b"GDI\0".as_ptr(), 0x1000_0000, 0, 0, 64, 64, 0, 0, 0, 0);
        ShowWindow(hwnd, 5);
        UpdateWindow(hwnd);
        let mut w = 0u32;
        let msg = if PAINTED { b"gui_ok=1\n" } else { b"gui_ok=0\n" };
        WriteFile(GetStdHandle(-11i32 as u32), msg.as_ptr(), msg.len() as u32, &mut w, null_mut());
        ExitProcess(if hwnd != 0 && PAINTED { 0 } else { 1 });
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
