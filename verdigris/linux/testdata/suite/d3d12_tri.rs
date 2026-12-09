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

const IID_IDXGIFACTORY4: Guid = Guid {
    data1: 0x1bc6ea02,
    data2: 0xef36,
    data3: 0x464f,
    data4: [0xbf, 0x0c, 0x21, 0xca, 0x39, 0xe5, 0x16, 0x8a],
};
const IID_IDXGISWAPCHAIN3: Guid = Guid {
    data1: 0x94d99bdb,
    data2: 0xf1f8,
    data3: 0x4ab0,
    data4: [0xb2, 0x36, 0x7d, 0xa0, 0x17, 0x0e, 0xda, 0xb1],
};
const IID_ID3D12DEVICE: Guid = Guid {
    data1: 0x189819f1,
    data2: 0x1db6,
    data3: 0x4b57,
    data4: [0xbe, 0x54, 0x18, 0x21, 0x33, 0x9b, 0x85, 0xf7],
};
const IID_ID3D12COMMANDQUEUE: Guid = Guid {
    data1: 0x0ec870a6,
    data2: 0x5d7e,
    data3: 0x4c22,
    data4: [0x8c, 0xfc, 0x5b, 0xaa, 0xe0, 0x76, 0x16, 0xed],
};
const IID_ID3D12COMMANDALLOCATOR: Guid = Guid {
    data1: 0x6102dee4,
    data2: 0xaf59,
    data3: 0x4b09,
    data4: [0xb9, 0x99, 0xb4, 0x4d, 0x73, 0xf0, 0x9b, 0x24],
};
const IID_ID3D12GRAPHICSCOMMANDLIST: Guid = Guid {
    data1: 0x5b160d0f,
    data2: 0xac1b,
    data3: 0x4185,
    data4: [0x8b, 0xa8, 0xb3, 0xae, 0x42, 0xa5, 0xa4, 0x55],
};
const IID_ID3D12DESCRIPTORHEAP: Guid = Guid {
    data1: 0x8efb471d,
    data2: 0x616c,
    data3: 0x4f49,
    data4: [0x90, 0xf7, 0x12, 0x7b, 0xb7, 0x63, 0xfa, 0x51],
};
const IID_ID3D12ROOTSIGNATURE: Guid = Guid {
    data1: 0xc54a6b66,
    data2: 0x72df,
    data3: 0x4ee8,
    data4: [0x8b, 0xe5, 0xa9, 0x46, 0xa1, 0x42, 0x92, 0x14],
};
const IID_ID3D12PIPELINESTATE: Guid = Guid {
    data1: 0x765a30f3,
    data2: 0xf624,
    data3: 0x4c6f,
    data4: [0xa8, 0x28, 0xac, 0xe9, 0x48, 0x62, 0x24, 0x45],
};
const IID_ID3D12RESOURCE: Guid = Guid {
    data1: 0x696442be,
    data2: 0xa72e,
    data3: 0x4059,
    data4: [0xbc, 0x79, 0x5b, 0x5c, 0x98, 0x04, 0x0f, 0xad],
};
const IID_ID3D12FENCE: Guid = Guid {
    data1: 0x0a753dcf,
    data2: 0xc4d8,
    data3: 0x4b91,
    data4: [0xad, 0xf6, 0xbe, 0x5a, 0x60, 0xd9, 0x5a, 0x76],
};

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetStdHandle(which: u32) -> isize;
    fn WriteFile(file: isize, buf: *const u8, len: u32, written: *mut u32, ov: *mut c_void) -> i32;
    fn ExitProcess(code: u32) -> !;
    fn GetCommandLineA() -> *const u8;
    fn CreateEventW(attrs: *const c_void, manual: i32, init: i32, name: *const u16) -> usize;
    fn WaitForSingleObject(handle: usize, ms: u32) -> u32;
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

#[link(name = "dxgi", kind = "raw-dylib")]
extern "system" {
    fn CreateDXGIFactory2(flags: u32, riid: *const Guid, ppv: *mut *mut c_void) -> i32;
}

#[link(name = "d3d12", kind = "raw-dylib")]
extern "system" {
    fn D3D12CreateDevice(
        adapter: *mut c_void,
        min_feature_level: u32,
        riid: *const Guid,
        pp_device: *mut *mut c_void,
    ) -> i32;
    fn D3D12SerializeRootSignature(
        desc: *const D3d12RootSignatureDesc,
        version: u32,
        pp_blob: *mut *mut c_void,
        pp_err: *mut *mut c_void,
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
        let slice = core::slice::from_raw_parts(p, len);
        slice.windows(flag.len()).any(|w| w == flag)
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
#[derive(Clone, Copy)]
struct DxgiSampleDesc {
    count: u32,
    quality: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DxgiSwapChainDesc1 {
    width: u32,
    height: u32,
    format: u32,
    stereo: i32,
    sample_desc: DxgiSampleDesc,
    buffer_usage: u32,
    buffer_count: u32,
    scaling: u32,
    swap_effect: u32,
    alpha_mode: u32,
    flags: u32,
}

#[repr(C)]
struct D3d12CommandQueueDesc {
    ty: u32,
    priority: i32,
    flags: u32,
    node_mask: u32,
}

#[repr(C)]
struct D3d12DescriptorHeapDesc {
    ty: u32,
    num_descriptors: u32,
    flags: u32,
    node_mask: u32,
}

#[repr(C)]
struct D3d12HeapProperties {
    ty: u32,
    cpu_page_property: u32,
    memory_pool_preference: u32,
    creation_node_mask: u32,
    visible_node_mask: u32,
}

#[repr(C)]
struct D3d12ResourceDesc {
    dimension: u32,
    _pad0: u32,
    alignment: u64,
    width: u64,
    height: u32,
    depth_or_array_size: u16,
    mip_levels: u16,
    format: u32,
    sample_count: u32,
    sample_quality: u32,
    layout: u32,
    flags: u32,
    _pad1: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct D3d12ShaderBytecode {
    p_shader_bytecode: *const u8,
    bytecode_length: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct D3d12StreamOutputDesc {
    p_so_declaration: *const c_void,
    num_entries: u32,
    p_buffer_strides: *const u32,
    num_strides: u32,
    rasterized_stream: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct D3d12RenderTargetBlendDesc {
    blend_enable: i32,
    logic_op_enable: i32,
    src_blend: u32,
    dest_blend: u32,
    blend_op: u32,
    src_blend_alpha: u32,
    dest_blend_alpha: u32,
    blend_op_alpha: u32,
    logic_op: u32,
    render_target_write_mask: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct D3d12BlendDesc {
    alpha_to_coverage_enable: i32,
    independent_blend_enable: i32,
    render_target: [D3d12RenderTargetBlendDesc; 8],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct D3d12RasterizerDesc {
    fill_mode: u32,
    cull_mode: u32,
    front_counter_clockwise: i32,
    depth_bias: i32,
    depth_bias_clamp: f32,
    slope_scaled_depth_bias: f32,
    depth_clip_enable: i32,
    multisample_enable: i32,
    antialiased_line_enable: i32,
    forced_sample_count: u32,
    conservative_raster: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct D3d12DepthStencilOpDesc {
    stencil_fail_op: u32,
    stencil_depth_fail_op: u32,
    stencil_pass_op: u32,
    stencil_func: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct D3d12DepthStencilDesc {
    depth_enable: i32,
    depth_write_mask: u32,
    depth_func: u32,
    stencil_enable: i32,
    stencil_read_mask: u8,
    stencil_write_mask: u8,
    front_face: D3d12DepthStencilOpDesc,
    back_face: D3d12DepthStencilOpDesc,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct D3d12InputElementDesc {
    semantic_name: *const u8,
    semantic_index: u32,
    format: u32,
    input_slot: u32,
    aligned_byte_offset: u32,
    input_slot_class: u32,
    instance_data_step_rate: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct D3d12InputLayoutDesc {
    p_input_element_descs: *const D3d12InputElementDesc,
    num_elements: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct D3d12CachedPipelineState {
    p_cached_blob: *const c_void,
    cached_blob_size_in_bytes: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct D3d12GraphicsPipelineStateDesc {
    p_root_signature: *mut c_void,
    vs: D3d12ShaderBytecode,
    ps: D3d12ShaderBytecode,
    ds: D3d12ShaderBytecode,
    hs: D3d12ShaderBytecode,
    gs: D3d12ShaderBytecode,
    stream_output: D3d12StreamOutputDesc,
    blend_state: D3d12BlendDesc,
    sample_mask: u32,
    rasterizer_state: D3d12RasterizerDesc,
    depth_stencil_state: D3d12DepthStencilDesc,
    input_layout: D3d12InputLayoutDesc,
    ib_strip_cut_value: u32,
    primitive_topology_type: u32,
    num_render_targets: u32,
    rtv_formats: [u32; 8],
    dsv_format: u32,
    sample_count: u32,
    sample_quality: u32,
    node_mask: u32,
    cached_pso: D3d12CachedPipelineState,
    flags: u32,
}

#[repr(C)]
struct D3d12RootSignatureDesc {
    num_parameters: u32,
    p_parameters: *const c_void,
    num_static_samplers: u32,
    p_static_samplers: *const c_void,
    flags: u32,
}

#[repr(C)]
struct D3d12VertexBufferView {
    buffer_location: u64,
    size_in_bytes: u32,
    stride_in_bytes: u32,
}

#[repr(C)]
struct D3d12Viewport {
    top_left_x: f32,
    top_left_y: f32,
    width: f32,
    height: f32,
    min_depth: f32,
    max_depth: f32,
}

#[repr(C)]
struct D3d12Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct D3d12ResourceTransitionBarrier {
    p_resource: *mut c_void,
    subresource: u32,
    state_before: u32,
    state_after: u32,
}

#[repr(C)]
struct D3d12ResourceBarrier {
    ty: u32,
    flags: u32,
    transition: D3d12ResourceTransitionBarrier,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 3],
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

static HLSL_SRC: &[u8] = b"
struct VSIn {
    float3 pos : POSITION;
    float4 col : COLOR;
};
struct VSOut {
    float4 pos : SV_POSITION;
    float4 col : COLOR;
};
VSOut VSMain(VSIn input) {
    VSOut o;
    o.pos = float4(input.pos.x, input.pos.y, input.pos.z, 1.0);
    o.col = input.col;
    return o;
}
float4 PSMain(VSOut input) : SV_TARGET {
    return input.col;
}
";

const BENCH_TRIS: usize = 2048;

#[no_mangle]
pub extern "C" fn start() -> ! {
    unsafe {
        let mut freq = 1i64;
        QueryPerformanceFrequency(&mut freq);
        let t_start = qpc_now();
        let bench = has_cmd_flag(b"--bench");
        let w: u32 = if bench { 1280 } else { 64 };
        let h: u32 = if bench { 720 } else { 64 };
        let frames: u32 = if bench { 300 } else { 1 };

        // 1. Window
        let cls = b"d3d12_tri_cls\0";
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
        let hwnd = CreateWindowExA(
            0,
            cls.as_ptr(),
            b"d3d12_tri\0".as_ptr(),
            0x10CF0000, // WS_OVERLAPPEDWINDOW | WS_VISIBLE
            0,
            0,
            w as i32,
            h as i32,
            0,
            0,
            0,
            0,
        );
        if hwnd == 0 {
            fail(b"d3d12_fail_hwnd\n", 1);
        }
        ShowWindow(hwnd, 5);

        // 2. Factory + Device + CommandQueue + SwapChain3
        let mut factory: *mut c_void = null_mut();
        if CreateDXGIFactory2(0, &IID_IDXGIFACTORY4, &mut factory) < 0 || factory.is_null() {
            fail(b"d3d12_fail_factory\n", 2);
        }

        let mut device: *mut c_void = null_mut();
        if D3D12CreateDevice(null_mut(), 0xB000, &IID_ID3D12DEVICE, &mut device) < 0 || device.is_null() {
            fail(b"d3d12_fail_device\n", 3);
        }

        type CreateQueueFn = unsafe extern "system" fn(*mut c_void, *const D3d12CommandQueueDesc, *const Guid, *mut *mut c_void) -> i32;
        let create_queue: CreateQueueFn = core::mem::transmute(vslot(device, 8));
        let q_desc = D3d12CommandQueueDesc { ty: 0, priority: 0, flags: 0, node_mask: 0 };
        let mut queue: *mut c_void = null_mut();
        if create_queue(device, &q_desc, &IID_ID3D12COMMANDQUEUE, &mut queue) < 0 || queue.is_null() {
            fail(b"d3d12_fail_queue\n", 4);
        }

        type CreateScForHwndFn = unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            usize,
            *const DxgiSwapChainDesc1,
            *const c_void,
            *mut c_void,
            *mut *mut c_void,
        ) -> i32;
        let create_sc: CreateScForHwndFn = core::mem::transmute(vslot(factory, 15));
        let sc_desc = DxgiSwapChainDesc1 {
            width: w,
            height: h,
            format: 28, // DXGI_FORMAT_R8G8B8A8_UNORM
            stereo: 0,
            sample_desc: DxgiSampleDesc { count: 1, quality: 0 },
            buffer_usage: 0x20,
            buffer_count: 2,
            scaling: 0,
            swap_effect: 4, // DXGI_SWAP_EFFECT_FLIP_DISCARD
            alpha_mode: 0,
            flags: 0,
        };
        let mut sc_raw: *mut c_void = null_mut();
        if create_sc(factory, queue, hwnd, &sc_desc, null(), null_mut(), &mut sc_raw) < 0 || sc_raw.is_null() {
            fail(b"d3d12_fail_swapchain\n", 5);
        }
        type QiFn = unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32;
        let sc_qi: QiFn = core::mem::transmute(vslot(sc_raw, 0));
        let mut swapchain3: *mut c_void = null_mut();
        if sc_qi(sc_raw, &IID_IDXGISWAPCHAIN3, &mut swapchain3) < 0 || swapchain3.is_null() {
            fail(b"d3d12_fail_sc3_qi\n", 6);
        }

        // 3. RTV Descriptor Heap & Backbuffer Views
        type CreateHeapFn = unsafe extern "system" fn(*mut c_void, *const D3d12DescriptorHeapDesc, *const Guid, *mut *mut c_void) -> i32;
        let create_heap: CreateHeapFn = core::mem::transmute(vslot(device, 14));
        let heap_desc = D3d12DescriptorHeapDesc { ty: 2, num_descriptors: 2, flags: 0, node_mask: 0 };
        let mut rtv_heap: *mut c_void = null_mut();
        if create_heap(device, &heap_desc, &IID_ID3D12DESCRIPTORHEAP, &mut rtv_heap) < 0 || rtv_heap.is_null() {
            fail(b"d3d12_fail_rtv_heap\n", 7);
        }

        type GetIncSizeFn = unsafe extern "system" fn(*mut c_void, u32) -> u32;
        let get_inc_size: GetIncSizeFn = core::mem::transmute(vslot(device, 15));
        let rtv_inc = get_inc_size(device, 2) as u64;

        type GetCpuHandleFn = unsafe extern "system" fn(*mut c_void, *mut u64) -> *mut u64;
        let get_cpu_handle: GetCpuHandleFn = core::mem::transmute(vslot(rtv_heap, 9));
        let mut rtv_start = 0u64;
        get_cpu_handle(rtv_heap, &mut rtv_start);

        type GetBufferFn = unsafe extern "system" fn(*mut c_void, u32, *const Guid, *mut *mut c_void) -> i32;
        type CreateRtvFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *const c_void, u64);
        let get_buffer: GetBufferFn = core::mem::transmute(vslot(swapchain3, 9));
        let create_rtv: CreateRtvFn = core::mem::transmute(vslot(device, 20));
        let mut backbuffers: [*mut c_void; 2] = [null_mut(); 2];
        for i in 0..2u32 {
            if get_buffer(swapchain3, i, &IID_ID3D12RESOURCE, &mut backbuffers[i as usize]) < 0 || backbuffers[i as usize].is_null() {
                fail(b"d3d12_fail_get_buffer\n", 8);
            }
            create_rtv(device, backbuffers[i as usize], null(), rtv_start + (i as u64) * rtv_inc);
        }

        // 4. Root signature & shaders & PSO
        let rs_desc = D3d12RootSignatureDesc {
            num_parameters: 0,
            p_parameters: null(),
            num_static_samplers: 0,
            p_static_samplers: null(),
            flags: 1, // ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT
        };
        let mut rs_blob: *mut c_void = null_mut();
        if D3D12SerializeRootSignature(&rs_desc, 1, &mut rs_blob, null_mut()) < 0 || rs_blob.is_null() {
            fail(b"d3d12_fail_serialize_rs\n", 9);
        }
        let (rs_ptr, rs_len) = blob_bytes(rs_blob);
        type CreateRsFn = unsafe extern "system" fn(*mut c_void, u32, *const u8, usize, *const Guid, *mut *mut c_void) -> i32;
        let create_rs: CreateRsFn = core::mem::transmute(vslot(device, 16));
        let mut root_sig: *mut c_void = null_mut();
        if create_rs(device, 0, rs_ptr, rs_len, &IID_ID3D12ROOTSIGNATURE, &mut root_sig) < 0 || root_sig.is_null() {
            fail(b"d3d12_fail_create_rs\n", 10);
        }

        let mut vs_blob: *mut c_void = null_mut();
        let mut ps_blob: *mut c_void = null_mut();
        if D3DCompile(HLSL_SRC.as_ptr(), HLSL_SRC.len(), b"tri.hlsl\0".as_ptr(), null(), null(), b"VSMain\0".as_ptr(), b"vs_5_0\0".as_ptr(), 0, 0, &mut vs_blob, null_mut()) < 0 || vs_blob.is_null() {
            fail(b"d3d12_fail_vs_compile\n", 11);
        }
        if D3DCompile(HLSL_SRC.as_ptr(), HLSL_SRC.len(), b"tri.hlsl\0".as_ptr(), null(), null(), b"PSMain\0".as_ptr(), b"ps_5_0\0".as_ptr(), 0, 0, &mut ps_blob, null_mut()) < 0 || ps_blob.is_null() {
            fail(b"d3d12_fail_ps_compile\n", 12);
        }
        let (vs_ptr, vs_len) = blob_bytes(vs_blob);
        let (ps_ptr, ps_len) = blob_bytes(ps_blob);

        let elems = [
            D3d12InputElementDesc {
                semantic_name: b"POSITION\0".as_ptr(),
                semantic_index: 0,
                format: 6, // R32G32B32_FLOAT
                input_slot: 0,
                aligned_byte_offset: 0,
                input_slot_class: 0,
                instance_data_step_rate: 0,
            },
            D3d12InputElementDesc {
                semantic_name: b"COLOR\0".as_ptr(),
                semantic_index: 0,
                format: 2, // R32G32B32A32_FLOAT
                input_slot: 0,
                aligned_byte_offset: 12,
                input_slot_class: 0,
                instance_data_step_rate: 0,
            },
        ];

        let mut pso_desc = D3d12GraphicsPipelineStateDesc {
            p_root_signature: root_sig,
            vs: D3d12ShaderBytecode { p_shader_bytecode: vs_ptr, bytecode_length: vs_len },
            ps: D3d12ShaderBytecode { p_shader_bytecode: ps_ptr, bytecode_length: ps_len },
            ds: D3d12ShaderBytecode { p_shader_bytecode: null(), bytecode_length: 0 },
            hs: D3d12ShaderBytecode { p_shader_bytecode: null(), bytecode_length: 0 },
            gs: D3d12ShaderBytecode { p_shader_bytecode: null(), bytecode_length: 0 },
            stream_output: D3d12StreamOutputDesc {
                p_so_declaration: null(),
                num_entries: 0,
                p_buffer_strides: null(),
                num_strides: 0,
                rasterized_stream: 0,
            },
            blend_state: D3d12BlendDesc::default(),
            sample_mask: !0u32,
            rasterizer_state: D3d12RasterizerDesc {
                fill_mode: 3, // SOLID
                cull_mode: 1, // NONE
                front_counter_clockwise: 0,
                depth_bias: 0,
                depth_bias_clamp: 0.0,
                slope_scaled_depth_bias: 0.0,
                depth_clip_enable: 1,
                multisample_enable: 0,
                antialiased_line_enable: 0,
                forced_sample_count: 0,
                conservative_raster: 0,
            },
            depth_stencil_state: D3d12DepthStencilDesc {
                depth_enable: 0,
                depth_write_mask: 0,
                depth_func: 2,
                stencil_enable: 0,
                stencil_read_mask: 0xff,
                stencil_write_mask: 0xff,
                front_face: D3d12DepthStencilOpDesc::default(),
                back_face: D3d12DepthStencilOpDesc::default(),
            },
            input_layout: D3d12InputLayoutDesc {
                p_input_element_descs: elems.as_ptr(),
                num_elements: elems.len() as u32,
            },
            ib_strip_cut_value: 0,
            primitive_topology_type: 3, // TRIANGLE
            num_render_targets: 1,
            rtv_formats: [28, 0, 0, 0, 0, 0, 0, 0],
            dsv_format: 0,
            sample_count: 1,
            sample_quality: 0,
            node_mask: 0,
            cached_pso: D3d12CachedPipelineState { p_cached_blob: null(), cached_blob_size_in_bytes: 0 },
            flags: 0,
        };
        pso_desc.blend_state.render_target[0].render_target_write_mask = 0x0f;

        type CreateGpsoFn = unsafe extern "system" fn(*mut c_void, *const D3d12GraphicsPipelineStateDesc, *const Guid, *mut *mut c_void) -> i32;
        let create_gpso: CreateGpsoFn = core::mem::transmute(vslot(device, 10));
        let mut pso: *mut c_void = null_mut();
        if create_gpso(device, &pso_desc, &IID_ID3D12PIPELINESTATE, &mut pso) < 0 || pso.is_null() {
            fail(b"d3d12_fail_create_pso\n", 13);
        }

        // 5. Command allocator + Command list
        type CreateAllocFn = unsafe extern "system" fn(*mut c_void, u32, *const Guid, *mut *mut c_void) -> i32;
        let create_alloc: CreateAllocFn = core::mem::transmute(vslot(device, 9));
        let mut alloc: *mut c_void = null_mut();
        if create_alloc(device, 0, &IID_ID3D12COMMANDALLOCATOR, &mut alloc) < 0 || alloc.is_null() {
            fail(b"d3d12_fail_alloc\n", 14);
        }

        type CreateCmdListFn = unsafe extern "system" fn(*mut c_void, u32, u32, *mut c_void, *mut c_void, *const Guid, *mut *mut c_void) -> i32;
        let create_cl: CreateCmdListFn = core::mem::transmute(vslot(device, 12));
        let mut cmd: *mut c_void = null_mut();
        if create_cl(device, 0, 0, alloc, pso, &IID_ID3D12GRAPHICSCOMMANDLIST, &mut cmd) < 0 || cmd.is_null() {
            fail(b"d3d12_fail_cmdlist\n", 15);
        }
        type CloseFn = unsafe extern "system" fn(*mut c_void) -> i32;
        let cl_close: CloseFn = core::mem::transmute(vslot(cmd, 9));
        cl_close(cmd);

        // 6. Upload vertex buffer (1 tri default, 2048 tris under --bench)
        let tri_count = if bench { BENCH_TRIS } else { 1 };
        let vert_count = tri_count * 3;
        let vb_bytes = vert_count * core::mem::size_of::<Vertex>();
        let hp = D3d12HeapProperties { ty: 2, cpu_page_property: 0, memory_pool_preference: 0, creation_node_mask: 1, visible_node_mask: 1 };
        let buf_desc = D3d12ResourceDesc {
            dimension: 1,
            _pad0: 0,
            alignment: 0,
            width: vb_bytes as u64,
            height: 1,
            depth_or_array_size: 1,
            mip_levels: 1,
            format: 0,
            sample_count: 1,
            sample_quality: 0,
            layout: 1,
            flags: 0,
            _pad1: 0,
        };
        type CreateResFn = unsafe extern "system" fn(*mut c_void, *const D3d12HeapProperties, u32, *const D3d12ResourceDesc, u32, *const c_void, *const Guid, *mut *mut c_void) -> i32;
        let create_res: CreateResFn = core::mem::transmute(vslot(device, 27));
        let mut vb: *mut c_void = null_mut();
        if create_res(device, &hp, 0, &buf_desc, 0x1, null(), &IID_ID3D12RESOURCE, &mut vb) < 0 || vb.is_null() {
            fail(b"d3d12_fail_vb\n", 16);
        }

        type MapFn = unsafe extern "system" fn(*mut c_void, u32, *const c_void, *mut *mut c_void) -> i32;
        type UnmapFn = unsafe extern "system" fn(*mut c_void, u32, *const c_void);
        type GetGpuVaFn = unsafe extern "system" fn(*mut c_void) -> u64;
        let res_map: MapFn = core::mem::transmute(vslot(vb, 8));
        let res_unmap: UnmapFn = core::mem::transmute(vslot(vb, 9));
        let res_va: GetGpuVaFn = core::mem::transmute(vslot(vb, 11));
        let mut mapped: *mut c_void = null_mut();
        if res_map(vb, 0, null(), &mut mapped) < 0 || mapped.is_null() {
            fail(b"d3d12_fail_map\n", 17);
        }
        let dst = core::slice::from_raw_parts_mut(mapped as *mut Vertex, vert_count);
        if !bench {
            dst[0] = Vertex { pos: [0.0, 0.75, 0.5], col: [0.0, 1.0, 0.0, 1.0] };
            dst[1] = Vertex { pos: [0.75, -0.75, 0.5], col: [0.0, 1.0, 0.0, 1.0] };
            dst[2] = Vertex { pos: [-0.75, -0.75, 0.5], col: [0.0, 1.0, 0.0, 1.0] };
        } else {
            let cols = 64usize;
            let rows = BENCH_TRIS / cols;
            for t in 0..BENCH_TRIS {
                let cx = ((t % cols) as f32 + 0.5) / (cols as f32) * 1.8 - 0.9;
                let cy = ((t / cols) as f32 + 0.5) / (rows as f32) * 1.8 - 0.9;
                let s = 0.025f32;
                let g = 0.5 + 0.5 * ((t % 8) as f32) / 7.0;
                let base = t * 3;
                dst[base] = Vertex { pos: [cx, cy + s, 0.5], col: [0.0, g, 0.2, 1.0] };
                dst[base + 1] = Vertex { pos: [cx + s, cy - s, 0.5], col: [0.1, g, 0.0, 1.0] };
                dst[base + 2] = Vertex { pos: [cx - s, cy - s, 0.5], col: [0.0, g, 0.1, 1.0] };
            }
        }
        res_unmap(vb, 0, null());

        let vbv = D3d12VertexBufferView {
            buffer_location: res_va(vb),
            size_in_bytes: vb_bytes as u32,
            stride_in_bytes: core::mem::size_of::<Vertex>() as u32,
        };

        // 7. Fence + Win32 event
        type CreateFenceFn = unsafe extern "system" fn(*mut c_void, u64, u32, *const Guid, *mut *mut c_void) -> i32;
        let create_fence: CreateFenceFn = core::mem::transmute(vslot(device, 36));
        let mut fence: *mut c_void = null_mut();
        if create_fence(device, 0, 0, &IID_ID3D12FENCE, &mut fence) < 0 || fence.is_null() {
            fail(b"d3d12_fail_fence\n", 18);
        }
        let evt = CreateEventW(null(), 0, 0, null());
        if evt == 0 {
            fail(b"d3d12_fail_event\n", 19);
        }

        // Resolve hot loop function pointers
        type AllocResetFn = unsafe extern "system" fn(*mut c_void) -> i32;
        type ClResetFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;
        type SetRsFn = unsafe extern "system" fn(*mut c_void, *mut c_void);
        type SetPsoFn = unsafe extern "system" fn(*mut c_void, *mut c_void);
        type ClBarrierFn = unsafe extern "system" fn(*mut c_void, u32, *const D3d12ResourceBarrier);
        type SetVpFn = unsafe extern "system" fn(*mut c_void, u32, *const D3d12Viewport);
        type SetScFn = unsafe extern "system" fn(*mut c_void, u32, *const D3d12Rect);
        type OmSetRtFn = unsafe extern "system" fn(*mut c_void, u32, *const u64, i32, *const u64);
        type ClearRtvFn = unsafe extern "system" fn(*mut c_void, u64, *const [f32; 4], u32, *const c_void);
        type IaSetTopoFn = unsafe extern "system" fn(*mut c_void, u32);
        type IaSetVbFn = unsafe extern "system" fn(*mut c_void, u32, u32, *const D3d12VertexBufferView);
        type DrawInstFn = unsafe extern "system" fn(*mut c_void, u32, u32, u32, u32);
        type ExecFn = unsafe extern "system" fn(*mut c_void, u32, *const *mut c_void);
        type SignalFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u64) -> i32;
        type PresentFn = unsafe extern "system" fn(*mut c_void, u32, u32) -> i32;
        type GetBbIdxFn = unsafe extern "system" fn(*mut c_void) -> u32;
        type FenceValFn = unsafe extern "system" fn(*mut c_void) -> u64;
        type FenceEvtFn = unsafe extern "system" fn(*mut c_void, u64, usize) -> i32;

        let alloc_reset: AllocResetFn = core::mem::transmute(vslot(alloc, 8));
        let cl_reset: ClResetFn = core::mem::transmute(vslot(cmd, 10));
        let cl_draw: DrawInstFn = core::mem::transmute(vslot(cmd, 12));
        let cl_topo: IaSetTopoFn = core::mem::transmute(vslot(cmd, 20));
        let cl_vp: SetVpFn = core::mem::transmute(vslot(cmd, 21));
        let cl_sc: SetScFn = core::mem::transmute(vslot(cmd, 22));
        let cl_pso: SetPsoFn = core::mem::transmute(vslot(cmd, 25));
        let cl_barrier: ClBarrierFn = core::mem::transmute(vslot(cmd, 26));
        let cl_rs: SetRsFn = core::mem::transmute(vslot(cmd, 30));
        let cl_vb: IaSetVbFn = core::mem::transmute(vslot(cmd, 44));
        let cl_om: OmSetRtFn = core::mem::transmute(vslot(cmd, 46));
        let cl_clear: ClearRtvFn = core::mem::transmute(vslot(cmd, 48));

        let q_exec: ExecFn = core::mem::transmute(vslot(queue, 10));
        let q_signal: SignalFn = core::mem::transmute(vslot(queue, 14));
        let sc_present: PresentFn = core::mem::transmute(vslot(swapchain3, 8));
        let sc_idx: GetBbIdxFn = core::mem::transmute(vslot(swapchain3, 36));
        let fence_val_fn: FenceValFn = core::mem::transmute(vslot(fence, 8));
        let fence_evt_fn: FenceEvtFn = core::mem::transmute(vslot(fence, 9));

        let vp = D3d12Viewport { top_left_x: 0.0, top_left_y: 0.0, width: w as f32, height: h as f32, min_depth: 0.0, max_depth: 1.0 };
        let scissor = D3d12Rect { left: 0, top: 0, right: w as i32, bottom: h as i32 };
        let clear_blue = [0.0f32, 0.0, 1.0, 1.0];

        let mut fence_target = 0u64;
        let mut t_first = t_start;
        for f in 0..frames {
            let bb = sc_idx(swapchain3) & 1;
            let rtv_h = rtv_start + (bb as u64) * rtv_inc;
            let bb_res = backbuffers[bb as usize];

            alloc_reset(alloc);
            cl_reset(cmd, alloc, pso);
            cl_pso(cmd, pso);
            cl_rs(cmd, root_sig);
            cl_vp(cmd, 1, &vp);
            cl_sc(cmd, 1, &scissor);

            let to_rt = D3d12ResourceBarrier {
                ty: 0,
                flags: 0,
                transition: D3d12ResourceTransitionBarrier {
                    p_resource: bb_res,
                    subresource: !0u32,
                    state_before: 0, // PRESENT
                    state_after: 4,  // RENDER_TARGET
                },
            };
            cl_barrier(cmd, 1, &to_rt);

            cl_om(cmd, 1, &rtv_h, 0, null());
            cl_clear(cmd, rtv_h, &clear_blue, 0, null());
            cl_topo(cmd, 4); // TRIANGLELIST
            cl_vb(cmd, 0, 1, &vbv);
            cl_draw(cmd, vert_count as u32, 1, 0, 0);

            let to_pres = D3d12ResourceBarrier {
                ty: 0,
                flags: 0,
                transition: D3d12ResourceTransitionBarrier {
                    p_resource: bb_res,
                    subresource: !0u32,
                    state_before: 4, // RENDER_TARGET
                    state_after: 0,  // PRESENT
                },
            };
            cl_barrier(cmd, 1, &to_pres);

            cl_close(cmd);

            let lists = [cmd];
            q_exec(queue, 1, lists.as_ptr());
            sc_present(swapchain3, 0, 0);

            fence_target += 1;
            q_signal(queue, fence, fence_target);
            fence_evt_fn(fence, fence_target, evt);
            WaitForSingleObject(evt, !0u32);
            if fence_val_fn(fence) < fence_target {
                fail(b"d3d12_fail_fence_wait\n", 20);
            }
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

        print(b"d3d12_ok=1\n");
        ExitProcess(0)
    }
}
