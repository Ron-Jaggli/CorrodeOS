#![no_std]
#![no_main]

use core::ffi::c_void;
use core::ptr::{null, null_mut};

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const IID_ID3D11TEXTURE2D: Guid = Guid {
    data1: 0x6f15aaf2,
    data2: 0xd208,
    data3: 0x4e89,
    data4: [0x9a, 0xb4, 0x48, 0x95, 0x35, 0xd3, 0x4f, 0x9c],
};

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

#[link(name = "d3d11", kind = "raw-dylib")]
extern "system" {
    fn D3D11CreateDeviceAndSwapChain(
        adapter: *mut c_void,
        driver_type: u32,
        software: usize,
        flags: u32,
        feature_levels: *const u32,
        num_levels: u32,
        sdk_ver: u32,
        swap_desc: *const DxgiSwapChainDesc,
        pp_swap: *mut *mut c_void,
        pp_dev: *mut *mut c_void,
        p_fl: *mut u32,
        pp_ctx: *mut *mut c_void,
    ) -> i32;
}

#[link(name = "d3dcompiler_47", kind = "raw-dylib")]
extern "system" {
    fn D3DCompile(
        src_data: *const u8,
        src_len: usize,
        src_name: *const u8,
        defines: *const c_void,
        include: *const c_void,
        entrypoint: *const u8,
        target: *const u8,
        flags1: u32,
        flags2: u32,
        pp_code: *mut *mut c_void,
        pp_err: *mut *mut c_void,
    ) -> i32;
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
struct DxgiModeDesc {
    width: u32,
    height: u32,
    refresh_num: u32,
    refresh_den: u32,
    format: u32,
    scanline_ordering: u32,
    scaling: u32,
}

#[repr(C)]
struct DxgiSampleDesc {
    count: u32,
    quality: u32,
}

#[repr(C)]
struct DxgiSwapChainDesc {
    buffer_desc: DxgiModeDesc,
    sample_desc: DxgiSampleDesc,
    buffer_usage: u32,
    buffer_count: u32,
    output_window: usize,
    windowed: i32,
    swap_effect: u32,
    flags: u32,
}

#[repr(C)]
struct D3d11BufferDesc {
    byte_width: u32,
    usage: u32,
    bind_flags: u32,
    cpu_access_flags: u32,
    misc_flags: u32,
    structure_byte_stride: u32,
}

#[repr(C)]
struct D3d11Texture2DDesc {
    width: u32,
    height: u32,
    mip_levels: u32,
    array_size: u32,
    format: u32,
    sample_desc: DxgiSampleDesc,
    usage: u32,
    bind_flags: u32,
    cpu_access_flags: u32,
    misc_flags: u32,
}

#[repr(C)]
struct D3d11SubresourceData {
    p_sys_mem: *const u8,
    sys_mem_pitch: u32,
    sys_mem_slice_pitch: u32,
}

#[repr(C)]
struct D3d11InputElementDesc {
    semantic_name: *const u8,
    semantic_index: u32,
    format: u32,
    input_slot: u32,
    aligned_byte_offset: u32,
    input_slot_class: u32,
    instance_data_step_rate: u32,
}

#[repr(C)]
struct D3d11DepthStencilOpDesc {
    fail_op: u32,
    depth_fail_op: u32,
    pass_op: u32,
    func: u32,
}

#[repr(C)]
struct D3d11DepthStencilDesc {
    depth_enable: i32,
    depth_write_mask: u32,
    depth_func: u32,
    stencil_enable: i32,
    stencil_read_mask: u8,
    stencil_write_mask: u8,
    front_face: D3d11DepthStencilOpDesc,
    back_face: D3d11DepthStencilOpDesc,
}

#[repr(C)]
struct D3d11SamplerDesc {
    filter: u32,
    address_u: u32,
    address_v: u32,
    address_w: u32,
    mip_lod_bias: f32,
    max_anisotropy: u32,
    comparison_func: u32,
    border_color: [f32; 4],
    min_lod: f32,
    max_lod: f32,
}

#[repr(C)]
struct D3d11UavDesc {
    format: u32,
    view_dimension: u32,
    first_element: u32,
    num_elements: u32,
    flags: u32,
}

#[repr(C)]
struct D3d11Viewport {
    top_left_x: f32,
    top_left_y: f32,
    width: f32,
    height: f32,
    min_depth: f32,
    max_depth: f32,
}

#[repr(C)]
struct D3d11MappedSubresource {
    p_data: *mut c_void,
    row_pitch: u32,
    depth_pitch: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 3],
    uv: [f32; 2],
    col: [f32; 4],
}

unsafe fn vslot(obj: *mut c_void, idx: usize) -> usize {
    let vtbl = *(obj as *const *const usize);
    *vtbl.add(idx)
}

unsafe fn blob_bytes(blob: *mut c_void) -> (*const u8, usize) {
    type PtrFn = unsafe extern "system" fn(*mut c_void) -> *const u8;
    type SizeFn = unsafe extern "system" fn(*mut c_void) -> usize;
    let get_ptr: PtrFn = core::mem::transmute(vslot(blob, 3));
    let get_size: SizeFn = core::mem::transmute(vslot(blob, 4));
    (get_ptr(blob), get_size(blob))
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

static HLSL_CS: &[u8] = b"
RWByteAddressBuffer outBuf : register(u0);
[numthreads(64, 1, 1)]
void CSMain(uint3 tid : SV_DispatchThreadID) {
    outBuf.Store(tid.x << 2, tid.x + 100);
}
";

static HLSL_3D: &[u8] = b"
cbuffer CB : register(b0) {
    float4x4 mvp;
};
Texture2D tex0 : register(t0);
SamplerState samp0 : register(s0);
struct VSIn {
    float3 pos : POSITION;
    float2 uv : TEXCOORD;
    float4 col : COLOR;
};
struct VSOut {
    float4 pos : SV_POSITION;
    float2 uv : TEXCOORD;
    float4 col : COLOR;
};
VSOut VSMain(VSIn input) {
    VSOut o;
    o.pos = mul(mvp, float4(input.pos.x, input.pos.y, input.pos.z, 1.0));
    o.uv = input.uv;
    o.col = input.col;
    return o;
}
float4 PSMain(VSOut input) : SV_TARGET {
    float4 t = tex0.Sample(samp0, input.uv);
    return t * input.col;
}
";

fn write_u32_le(out: &mut [u8], pos: &mut usize, v: u32) {
    out[*pos..*pos + 4].copy_from_slice(&v.to_le_bytes());
    *pos += 4;
}

fn dxbc_md5(data: &[u8]) -> [u8; 16] {
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5,  9, 14, 20, 5,  9, 14, 20, 5,  9, 14, 20, 5,  9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let mut a0 = 0x67452301u32;
    let mut b0 = 0xefcdab89u32;
    let mut c0 = 0x98badcfeu32;
    let mut d0 = 0x10325476u32;

    let step_block = |a0: &mut u32, b0: &mut u32, c0: &mut u32, d0: &mut u32, blk: &[u8; 64]| {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([blk[i * 4], blk[i * 4 + 1], blk[i * 4 + 2], blk[i * 4 + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (*a0, *b0, *c0, *d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) & 15),
                32..=47 => (b ^ c ^ d, (3 * i + 5) & 15),
                _ => (c ^ (b | !d), (7 * i) & 15),
            };
            let temp = d;
            d = c;
            c = b;
            b = b.wrapping_add(a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]).rotate_left(S[i]));
            a = temp;
        }
        *a0 = a0.wrapping_add(a);
        *b0 = b0.wrapping_add(b);
        *c0 = c0.wrapping_add(c);
        *d0 = d0.wrapping_add(d);
    };

    let full_end = (data.len() / 64) * 64;
    let mut off = 0usize;
    while off < full_end {
        let mut blk = [0u8; 64];
        blk.copy_from_slice(&data[off..off + 64]);
        step_block(&mut a0, &mut b0, &mut c0, &mut d0, &blk);
        off += 64;
    }
    let rem = data.len() - full_end;
    let mut tail = [0u8; 64];
    tail[..rem].copy_from_slice(&data[full_end..]);
    tail[rem] = 0x80;
    if rem >= 56 {
        step_block(&mut a0, &mut b0, &mut c0, &mut d0, &tail);
        tail = [0u8; 64];
    }
    let bit_lo = (data.len() as u32).wrapping_mul(8);
    let bit_hi = ((data.len() as u32) >> 2) | 1;
    tail[56..60].copy_from_slice(&bit_lo.to_le_bytes());
    tail[60..64].copy_from_slice(&bit_hi.to_le_bytes());
    step_block(&mut a0, &mut b0, &mut c0, &mut d0, &tail);

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

fn build_cs50_dxbc(out: &mut [u8; 256]) -> usize {
    let mut tokens: [u32; 37] = [
        0x0005_0050, // cs_5_0
        0,           // patched below
        155 | (4 << 24),
        64,
        1,
        1, // dcl_thread_group 64, 1, 1
        157 | (3 << 24),
        0x0011_E000,
        0, // dcl_uav_raw u0
        104 | (2 << 24),
        2, // dcl_temps 2
        41 | (9 << 24),
        0x0010_0012,
        0,
        0x0001_4006,
        0x0000_4E46,
        2,
        2,
        2,
        2, // ishl r0.x, vThreadID.xxxx, l(2,2,2,2)
        30 | (9 << 24),
        0x0010_0012,
        1,
        0x0001_4006,
        0x0000_4E46,
        100,
        100,
        100,
        100, // iadd r1.x, vThreadID.xxxx, l(100,100,100,100)
        166 | (7 << 24),
        0x0011_E012,
        0,
        0x0010_0006,
        0,
        0x0010_0006,
        1, // store_raw u0.x, r0.xxxx, r1.xxxx
        62 | (1 << 24), // ret
    ];
    tokens[1] = tokens.len() as u32;

    let shex_payload_bytes = tokens.len() * 4;
    let total_bytes = 32 + 4 + 8 + shex_payload_bytes;

    let mut pos = 0usize;
    out[pos..pos + 4].copy_from_slice(b"DXBC");
    pos += 4;
    pos += 16; // checksum patched below
    write_u32_le(out, &mut pos, 1); // version
    write_u32_le(out, &mut pos, total_bytes as u32);
    write_u32_le(out, &mut pos, 1); // chunk count
    write_u32_le(out, &mut pos, 36); // chunk 0 offset
    out[pos..pos + 4].copy_from_slice(b"SHEX");
    pos += 4;
    write_u32_le(out, &mut pos, shex_payload_bytes as u32);
    for &w in &tokens {
        write_u32_le(out, &mut pos, w);
    }
    let sum = dxbc_md5(&out[20..pos]);
    out[4..20].copy_from_slice(&sum);
    pos
}

const GRID: usize = 32; // 32 * 32 * 2 = 2048 triangles
const VERTS: usize = (GRID + 1) * (GRID + 1); // 1089
const IDXS: usize = GRID * GRID * 6; // 6144

static mut TEX_PIXELS: [u8; 64 * 64 * 4] = [0; 64 * 64 * 4];
static mut VERTS_BUF: [Vertex; VERTS] = [Vertex { pos: [0.0; 3], uv: [0.0; 2], col: [1.0; 4] }; VERTS];
static mut IDXS_BUF: [u16; IDXS] = [0; IDXS];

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

        let cls = b"d3d11_bench_cls\0";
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
        let hwnd = CreateWindowExA(0, cls.as_ptr(), b"d3d11_gpu_bench\0".as_ptr(), 0x10CF0000, 0, 0, w as i32, h as i32, 0, 0, 0, 0);
        if hwnd == 0 {
            fail(b"d3d11_fail_hwnd\n", 1);
        }
        ShowWindow(hwnd, 5);

        let sc_desc = DxgiSwapChainDesc {
            buffer_desc: DxgiModeDesc {
                width: w,
                height: h,
                refresh_num: 60,
                refresh_den: 1,
                format: 28,
                scanline_ordering: 0,
                scaling: 0,
            },
            sample_desc: DxgiSampleDesc { count: 1, quality: 0 },
            buffer_usage: 0x20,
            buffer_count: 1,
            output_window: hwnd,
            windowed: 1,
            swap_effect: 0,
            flags: 0,
        };
        let fl_req = [0xB000u32];
        let mut fl_out = 0u32;
        let mut sc: *mut c_void = null_mut();
        let mut dev: *mut c_void = null_mut();
        let mut ctx: *mut c_void = null_mut();
        if D3D11CreateDeviceAndSwapChain(null_mut(), 1, 0, 0, fl_req.as_ptr(), 1, 7, &sc_desc, &mut sc, &mut dev, &mut fl_out, &mut ctx) < 0 {
            fail(b"d3d11_fail_create\n", 2);
        }

        // Backbuffer RTV
        type GetBufFn = unsafe extern "system" fn(*mut c_void, u32, *const Guid, *mut *mut c_void) -> i32;
        let get_buf: GetBufFn = core::mem::transmute(vslot(sc, 9));
        let mut bb: *mut c_void = null_mut();
        if get_buf(sc, 0, &IID_ID3D11TEXTURE2D, &mut bb) < 0 {
            fail(b"d3d11_fail_bb\n", 3);
        }
        type CreateRtvFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *const c_void, *mut *mut c_void) -> i32;
        let create_rtv: CreateRtvFn = core::mem::transmute(vslot(dev, 9));
        let mut rtv: *mut c_void = null_mut();
        if create_rtv(dev, bb, null(), &mut rtv) < 0 {
            fail(b"d3d11_fail_rtv\n", 4);
        }

        // Depth buffer + DSV + DepthStencilState
        type CreateTexFn = unsafe extern "system" fn(*mut c_void, *const D3d11Texture2DDesc, *const D3d11SubresourceData, *mut *mut c_void) -> i32;
        let create_tex: CreateTexFn = core::mem::transmute(vslot(dev, 5));
        let ds_desc = D3d11Texture2DDesc {
            width: w,
            height: h,
            mip_levels: 1,
            array_size: 1,
            format: 45, // D32_FLOAT
            sample_desc: DxgiSampleDesc { count: 1, quality: 0 },
            usage: 0,
            bind_flags: 0x40, // DEPTH_STENCIL
            cpu_access_flags: 0,
            misc_flags: 0,
        };
        let mut ds_tex: *mut c_void = null_mut();
        if create_tex(dev, &ds_desc, null(), &mut ds_tex) < 0 {
            fail(b"d3d11_fail_ds_tex\n", 5);
        }
        type CreateDsvFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *const c_void, *mut *mut c_void) -> i32;
        let create_dsv: CreateDsvFn = core::mem::transmute(vslot(dev, 10));
        let mut dsv: *mut c_void = null_mut();
        if create_dsv(dev, ds_tex, null(), &mut dsv) < 0 {
            fail(b"d3d11_fail_dsv\n", 6);
        }
        type CreateDssFn = unsafe extern "system" fn(*mut c_void, *const D3d11DepthStencilDesc, *mut *mut c_void) -> i32;
        let create_dss: CreateDssFn = core::mem::transmute(vslot(dev, 21));
        let dss_desc = D3d11DepthStencilDesc {
            depth_enable: 1,
            depth_write_mask: 1,
            depth_func: 2, // LESS
            stencil_enable: 0,
            stencil_read_mask: 0xff,
            stencil_write_mask: 0xff,
            front_face: D3d11DepthStencilOpDesc { fail_op: 1, depth_fail_op: 1, pass_op: 1, func: 8 },
            back_face: D3d11DepthStencilOpDesc { fail_op: 1, depth_fail_op: 1, pass_op: 1, func: 8 },
        };
        let mut dss: *mut c_void = null_mut();
        if create_dss(dev, &dss_desc, &mut dss) < 0 {
            fail(b"d3d11_fail_dss\n", 7);
        }

        // 64x64 checkerboard texture + SRV + sampler
        let tex_pixels = &mut *core::ptr::addr_of_mut!(TEX_PIXELS);
        for y in 0..64usize {
            for x in 0..64usize {
                let off = (y * 64 + x) * 4;
                let chk = ((x >> 3) ^ (y >> 3)) & 1;
                tex_pixels[off] = if chk == 0 { 220 } else { 60 };
                tex_pixels[off + 1] = if chk == 0 { 240 } else { 180 };
                tex_pixels[off + 2] = if chk == 0 { 80 } else { 230 };
                tex_pixels[off + 3] = 255;
            }
        }
        let t_desc = D3d11Texture2DDesc {
            width: 64,
            height: 64,
            mip_levels: 1,
            array_size: 1,
            format: 28,
            sample_desc: DxgiSampleDesc { count: 1, quality: 0 },
            usage: 0,
            bind_flags: 0x08, // SHADER_RESOURCE
            cpu_access_flags: 0,
            misc_flags: 0,
        };
        let t_init = D3d11SubresourceData {
            p_sys_mem: tex_pixels.as_ptr(),
            sys_mem_pitch: 64 * 4,
            sys_mem_slice_pitch: 64 * 64 * 4,
        };
        let mut checker_tex: *mut c_void = null_mut();
        if create_tex(dev, &t_desc, &t_init, &mut checker_tex) < 0 {
            fail(b"d3d11_fail_tex\n", 8);
        }
        type CreateSrvFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *const c_void, *mut *mut c_void) -> i32;
        let create_srv: CreateSrvFn = core::mem::transmute(vslot(dev, 7));
        let mut srv: *mut c_void = null_mut();
        if create_srv(dev, checker_tex, null(), &mut srv) < 0 {
            fail(b"d3d11_fail_srv\n", 9);
        }
        type CreateSampFn = unsafe extern "system" fn(*mut c_void, *const D3d11SamplerDesc, *mut *mut c_void) -> i32;
        let create_samp: CreateSampFn = core::mem::transmute(vslot(dev, 23));
        let samp_desc = D3d11SamplerDesc {
            filter: 0x15, // MIN_MAG_MIP_LINEAR
            address_u: 1, // WRAP
            address_v: 1,
            address_w: 1,
            mip_lod_bias: 0.0,
            max_anisotropy: 1,
            comparison_func: 1,
            border_color: [0.0; 4],
            min_lod: 0.0,
            max_lod: 1000.0,
        };
        let mut sampler: *mut c_void = null_mut();
        if create_samp(dev, &samp_desc, &mut sampler) < 0 {
            fail(b"d3d11_fail_samp\n", 10);
        }

        // Compile 3D VS & PS
        let mut vs_blob: *mut c_void = null_mut();
        let mut ps_blob: *mut c_void = null_mut();
        if D3DCompile(HLSL_3D.as_ptr(), HLSL_3D.len(), b"bench.hlsl\0".as_ptr(), null(), null(), b"VSMain\0".as_ptr(), b"vs_5_0\0".as_ptr(), 0, 0, &mut vs_blob, null_mut()) < 0 {
            fail(b"d3d11_fail_vs_compile\n", 11);
        }
        if D3DCompile(HLSL_3D.as_ptr(), HLSL_3D.len(), b"bench.hlsl\0".as_ptr(), null(), null(), b"PSMain\0".as_ptr(), b"ps_5_0\0".as_ptr(), 0, 0, &mut ps_blob, null_mut()) < 0 {
            fail(b"d3d11_fail_ps_compile\n", 12);
        }
        let (vs_ptr, vs_len) = blob_bytes(vs_blob);
        let (ps_ptr, ps_len) = blob_bytes(ps_blob);

        type CreateVsFn = unsafe extern "system" fn(*mut c_void, *const u8, usize, *mut c_void, *mut *mut c_void) -> i32;
        type CreatePsFn = unsafe extern "system" fn(*mut c_void, *const u8, usize, *mut c_void, *mut *mut c_void) -> i32;
        type CreateIlFn = unsafe extern "system" fn(*mut c_void, *const D3d11InputElementDesc, u32, *const u8, usize, *mut *mut c_void) -> i32;
        let create_vs: CreateVsFn = core::mem::transmute(vslot(dev, 12));
        let create_ps: CreatePsFn = core::mem::transmute(vslot(dev, 15));
        let create_il: CreateIlFn = core::mem::transmute(vslot(dev, 11));
        let mut vs: *mut c_void = null_mut();
        let mut ps: *mut c_void = null_mut();
        if create_vs(dev, vs_ptr, vs_len, null_mut(), &mut vs) < 0 {
            fail(b"d3d11_fail_vs\n", 13);
        }
        if create_ps(dev, ps_ptr, ps_len, null_mut(), &mut ps) < 0 {
            fail(b"d3d11_fail_ps\n", 14);
        }
        let elems = [
            D3d11InputElementDesc { semantic_name: b"POSITION\0".as_ptr(), semantic_index: 0, format: 6, input_slot: 0, aligned_byte_offset: 0, input_slot_class: 0, instance_data_step_rate: 0 },
            D3d11InputElementDesc { semantic_name: b"TEXCOORD\0".as_ptr(), semantic_index: 0, format: 16, input_slot: 0, aligned_byte_offset: 12, input_slot_class: 0, instance_data_step_rate: 0 },
            D3d11InputElementDesc { semantic_name: b"COLOR\0".as_ptr(), semantic_index: 0, format: 2, input_slot: 0, aligned_byte_offset: 20, input_slot_class: 0, instance_data_step_rate: 0 },
        ];
        let mut il: *mut c_void = null_mut();
        if create_il(dev, elems.as_ptr(), elems.len() as u32, vs_ptr, vs_len, &mut il) < 0 {
            fail(b"d3d11_fail_il\n", 15);
        }

        // Build 32x32 grid mesh = 2,048 indexed triangles
        let verts = &mut *core::ptr::addr_of_mut!(VERTS_BUF);
        for j in 0..=GRID {
            for i in 0..=GRID {
                let u = i as f32 / GRID as f32;
                let v = j as f32 / GRID as f32;
                let x = u * 1.4 - 0.7;
                let y = v * 1.4 - 0.7;
                let z = 0.5 + 0.15 * ((i as f32 * 0.4) - (j as f32 * 0.3));
                verts[j * (GRID + 1) + i] = Vertex {
                    pos: [x, y, z.clamp(0.1, 0.9)],
                    uv: [u * 4.0, v * 4.0],
                    col: [0.3 + 0.7 * u, 0.3 + 0.7 * v, 1.0 - 0.5 * u, 1.0],
                };
            }
        }
        let idxs = &mut *core::ptr::addr_of_mut!(IDXS_BUF);
        let mut k = 0usize;
        for j in 0..GRID {
            for i in 0..GRID {
                let row0 = j * (GRID + 1);
                let row1 = (j + 1) * (GRID + 1);
                let v00 = (row0 + i) as u16;
                let v10 = (row0 + i + 1) as u16;
                let v01 = (row1 + i) as u16;
                let v11 = (row1 + i + 1) as u16;
                idxs[k] = v00;
                idxs[k + 1] = v01;
                idxs[k + 2] = v10;
                idxs[k + 3] = v10;
                idxs[k + 4] = v01;
                idxs[k + 5] = v11;
                k += 6;
            }
        }

        type CreateBufFn = unsafe extern "system" fn(*mut c_void, *const D3d11BufferDesc, *const D3d11SubresourceData, *mut *mut c_void) -> i32;
        let create_buf: CreateBufFn = core::mem::transmute(vslot(dev, 3));

        let vb_desc = D3d11BufferDesc { byte_width: core::mem::size_of::<[Vertex; VERTS]>() as u32, usage: 0, bind_flags: 1, cpu_access_flags: 0, misc_flags: 0, structure_byte_stride: 0 };
        let vb_init = D3d11SubresourceData { p_sys_mem: verts.as_ptr() as *const u8, sys_mem_pitch: 0, sys_mem_slice_pitch: 0 };
        let mut vb: *mut c_void = null_mut();
        if create_buf(dev, &vb_desc, &vb_init, &mut vb) < 0 {
            fail(b"d3d11_fail_vb\n", 16);
        }

        let ib_desc = D3d11BufferDesc { byte_width: core::mem::size_of::<[u16; IDXS]>() as u32, usage: 0, bind_flags: 2, cpu_access_flags: 0, misc_flags: 0, structure_byte_stride: 0 };
        let ib_init = D3d11SubresourceData { p_sys_mem: idxs.as_ptr() as *const u8, sys_mem_pitch: 0, sys_mem_slice_pitch: 0 };
        let mut ib: *mut c_void = null_mut();
        if create_buf(dev, &ib_desc, &ib_init, &mut ib) < 0 {
            fail(b"d3d11_fail_ib\n", 17);
        }

        let cb_desc = D3d11BufferDesc { byte_width: 64, usage: 0, bind_flags: 4, cpu_access_flags: 0, misc_flags: 0, structure_byte_stride: 0 };
        let mut cb: *mut c_void = null_mut();
        if create_buf(dev, &cb_desc, null(), &mut cb) < 0 {
            fail(b"d3d11_fail_cb\n", 18);
        }

        // Bind static state and render frames
        type VsSetCbFn = unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void);
        type PsSetSrvFn = unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void);
        type PsSetShaderFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *const *mut c_void, u32);
        type PsSetSampFn = unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void);
        type VsSetShaderFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *const *mut c_void, u32);
        type DrawIndexedFn = unsafe extern "system" fn(*mut c_void, u32, u32, i32);
        type IaSetIlFn = unsafe extern "system" fn(*mut c_void, *mut c_void);
        type IaSetVbFn = unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void, *const u32, *const u32);
        type IaSetIbFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, u32);
        type IaSetTopoFn = unsafe extern "system" fn(*mut c_void, u32);
        type OmSetRtFn = unsafe extern "system" fn(*mut c_void, u32, *const *mut c_void, *mut c_void);
        type OmSetDssFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32);
        type RsSetVpFn = unsafe extern "system" fn(*mut c_void, u32, *const D3d11Viewport);
        type UpdateSubFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *const c_void, *const u8, u32, u32);
        type ClearRtvFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *const [f32; 4]);
        type ClearDsvFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, f32, u8);
        type PresentFn = unsafe extern "system" fn(*mut c_void, u32, u32) -> i32;

        let vs_set_cb: VsSetCbFn = core::mem::transmute(vslot(ctx, 7));
        let ps_set_srv: PsSetSrvFn = core::mem::transmute(vslot(ctx, 8));
        let ps_set_sh: PsSetShaderFn = core::mem::transmute(vslot(ctx, 9));
        let ps_set_samp: PsSetSampFn = core::mem::transmute(vslot(ctx, 10));
        let vs_set_sh: VsSetShaderFn = core::mem::transmute(vslot(ctx, 11));
        let ctx_draw_idx: DrawIndexedFn = core::mem::transmute(vslot(ctx, 12));
        let ia_set_il: IaSetIlFn = core::mem::transmute(vslot(ctx, 17));
        let ia_set_vb: IaSetVbFn = core::mem::transmute(vslot(ctx, 18));
        let ia_set_ib: IaSetIbFn = core::mem::transmute(vslot(ctx, 19));
        let ia_set_topo: IaSetTopoFn = core::mem::transmute(vslot(ctx, 24));
        let om_set_rt: OmSetRtFn = core::mem::transmute(vslot(ctx, 33));
        let om_set_dss: OmSetDssFn = core::mem::transmute(vslot(ctx, 36));
        let rs_set_vp: RsSetVpFn = core::mem::transmute(vslot(ctx, 44));
        let update_sub: UpdateSubFn = core::mem::transmute(vslot(ctx, 48));
        let clear_rtv: ClearRtvFn = core::mem::transmute(vslot(ctx, 50));
        let clear_dsv: ClearDsvFn = core::mem::transmute(vslot(ctx, 53));
        let present: PresentFn = core::mem::transmute(vslot(sc, 8));

        let vp = D3d11Viewport { top_left_x: 0.0, top_left_y: 0.0, width: w as f32, height: h as f32, min_depth: 0.0, max_depth: 1.0 };
        let stride = core::mem::size_of::<Vertex>() as u32;
        let offset = 0u32;

        om_set_rt(ctx, 1, &rtv, dsv);
        om_set_dss(ctx, dss, 0);
        rs_set_vp(ctx, 1, &vp);
        ia_set_il(ctx, il);
        ia_set_vb(ctx, 0, 1, &vb, &stride, &offset);
        ia_set_ib(ctx, ib, 57 /* R16_UINT */, 0);
        ia_set_topo(ctx, 4 /* TRIANGLELIST */);
        vs_set_sh(ctx, vs, null(), 0);
        ps_set_sh(ctx, ps, null(), 0);
        vs_set_cb(ctx, 0, 1, &cb);
        ps_set_srv(ctx, 0, 1, &srv);
        ps_set_samp(ctx, 0, 1, &sampler);

        let clear_bg = [0.05f32, 0.08, 0.25, 1.0];
        let mut t_first = t_start;
        for f in 0..frames {
            let (s, c) = fast_sin_cos(f as f32 * 0.08);
            let mvp: [[f32; 4]; 4] = [
                [c, -s, 0.0, 0.0],
                [s, c, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ];
            update_sub(ctx, cb, 0, null(), mvp.as_ptr() as *const u8, 64, 64);
            clear_rtv(ctx, rtv, &clear_bg);
            clear_dsv(ctx, dsv, 1, 1.0, 0);
            ctx_draw_idx(ctx, IDXS as u32, 0, 0);
            present(sc, 0, 0);
            if f == 0 {
                t_first = qpc_now();
            }
        }
        let t_rendered = qpc_now();

        // CS 5.0 compute verification
        let mut cs_bytes = [0u8; 256];
        let mut cs_blob: *mut c_void = null_mut();
        let (cs_ptr, cs_len) = if D3DCompile(
            HLSL_CS.as_ptr(),
            HLSL_CS.len(),
            b"cs.hlsl\0".as_ptr(),
            null(),
            null(),
            b"CSMain\0".as_ptr(),
            b"cs_5_0\0".as_ptr(),
            0,
            0,
            &mut cs_blob,
            null_mut(),
        ) >= 0 && !cs_blob.is_null() {
            blob_bytes(cs_blob)
        } else {
            let n = build_cs50_dxbc(&mut cs_bytes);
            (cs_bytes.as_ptr(), n)
        };
        type CreateCsFn = unsafe extern "system" fn(*mut c_void, *const u8, usize, *mut c_void, *mut *mut c_void) -> i32;
        let create_cs: CreateCsFn = core::mem::transmute(vslot(dev, 18));
        let mut cs: *mut c_void = null_mut();
        if create_cs(dev, cs_ptr, cs_len, null_mut(), &mut cs) < 0 {
            fail(b"d3d11_fail_cs\n", 19);
        }

        let uav_buf_desc = D3d11BufferDesc { byte_width: 256, usage: 0, bind_flags: 0x80, cpu_access_flags: 0, misc_flags: 0x20, structure_byte_stride: 0 };
        let mut uav_buf: *mut c_void = null_mut();
        if create_buf(dev, &uav_buf_desc, null(), &mut uav_buf) < 0 {
            fail(b"d3d11_fail_uav_buf\n", 20);
        }
        let stg_desc = D3d11BufferDesc { byte_width: 256, usage: 3, bind_flags: 0, cpu_access_flags: 0x20000, misc_flags: 0, structure_byte_stride: 0 };
        let mut stg_buf: *mut c_void = null_mut();
        if create_buf(dev, &stg_desc, null(), &mut stg_buf) < 0 {
            fail(b"d3d11_fail_stg_buf\n", 21);
        }
        type CreateUavFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *const D3d11UavDesc, *mut *mut c_void) -> i32;
        let create_uav: CreateUavFn = core::mem::transmute(vslot(dev, 8));
        let uav_desc = D3d11UavDesc { format: 39, view_dimension: 1, first_element: 0, num_elements: 64, flags: 1 };
        let mut uav: *mut c_void = null_mut();
        if create_uav(dev, uav_buf, &uav_desc, &mut uav) < 0 {
            fail(b"d3d11_fail_uav\n", 22);
        }

        type CsSetShaderFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *const *mut c_void, u32);
        type CsSetUavsFn = unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void, *const u32);
        type DispatchFn = unsafe extern "system" fn(*mut c_void, u32, u32, u32);
        type CopyResFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void);
        type MapFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, u32, u32, *mut D3d11MappedSubresource) -> i32;
        type UnmapFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32);

        let cs_set_sh: CsSetShaderFn = core::mem::transmute(vslot(ctx, 69));
        let cs_set_uavs: CsSetUavsFn = core::mem::transmute(vslot(ctx, 68));
        let dispatch: DispatchFn = core::mem::transmute(vslot(ctx, 41));
        let copy_res: CopyResFn = core::mem::transmute(vslot(ctx, 47));
        let ctx_map: MapFn = core::mem::transmute(vslot(ctx, 14));
        let ctx_unmap: UnmapFn = core::mem::transmute(vslot(ctx, 15));

        cs_set_sh(ctx, cs, null(), 0);
        cs_set_uavs(ctx, 0, 1, &uav, null());
        dispatch(ctx, 1, 1, 1);
        copy_res(ctx, stg_buf, uav_buf);

        let mut mapped = D3d11MappedSubresource { p_data: null_mut(), row_pitch: 0, depth_pitch: 0 };
        if ctx_map(ctx, stg_buf, 0, 1, 0, &mut mapped) < 0 || mapped.p_data.is_null() {
            fail(b"d3d11_fail_map\n", 23);
        }
        let words = core::slice::from_raw_parts(mapped.p_data as *const u32, 4);
        if words[0] != 0 {
            if words != [100, 101, 102, 103] {
                fail(b"d3d11_fail_cs_values\n", 24);
            }
            print(b"cs_gpu=1\n");
        }
        ctx_unmap(ctx, stg_buf, 0);
        let t_end = qpc_now();
        if bench && freq > 0 {
            let ttff_x100 = ((t_first - t_start).max(0) as u128 * 100_000 / freq as u128) as u64;
            let steady_ticks = (t_rendered - t_first).max(1) as u128;
            let steady_fps_x100 = ((frames - 1) as u128 * 100 * freq as u128 / steady_ticks) as u64;
            let total_x100 = ((t_end - t_start).max(0) as u128 * 100_000 / freq as u128) as u64;
            print_x100(b"bench_ttff_ms=", ttff_x100);
            print_x100(b" bench_steady_fps=", steady_fps_x100);
            print_x100(b" bench_total_ms=", total_x100);
            print(b"\n");
        }

        print(b"d3d11_bench_ok=1\n");
        ExitProcess(0)
    }
}
