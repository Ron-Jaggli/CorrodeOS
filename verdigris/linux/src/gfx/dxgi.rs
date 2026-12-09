//! `dxgi.dll` translation: `IDXGIFactory1..4`, `IDXGIAdapter1`, `IDXGISwapChain..3`,
//! adapter metadata (preferring live Vulkan physical device info when present),
//! and RGBA framebuffer presentation to `user::present_rgba` / Vulkan swapchains
//! for both Direct3D 11 and Direct3D 12.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::display;
use crate::gfx::com::{
    add_ref, query_iids, release, ComObj, Guid, Hresult, DXGI_ERROR_NOT_FOUND, E_INVALIDARG,
    E_NOINTERFACE, E_POINTER, IID_IDXGIADAPTER, IID_IDXGIADAPTER1, IID_IDXGIFACTORY,
    IID_IDXGIFACTORY1, IID_IDXGIFACTORY2, IID_IDXGIFACTORY3, IID_IDXGIFACTORY4,
    IID_IDXGIFACTORY5, IID_IDXGIFACTORY6, IID_IDXGISWAPCHAIN, IID_IDXGISWAPCHAIN1,
    IID_IDXGISWAPCHAIN2, IID_IDXGISWAPCHAIN3, S_OK,
};
use crate::gfx::raster::Surface2D;
use crate::gfx::vk_backend::{GpuContext, GpuSwapchain, GpuTexture2D, VK_FORMAT_R8G8B8A8_UNORM};
use crate::translate::Export;
use crate::user;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DxgiRational {
    pub numerator: u32,
    pub denominator: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DxgiModeDesc {
    pub width: u32,
    pub height: u32,
    pub refresh_rate: DxgiRational,
    pub format: u32,
    pub scanline_ordering: u32,
    pub scaling: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DxgiSampleDesc {
    pub count: u32,
    pub quality: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DxgiSwapChainDesc {
    pub buffer_desc: DxgiModeDesc,
    pub sample_desc: DxgiSampleDesc,
    pub buffer_usage: u32,
    pub buffer_count: u32,
    pub output_window: usize,
    pub windowed: i32,
    pub swap_effect: u32,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DxgiSwapChainDesc1 {
    pub width: u32,
    pub height: u32,
    pub format: u32,
    pub stereo: i32,
    pub sample_desc: DxgiSampleDesc,
    pub buffer_usage: u32,
    pub buffer_count: u32,
    pub scaling: u32,
    pub swap_effect: u32,
    pub alpha_mode: u32,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DxgiAdapterDesc {
    pub description: [u16; 128],
    pub vendor_id: u32,
    pub device_id: u32,
    pub sub_sys_id: u32,
    pub revision: u32,
    pub dedicated_video_memory: usize,
    pub dedicated_system_memory: usize,
    pub shared_system_memory: usize,
    pub adapter_luid_low: u32,
    pub adapter_luid_high: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DxgiAdapterDesc1 {
    pub description: [u16; 128],
    pub vendor_id: u32,
    pub device_id: u32,
    pub sub_sys_id: u32,
    pub revision: u32,
    pub dedicated_video_memory: usize,
    pub dedicated_system_memory: usize,
    pub shared_system_memory: usize,
    pub adapter_luid_low: u32,
    pub adapter_luid_high: i32,
    pub flags: u32,
}

// ---------------------------------------------------------------- Vtables

#[repr(C)]
pub struct IDXGIFactory1Vtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult,
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult,
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult,
    pub get_parent:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub enum_adapters: unsafe extern "win64" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult,
    pub make_window_association: unsafe extern "win64" fn(*mut c_void, usize, u32) -> Hresult,
    pub get_window_association: unsafe extern "win64" fn(*mut c_void, *mut usize) -> Hresult,
    pub create_swap_chain: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        *const DxgiSwapChainDesc,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_software_adapter:
        unsafe extern "win64" fn(*mut c_void, usize, *mut *mut c_void) -> Hresult,
    pub enum_adapters1: unsafe extern "win64" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult,
    pub is_current: unsafe extern "win64" fn(*mut c_void) -> i32,
}

#[repr(C)]
pub struct IDXGIFactory4Vtbl {
    pub base: IDXGIFactory1Vtbl,
    // IDXGIFactory2
    pub is_windowed_stereo_enabled: unsafe extern "win64" fn(*mut c_void) -> i32, // 14
    pub create_swap_chain_for_hwnd: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        usize,
        *const DxgiSwapChainDesc1,
        *const c_void,
        *mut c_void,
        *mut *mut c_void,
    ) -> Hresult, // 15
    pub create_swap_chain_for_core_window: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        *mut c_void,
        *const DxgiSwapChainDesc1,
        *mut c_void,
        *mut *mut c_void,
    ) -> Hresult, // 16
    pub get_shared_resource_adapter_luid:
        unsafe extern "win64" fn(*mut c_void, usize, *mut u64) -> Hresult, // 17
    pub register_stereo_status_window:
        unsafe extern "win64" fn(*mut c_void, usize, u32, *mut u32) -> Hresult, // 18
    pub register_stereo_status_event:
        unsafe extern "win64" fn(*mut c_void, usize, *mut u32) -> Hresult, // 19
    pub unregister_stereo_status: unsafe extern "win64" fn(*mut c_void, u32), // 20
    pub register_occlusion_status_window:
        unsafe extern "win64" fn(*mut c_void, usize, u32, *mut u32) -> Hresult, // 21
    pub register_occlusion_status_event:
        unsafe extern "win64" fn(*mut c_void, usize, *mut u32) -> Hresult, // 22
    pub unregister_occlusion_status: unsafe extern "win64" fn(*mut c_void, u32), // 23
    pub create_swap_chain_for_composition: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        *const DxgiSwapChainDesc1,
        *mut c_void,
        *mut *mut c_void,
    ) -> Hresult, // 24
    // IDXGIFactory3
    pub get_creation_flags: unsafe extern "win64" fn(*mut c_void) -> u32, // 25
    // IDXGIFactory4
    pub enum_adapter_by_luid:
        unsafe extern "win64" fn(*mut c_void, u64, *const Guid, *mut *mut c_void) -> Hresult, // 26
    pub enum_warp_adapter:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 27
}

#[repr(C)]
pub struct IDXGIAdapter1Vtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult,
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult,
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult,
    pub get_parent:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub enum_outputs: unsafe extern "win64" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult,
    pub get_desc: unsafe extern "win64" fn(*mut c_void, *mut DxgiAdapterDesc) -> Hresult,
    pub check_interface_support:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut i64) -> Hresult,
    pub get_desc1: unsafe extern "win64" fn(*mut c_void, *mut DxgiAdapterDesc1) -> Hresult,
}

#[repr(C)]
pub struct IDXGISwapChainVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult,
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult,
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult,
    pub get_parent:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub get_device:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub present: unsafe extern "win64" fn(*mut c_void, u32, u32) -> Hresult,
    pub get_buffer:
        unsafe extern "win64" fn(*mut c_void, u32, *const Guid, *mut *mut c_void) -> Hresult,
    pub set_fullscreen_state: unsafe extern "win64" fn(*mut c_void, i32, *mut c_void) -> Hresult,
    pub get_fullscreen_state:
        unsafe extern "win64" fn(*mut c_void, *mut i32, *mut *mut c_void) -> Hresult,
    pub get_desc: unsafe extern "win64" fn(*mut c_void, *mut DxgiSwapChainDesc) -> Hresult,
    pub resize_buffers: unsafe extern "win64" fn(*mut c_void, u32, u32, u32, u32, u32) -> Hresult,
    pub resize_target: unsafe extern "win64" fn(*mut c_void, *const DxgiModeDesc) -> Hresult,
    pub get_containing_output: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult,
    pub get_frame_statistics: unsafe extern "win64" fn(*mut c_void, *mut c_void) -> Hresult,
    pub get_last_present_count: unsafe extern "win64" fn(*mut c_void, *mut u32) -> Hresult,
}

#[repr(C)]
pub struct IDXGISwapChain3Vtbl {
    pub base: IDXGISwapChainVtbl,
    // IDXGISwapChain1
    pub get_desc1: unsafe extern "win64" fn(*mut c_void, *mut DxgiSwapChainDesc1) -> Hresult, // 18
    pub get_fullscreen_desc: unsafe extern "win64" fn(*mut c_void, *mut c_void) -> Hresult, // 19
    pub get_hwnd: unsafe extern "win64" fn(*mut c_void, *mut usize) -> Hresult, // 20
    pub get_core_window:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 21
    pub present1:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *const c_void) -> Hresult, // 22
    pub is_temporary_mono_supported: unsafe extern "win64" fn(*mut c_void) -> i32, // 23
    pub get_restrict_to_output: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult, // 24
    pub set_background_color: unsafe extern "win64" fn(*mut c_void, *const [f32; 4]) -> Hresult, // 25
    pub get_background_color: unsafe extern "win64" fn(*mut c_void, *mut [f32; 4]) -> Hresult, // 26
    pub set_rotation: unsafe extern "win64" fn(*mut c_void, u32) -> Hresult, // 27
    pub get_rotation: unsafe extern "win64" fn(*mut c_void, *mut u32) -> Hresult, // 28
    // IDXGISwapChain2
    pub set_source_size: unsafe extern "win64" fn(*mut c_void, u32, u32) -> Hresult, // 29
    pub get_source_size: unsafe extern "win64" fn(*mut c_void, *mut u32, *mut u32) -> Hresult, // 30
    pub set_maximum_frame_latency: unsafe extern "win64" fn(*mut c_void, u32) -> Hresult, // 31
    pub get_maximum_frame_latency: unsafe extern "win64" fn(*mut c_void, *mut u32) -> Hresult, // 32
    pub get_frame_latency_waitable_object: unsafe extern "win64" fn(*mut c_void) -> usize, // 33
    pub set_matrix_transform: unsafe extern "win64" fn(*mut c_void, *const f32) -> Hresult, // 34
    pub get_matrix_transform: unsafe extern "win64" fn(*mut c_void, *mut f32) -> Hresult, // 35
    // IDXGISwapChain3
    pub get_current_back_buffer_index: unsafe extern "win64" fn(*mut c_void) -> u32, // 36
    pub check_color_space_support:
        unsafe extern "win64" fn(*mut c_void, u32, *mut u32) -> Hresult, // 37
    pub set_color_space1: unsafe extern "win64" fn(*mut c_void, u32) -> Hresult, // 38
    pub resize_buffers1: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        u32,
        u32,
        u32,
        u32,
        *const u32,
        *const *mut c_void,
    ) -> Hresult, // 39
}

// ---------------------------------------------------------------- Common Stubs

unsafe extern "win64" fn set_private_data_ok(
    _this: *mut c_void,
    _guid: *const Guid,
    _size: u32,
    _data: *const c_void,
) -> Hresult {
    S_OK
}

unsafe extern "win64" fn set_private_data_iface_ok(
    _this: *mut c_void,
    _guid: *const Guid,
    _iface: *const c_void,
) -> Hresult {
    S_OK
}

unsafe extern "win64" fn get_private_data_not_found(
    _this: *mut c_void,
    _guid: *const Guid,
    _size: *mut u32,
    _data: *mut c_void,
) -> Hresult {
    DXGI_ERROR_NOT_FOUND
}

// ---------------------------------------------------------------- IDXGIAdapter1

pub struct AdapterData;

unsafe extern "win64" fn adapter_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    // SAFETY: valid `IDXGIAdapter1`.
    unsafe { query_iids::<IDXGIAdapter1Vtbl, AdapterData>(this, riid, ppv, &[IID_IDXGIADAPTER, IID_IDXGIADAPTER1]) }
}

unsafe extern "win64" fn adapter_get_parent(
    _this: *mut c_void,
    riid: *const Guid,
    pp_parent: *mut *mut c_void,
) -> Hresult {
    create_dxgi_factory1(riid, pp_parent)
}

unsafe extern "win64" fn adapter_enum_outputs(
    _this: *mut c_void,
    _output: u32,
    pp_output: *mut *mut c_void,
) -> Hresult {
    if !pp_output.is_null() {
        // SAFETY: caller out ptr.
        unsafe { pp_output.write_unaligned(std::ptr::null_mut()) };
    }
    DXGI_ERROR_NOT_FOUND
}

fn fill_adapter_desc1() -> DxgiAdapterDesc1 {
    let info = crate::gfx::vulkan::query_adapter_info();
    let (name, vendor_id, device_id, vram) = match info {
        Some(a) => (a.name, a.vendor_id, a.device_id, a.dedicated_vram),
        None => (
            "Verdigris Direct3D Software Adapter".to_string(),
            0x1414,
            0x008C,
            1024 * 1024 * 1024,
        ),
    };
    let mut description = [0u16; 128];
    for (i, ch) in name.encode_utf16().take(127).enumerate() {
        description[i] = ch;
    }
    DxgiAdapterDesc1 {
        description,
        vendor_id,
        device_id,
        sub_sys_id: 0,
        revision: 1,
        dedicated_video_memory: vram,
        dedicated_system_memory: 0,
        shared_system_memory: 1024 * 1024 * 1024,
        adapter_luid_low: 1,
        adapter_luid_high: 0,
        flags: 0,
    }
}

unsafe extern "win64" fn adapter_get_desc1(
    _this: *mut c_void,
    desc: *mut DxgiAdapterDesc1,
) -> Hresult {
    if desc.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: caller writable pointer.
    unsafe { desc.write_unaligned(fill_adapter_desc1()) };
    S_OK
}

unsafe extern "win64" fn adapter_get_desc(
    _this: *mut c_void,
    desc: *mut DxgiAdapterDesc,
) -> Hresult {
    if desc.is_null() {
        return E_INVALIDARG;
    }
    let d1 = fill_adapter_desc1();
    let d0 = DxgiAdapterDesc {
        description: d1.description,
        vendor_id: d1.vendor_id,
        device_id: d1.device_id,
        sub_sys_id: d1.sub_sys_id,
        revision: d1.revision,
        dedicated_video_memory: d1.dedicated_video_memory,
        dedicated_system_memory: d1.dedicated_system_memory,
        shared_system_memory: d1.shared_system_memory,
        adapter_luid_low: d1.adapter_luid_low,
        adapter_luid_high: d1.adapter_luid_high,
    };
    // SAFETY: caller writable pointer.
    unsafe { desc.write_unaligned(d0) };
    S_OK
}

unsafe extern "win64" fn adapter_check_iface(
    _this: *mut c_void,
    _guid: *const Guid,
    umd_version: *mut i64,
) -> Hresult {
    if !umd_version.is_null() {
        // SAFETY: writable pointer.
        unsafe { umd_version.write_unaligned(0x000A_0000_0000_0001) };
    }
    S_OK
}

static IDXGI_ADAPTER1_VTBL: IDXGIAdapter1Vtbl = IDXGIAdapter1Vtbl {
    query_interface: adapter_qi,
    add_ref: add_ref::<IDXGIAdapter1Vtbl, AdapterData>,
    release: release::<IDXGIAdapter1Vtbl, AdapterData>,
    set_private_data: set_private_data_ok,
    set_private_data_interface: set_private_data_iface_ok,
    get_private_data: get_private_data_not_found,
    get_parent: adapter_get_parent,
    enum_outputs: adapter_enum_outputs,
    get_desc: adapter_get_desc,
    check_interface_support: adapter_check_iface,
    get_desc1: adapter_get_desc1,
};

// ---------------------------------------------------------------- IDXGISwapChain3

pub struct SwapChainShared {
    pub device: usize,
    pub is_d3d12: bool,
    pub desc: Mutex<DxgiSwapChainDesc>,
    pub desc1: Mutex<DxgiSwapChainDesc1>,
    pub surfaces: Mutex<Vec<Arc<Mutex<Surface2D>>>>,
    pub gpu_textures: Mutex<Vec<Option<Arc<GpuTexture2D>>>>,
    pub gpu_swapchain: Mutex<Option<GpuSwapchain>>,
    pub present_count: AtomicU32,
    pub current_index: AtomicU32,
    pub buffer_count: AtomicU32,
}

pub struct SwapChainData {
    pub shared: Arc<SwapChainShared>,
}

type SwapChainCom = ComObj<IDXGISwapChain3Vtbl, SwapChainData>;

unsafe extern "win64" fn swap_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    // SAFETY: valid `IDXGISwapChain3`.
    unsafe {
        query_iids::<IDXGISwapChain3Vtbl, SwapChainData>(
            this,
            riid,
            ppv,
            &[
                IID_IDXGISWAPCHAIN,
                IID_IDXGISWAPCHAIN1,
                IID_IDXGISWAPCHAIN2,
                IID_IDXGISWAPCHAIN3,
            ],
        )
    }
}

unsafe extern "win64" fn swap_get_parent(
    _this: *mut c_void,
    riid: *const Guid,
    pp_parent: *mut *mut c_void,
) -> Hresult {
    create_dxgi_factory1(riid, pp_parent)
}

unsafe extern "win64" fn swap_get_device(
    this: *mut c_void,
    riid: *const Guid,
    pp_device: *mut *mut c_void,
) -> Hresult {
    if pp_device.is_null() {
        return E_POINTER;
    }
    if this.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: valid `SwapChainCom`.
    let sc = unsafe { &*(this as *const SwapChainCom) };
    let dev = sc.data.shared.device as *mut c_void;
    if dev.is_null() {
        return E_NOINTERFACE;
    }
    if sc.data.shared.is_d3d12 {
        // SAFETY: `dev` is a validated `ID3D12CommandQueue` COM object; slot 7 is `GetDevice`.
        let vtbl = unsafe { *(dev as *const *const usize) };
        let get_dev: unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult =
            unsafe { std::mem::transmute(*vtbl.add(7)) };
        return unsafe { get_dev(dev, riid, pp_device) };
    }
    crate::gfx::d3d11::query_device_interface(dev, riid, pp_device)
}

unsafe extern "win64" fn swap_present(
    this: *mut c_void,
    sync_interval: u32,
    _flags: u32,
) -> Hresult {
    if this.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: valid `SwapChainCom`.
    let sc = unsafe { &*(this as *const SwapChainCom) };
    let hwnd = sc.data.shared.desc.lock().unwrap().output_window;
    let count = sc.data.shared.buffer_count.load(Ordering::Relaxed).max(1);
    let idx = if sc.data.shared.is_d3d12 {
        sc.data.shared.current_index.load(Ordering::Relaxed) % count
    } else {
        0
    };
    let gtex = sc
        .data
        .shared
        .gpu_textures
        .lock()
        .unwrap()
        .get(idx as usize)
        .and_then(|o| o.clone());
    let surf_arc = sc
        .data
        .shared
        .surfaces
        .lock()
        .unwrap()
        .get(idx as usize)
        .cloned();
    if let (Some(gpu), Some(gt)) = (GpuContext::get(), gtex) {
        if hwnd != 0 && !display::is_headless() {
            let mut gsc_opt = sc.data.shared.gpu_swapchain.lock().unwrap();
            if gsc_opt.is_none() {
                *gsc_opt = GpuSwapchain::new(&gpu, hwnd, gt.width, gt.height, sync_interval > 0);
            }
            if let Some(ref mut gsc) = *gsc_opt {
                gsc.present(&gt, sync_interval);
                sc.data.shared.present_count.fetch_add(1, Ordering::Relaxed);
                if sc.data.shared.is_d3d12 {
                    sc.data.shared.current_index.store((idx + 1) % count, Ordering::Relaxed);
                }
                return S_OK;
            }
        }
        gpu.flush();
        if display::should_capture_screenshot_now() || hwnd == 0 {
            let rgba = gpu.readback_rgba(&gt);
            let (mut w, mut h) = (gt.width, gt.height);
            if let Some(ref sa) = surf_arc {
                let mut surf = sa.lock().unwrap();
                let n = surf.rgba.len().min(rgba.len());
                surf.rgba[..n].copy_from_slice(&rgba[..n]);
                w = surf.width;
                h = surf.height;
            }
            sc.data.shared.present_count.fetch_add(1, Ordering::Relaxed);
            if sc.data.shared.is_d3d12 {
                sc.data.shared.current_index.store((idx + 1) % count, Ordering::Relaxed);
            }
            user::present_rgba(hwnd, w, h, &rgba);
            return S_OK;
        }
        sc.data.shared.present_count.fetch_add(1, Ordering::Relaxed);
        if sc.data.shared.is_d3d12 {
            sc.data.shared.current_index.store((idx + 1) % count, Ordering::Relaxed);
        }
        display::notify_frame_presented();
        return S_OK;
    }

    if let Some(sa) = surf_arc {
        let (w, h, rgba) = {
            let surf = sa.lock().unwrap();
            (surf.width, surf.height, surf.rgba.clone())
        };
        sc.data.shared.present_count.fetch_add(1, Ordering::Relaxed);
        if sc.data.shared.is_d3d12 {
            sc.data.shared.current_index.store((idx + 1) % count, Ordering::Relaxed);
        }
        user::present_rgba(hwnd, w, h, &rgba);
    }
    S_OK
}

unsafe extern "win64" fn swap_present1(
    this: *mut c_void,
    sync_interval: u32,
    flags: u32,
    _present_params: *const c_void,
) -> Hresult {
    unsafe { swap_present(this, sync_interval, flags) }
}

unsafe extern "win64" fn swap_get_buffer(
    this: *mut c_void,
    buffer: u32,
    _riid: *const Guid,
    pp_surface: *mut *mut c_void,
) -> Hresult {
    if pp_surface.is_null() {
        return E_POINTER;
    }
    // SAFETY: caller out pointer.
    unsafe { pp_surface.write_unaligned(std::ptr::null_mut()) };
    if this.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: valid `SwapChainCom`.
    let sc = unsafe { &*(this as *const SwapChainCom) };
    let count = sc.data.shared.buffer_count.load(Ordering::Relaxed).max(1);
    if buffer >= count {
        return E_INVALIDARG;
    }
    let desc = *sc.data.shared.desc.lock().unwrap();
    let Some(surf_arc) = sc.data.shared.surfaces.lock().unwrap().get(buffer as usize).cloned() else {
        return E_INVALIDARG;
    };
    let gtex = sc
        .data
        .shared
        .gpu_textures
        .lock()
        .unwrap()
        .get(buffer as usize)
        .and_then(|o| o.clone());
    let (w, h) = {
        let s = surf_arc.lock().unwrap();
        (s.width, s.height)
    };
    let sync_cpu = desc.output_window == 0 && !display::is_headless();
    let obj = if sc.data.shared.is_d3d12 {
        crate::gfx::d3d12::wrap_swapchain_backbuffer(
            sc.data.shared.device as *mut c_void,
            w,
            h,
            desc.buffer_desc.format,
            surf_arc,
            gtex,
            sync_cpu,
        )
    } else {
        crate::gfx::d3d11::wrap_swapchain_backbuffer(
            sc.data.shared.device as *mut c_void,
            w,
            h,
            desc.buffer_desc.format,
            surf_arc,
            gtex,
            sync_cpu,
        )
    };
    // SAFETY: caller out pointer.
    unsafe { pp_surface.write_unaligned(obj) };
    S_OK
}

unsafe extern "win64" fn swap_set_fs(
    _this: *mut c_void,
    _fs: i32,
    _target: *mut c_void,
) -> Hresult {
    S_OK
}

unsafe extern "win64" fn swap_get_fs(
    _this: *mut c_void,
    fs: *mut i32,
    target: *mut *mut c_void,
) -> Hresult {
    if !fs.is_null() {
        // SAFETY: writable pointer.
        unsafe { fs.write_unaligned(0) };
    }
    if !target.is_null() {
        // SAFETY: writable pointer.
        unsafe { target.write_unaligned(std::ptr::null_mut()) };
    }
    S_OK
}

unsafe extern "win64" fn swap_get_desc(
    this: *mut c_void,
    out: *mut DxgiSwapChainDesc,
) -> Hresult {
    if out.is_null() || this.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: valid `SwapChainCom`.
    let sc = unsafe { &*(this as *const SwapChainCom) };
    let desc = *sc.data.shared.desc.lock().unwrap();
    // SAFETY: writable pointer.
    unsafe { out.write_unaligned(desc) };
    S_OK
}

unsafe extern "win64" fn swap_get_desc1(
    this: *mut c_void,
    out: *mut DxgiSwapChainDesc1,
) -> Hresult {
    if out.is_null() || this.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: valid `SwapChainCom`.
    let sc = unsafe { &*(this as *const SwapChainCom) };
    let desc1 = *sc.data.shared.desc1.lock().unwrap();
    // SAFETY: writable pointer.
    unsafe { out.write_unaligned(desc1) };
    S_OK
}

unsafe extern "win64" fn swap_get_hwnd(this: *mut c_void, out: *mut usize) -> Hresult {
    if out.is_null() || this.is_null() {
        return E_INVALIDARG;
    }
    let sc = unsafe { &*(this as *const SwapChainCom) };
    let hwnd = sc.data.shared.desc.lock().unwrap().output_window;
    unsafe { out.write_unaligned(hwnd) };
    S_OK
}

unsafe extern "win64" fn swap_resize_buffers(
    this: *mut c_void,
    buffer_count: u32,
    width: u32,
    height: u32,
    new_format: u32,
    _flags: u32,
) -> Hresult {
    if this.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: valid `SwapChainCom`.
    let sc = unsafe { &*(this as *const SwapChainCom) };
    let hwnd = sc.data.shared.desc.lock().unwrap().output_window;
    let (ww, hh) = if width == 0 || height == 0 {
        user::window_size(hwnd).unwrap_or((640, 480))
    } else {
        (width, height)
    };
    let w = ww.max(1);
    let h = hh.max(1);
    let nbuf = if buffer_count > 0 {
        buffer_count.min(8)
    } else {
        sc.data.shared.buffer_count.load(Ordering::Relaxed).max(1)
    };
    sc.data.shared.buffer_count.store(nbuf, Ordering::Relaxed);
    sc.data.shared.current_index.store(0, Ordering::Relaxed);
    {
        let mut d = sc.data.shared.desc.lock().unwrap();
        d.buffer_desc.width = w;
        d.buffer_desc.height = h;
        d.buffer_count = nbuf;
        if new_format != 0 {
            d.buffer_desc.format = new_format;
        }
    }
    {
        let mut d1 = sc.data.shared.desc1.lock().unwrap();
        d1.width = w;
        d1.height = h;
        d1.buffer_count = nbuf;
        if new_format != 0 {
            d1.format = new_format;
        }
    }
    let mut new_surfs = Vec::with_capacity(nbuf as usize);
    let mut new_gtex = Vec::with_capacity(nbuf as usize);
    let gc = GpuContext::get();
    for _ in 0..nbuf {
        new_surfs.push(Arc::new(Mutex::new(Surface2D::new(w, h))));
        new_gtex.push(
            gc.as_ref()
                .and_then(|ctx| ctx.create_texture_2d(w, h, VK_FORMAT_R8G8B8A8_UNORM, false)),
        );
    }
    *sc.data.shared.surfaces.lock().unwrap() = new_surfs;
    *sc.data.shared.gpu_textures.lock().unwrap() = new_gtex;
    if let Some(ref mut gsc) = *sc.data.shared.gpu_swapchain.lock().unwrap() {
        gsc.mark_resized(w, h);
    }
    S_OK
}

unsafe extern "win64" fn swap_resize_buffers1(
    this: *mut c_void,
    buffer_count: u32,
    width: u32,
    height: u32,
    format: u32,
    flags: u32,
    _creation_node_mask: *const u32,
    _present_queue: *const *mut c_void,
) -> Hresult {
    unsafe { swap_resize_buffers(this, buffer_count, width, height, format, flags) }
}

unsafe extern "win64" fn swap_resize_target(
    _this: *mut c_void,
    _target_params: *const DxgiModeDesc,
) -> Hresult {
    S_OK
}

unsafe extern "win64" fn swap_get_containing_output(
    _this: *mut c_void,
    pp_output: *mut *mut c_void,
) -> Hresult {
    if !pp_output.is_null() {
        // SAFETY: writable pointer.
        unsafe { pp_output.write_unaligned(std::ptr::null_mut()) };
    }
    DXGI_ERROR_NOT_FOUND
}

unsafe extern "win64" fn swap_get_frame_stats(_this: *mut c_void, _stats: *mut c_void) -> Hresult {
    S_OK
}

unsafe extern "win64" fn swap_get_last_present_count(
    this: *mut c_void,
    count: *mut u32,
) -> Hresult {
    if count.is_null() || this.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: valid `SwapChainCom`.
    let sc = unsafe { &*(this as *const SwapChainCom) };
    let val = sc.data.shared.present_count.load(Ordering::Relaxed);
    // SAFETY: writable pointer.
    unsafe { count.write_unaligned(val) };
    S_OK
}

unsafe extern "win64" fn swap_get_current_back_buffer_index(this: *mut c_void) -> u32 {
    if this.is_null() {
        return 0;
    }
    let sc = unsafe { &*(this as *const SwapChainCom) };
    let count = sc.data.shared.buffer_count.load(Ordering::Relaxed).max(1);
    sc.data.shared.current_index.load(Ordering::Relaxed) % count
}

unsafe extern "win64" fn swap_noop_ptr(_t: *mut c_void, _p: *mut c_void) -> Hresult {
    S_OK
}
unsafe extern "win64" fn swap_noop_cptr(_t: *mut c_void, _p: *const [f32; 4]) -> Hresult {
    S_OK
}
unsafe extern "win64" fn swap_noop_mptr(_t: *mut c_void, _p: *mut [f32; 4]) -> Hresult {
    S_OK
}
unsafe extern "win64" fn swap_noop_f(_t: *mut c_void, _p: *const f32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn swap_noop_mf(_t: *mut c_void, _p: *mut f32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn swap_noop_qi(
    _t: *mut c_void,
    _r: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    if !ppv.is_null() {
        unsafe { ppv.write_unaligned(std::ptr::null_mut()) };
    }
    E_NOINTERFACE
}
unsafe extern "win64" fn swap_temp_mono(_t: *mut c_void) -> i32 {
    0
}
unsafe extern "win64" fn swap_noop_u(_t: *mut c_void, _u: u32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn swap_noop_mu(_t: *mut c_void, out: *mut u32) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(1) };
    }
    S_OK
}
unsafe extern "win64" fn swap_noop_2u(_t: *mut c_void, _a: u32, _b: u32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn swap_get_src_sz(
    this: *mut c_void,
    w: *mut u32,
    h: *mut u32,
) -> Hresult {
    if !this.is_null() {
        let sc = unsafe { &*(this as *const SwapChainCom) };
        let d = *sc.data.shared.desc.lock().unwrap();
        if !w.is_null() {
            unsafe { w.write_unaligned(d.buffer_desc.width) };
        }
        if !h.is_null() {
            unsafe { h.write_unaligned(d.buffer_desc.height) };
        }
    }
    S_OK
}
unsafe extern "win64" fn swap_waitable(_t: *mut c_void) -> usize {
    0
}
unsafe extern "win64" fn swap_check_cs(_t: *mut c_void, _cs: u32, out: *mut u32) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(0x3) };
    }
    S_OK
}

static IDXGI_SWAPCHAIN3_VTBL: IDXGISwapChain3Vtbl = IDXGISwapChain3Vtbl {
    base: IDXGISwapChainVtbl {
        query_interface: swap_qi,
        add_ref: add_ref::<IDXGISwapChain3Vtbl, SwapChainData>,
        release: release::<IDXGISwapChain3Vtbl, SwapChainData>,
        set_private_data: set_private_data_ok,
        set_private_data_interface: set_private_data_iface_ok,
        get_private_data: get_private_data_not_found,
        get_parent: swap_get_parent,
        get_device: swap_get_device,
        present: swap_present,
        get_buffer: swap_get_buffer,
        set_fullscreen_state: swap_set_fs,
        get_fullscreen_state: swap_get_fs,
        get_desc: swap_get_desc,
        resize_buffers: swap_resize_buffers,
        resize_target: swap_resize_target,
        get_containing_output: swap_get_containing_output,
        get_frame_statistics: swap_get_frame_stats,
        get_last_present_count: swap_get_last_present_count,
    },
    get_desc1: swap_get_desc1,
    get_fullscreen_desc: swap_noop_ptr,
    get_hwnd: swap_get_hwnd,
    get_core_window: swap_noop_qi,
    present1: swap_present1,
    is_temporary_mono_supported: swap_temp_mono,
    get_restrict_to_output: swap_get_containing_output,
    set_background_color: swap_noop_cptr,
    get_background_color: swap_noop_mptr,
    set_rotation: swap_noop_u,
    get_rotation: swap_noop_mu,
    set_source_size: swap_noop_2u,
    get_source_size: swap_get_src_sz,
    set_maximum_frame_latency: swap_noop_u,
    get_maximum_frame_latency: swap_noop_mu,
    get_frame_latency_waitable_object: swap_waitable,
    set_matrix_transform: swap_noop_f,
    get_matrix_transform: swap_noop_mf,
    get_current_back_buffer_index: swap_get_current_back_buffer_index,
    check_color_space_support: swap_check_cs,
    set_color_space1: swap_noop_u,
    resize_buffers1: swap_resize_buffers1,
};

pub fn create_swap_chain_for_device(
    device: *mut c_void,
    desc: &DxgiSwapChainDesc,
) -> *mut c_void {
    let mut fixed = *desc;
    if fixed.buffer_desc.width == 0 || fixed.buffer_desc.height == 0 {
        let (w, h) = user::window_size(fixed.output_window).unwrap_or((640, 480));
        if fixed.buffer_desc.width == 0 {
            fixed.buffer_desc.width = w;
        }
        if fixed.buffer_desc.height == 0 {
            fixed.buffer_desc.height = h;
        }
    }
    let w = fixed.buffer_desc.width.max(1);
    let h = fixed.buffer_desc.height.max(1);
    let nbuf = fixed.buffer_count.clamp(1, 8);
    fixed.buffer_count = nbuf;
    let is_d3d12 = crate::gfx::d3d12::is_command_queue(device);
    let gc = GpuContext::get();
    let mut surfaces = Vec::with_capacity(nbuf as usize);
    let mut gpu_textures = Vec::with_capacity(nbuf as usize);
    for _ in 0..nbuf {
        surfaces.push(Arc::new(Mutex::new(Surface2D::new(w, h))));
        gpu_textures.push(
            gc.as_ref()
                .and_then(|ctx| ctx.create_texture_2d(w, h, VK_FORMAT_R8G8B8A8_UNORM, false)),
        );
    }
    let desc1 = DxgiSwapChainDesc1 {
        width: w,
        height: h,
        format: fixed.buffer_desc.format,
        stereo: 0,
        sample_desc: fixed.sample_desc,
        buffer_usage: fixed.buffer_usage,
        buffer_count: nbuf,
        scaling: 0,
        swap_effect: fixed.swap_effect,
        alpha_mode: 0,
        flags: fixed.flags,
    };
    let shared = Arc::new(SwapChainShared {
        device: device as usize,
        is_d3d12,
        desc: Mutex::new(fixed),
        desc1: Mutex::new(desc1),
        surfaces: Mutex::new(surfaces),
        gpu_textures: Mutex::new(gpu_textures),
        gpu_swapchain: Mutex::new(None),
        present_count: AtomicU32::new(0),
        current_index: AtomicU32::new(0),
        buffer_count: AtomicU32::new(nbuf),
    });
    ComObj::into_raw(&IDXGI_SWAPCHAIN3_VTBL, SwapChainData { shared })
}

// ---------------------------------------------------------------- IDXGIFactory4

pub struct FactoryData {
    pub assoc_hwnd: Mutex<usize>,
    pub creation_flags: u32,
}

type FactoryCom = ComObj<IDXGIFactory4Vtbl, FactoryData>;

unsafe extern "win64" fn factory_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    // SAFETY: valid `IDXGIFactory4`.
    unsafe {
        query_iids::<IDXGIFactory4Vtbl, FactoryData>(
            this,
            riid,
            ppv,
            &[
                IID_IDXGIFACTORY,
                IID_IDXGIFACTORY1,
                IID_IDXGIFACTORY2,
                IID_IDXGIFACTORY3,
                IID_IDXGIFACTORY4,
                IID_IDXGIFACTORY5,
                IID_IDXGIFACTORY6,
            ],
        )
    }
}

unsafe extern "win64" fn factory_get_parent(
    _this: *mut c_void,
    _riid: *const Guid,
    pp_parent: *mut *mut c_void,
) -> Hresult {
    if !pp_parent.is_null() {
        // SAFETY: writable pointer.
        unsafe { pp_parent.write_unaligned(std::ptr::null_mut()) };
    }
    E_NOINTERFACE
}

unsafe extern "win64" fn factory_enum_adapters(
    _this: *mut c_void,
    adapter: u32,
    pp_adapter: *mut *mut c_void,
) -> Hresult {
    if pp_adapter.is_null() {
        return E_INVALIDARG;
    }
    if adapter != 0 {
        // SAFETY: writable pointer.
        unsafe { pp_adapter.write_unaligned(std::ptr::null_mut()) };
        return DXGI_ERROR_NOT_FOUND;
    }
    let obj = ComObj::into_raw(&IDXGI_ADAPTER1_VTBL, AdapterData);
    // SAFETY: writable pointer.
    unsafe { pp_adapter.write_unaligned(obj) };
    S_OK
}

unsafe extern "win64" fn factory_make_assoc(
    this: *mut c_void,
    hwnd: usize,
    _flags: u32,
) -> Hresult {
    if !this.is_null() {
        // SAFETY: valid `FactoryCom`.
        let f = unsafe { &*(this as *const FactoryCom) };
        *f.data.assoc_hwnd.lock().unwrap() = hwnd;
    }
    S_OK
}

unsafe extern "win64" fn factory_get_assoc(this: *mut c_void, hwnd: *mut usize) -> Hresult {
    if hwnd.is_null() || this.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: valid `FactoryCom`.
    let f = unsafe { &*(this as *const FactoryCom) };
    let val = *f.data.assoc_hwnd.lock().unwrap();
    // SAFETY: writable pointer.
    unsafe { hwnd.write_unaligned(val) };
    S_OK
}

unsafe extern "win64" fn factory_create_swap_chain(
    _this: *mut c_void,
    device: *mut c_void,
    desc: *const DxgiSwapChainDesc,
    pp_swap_chain: *mut *mut c_void,
) -> Hresult {
    if pp_swap_chain.is_null() || desc.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: caller readable pointer.
    let d = unsafe { desc.read_unaligned() };
    let sc = create_swap_chain_for_device(device, &d);
    // SAFETY: caller out pointer.
    unsafe { pp_swap_chain.write_unaligned(sc) };
    S_OK
}

unsafe extern "win64" fn factory_create_swap_chain_for_hwnd(
    _this: *mut c_void,
    device: *mut c_void,
    hwnd: usize,
    desc1: *const DxgiSwapChainDesc1,
    _fs_desc: *const c_void,
    _restrict_output: *mut c_void,
    pp_swap_chain: *mut *mut c_void,
) -> Hresult {
    if pp_swap_chain.is_null() || desc1.is_null() {
        return E_INVALIDARG;
    }
    let d1 = unsafe { desc1.read_unaligned() };
    let d = DxgiSwapChainDesc {
        buffer_desc: DxgiModeDesc {
            width: d1.width,
            height: d1.height,
            refresh_rate: DxgiRational {
                numerator: 60,
                denominator: 1,
            },
            format: if d1.format != 0 { d1.format } else { 28 },
            scanline_ordering: 0,
            scaling: d1.scaling,
        },
        sample_desc: d1.sample_desc,
        buffer_usage: d1.buffer_usage,
        buffer_count: d1.buffer_count.clamp(1, 8),
        output_window: hwnd,
        windowed: 1,
        swap_effect: d1.swap_effect,
        flags: d1.flags,
    };
    let sc = create_swap_chain_for_device(device, &d);
    unsafe { pp_swap_chain.write_unaligned(sc) };
    S_OK
}

unsafe extern "win64" fn factory_create_swap_chain_for_window(
    this: *mut c_void,
    device: *mut c_void,
    window: *mut c_void,
    desc1: *const DxgiSwapChainDesc1,
    restrict_output: *mut c_void,
    pp_swap_chain: *mut *mut c_void,
) -> Hresult {
    unsafe {
        factory_create_swap_chain_for_hwnd(
            this,
            device,
            window as usize,
            desc1,
            std::ptr::null(),
            restrict_output,
            pp_swap_chain,
        )
    }
}

unsafe extern "win64" fn factory_create_swap_chain_for_comp(
    this: *mut c_void,
    device: *mut c_void,
    desc1: *const DxgiSwapChainDesc1,
    restrict_output: *mut c_void,
    pp_swap_chain: *mut *mut c_void,
) -> Hresult {
    unsafe {
        factory_create_swap_chain_for_hwnd(
            this,
            device,
            0,
            desc1,
            std::ptr::null(),
            restrict_output,
            pp_swap_chain,
        )
    }
}

unsafe extern "win64" fn factory_create_sw_adapter(
    _this: *mut c_void,
    _module: usize,
    pp_adapter: *mut *mut c_void,
) -> Hresult {
    factory_enum_adapters(_this, 0, pp_adapter)
}

unsafe extern "win64" fn factory_is_current(_this: *mut c_void) -> i32 {
    1
}
unsafe extern "win64" fn factory_stereo_enabled(_this: *mut c_void) -> i32 {
    0
}
unsafe extern "win64" fn factory_shared_luid(
    _t: *mut c_void,
    _h: usize,
    luid: *mut u64,
) -> Hresult {
    if !luid.is_null() {
        unsafe { luid.write_unaligned(1) };
    }
    S_OK
}
unsafe extern "win64" fn factory_reg_status(
    _t: *mut c_void,
    _hwnd: usize,
    _arg: u32,
    cookie: *mut u32,
) -> Hresult {
    if !cookie.is_null() {
        unsafe { cookie.write_unaligned(1) };
    }
    S_OK
}
unsafe extern "win64" fn factory_reg_status_evt(
    _t: *mut c_void,
    _evt: usize,
    cookie: *mut u32,
) -> Hresult {
    if !cookie.is_null() {
        unsafe { cookie.write_unaligned(1) };
    }
    S_OK
}
unsafe extern "win64" fn factory_unreg_status(_t: *mut c_void, _cookie: u32) {}
unsafe extern "win64" fn factory_creation_flags(this: *mut c_void) -> u32 {
    if this.is_null() {
        return 0;
    }
    unsafe { (*(this as *const FactoryCom)).data.creation_flags }
}
unsafe extern "win64" fn factory_enum_by_luid(
    this: *mut c_void,
    _luid: u64,
    _riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { factory_enum_adapters(this, 0, ppv) }
}
unsafe extern "win64" fn factory_enum_warp(
    this: *mut c_void,
    _riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { factory_enum_adapters(this, 0, ppv) }
}

static IDXGI_FACTORY4_VTBL: IDXGIFactory4Vtbl = IDXGIFactory4Vtbl {
    base: IDXGIFactory1Vtbl {
        query_interface: factory_qi,
        add_ref: add_ref::<IDXGIFactory4Vtbl, FactoryData>,
        release: release::<IDXGIFactory4Vtbl, FactoryData>,
        set_private_data: set_private_data_ok,
        set_private_data_interface: set_private_data_iface_ok,
        get_private_data: get_private_data_not_found,
        get_parent: factory_get_parent,
        enum_adapters: factory_enum_adapters,
        make_window_association: factory_make_assoc,
        get_window_association: factory_get_assoc,
        create_swap_chain: factory_create_swap_chain,
        create_software_adapter: factory_create_sw_adapter,
        enum_adapters1: factory_enum_adapters,
        is_current: factory_is_current,
    },
    is_windowed_stereo_enabled: factory_stereo_enabled,
    create_swap_chain_for_hwnd: factory_create_swap_chain_for_hwnd,
    create_swap_chain_for_core_window: factory_create_swap_chain_for_window,
    get_shared_resource_adapter_luid: factory_shared_luid,
    register_stereo_status_window: factory_reg_status,
    register_stereo_status_event: factory_reg_status_evt,
    unregister_stereo_status: factory_unreg_status,
    register_occlusion_status_window: factory_reg_status,
    register_occlusion_status_event: factory_reg_status_evt,
    unregister_occlusion_status: factory_unreg_status,
    create_swap_chain_for_composition: factory_create_swap_chain_for_comp,
    get_creation_flags: factory_creation_flags,
    enum_adapter_by_luid: factory_enum_by_luid,
    enum_warp_adapter: factory_enum_warp,
};

#[allow(non_snake_case)]
pub extern "win64" fn create_dxgi_factory(
    riid: *const Guid,
    pp_factory: *mut *mut c_void,
) -> Hresult {
    create_dxgi_factory2(0, riid, pp_factory)
}

#[allow(non_snake_case)]
pub extern "win64" fn create_dxgi_factory1(
    riid: *const Guid,
    pp_factory: *mut *mut c_void,
) -> Hresult {
    create_dxgi_factory2(0, riid, pp_factory)
}

#[allow(non_snake_case)]
pub extern "win64" fn create_dxgi_factory2(
    flags: u32,
    riid: *const Guid,
    pp_factory: *mut *mut c_void,
) -> Hresult {
    if pp_factory.is_null() {
        return E_POINTER;
    }
    // SAFETY: out pointer.
    unsafe { pp_factory.write_unaligned(std::ptr::null_mut()) };
    let obj = ComObj::into_raw(
        &IDXGI_FACTORY4_VTBL,
        FactoryData {
            assoc_hwnd: Mutex::new(0),
            creation_flags: flags,
        },
    );
    if !riid.is_null() {
        // SAFETY: valid COM object just created.
        let hr = unsafe { factory_qi(obj, riid, pp_factory) };
        // SAFETY: release creation ref so caller owns exactly 1 ref.
        unsafe { release::<IDXGIFactory4Vtbl, FactoryData>(obj) };
        hr
    } else {
        // SAFETY: out pointer.
        unsafe { pp_factory.write_unaligned(obj) };
        S_OK
    }
}

pub fn exports() -> Vec<Export> {
    vec![
        Export::named("dxgi.dll", "CreateDXGIFactory", create_dxgi_factory as *const () as usize),
        Export::named("dxgi.dll", "CreateDXGIFactory1", create_dxgi_factory1 as *const () as usize),
        Export::named("dxgi.dll", "CreateDXGIFactory2", create_dxgi_factory2 as *const () as usize),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vtable_slot_counts_and_structs_match_win64() {
        assert_eq!(std::mem::size_of::<IDXGIFactory1Vtbl>(), 14 * std::mem::size_of::<usize>());
        assert_eq!(std::mem::size_of::<IDXGIFactory4Vtbl>(), 28 * std::mem::size_of::<usize>());
        assert_eq!(std::mem::size_of::<IDXGIAdapter1Vtbl>(), 11 * std::mem::size_of::<usize>());
        assert_eq!(std::mem::size_of::<IDXGISwapChainVtbl>(), 18 * std::mem::size_of::<usize>());
        assert_eq!(std::mem::size_of::<IDXGISwapChain3Vtbl>(), 40 * std::mem::size_of::<usize>());
        assert_eq!(std::mem::size_of::<DxgiSwapChainDesc>(), 72);
        assert_eq!(std::mem::size_of::<DxgiSwapChainDesc1>(), 48);
        assert_eq!(std::mem::size_of::<DxgiAdapterDesc1>(), 312);
    }
}
