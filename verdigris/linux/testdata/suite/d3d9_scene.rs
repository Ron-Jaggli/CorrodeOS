#![no_std]
#![no_main]

use core::ffi::c_void;
use core::ptr::{null, null_mut};

#[no_mangle]
pub static _fltused: i32 = 0;

#[no_mangle]
pub extern "C" fn __chkstk() {}

#[repr(C)]
struct PresentParams {
    w: u32,
    h: u32,
    fmt: u32,
    count: u32,
    ms: u32,
    msq: u32,
    swap_effect: u32,
    hwnd: usize,
    windowed: i32,
    auto_ds: i32,
    ds_fmt: u32,
    flags: u32,
    hz: u32,
    interval: u32,
}

#[repr(C, packed)]
struct Vertex {
    x: f32,
    y: f32,
    z: f32,
    rhw: f32,
    color: u32,
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetStdHandle(which: u32) -> isize;
    fn WriteFile(file: isize, buf: *const u8, len: u32, written: *mut u32, ov: *mut c_void) -> i32;
    fn ExitProcess(code: u32) -> !;
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn CreateWindowExA(ex: u32, cls: *const u8, title: *const u8, style: u32, x: i32, y: i32, w: i32, h: i32, parent: usize, menu: usize, inst: usize, param: usize) -> usize;
    fn RegisterClassExA(wc: *const u8) -> u16;
    fn DefWindowProcA(hwnd: usize, msg: u32, wp: usize, lp: isize) -> isize;
}

#[link(name = "d3d9", kind = "raw-dylib")]
extern "system" {
    fn Direct3DCreate9(sdk_ver: u32) -> *mut c_void;
}

unsafe fn vslot(obj: *mut c_void, idx: usize) -> usize {
    let vtbl = *(obj as *const *const usize);
    *vtbl.add(idx)
}

#[no_mangle]
pub extern "C" fn start() -> ! {
    unsafe {
        let mut wc = [0u8; 80];
        let cls = b"D3D9Test\0".as_ptr();
        (wc.as_mut_ptr() as *mut u32).write_unaligned(80);
        (wc.as_mut_ptr().add(8) as *mut usize).write_unaligned(DefWindowProcA as *const () as usize);
        (wc.as_mut_ptr().add(64) as *mut usize).write_unaligned(cls as usize);
        RegisterClassExA(wc.as_ptr());
        let hwnd = CreateWindowExA(0, cls, b"DX9\0".as_ptr(), 0x1000_0000, 0, 0, 64, 64, 0, 0, 0, 0);

        let d3d = Direct3DCreate9(32);
        let create_dev: extern "win64" fn(*mut c_void, u32, u32, usize, u32, *mut PresentParams, *mut *mut c_void) -> i32 = core::mem::transmute(vslot(d3d, 16));
        let mut pp = PresentParams {
            w: 64, h: 64, fmt: 21, count: 1, ms: 0, msq: 0, swap_effect: 1, hwnd, windowed: 1, auto_ds: 0, ds_fmt: 0, flags: 0, hz: 0, interval: 0,
        };
        let mut dev = null_mut();
        if create_dev(d3d, 0, 1, hwnd, 0x20, &mut pp, &mut dev) < 0 {
            ExitProcess(1);
        }

        let present: extern "win64" fn(*mut c_void, *const c_void, *const c_void, usize, *const c_void) -> i32 = core::mem::transmute(vslot(dev, 17));
        let begin_scene: extern "win64" fn(*mut c_void) -> i32 = core::mem::transmute(vslot(dev, 41));
        let end_scene: extern "win64" fn(*mut c_void) -> i32 = core::mem::transmute(vslot(dev, 42));
        let clear: extern "win64" fn(*mut c_void, u32, *const c_void, u32, u32, f32, u32) -> i32 = core::mem::transmute(vslot(dev, 43));
        let set_fvf: extern "win64" fn(*mut c_void, u32) -> i32 = core::mem::transmute(vslot(dev, 89));
        let draw_up: extern "win64" fn(*mut c_void, u32, u32, *const c_void, u32) -> i32 = core::mem::transmute(vslot(dev, 83));

        clear(dev, 0, null(), 1, 0xFF10_2030, 1.0, 0);
        begin_scene(dev);
        set_fvf(dev, 0x004 | 0x040);
        let verts = [
            Vertex { x: 32.0, y: 6.0, z: 0.5, rhw: 1.0, color: 0xFFFF_0000 },
            Vertex { x: 58.0, y: 58.0, z: 0.5, rhw: 1.0, color: 0xFFFF_0000 },
            Vertex { x: 6.0, y: 58.0, z: 0.5, rhw: 1.0, color: 0xFFFF_0000 },
        ];
        draw_up(dev, 4, 1, verts.as_ptr().cast(), core::mem::size_of::<Vertex>() as u32);
        end_scene(dev);
        present(dev, null(), null(), 0, null());

        let mut w = 0u32;
        let msg = b"d3d9_ok=1\n";
        WriteFile(GetStdHandle(-11i32 as u32), msg.as_ptr(), msg.len() as u32, &mut w, null_mut());
        ExitProcess(0);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
