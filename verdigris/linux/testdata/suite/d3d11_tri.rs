#![no_std]
#![no_main]

use core::ffi::c_void;
use core::ptr::{null, null_mut};

#[no_mangle]
pub static _fltused: i32 = 0;

#[no_mangle]
pub extern "C" fn __chkstk() {}

#[repr(C)]
struct Guid {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

#[repr(C)]
struct DxgiModeDesc {
    width: u32,
    height: u32,
    num: u32,
    den: u32,
    format: u32,
    scan: u32,
    scale: u32,
}

#[repr(C)]
struct DxgiSampleDesc {
    count: u32,
    quality: u32,
}

#[repr(C)]
struct DxgiSwapChainDesc {
    buf_desc: DxgiModeDesc,
    sample_desc: DxgiSampleDesc,
    usage: u32,
    count: u32,
    hwnd: usize,
    windowed: i32,
    effect: u32,
    flags: u32,
}

#[repr(C)]
struct BufferDesc {
    byte_width: u32,
    usage: u32,
    bind_flags: u32,
    cpu_access: u32,
    misc: u32,
    stride: u32,
}

#[repr(C)]
struct SubresourceData {
    mem: *const c_void,
    pitch: u32,
    slice_pitch: u32,
}

#[repr(C)]
struct InputElem {
    name: *const u8,
    idx: u32,
    format: u32,
    slot: u32,
    offset: u32,
    cls: u32,
    step: u32,
}

#[repr(C)]
struct Viewport {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    min_z: f32,
    max_z: f32,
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

#[link(name = "d3d11", kind = "raw-dylib")]
extern "system" {
    fn D3D11CreateDeviceAndSwapChain(
        adapter: *mut c_void,
        driver: u32,
        sw: usize,
        flags: u32,
        levels: *const u32,
        num_levels: u32,
        sdk: u32,
        sc_desc: *const DxgiSwapChainDesc,
        pp_sc: *mut *mut c_void,
        pp_dev: *mut *mut c_void,
        p_fl: *mut u32,
        pp_ctx: *mut *mut c_void,
    ) -> i32;
}

#[link(name = "d3dcompiler_47", kind = "raw-dylib")]
extern "system" {
    fn D3DCompile(
        src: *const u8,
        len: usize,
        name: *const u8,
        defs: *const c_void,
        inc: *const c_void,
        entry: *const u8,
        target: *const u8,
        f1: u32,
        f2: u32,
        pp_code: *mut *mut c_void,
        pp_err: *mut *mut c_void,
    ) -> i32;
}

unsafe fn vslot(obj: *mut c_void, idx: usize) -> usize {
    let vtbl = *(obj as *const *const usize);
    *vtbl.add(idx)
}

#[no_mangle]
pub extern "C" fn start() -> ! {
    unsafe {
        let mut wc = [0u8; 80];
        let cls = b"D3D11Test\0".as_ptr();
        (wc.as_mut_ptr() as *mut u32).write_unaligned(80);
        (wc.as_mut_ptr().add(8) as *mut usize).write_unaligned(DefWindowProcA as *const () as usize);
        (wc.as_mut_ptr().add(64) as *mut usize).write_unaligned(cls as usize);
        RegisterClassExA(wc.as_ptr());
        let hwnd = CreateWindowExA(0, cls, b"DX11\0".as_ptr(), 0x1000_0000, 0, 0, 64, 64, 0, 0, 0, 0);

        let scd = DxgiSwapChainDesc {
            buf_desc: DxgiModeDesc { width: 64, height: 64, num: 60, den: 1, format: 28, scan: 0, scale: 0 },
            sample_desc: DxgiSampleDesc { count: 1, quality: 0 },
            usage: 0x20,
            count: 1,
            hwnd,
            windowed: 1,
            effect: 0,
            flags: 0,
        };
        let mut sc = null_mut();
        let mut dev = null_mut();
        let mut ctx = null_mut();
        let hr = D3D11CreateDeviceAndSwapChain(null_mut(), 1, 0, 0, null(), 0, 7, &scd, &mut sc, &mut dev, null_mut(), &mut ctx);
        if hr < 0 {
            ExitProcess(1);
        }

        let vs_src = b"struct I{float3 p:POSITION;float4 c:COLOR;};struct O{float4 p:SV_POSITION;float4 c:COLOR;};O VSMain(I i){O o;o.p=float4(i.p,1.0);o.c=i.c;return o;}";
        let ps_src = b"struct I{float4 p:SV_POSITION;float4 c:COLOR;};float4 PSMain(I i):SV_TARGET{return i.c;}";
        let mut vs_blob = null_mut();
        let mut ps_blob = null_mut();
        D3DCompile(vs_src.as_ptr(), vs_src.len(), null(), null(), null(), b"VSMain\0".as_ptr(), b"vs_4_0\0".as_ptr(), 0, 0, &mut vs_blob, null_mut());
        D3DCompile(ps_src.as_ptr(), ps_src.len(), null(), null(), null(), b"PSMain\0".as_ptr(), b"ps_4_0\0".as_ptr(), 0, 0, &mut ps_blob, null_mut());

        let blob_ptr: extern "win64" fn(*mut c_void) -> *const u8 = core::mem::transmute(vslot(vs_blob, 3));
        let blob_len: extern "win64" fn(*mut c_void) -> usize = core::mem::transmute(vslot(vs_blob, 4));
        let vp = blob_ptr(vs_blob);
        let vl = blob_len(vs_blob);
        let pp = blob_ptr(ps_blob);
        let pl = blob_len(ps_blob);

        let create_vs: extern "win64" fn(*mut c_void, *const u8, usize, *mut c_void, *mut *mut c_void) -> i32 = core::mem::transmute(vslot(dev, 12));
        let create_ps: extern "win64" fn(*mut c_void, *const u8, usize, *mut c_void, *mut *mut c_void) -> i32 = core::mem::transmute(vslot(dev, 15));
        let create_il: extern "win64" fn(*mut c_void, *const InputElem, u32, *const u8, usize, *mut *mut c_void) -> i32 = core::mem::transmute(vslot(dev, 11));
        let create_buf: extern "win64" fn(*mut c_void, *const BufferDesc, *const SubresourceData, *mut *mut c_void) -> i32 = core::mem::transmute(vslot(dev, 3));
        let create_rtv: extern "win64" fn(*mut c_void, *mut c_void, *const c_void, *mut *mut c_void) -> i32 = core::mem::transmute(vslot(dev, 9));

        let mut vs = null_mut();
        let mut ps = null_mut();
        create_vs(dev, vp, vl, null_mut(), &mut vs);
        create_ps(dev, pp, pl, null_mut(), &mut ps);

        let layout = [
            InputElem { name: b"POSITION\0".as_ptr(), idx: 0, format: 6, slot: 0, offset: 0, cls: 0, step: 0 },
            InputElem { name: b"COLOR\0".as_ptr(), idx: 0, format: 2, slot: 0, offset: 12, cls: 0, step: 0 },
        ];
        let mut il = null_mut();
        create_il(dev, layout.as_ptr(), 2, vp, vl, &mut il);

        let verts: [f32; 21] = [
             0.0,  0.8, 0.5,  0.0, 1.0, 0.0, 1.0,
             0.8, -0.8, 0.5,  0.0, 1.0, 0.0, 1.0,
            -0.8, -0.8, 0.5,  0.0, 1.0, 0.0, 1.0,
        ];
        let bdesc = BufferDesc { byte_width: 84, usage: 0, bind_flags: 1, cpu_access: 0, misc: 0, stride: 0 };
        let binit = SubresourceData { mem: verts.as_ptr().cast(), pitch: 0, slice_pitch: 0 };
        let mut vb = null_mut();
        create_buf(dev, &bdesc, &binit, &mut vb);

        let get_buf: extern "win64" fn(*mut c_void, u32, *const Guid, *mut *mut c_void) -> i32 = core::mem::transmute(vslot(sc, 9));
        let iid_tex = Guid { d1: 0x6f15_aaf2, d2: 0xd208, d3: 0x4e89, d4: [0x9a, 0xb4, 0x48, 0x95, 0x35, 0xd3, 0x4f, 0x9c] };
        let mut backbuf = null_mut();
        get_buf(sc, 0, &iid_tex, &mut backbuf);
        let mut rtv = null_mut();
        create_rtv(dev, backbuf, null(), &mut rtv);

        let om_set_rt: extern "win64" fn(*mut c_void, u32, *const *mut c_void, *mut c_void) = core::mem::transmute(vslot(ctx, 33));
        let rs_set_vp: extern "win64" fn(*mut c_void, u32, *const Viewport) = core::mem::transmute(vslot(ctx, 44));
        let clear_rtv: extern "win64" fn(*mut c_void, *mut c_void, *const f32) = core::mem::transmute(vslot(ctx, 50));
        let ia_set_il: extern "win64" fn(*mut c_void, *mut c_void) = core::mem::transmute(vslot(ctx, 17));
        let ia_set_vb: extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void, *const u32, *const u32) = core::mem::transmute(vslot(ctx, 18));
        let ia_set_tp: extern "win64" fn(*mut c_void, u32) = core::mem::transmute(vslot(ctx, 24));
        let vs_set: extern "win64" fn(*mut c_void, *mut c_void, *const *mut c_void, u32) = core::mem::transmute(vslot(ctx, 11));
        let ps_set: extern "win64" fn(*mut c_void, *mut c_void, *const *mut c_void, u32) = core::mem::transmute(vslot(ctx, 9));
        let draw: extern "win64" fn(*mut c_void, u32, u32) = core::mem::transmute(vslot(ctx, 13));
        let present: extern "win64" fn(*mut c_void, u32, u32) -> i32 = core::mem::transmute(vslot(sc, 8));

        let vp_desc = Viewport { x: 0.0, y: 0.0, w: 64.0, h: 64.0, min_z: 0.0, max_z: 1.0 };
        let bg = [0.0f32, 0.0, 0.5, 1.0];
        let stride = 28u32;
        let offset = 0u32;

        om_set_rt(ctx, 1, &rtv, null_mut());
        rs_set_vp(ctx, 1, &vp_desc);
        clear_rtv(ctx, rtv, bg.as_ptr());
        ia_set_il(ctx, il);
        ia_set_vb(ctx, 0, 1, &vb, &stride, &offset);
        ia_set_tp(ctx, 4);
        vs_set(ctx, vs, null(), 0);
        ps_set(ctx, ps, null(), 0);
        draw(ctx, 3, 0);
        present(sc, 0, 0);

        let mut w = 0u32;
        let msg = b"d3d11_ok=1\n";
        WriteFile(GetStdHandle(-11i32 as u32), msg.as_ptr(), msg.len() as u32, &mut w, null_mut());
        ExitProcess(0);
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
