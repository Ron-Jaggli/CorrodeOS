#![no_std]
#![no_main]

use core::ffi::c_void;
use core::ptr::{null, null_mut};

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetStdHandle(which: u32) -> isize;
    fn WriteFile(file: isize, buf: *const u8, len: u32, written: *mut u32, ov: *mut c_void) -> i32;
    fn ExitProcess(code: u32) -> !;
    fn GetCommandLineA() -> *const u8;
    fn QueryPerformanceCounter(count: *mut i64) -> i32;
    fn QueryPerformanceFrequency(freq: *mut i64) -> i32;
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn RegisterClassExA(wc: *const WndClassExA) -> u16;
    fn CreateWindowExA(
        ex: u32,
        cls: *const u8,
        title: *const u8,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: usize,
        menu: usize,
        inst: usize,
        param: usize,
    ) -> usize;
    fn ShowWindow(hwnd: usize, cmd: i32) -> i32;
    fn DefWindowProcA(hwnd: usize, msg: u32, wp: usize, lp: isize) -> isize;
}

#[link(name = "d3d9", kind = "raw-dylib")]
extern "system" {
    fn Direct3DCreate9(sdk_version: u32) -> *mut c_void;
}

#[no_mangle]
pub static _fltused: i32 = 0;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(99) }
}

fn print(s: &[u8]) {
    unsafe {
        let h = GetStdHandle((-11i32) as u32);
        let mut w = 0u32;
        WriteFile(h, s.as_ptr(), s.len() as u32, &mut w, null_mut());
    }
}

fn fail(msg: &[u8], code: u32) -> ! {
    print(msg);
    unsafe { ExitProcess(code) }
}

fn qpc_now() -> i64 {
    let mut v = 0i64;
    unsafe { QueryPerformanceCounter(&mut v) };
    v
}

fn print_u64(mut v: u64) {
    let mut buf = [0u8; 24];
    if v == 0 {
        print(b"0");
        return;
    }
    let mut i = buf.len();
    while v > 0 {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    print(&buf[i..]);
}

fn print_x100(label: &[u8], val_x100: u64) {
    print(label);
    print_u64(val_x100 / 100);
    print(b".");
    let frac = val_x100 % 100;
    let d1 = b'0' + (frac / 10) as u8;
    let d2 = b'0' + (frac % 10) as u8;
    print(&[d1, d2]);
}

fn has_cmd_flag(flag: &[u8]) -> bool {
    unsafe {
        let p = GetCommandLineA();
        if p.is_null() {
            return false;
        }
        let mut len = 0usize;
        while *p.add(len) != 0 {
            len += 1;
        }
        if len < flag.len() {
            return false;
        }
        core::slice::from_raw_parts(p, len)
            .windows(flag.len())
            .any(|w| w == flag)
    }
}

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

extern "system" fn wnd_proc(hwnd: usize, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe { DefWindowProcA(hwnd, msg, wp, lp) }
}

#[repr(C)]
struct D3dPresentParameters {
    back_buffer_width: u32,
    back_buffer_height: u32,
    back_buffer_format: u32,
    back_buffer_count: u32,
    multisample_type: u32,
    multisample_quality: u32,
    swap_effect: u32,
    h_device_window: usize,
    windowed: i32,
    enable_auto_depth_stencil: i32,
    auto_depth_stencil_format: u32,
    flags: u32,
    full_screen_refresh_rate_in_hz: u32,
    presentation_interval: u32,
}

#[repr(C)]
struct D3dViewport9 {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    min_z: f32,
    max_z: f32,
}

#[repr(C)]
struct D3dLockedRect {
    pitch: i32,
    p_bits: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct D3dColorValue {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct D3dVector {
    x: f32,
    y: f32,
    z: f32,
}

#[repr(C)]
struct D3dLight9 {
    ty: u32,
    diffuse: D3dColorValue,
    specular: D3dColorValue,
    ambient: D3dColorValue,
    position: D3dVector,
    direction: D3dVector,
    range: f32,
    falloff: f32,
    attenuation0: f32,
    attenuation1: f32,
    attenuation2: f32,
    theta: f32,
    phi: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FfpVertex {
    pos: [f32; 3],
    norm: [f32; 3],
    diffuse: u32,
    uv: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Sm3Vertex {
    pos: [f32; 3],
    diffuse: u32,
}

unsafe fn vslot(obj: *mut c_void, idx: usize) -> usize {
    let vtbl = *(obj as *const *const usize);
    *vtbl.add(idx)
}

fn fast_sin_cos(x: f32) -> (f32, f32) {
    let pi2 = 6.2831853f32;
    let mut t = x;
    while t > 3.14159265f32 {
        t -= pi2;
    }
    while t < -3.14159265f32 {
        t += pi2;
    }
    let t2 = t * t;
    let s = t * (1.0 - t2 / 6.0 + (t2 * t2) / 120.0);
    let c = 1.0 - t2 * 0.5 + (t2 * t2) / 24.0;
    (s, c)
}

static VS_SM3: [u32; 33] = [
    0xFFFE_0300, // vs_3_0
    0x0200_001F, 0x8000_0000, 0x900F_0000, // dcl_position v0
    0x0200_001F, 0x8000_000A, 0x900F_0001, // dcl_color v1
    0x0200_001F, 0x8000_0000, 0xE00F_0000, // dcl_position o0
    0x0200_001F, 0x8000_000A, 0xE00F_0001, // dcl_color o1
    0x0300_0009, 0xE001_0000, 0x90E4_0000, 0xA0E4_0000, // dp4 o0.x, v0, c0
    0x0300_0009, 0xE002_0000, 0x90E4_0000, 0xA0E4_0001, // dp4 o0.y, v0, c1
    0x0300_0009, 0xE004_0000, 0x90E4_0000, 0xA0E4_0002, // dp4 o0.z, v0, c2
    0x0300_0009, 0xE008_0000, 0x90E4_0000, 0xA0E4_0003, // dp4 o0.w, v0, c3
    0x0200_0001, 0xE00F_0001, 0x90E4_0001, // mov o1, v1
    0x0000_FFFF,
];

static PS_SM3: [u32; 9] = [
    0xFFFF_0300, // ps_3_0
    0x0200_001F, 0x8000_000A, 0x900F_0000, // dcl_color v0
    0x0300_0005, 0x800F_0800, 0x90E4_0000, 0xA0E4_0000, // mul oC0, v0, c0
    0x0000_FFFF,
];

const GRID: usize = 32; // 32 * 32 * 2 = 2048 indexed triangles
const VERTS: usize = (GRID + 1) * (GRID + 1);
const IDXS: usize = GRID * GRID * 6;
const FVF_FFP: u32 = 0x152; // XYZ | NORMAL | DIFFUSE | TEX1
const FVF_SM3: u32 = 0x42; // XYZ | DIFFUSE

#[no_mangle]
pub extern "C" fn start() -> ! {
    unsafe {
        let mut freq = 1i64;
        QueryPerformanceFrequency(&mut freq);
        let t_start = qpc_now();
        let bench = has_cmd_flag(b"--bench");
        let w: u32 = 1280;
        let h: u32 = 720;
        let frames: u32 = if bench { 300 } else { 4 };

        let cls = b"d3d9_bench_cls\0";
        let wc = WndClassExA {
            cb_size: core::mem::size_of::<WndClassExA>() as u32,
            style: 0x0023,
            wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: 0,
            h_icon: 0,
            h_cursor: 0,
            hbr_background: 0,
            lpsz_menu_name: null(),
            lpsz_class_name: cls.as_ptr(),
            h_icon_sm: 0,
        };
        RegisterClassExA(&wc);
        let hwnd = CreateWindowExA(0, cls.as_ptr(), b"d3d9_gpu_bench\0".as_ptr(), 0x10CF0000, 0, 0, w as i32, h as i32, 0, 0, 0, 0);
        if hwnd == 0 {
            fail(b"d3d9_fail_hwnd\n", 1);
        }
        ShowWindow(hwnd, 5);

        let d3d9 = Direct3DCreate9(32);
        if d3d9.is_null() {
            fail(b"d3d9_fail_d3d9\n", 2);
        }
        let mut pp = D3dPresentParameters {
            back_buffer_width: w,
            back_buffer_height: h,
            back_buffer_format: 21, // A8R8G8B8
            back_buffer_count: 1,
            multisample_type: 0,
            multisample_quality: 0,
            swap_effect: 1,
            h_device_window: hwnd,
            windowed: 1,
            enable_auto_depth_stencil: 1,
            auto_depth_stencil_format: 75, // D24S8
            flags: 0,
            full_screen_refresh_rate_in_hz: 0,
            presentation_interval: if bench { 0x8000_0000 } else { 0 },
        };
        type CreateDevFn = unsafe extern "system" fn(*mut c_void, u32, u32, usize, u32, *mut D3dPresentParameters, *mut *mut c_void) -> i32;
        let create_dev: CreateDevFn = core::mem::transmute(vslot(d3d9, 16));
        let mut dev: *mut c_void = null_mut();
        if create_dev(d3d9, 0, 1, hwnd, 0x40, &mut pp, &mut dev) < 0 || dev.is_null() {
            fail(b"d3d9_fail_device\n", 3);
        }

        // Checkerboard texture
        type CreateTexFn = unsafe extern "system" fn(*mut c_void, u32, u32, u32, u32, u32, u32, *mut *mut c_void, *mut c_void) -> i32;
        let create_tex: CreateTexFn = core::mem::transmute(vslot(dev, 23));
        let mut tex: *mut c_void = null_mut();
        if create_tex(dev, 64, 64, 1, 0, 21, 1, &mut tex, null_mut()) < 0 {
            fail(b"d3d9_fail_tex\n", 4);
        }
        type LockRectFn = unsafe extern "system" fn(*mut c_void, u32, *mut D3dLockedRect, *const c_void, u32) -> i32;
        type UnlockRectFn = unsafe extern "system" fn(*mut c_void, u32) -> i32;
        let lock_rect: LockRectFn = core::mem::transmute(vslot(tex, 19));
        let unlock_rect: UnlockRectFn = core::mem::transmute(vslot(tex, 20));
        let mut lr = D3dLockedRect { pitch: 0, p_bits: null_mut() };
        if lock_rect(tex, 0, &mut lr, null(), 0) < 0 || lr.p_bits.is_null() {
            fail(b"d3d9_fail_tex_lock\n", 5);
        }
        for y in 0..64usize {
            let row = core::slice::from_raw_parts_mut((lr.p_bits as *mut u8).add(y * lr.pitch as usize), 64 * 4);
            for x in 0..64usize {
                let chk = ((x >> 3) ^ (y >> 3)) & 1;
                let off = x * 4;
                row[off] = if chk == 0 { 80 } else { 220 };
                row[off + 1] = if chk == 0 { 220 } else { 180 };
                row[off + 2] = if chk == 0 { 240 } else { 60 };
                row[off + 3] = 255;
            }
        }
        unlock_rect(tex, 0);

        // Static VB & IB (2,048 indexed triangles)
        type CreateVbFn = unsafe extern "system" fn(*mut c_void, u32, u32, u32, u32, *mut *mut c_void, *mut c_void) -> i32;
        type CreateIbFn = unsafe extern "system" fn(*mut c_void, u32, u32, u32, u32, *mut *mut c_void, *mut c_void) -> i32;
        type BufLockFn = unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void, u32) -> i32;
        type BufUnlockFn = unsafe extern "system" fn(*mut c_void) -> i32;

        let create_vb: CreateVbFn = core::mem::transmute(vslot(dev, 26));
        let create_ib: CreateIbFn = core::mem::transmute(vslot(dev, 27));

        let vb_bytes = (VERTS * core::mem::size_of::<FfpVertex>()) as u32;
        let mut vb: *mut c_void = null_mut();
        if create_vb(dev, vb_bytes, 0, FVF_FFP, 1, &mut vb, null_mut()) < 0 {
            fail(b"d3d9_fail_vb\n", 6);
        }
        let vb_lock: BufLockFn = core::mem::transmute(vslot(vb, 11));
        let vb_unlock: BufUnlockFn = core::mem::transmute(vslot(vb, 12));
        let mut vb_ptr: *mut c_void = null_mut();
        if vb_lock(vb, 0, vb_bytes, &mut vb_ptr, 0) < 0 {
            fail(b"d3d9_fail_vb_lock\n", 7);
        }
        let verts = core::slice::from_raw_parts_mut(vb_ptr as *mut FfpVertex, VERTS);
        for j in 0..=GRID {
            for i in 0..=GRID {
                let u = i as f32 / GRID as f32;
                let v = j as f32 / GRID as f32;
                verts[j * (GRID + 1) + i] = FfpVertex {
                    pos: [u * 1.4 - 0.7, v * 1.4 - 0.7, (0.5 + 0.12 * ((i as f32 * 0.3) - (j as f32 * 0.2))).clamp(0.1, 0.9)],
                    norm: [0.0, 0.2, -0.98],
                    diffuse: 0xFF_FF_EE_CC,
                    uv: [u * 4.0, v * 4.0],
                };
            }
        }
        vb_unlock(vb);

        let ib_bytes = (IDXS * 2) as u32;
        let mut ib: *mut c_void = null_mut();
        if create_ib(dev, ib_bytes, 0, 101 /* INDEX16 */, 1, &mut ib, null_mut()) < 0 {
            fail(b"d3d9_fail_ib\n", 8);
        }
        let ib_lock: BufLockFn = core::mem::transmute(vslot(ib, 11));
        let ib_unlock: BufUnlockFn = core::mem::transmute(vslot(ib, 12));
        let mut ib_ptr: *mut c_void = null_mut();
        if ib_lock(ib, 0, ib_bytes, &mut ib_ptr, 0) < 0 {
            fail(b"d3d9_fail_ib_lock\n", 9);
        }
        let idxs = core::slice::from_raw_parts_mut(ib_ptr as *mut u16, IDXS);
        let mut k = 0usize;
        for j in 0..GRID {
            for i in 0..GRID {
                let r0 = j * (GRID + 1);
                let r1 = (j + 1) * (GRID + 1);
                let v00 = (r0 + i) as u16;
                let v10 = (r0 + i + 1) as u16;
                let v01 = (r1 + i) as u16;
                let v11 = (r1 + i + 1) as u16;
                idxs[k] = v00;
                idxs[k + 1] = v10;
                idxs[k + 2] = v01;
                idxs[k + 3] = v10;
                idxs[k + 4] = v11;
                idxs[k + 5] = v01;
                k += 6;
            }
        }
        ib_unlock(ib);

        // SM 3.0 triangle vertex buffer + shaders
        let sm3_bytes = (3 * core::mem::size_of::<Sm3Vertex>()) as u32;
        let mut sm3_vb: *mut c_void = null_mut();
        if create_vb(dev, sm3_bytes, 0, FVF_SM3, 1, &mut sm3_vb, null_mut()) < 0 {
            fail(b"d3d9_fail_sm3_vb\n", 10);
        }
        let sm3_lock: BufLockFn = core::mem::transmute(vslot(sm3_vb, 11));
        let sm3_unlock: BufUnlockFn = core::mem::transmute(vslot(sm3_vb, 12));
        let mut sm3_ptr: *mut c_void = null_mut();
        sm3_lock(sm3_vb, 0, sm3_bytes, &mut sm3_ptr, 0);
        let sm3_verts = core::slice::from_raw_parts_mut(sm3_ptr as *mut Sm3Vertex, 3);
        sm3_verts[0] = Sm3Vertex { pos: [-0.9, -0.7, 0.25], diffuse: 0xFF_20_FF_40 };
        sm3_verts[1] = Sm3Vertex { pos: [-0.5, -0.7, 0.25], diffuse: 0xFF_20_FF_40 };
        sm3_verts[2] = Sm3Vertex { pos: [-0.7, -0.4, 0.25], diffuse: 0xFF_20_FF_40 };
        sm3_unlock(sm3_vb);

        type CreateVsFn = unsafe extern "system" fn(*mut c_void, *const u32, *mut *mut c_void) -> i32;
        type CreatePsFn = unsafe extern "system" fn(*mut c_void, *const u32, *mut *mut c_void) -> i32;
        let create_vs: CreateVsFn = core::mem::transmute(vslot(dev, 91));
        let create_ps: CreatePsFn = core::mem::transmute(vslot(dev, 106));
        let mut vs3: *mut c_void = null_mut();
        let mut ps3: *mut c_void = null_mut();
        if create_vs(dev, VS_SM3.as_ptr(), &mut vs3) < 0 || vs3.is_null() {
            fail(b"d3d9_fail_vs3\n", 11);
        }
        if create_ps(dev, PS_SM3.as_ptr(), &mut ps3) < 0 || ps3.is_null() {
            fail(b"d3d9_fail_ps3\n", 12);
        }

        // Device methods
        type PresentFn = unsafe extern "system" fn(*mut c_void, *const c_void, *const c_void, usize, *const c_void) -> i32;
        type BeginSceneFn = unsafe extern "system" fn(*mut c_void) -> i32;
        type EndSceneFn = unsafe extern "system" fn(*mut c_void) -> i32;
        type ClearFn = unsafe extern "system" fn(*mut c_void, u32, *const c_void, u32, u32, f32, u32) -> i32;
        type SetTfFn = unsafe extern "system" fn(*mut c_void, u32, *const [f32; 16]) -> i32;
        type SetVpFn = unsafe extern "system" fn(*mut c_void, *const D3dViewport9) -> i32;
        type SetLightFn = unsafe extern "system" fn(*mut c_void, u32, *const D3dLight9) -> i32;
        type LightEnableFn = unsafe extern "system" fn(*mut c_void, u32, i32) -> i32;
        type SetRsFn = unsafe extern "system" fn(*mut c_void, u32, u32) -> i32;
        type SetTexFn = unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32;
        type DrawPrimFn = unsafe extern "system" fn(*mut c_void, u32, u32, u32) -> i32;
        type DrawIdxFn = unsafe extern "system" fn(*mut c_void, u32, i32, u32, u32, u32, u32) -> i32;
        type SetFvfFn = unsafe extern "system" fn(*mut c_void, u32) -> i32;
        type SetVsFn = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
        type SetVsConstFn = unsafe extern "system" fn(*mut c_void, u32, *const f32, u32) -> i32;
        type SetStreamFn = unsafe extern "system" fn(*mut c_void, u32, *mut c_void, u32, u32) -> i32;
        type SetIdxFn = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
        type SetPsFn = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;
        type SetPsConstFn = unsafe extern "system" fn(*mut c_void, u32, *const f32, u32) -> i32;

        let present: PresentFn = core::mem::transmute(vslot(dev, 17));
        let begin_scene: BeginSceneFn = core::mem::transmute(vslot(dev, 41));
        let end_scene: EndSceneFn = core::mem::transmute(vslot(dev, 42));
        let clear: ClearFn = core::mem::transmute(vslot(dev, 43));
        let set_tf: SetTfFn = core::mem::transmute(vslot(dev, 44));
        let set_vp: SetVpFn = core::mem::transmute(vslot(dev, 47));
        let set_light: SetLightFn = core::mem::transmute(vslot(dev, 51));
        let light_enable: LightEnableFn = core::mem::transmute(vslot(dev, 53));
        let set_rs: SetRsFn = core::mem::transmute(vslot(dev, 57));
        let set_tex: SetTexFn = core::mem::transmute(vslot(dev, 65));
        let draw_prim: DrawPrimFn = core::mem::transmute(vslot(dev, 81));
        let draw_idx: DrawIdxFn = core::mem::transmute(vslot(dev, 82));
        let set_fvf: SetFvfFn = core::mem::transmute(vslot(dev, 89));
        let set_vs: SetVsFn = core::mem::transmute(vslot(dev, 92));
        let set_vs_cf: SetVsConstFn = core::mem::transmute(vslot(dev, 94));
        let set_stream: SetStreamFn = core::mem::transmute(vslot(dev, 100));
        let set_idx: SetIdxFn = core::mem::transmute(vslot(dev, 104));
        let set_ps: SetPsFn = core::mem::transmute(vslot(dev, 107));
        let set_ps_cf: SetPsConstFn = core::mem::transmute(vslot(dev, 109));

        let vp = D3dViewport9 { x: 0, y: 0, width: w, height: h, min_z: 0.0, max_z: 1.0 };
        set_vp(dev, &vp);
        let ident: [f32; 16] = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        set_tf(dev, 2 /* VIEW */, &ident);
        set_tf(dev, 3 /* PROJ */, &ident);

        let light = D3dLight9 {
            ty: 3, // DIRECTIONAL
            diffuse: D3dColorValue { r: 1.0, g: 1.0, b: 1.0, a: 1.0 },
            specular: D3dColorValue { r: 0.0, g: 0.0, b: 0.0, a: 0.0 },
            ambient: D3dColorValue { r: 0.2, g: 0.2, b: 0.2, a: 1.0 },
            position: D3dVector { x: 0.0, y: 0.0, z: -2.0 },
            direction: D3dVector { x: 0.2, y: -0.3, z: 1.0 },
            range: 100.0,
            falloff: 1.0,
            attenuation0: 1.0,
            attenuation1: 0.0,
            attenuation2: 0.0,
            theta: 0.5,
            phi: 1.0,
        };
        set_light(dev, 0, &light);
        light_enable(dev, 0, 1);
        set_rs(dev, 7 /* ZENABLE */, 1);
        set_rs(dev, 137 /* LIGHTING */, 1);
        set_rs(dev, 139 /* AMBIENT */, 0x00303030);
        set_rs(dev, 22 /* CULLMODE */, 1 /* NONE */);

        let ps_c0: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

        let mut t_first = t_start;
        for f in 0..frames {
            let (s, c) = fast_sin_cos(f as f32 * 0.08);
            let world: [f32; 16] = [
                c, -s, 0.0, 0.0,
                s, c, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ];

            clear(dev, 0, null(), 3 /* TARGET | ZBUFFER */, 0xFF_10_18_40, 1.0, 0);
            begin_scene(dev);

            // FFP 2,048 triangles
            set_vs(dev, null_mut());
            set_ps(dev, null_mut());
            set_tf(dev, 256 /* WORLD */, &world);
            set_tex(dev, 0, tex);
            set_fvf(dev, FVF_FFP);
            set_stream(dev, 0, vb, 0, core::mem::size_of::<FfpVertex>() as u32);
            set_idx(dev, ib);
            draw_idx(dev, 4 /* TRIANGLELIST */, 0, 0, VERTS as u32, 0, (GRID * GRID * 2) as u32);

            // SM 3.0 programmable shader pass
            set_vs(dev, vs3);
            set_ps(dev, ps3);
            set_vs_cf(dev, 0, ident.as_ptr(), 4);
            set_ps_cf(dev, 0, ps_c0.as_ptr(), 1);
            set_fvf(dev, FVF_SM3);
            set_stream(dev, 0, sm3_vb, 0, core::mem::size_of::<Sm3Vertex>() as u32);
            draw_prim(dev, 4, 0, 1);

            set_vs(dev, null_mut());
            set_ps(dev, null_mut());
            end_scene(dev);
            present(dev, null(), null(), 0, null());
            if f == 0 {
                t_first = qpc_now();
            }
        }
        let t_end = qpc_now();
        if bench && freq > 0 {
            let ttff_x100 = ((t_first - t_start).max(0) as u128 * 100_000 / freq as u128) as u64;
            let steady_ticks = (t_end - t_first).max(1) as u128;
            let steady_fps_x100 = ((frames - 1) as u128 * 100 * freq as u128 / steady_ticks) as u64;
            let total_x100 = ((t_end - t_start).max(0) as u128 * 100_000 / freq as u128) as u64;
            print_x100(b"bench_ttff_ms=", ttff_x100);
            print_x100(b" bench_steady_fps=", steady_fps_x100);
            print_x100(b" bench_total_ms=", total_x100);
            print(b"\n");
        }

        print(b"d3d9_bench_ok=1\n");
        ExitProcess(0)
    }
}
