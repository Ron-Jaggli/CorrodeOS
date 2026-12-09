//! `d3d9.dll` translation: `IDirect3D9`, `IDirect3DDevice9`, buffers,
//! textures, surfaces, fixed-function transform/lighting/raster pipeline, FVF +
//! vertex declarations, and framebuffer presentation via `user::present_rgba`.

use std::ffi::c_void;
use std::sync::{Arc, Mutex, OnceLock};

use crate::display;
use crate::gfx::com::{
    add_ref, query_iids, release, ComObj, Guid, Hresult, D3DERR_INVALIDCALL, D3DERR_NOTFOUND,
    E_POINTER, IID_IDIRECT3D9, IID_IDIRECT3DDEVICE9, S_OK,
};
use crate::gfx::raster::{
    draw_primitives, AddressMode, BlendFactor, CmpFunc, CullMode, DepthSurface, FillMode,
    FilterMode, Mat4, PipelineState, SamplerDesc, Surface2D, Topology, Vec4, Viewport, VsOutput,
    MAX_VARYINGS,
};
use crate::gfx::spirv;
use crate::gfx::vk_backend::{
    self, GpuBlendState, GpuBuffer, GpuBufferSource, GpuContext, GpuDepthState, GpuDrawCmd,
    GpuRasterState, GpuSwapchain, GpuTexture2D, GpuVertexAttr, GpuVertexBufferBind,
    VK_FORMAT_B8G8R8A8_UNORM, VK_FORMAT_D32_SFLOAT, VK_FORMAT_R32G32B32A32_SFLOAT,
    VK_FORMAT_R32G32B32_SFLOAT, VK_FORMAT_R32G32_SFLOAT, VK_FORMAT_R32_SFLOAT,
    VK_FORMAT_R8G8B8A8_UNORM,
};
use crate::translate::Export;
use crate::user;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3dPresentParameters {
    pub back_buffer_width: u32,
    pub back_buffer_height: u32,
    pub back_buffer_format: u32,
    pub back_buffer_count: u32,
    pub multi_sample_type: u32,
    pub multi_sample_quality: u32,
    pub swap_effect: u32,
    pub device_window: usize,
    pub windowed: i32,
    pub enable_auto_depth_stencil: i32,
    pub auto_depth_stencil_format: u32,
    pub flags: u32,
    pub full_screen_refresh_rate_in_hz: u32,
    pub presentation_interval: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3dViewport9 {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub min_z: f32,
    pub max_z: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3dDisplayMode {
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub format: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3dVertexElement9 {
    pub stream: u16,
    pub offset: u16,
    pub ty: u8,
    pub method: u8,
    pub usage: u8,
    pub usage_index: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3dLockedRect {
    pub pitch: i32,
    pub bits: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3dRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3dCaps9 {
    pub words: [u32; 76],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3dAdapterIdentifier9 {
    pub driver: [u8; 512],
    pub description: [u8; 512],
    pub device_name: [u8; 32],
    pub driver_version_low: u32,
    pub driver_version_high: u32,
    pub vendor_id: u32,
    pub device_id: u32,
    pub sub_sys_id: u32,
    pub revision: u32,
    pub device_identifier: Guid,
    pub whql_level: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3dMaterial9 {
    pub diffuse: [f32; 4],
    pub ambient: [f32; 4],
    pub specular: [f32; 4],
    pub emissive: [f32; 4],
    pub power: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3dLight9 {
    pub kind: u32,
    pub diffuse: [f32; 4],
    pub specular: [f32; 4],
    pub ambient: [f32; 4],
    pub position: [f32; 3],
    pub direction: [f32; 3],
    pub range: f32,
    pub falloff: f32,
    pub attenuation0: f32,
    pub attenuation1: f32,
    pub attenuation2: f32,
    pub theta: f32,
    pub phi: f32,
}

// ---------------------------------------------------------------- Vtables

#[repr(C)]
pub struct IDirect3D9Vtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub register_software_device: unsafe extern "win64" fn(*mut c_void, *mut c_void) -> Hresult, // 3
    pub get_adapter_count: unsafe extern "win64" fn(*mut c_void) -> u32, // 4
    pub get_adapter_identifier:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *mut D3dAdapterIdentifier9) -> Hresult, // 5
    pub get_adapter_mode_count: unsafe extern "win64" fn(*mut c_void, u32, u32) -> u32, // 6
    pub enum_adapter_modes:
        unsafe extern "win64" fn(*mut c_void, u32, u32, u32, *mut D3dDisplayMode) -> Hresult, // 7
    pub get_adapter_display_mode:
        unsafe extern "win64" fn(*mut c_void, u32, *mut D3dDisplayMode) -> Hresult, // 8
    pub check_device_type:
        unsafe extern "win64" fn(*mut c_void, u32, u32, u32, u32, i32) -> Hresult, // 9
    pub check_device_format:
        unsafe extern "win64" fn(*mut c_void, u32, u32, u32, u32, u32, u32) -> Hresult, // 10
    pub check_device_msaa:
        unsafe extern "win64" fn(*mut c_void, u32, u32, u32, i32, u32, *mut u32) -> Hresult, // 11
    pub check_depth_stencil_match:
        unsafe extern "win64" fn(*mut c_void, u32, u32, u32, u32, u32) -> Hresult, // 12
    pub check_device_fmt_conv:
        unsafe extern "win64" fn(*mut c_void, u32, u32, u32, u32) -> Hresult, // 13
    pub get_device_caps:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *mut D3dCaps9) -> Hresult, // 14
    pub get_adapter_monitor: unsafe extern "win64" fn(*mut c_void, u32) -> usize, // 15
    pub create_device: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        u32,
        usize,
        u32,
        *mut D3dPresentParameters,
        *mut *mut c_void,
    ) -> Hresult, // 16
}

#[repr(C)]
pub struct IDirect3DBuffer9Vtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_device: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult, // 3
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void, u32, u32) -> Hresult, // 4
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut c_void, *mut u32) -> Hresult, // 5
    pub free_private_data: unsafe extern "win64" fn(*mut c_void, *const Guid) -> Hresult, // 6
    pub set_priority: unsafe extern "win64" fn(*mut c_void, u32) -> u32, // 7
    pub get_priority: unsafe extern "win64" fn(*mut c_void) -> u32, // 8
    pub pre_load: unsafe extern "win64" fn(*mut c_void), // 9
    pub get_type: unsafe extern "win64" fn(*mut c_void) -> u32, // 10
    pub lock: unsafe extern "win64" fn(*mut c_void, u32, u32, *mut *mut c_void, u32) -> Hresult, // 11
    pub unlock: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 12
    pub get_desc: unsafe extern "win64" fn(*mut c_void, *mut c_void) -> Hresult, // 13
}

#[repr(C)]
pub struct IDirect3DTexture9Vtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_device: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult, // 3
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void, u32, u32) -> Hresult, // 4
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut c_void, *mut u32) -> Hresult, // 5
    pub free_private_data: unsafe extern "win64" fn(*mut c_void, *const Guid) -> Hresult, // 6
    pub set_priority: unsafe extern "win64" fn(*mut c_void, u32) -> u32, // 7
    pub get_priority: unsafe extern "win64" fn(*mut c_void) -> u32, // 8
    pub pre_load: unsafe extern "win64" fn(*mut c_void), // 9
    pub get_type: unsafe extern "win64" fn(*mut c_void) -> u32, // 10
    pub set_lod: unsafe extern "win64" fn(*mut c_void, u32) -> u32, // 11
    pub get_lod: unsafe extern "win64" fn(*mut c_void) -> u32, // 12
    pub get_level_count: unsafe extern "win64" fn(*mut c_void) -> u32, // 13
    pub set_autogen_filter: unsafe extern "win64" fn(*mut c_void, u32) -> Hresult, // 14
    pub get_autogen_filter: unsafe extern "win64" fn(*mut c_void) -> u32, // 15
    pub gen_mip_sub_levels: unsafe extern "win64" fn(*mut c_void), // 16
    pub get_level_desc: unsafe extern "win64" fn(*mut c_void, u32, *mut c_void) -> Hresult, // 17
    pub get_surface_level: unsafe extern "win64" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult, // 18
    pub lock_rect: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        *mut D3dLockedRect,
        *const D3dRect,
        u32,
    ) -> Hresult, // 19
    pub unlock_rect: unsafe extern "win64" fn(*mut c_void, u32) -> Hresult, // 20
    pub add_dirty_rect: unsafe extern "win64" fn(*mut c_void, *const D3dRect) -> Hresult, // 21
}

#[repr(C)]
pub struct IDirect3DSurface9Vtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_device: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult, // 3
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void, u32, u32) -> Hresult, // 4
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut c_void, *mut u32) -> Hresult, // 5
    pub free_private_data: unsafe extern "win64" fn(*mut c_void, *const Guid) -> Hresult, // 6
    pub set_priority: unsafe extern "win64" fn(*mut c_void, u32) -> u32, // 7
    pub get_priority: unsafe extern "win64" fn(*mut c_void) -> u32, // 8
    pub pre_load: unsafe extern "win64" fn(*mut c_void), // 9
    pub get_type: unsafe extern "win64" fn(*mut c_void) -> u32, // 10
    pub get_container: unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 11
    pub get_desc: unsafe extern "win64" fn(*mut c_void, *mut c_void) -> Hresult, // 12
    pub lock_rect: unsafe extern "win64" fn(
        *mut c_void,
        *mut D3dLockedRect,
        *const D3dRect,
        u32,
    ) -> Hresult, // 13
    pub unlock_rect: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 14
    pub get_dc: unsafe extern "win64" fn(*mut c_void, *mut usize) -> Hresult, // 15
    pub release_dc: unsafe extern "win64" fn(*mut c_void, usize) -> Hresult, // 16
}

#[repr(C)]
pub struct IDirect3DDevice9Vtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub test_cooperative_level: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 3
    pub get_available_texture_mem: unsafe extern "win64" fn(*mut c_void) -> u32, // 4
    pub evict_managed_resources: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 5
    pub get_direct3d: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult, // 6
    pub get_device_caps: unsafe extern "win64" fn(*mut c_void, *mut D3dCaps9) -> Hresult, // 7
    pub get_display_mode:
        unsafe extern "win64" fn(*mut c_void, u32, *mut D3dDisplayMode) -> Hresult, // 8
    pub get_creation_parameters: unsafe extern "win64" fn(*mut c_void, *mut c_void) -> Hresult, // 9
    pub set_cursor_props:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *mut c_void) -> Hresult, // 10
    pub set_cursor_pos: unsafe extern "win64" fn(*mut c_void, i32, i32, u32), // 11
    pub show_cursor: unsafe extern "win64" fn(*mut c_void, i32) -> i32, // 12
    pub create_additional_swap_chain:
        unsafe extern "win64" fn(*mut c_void, *mut D3dPresentParameters, *mut *mut c_void) -> Hresult, // 13
    pub get_swap_chain: unsafe extern "win64" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult, // 14
    pub get_number_of_swap_chains: unsafe extern "win64" fn(*mut c_void) -> u32, // 15
    pub reset: unsafe extern "win64" fn(*mut c_void, *mut D3dPresentParameters) -> Hresult, // 16
    pub present: unsafe extern "win64" fn(
        *mut c_void,
        *const D3dRect,
        *const D3dRect,
        usize,
        *const c_void,
    ) -> Hresult, // 17
    pub get_back_buffer:
        unsafe extern "win64" fn(*mut c_void, u32, u32, u32, *mut *mut c_void) -> Hresult, // 18
    pub get_raster_status: unsafe extern "win64" fn(*mut c_void, u32, *mut c_void) -> Hresult, // 19
    pub set_dialog_box_mode: unsafe extern "win64" fn(*mut c_void, i32) -> Hresult, // 20
    pub set_gamma_ramp: unsafe extern "win64" fn(*mut c_void, u32, u32, *const c_void), // 21
    pub get_gamma_ramp: unsafe extern "win64" fn(*mut c_void, u32, *mut c_void), // 22
    pub create_texture: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        u32,
        u32,
        u32,
        u32,
        u32,
        *mut *mut c_void,
        *mut c_void,
    ) -> Hresult, // 23
    pub create_vol_tex: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 24
    pub create_cube_tex: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 25
    pub create_vertex_buffer: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        u32,
        u32,
        u32,
        *mut *mut c_void,
        *mut c_void,
    ) -> Hresult, // 26
    pub create_index_buffer: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        u32,
        u32,
        u32,
        *mut *mut c_void,
        *mut c_void,
    ) -> Hresult, // 27
    pub create_rt: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 28
    pub create_ds: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 29
    pub update_surface: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 30
    pub update_texture: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 31
    pub get_rt_data: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 32
    pub get_fb_data: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 33
    pub stretch_rect: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 34
    pub color_fill: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 35
    pub create_offscreen: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 36
    pub set_render_target: unsafe extern "win64" fn(*mut c_void, u32, *mut c_void) -> Hresult, // 37
    pub get_render_target: unsafe extern "win64" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult, // 38
    pub set_depth_stencil_surface: unsafe extern "win64" fn(*mut c_void, *mut c_void) -> Hresult, // 39
    pub get_depth_stencil_surface:
        unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult, // 40
    pub begin_scene: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 41
    pub end_scene: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 42
    pub clear: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        *const D3dRect,
        u32,
        u32,
        f32,
        u32,
    ) -> Hresult, // 43
    pub set_transform: unsafe extern "win64" fn(*mut c_void, u32, *const [f32; 16]) -> Hresult, // 44
    pub get_transform: unsafe extern "win64" fn(*mut c_void, u32, *mut [f32; 16]) -> Hresult, // 45
    pub multiply_transform: unsafe extern "win64" fn(*mut c_void, u32, *const [f32; 16]) -> Hresult, // 46
    pub set_viewport: unsafe extern "win64" fn(*mut c_void, *const D3dViewport9) -> Hresult, // 47
    pub get_viewport: unsafe extern "win64" fn(*mut c_void, *mut D3dViewport9) -> Hresult, // 48
    pub set_material: unsafe extern "win64" fn(*mut c_void, *const D3dMaterial9) -> Hresult, // 49
    pub get_material: unsafe extern "win64" fn(*mut c_void, *mut D3dMaterial9) -> Hresult, // 50
    pub set_light: unsafe extern "win64" fn(*mut c_void, u32, *const D3dLight9) -> Hresult, // 51
    pub get_light: unsafe extern "win64" fn(*mut c_void, u32, *mut D3dLight9) -> Hresult, // 52
    pub light_enable: unsafe extern "win64" fn(*mut c_void, u32, i32) -> Hresult, // 53
    pub get_light_enable: unsafe extern "win64" fn(*mut c_void, u32, *mut i32) -> Hresult, // 54
    pub set_clip_plane: unsafe extern "win64" fn(*mut c_void, u32, *const f32) -> Hresult, // 55
    pub get_clip_plane: unsafe extern "win64" fn(*mut c_void, u32, *mut f32) -> Hresult, // 56
    pub set_render_state: unsafe extern "win64" fn(*mut c_void, u32, u32) -> Hresult, // 57
    pub get_render_state: unsafe extern "win64" fn(*mut c_void, u32, *mut u32) -> Hresult, // 58
    pub create_sb: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 59
    pub begin_sb: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 60
    pub end_sb: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 61
    pub set_clip_status: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 62
    pub get_clip_status: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 63
    pub get_texture: unsafe extern "win64" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult, // 64
    pub set_texture: unsafe extern "win64" fn(*mut c_void, u32, *mut c_void) -> Hresult, // 65
    pub get_tss: unsafe extern "win64" fn(*mut c_void, u32, u32, *mut u32) -> Hresult, // 66
    pub set_tss: unsafe extern "win64" fn(*mut c_void, u32, u32, u32) -> Hresult, // 67
    pub get_sampler_state: unsafe extern "win64" fn(*mut c_void, u32, u32, *mut u32) -> Hresult, // 68
    pub set_sampler_state: unsafe extern "win64" fn(*mut c_void, u32, u32, u32) -> Hresult, // 69
    pub validate_device: unsafe extern "win64" fn(*mut c_void, *mut u32) -> Hresult, // 70
    pub set_pal: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 71
    pub get_pal: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 72
    pub set_cur_pal: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 73
    pub get_cur_pal: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 74
    pub set_scissor_rect: unsafe extern "win64" fn(*mut c_void, *const D3dRect) -> Hresult, // 75
    pub get_scissor_rect: unsafe extern "win64" fn(*mut c_void, *mut D3dRect) -> Hresult, // 76
    pub set_sw_vp: unsafe extern "win64" fn(*mut c_void, i32) -> Hresult, // 77
    pub get_sw_vp: unsafe extern "win64" fn(*mut c_void) -> i32, // 78
    pub set_npatch: unsafe extern "win64" fn(*mut c_void, f32) -> Hresult, // 79
    pub get_npatch: unsafe extern "win64" fn(*mut c_void) -> f32, // 80
    pub draw_primitive: unsafe extern "win64" fn(*mut c_void, u32, u32, u32) -> Hresult, // 81
    pub draw_indexed_primitive:
        unsafe extern "win64" fn(*mut c_void, u32, i32, u32, u32, u32, u32) -> Hresult, // 82
    pub draw_primitive_up:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *const c_void, u32) -> Hresult, // 83
    pub draw_indexed_primitive_up: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        u32,
        u32,
        u32,
        *const c_void,
        u32,
        *const c_void,
        u32,
    ) -> Hresult, // 84
    pub process_vertices: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 85
    pub create_vertex_declaration:
        unsafe extern "win64" fn(*mut c_void, *const D3dVertexElement9, *mut *mut c_void) -> Hresult, // 86
    pub set_vertex_declaration: unsafe extern "win64" fn(*mut c_void, *mut c_void) -> Hresult, // 87
    pub get_vertex_declaration:
        unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult, // 88
    pub set_fvf: unsafe extern "win64" fn(*mut c_void, u32) -> Hresult, // 89
    pub get_fvf: unsafe extern "win64" fn(*mut c_void, *mut u32) -> Hresult, // 90
    pub create_vs: unsafe extern "win64" fn(*mut c_void, *const u32, *mut *mut c_void) -> Hresult, // 91
    pub set_vs: unsafe extern "win64" fn(*mut c_void, *mut c_void) -> Hresult, // 92
    pub get_vs: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult, // 93
    pub set_vs_cf: unsafe extern "win64" fn(*mut c_void, u32, *const f32, u32) -> Hresult, // 94
    pub get_vs_cf: unsafe extern "win64" fn(*mut c_void, u32, *mut f32, u32) -> Hresult, // 95
    pub set_vs_ci: unsafe extern "win64" fn(*mut c_void, u32, *const i32, u32) -> Hresult, // 96
    pub get_vs_ci: unsafe extern "win64" fn(*mut c_void, u32, *mut i32, u32) -> Hresult, // 97
    pub set_vs_cb: unsafe extern "win64" fn(*mut c_void, u32, *const i32, u32) -> Hresult, // 98
    pub get_vs_cb: unsafe extern "win64" fn(*mut c_void, u32, *mut i32, u32) -> Hresult, // 99
    pub set_stream_source:
        unsafe extern "win64" fn(*mut c_void, u32, *mut c_void, u32, u32) -> Hresult, // 100
    pub get_stream_source: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        *mut *mut c_void,
        *mut u32,
        *mut u32,
    ) -> Hresult, // 101
    pub set_stream_freq: unsafe extern "win64" fn(*mut c_void, u32, u32) -> Hresult, // 102
    pub get_stream_freq: unsafe extern "win64" fn(*mut c_void, u32, *mut u32) -> Hresult, // 103
    pub set_indices: unsafe extern "win64" fn(*mut c_void, *mut c_void) -> Hresult, // 104
    pub get_indices: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult, // 105
    pub create_ps: unsafe extern "win64" fn(*mut c_void, *const u32, *mut *mut c_void) -> Hresult, // 106
    pub set_ps: unsafe extern "win64" fn(*mut c_void, *mut c_void) -> Hresult, // 107
    pub get_ps: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult, // 108
    pub set_ps_cf: unsafe extern "win64" fn(*mut c_void, u32, *const f32, u32) -> Hresult, // 109
    pub get_ps_cf: unsafe extern "win64" fn(*mut c_void, u32, *mut f32, u32) -> Hresult, // 110
    pub set_ps_ci: unsafe extern "win64" fn(*mut c_void, u32, *const i32, u32) -> Hresult, // 111
    pub get_ps_ci: unsafe extern "win64" fn(*mut c_void, u32, *mut i32, u32) -> Hresult, // 112
    pub set_ps_cb: unsafe extern "win64" fn(*mut c_void, u32, *const i32, u32) -> Hresult, // 113
    pub get_ps_cb: unsafe extern "win64" fn(*mut c_void, u32, *mut i32, u32) -> Hresult, // 114
    pub draw_rect_patch: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 115
    pub draw_tri_patch: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 116
    pub delete_patch: unsafe extern "win64" fn(*mut c_void, u32) -> Hresult, // 117
    pub create_query: unsafe extern "win64" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult, // 118
}

// ---------------------------------------------------------------- Internal Objects

pub struct Buffer9Inner {
    pub is_index: bool,
    pub format: u32,
    pub data: Mutex<Vec<u8>>,
    pub gpu: Option<Arc<GpuBuffer>>,
}

pub struct Buffer9Data {
    device: usize,
    inner: Arc<Buffer9Inner>,
}

pub struct Texture9Data {
    device: usize,
    surface: Arc<Mutex<Surface2D>>,
    gpu: Option<Arc<GpuTexture2D>>,
    bgra_staging: Mutex<Vec<u8>>,
}

pub struct Surface9Data {
    device: usize,
    surface: Arc<Mutex<Surface2D>>,
    gpu: Option<Arc<GpuTexture2D>>,
    bgra_staging: Mutex<Vec<u8>>,
}

pub struct Decl9Data {
    elements: Vec<D3dVertexElement9>,
}

pub struct Shader9Inner {
    pub tokens: Vec<u32>,
    pub input_decls: Vec<(u8, u8, u32)>, // (usage, usage_idx, reg_num)
    pub spirv: OnceLock<Option<(Vec<u32>, u64)>>,
}

impl Shader9Inner {
    fn compile_spirv(&self) -> Option<&(Vec<u32>, u64)> {
        self.spirv
            .get_or_init(|| {
                spirv::compile_d3d9_sm23_to_spirv(&self.tokens)
                    .ok()
                    .map(|words| {
                        let h = vk_backend::hash_words(&words);
                        (words, h)
                    })
            })
            .as_ref()
    }
}

pub struct Shader9Data {
    device: usize,
    inner: Arc<Shader9Inner>,
}

struct Device9State {
    pp: D3dPresentParameters,
    backbuffer: Arc<Mutex<Surface2D>>,
    render_target: Arc<Mutex<Surface2D>>,
    depth: Arc<Mutex<DepthSurface>>,
    gpu_backbuffer: Option<Arc<GpuTexture2D>>,
    gpu_rt: Option<Arc<GpuTexture2D>>,
    gpu_depth: Option<Arc<GpuTexture2D>>,
    gpu_swapchain: Option<GpuSwapchain>,
    world: Mat4,
    view: Mat4,
    proj: Mat4,
    pipeline: PipelineState,
    scissor_enable: bool,
    scissor_rect: Option<[i32; 4]>,
    alpha_test_enable: bool,
    alpha_ref: u8,
    lighting: bool,
    ambient: Vec4,
    light0: D3dLight9,
    light0_enabled: bool,
    material: D3dMaterial9,
    fvf: u32,
    decl: Vec<D3dVertexElement9>,
    use_decl: bool,
    streams: [Option<(Arc<Buffer9Inner>, u32, u32)>; 8],
    indices: Option<Arc<Buffer9Inner>>,
    textures: [Option<Arc<Mutex<Surface2D>>>; 8],
    gpu_textures: [Option<Arc<GpuTexture2D>>; 8],
    sampler: SamplerDesc,
    vs: Option<Arc<Shader9Inner>>,
    ps: Option<Arc<Shader9Inner>>,
    vs_const_f: Vec<[f32; 4]>,
    ps_const_f: Vec<[f32; 4]>,
}

pub struct Device9Data {
    d3d: usize,
    state: Mutex<Device9State>,
}

pub struct Direct3D9Data;

// ---------------------------------------------------------------- Resource Methods

unsafe extern "win64" fn res9_set_priv(
    _t: *mut c_void,
    _g: *const Guid,
    _d: *const c_void,
    _s: u32,
    _f: u32,
) -> Hresult {
    S_OK
}
unsafe extern "win64" fn res9_get_priv(
    _t: *mut c_void,
    _g: *const Guid,
    _d: *mut c_void,
    _s: *mut u32,
) -> Hresult {
    D3DERR_NOTFOUND
}
unsafe extern "win64" fn res9_free_priv(_t: *mut c_void, _g: *const Guid) -> Hresult {
    S_OK
}
unsafe extern "win64" fn res9_set_prio(_t: *mut c_void, _p: u32) -> u32 {
    0
}
unsafe extern "win64" fn res9_get_prio(_t: *mut c_void) -> u32 {
    0
}
unsafe extern "win64" fn res9_preload(_t: *mut c_void) {}

unsafe extern "win64" fn buf9_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { query_iids::<IDirect3DBuffer9Vtbl, Buffer9Data>(this, riid, ppv, &[]) }
}

unsafe extern "win64" fn buf9_get_dev(this: *mut c_void, out: *mut *mut c_void) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { (*(this as *const ComObj<IDirect3DBuffer9Vtbl, Buffer9Data>)).data.device as *mut c_void };
    unsafe {
        add_ref::<IDirect3DDevice9Vtbl, Device9Data>(dev);
        out.write_unaligned(dev);
    }
    S_OK
}

unsafe extern "win64" fn buf9_get_type(this: *mut c_void) -> u32 {
    let b = unsafe { &*(this as *const ComObj<IDirect3DBuffer9Vtbl, Buffer9Data>) };
    if b.data.inner.is_index { 7 } else { 6 }
}

unsafe extern "win64" fn buf9_lock(
    this: *mut c_void,
    offset: u32,
    _size: u32,
    out: *mut *mut c_void,
    _flags: u32,
) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let b = unsafe { &*(this as *const ComObj<IDirect3DBuffer9Vtbl, Buffer9Data>) };
    let mut data = b.data.inner.data.lock().unwrap();
    let off = (offset as usize).min(data.len());
    unsafe { out.write_unaligned(data.as_mut_ptr().add(off).cast()) };
    S_OK
}

unsafe extern "win64" fn buf9_unlock(this: *mut c_void) -> Hresult {
    if !this.is_null() {
        let b = unsafe { &*(this as *const ComObj<IDirect3DBuffer9Vtbl, Buffer9Data>) };
        if let Some(ref gb) = b.data.inner.gpu {
            let data = b.data.inner.data.lock().unwrap();
            gb.write(0, &data);
        }
    }
    S_OK
}
unsafe extern "win64" fn buf9_get_desc(_this: *mut c_void, _desc: *mut c_void) -> Hresult {
    S_OK
}

static IDIRECT3D_BUFFER9_VTBL: IDirect3DBuffer9Vtbl = IDirect3DBuffer9Vtbl {
    query_interface: buf9_qi,
    add_ref: add_ref::<IDirect3DBuffer9Vtbl, Buffer9Data>,
    release: release::<IDirect3DBuffer9Vtbl, Buffer9Data>,
    get_device: buf9_get_dev,
    set_private_data: res9_set_priv,
    get_private_data: res9_get_priv,
    free_private_data: res9_free_priv,
    set_priority: res9_set_prio,
    get_priority: res9_get_prio,
    pre_load: res9_preload,
    get_type: buf9_get_type,
    lock: buf9_lock,
    unlock: buf9_unlock,
    get_desc: buf9_get_desc,
};

fn sync_bgra_to_rgba(staging: &[u8], surf: &mut Surface2D) {
    for (dst, src) in surf
        .rgba
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(staging.as_chunks::<4>().0.iter())
    {
        dst[0] = src[2];
        dst[1] = src[1];
        dst[2] = src[0];
        dst[3] = src[3];
    }
}

fn sync_rgba_to_bgra(surf: &Surface2D, staging: &mut Vec<u8>) {
    staging.resize(surf.rgba.len(), 0);
    for (dst, src) in staging
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(surf.rgba.as_chunks::<4>().0.iter())
    {
        dst[0] = src[2];
        dst[1] = src[1];
        dst[2] = src[0];
        dst[3] = src[3];
    }
}

unsafe extern "win64" fn surf9_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { query_iids::<IDirect3DSurface9Vtbl, Surface9Data>(this, riid, ppv, &[]) }
}

unsafe extern "win64" fn surf9_get_dev(this: *mut c_void, out: *mut *mut c_void) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { (*(this as *const ComObj<IDirect3DSurface9Vtbl, Surface9Data>)).data.device as *mut c_void };
    unsafe {
        add_ref::<IDirect3DDevice9Vtbl, Device9Data>(dev);
        out.write_unaligned(dev);
    }
    S_OK
}

unsafe extern "win64" fn surf9_get_type(_t: *mut c_void) -> u32 {
    1
}
unsafe extern "win64" fn surf9_get_container(
    _t: *mut c_void,
    _r: *const Guid,
    out: *mut *mut c_void,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    D3DERR_INVALIDCALL
}
unsafe extern "win64" fn surf9_get_desc(this: *mut c_void, out: *mut c_void) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let s = unsafe { &*(this as *const ComObj<IDirect3DSurface9Vtbl, Surface9Data>) };
    let surf = s.data.surface.lock().unwrap();
    // D3DSURFACE_DESC: Format(u32), Type(u32), Usage(u32), Pool(u32), MS(u32), MSQ(u32), Width(u32), Height(u32)
    let words: [u32; 8] = [21, 1, 0, 0, 0, 0, surf.width, surf.height];
    unsafe { (out as *mut [u32; 8]).write_unaligned(words) };
    S_OK
}

unsafe extern "win64" fn surf9_lock_rect(
    this: *mut c_void,
    locked: *mut D3dLockedRect,
    _rect: *const D3dRect,
    _flags: u32,
) -> Hresult {
    if locked.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let s = unsafe { &*(this as *const ComObj<IDirect3DSurface9Vtbl, Surface9Data>) };
    let mut surf = s.data.surface.lock().unwrap();
    if let (Some(gc), Some(ref gt)) = (GpuContext::get(), &s.data.gpu) {
        let rgba = gc.readback_rgba(gt);
        let n = surf.rgba.len().min(rgba.len());
        surf.rgba[..n].copy_from_slice(&rgba[..n]);
    }
    let mut staging = s.data.bgra_staging.lock().unwrap();
    sync_rgba_to_bgra(&surf, &mut staging);
    let pitch = (surf.width * 4) as i32;
    let ptr = staging.as_mut_ptr().cast();
    unsafe { locked.write_unaligned(D3dLockedRect { pitch, bits: ptr }) };
    S_OK
}

unsafe extern "win64" fn surf9_unlock_rect(this: *mut c_void) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let s = unsafe { &*(this as *const ComObj<IDirect3DSurface9Vtbl, Surface9Data>) };
    let staging = s.data.bgra_staging.lock().unwrap();
    if !staging.is_empty() {
        let mut surf = s.data.surface.lock().unwrap();
        sync_bgra_to_rgba(&staging, &mut surf);
        if let (Some(gc), Some(ref gt)) = (GpuContext::get(), &s.data.gpu) {
            gc.upload_rgba(gt, &surf.rgba);
        }
    }
    S_OK
}

unsafe extern "win64" fn surf9_get_dc(_t: *mut c_void, _hdc: *mut usize) -> Hresult {
    D3DERR_INVALIDCALL
}
unsafe extern "win64" fn surf9_rel_dc(_t: *mut c_void, _hdc: usize) -> Hresult {
    S_OK
}

static IDIRECT3D_SURFACE9_VTBL: IDirect3DSurface9Vtbl = IDirect3DSurface9Vtbl {
    query_interface: surf9_qi,
    add_ref: add_ref::<IDirect3DSurface9Vtbl, Surface9Data>,
    release: release::<IDirect3DSurface9Vtbl, Surface9Data>,
    get_device: surf9_get_dev,
    set_private_data: res9_set_priv,
    get_private_data: res9_get_priv,
    free_private_data: res9_free_priv,
    set_priority: res9_set_prio,
    get_priority: res9_get_prio,
    pre_load: res9_preload,
    get_type: surf9_get_type,
    get_container: surf9_get_container,
    get_desc: surf9_get_desc,
    lock_rect: surf9_lock_rect,
    unlock_rect: surf9_unlock_rect,
    get_dc: surf9_get_dc,
    release_dc: surf9_rel_dc,
};

unsafe extern "win64" fn tex9_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { query_iids::<IDirect3DTexture9Vtbl, Texture9Data>(this, riid, ppv, &[]) }
}

unsafe extern "win64" fn tex9_get_dev(this: *mut c_void, out: *mut *mut c_void) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { (*(this as *const ComObj<IDirect3DTexture9Vtbl, Texture9Data>)).data.device as *mut c_void };
    unsafe {
        add_ref::<IDirect3DDevice9Vtbl, Device9Data>(dev);
        out.write_unaligned(dev);
    }
    S_OK
}

unsafe extern "win64" fn tex9_get_type(_t: *mut c_void) -> u32 {
    3
}
unsafe extern "win64" fn tex9_lod(_t: *mut c_void, _v: u32) -> u32 {
    0
}
unsafe extern "win64" fn tex9_get_lod(_t: *mut c_void) -> u32 {
    0
}
unsafe extern "win64" fn tex9_level_count(_t: *mut c_void) -> u32 {
    1
}
unsafe extern "win64" fn tex9_set_filt(_t: *mut c_void, _f: u32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn tex9_get_filt(_t: *mut c_void) -> u32 {
    0
}
unsafe extern "win64" fn tex9_gen_mip(_t: *mut c_void) {}
unsafe extern "win64" fn tex9_get_level_desc(
    this: *mut c_void,
    _lvl: u32,
    out: *mut c_void,
) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let t = unsafe { &*(this as *const ComObj<IDirect3DTexture9Vtbl, Texture9Data>) };
    let surf = t.data.surface.lock().unwrap();
    let words: [u32; 8] = [21, 1, 0, 0, 0, 0, surf.width, surf.height];
    unsafe { (out as *mut [u32; 8]).write_unaligned(words) };
    S_OK
}

unsafe extern "win64" fn tex9_get_surface_level(
    this: *mut c_void,
    _lvl: u32,
    out: *mut *mut c_void,
) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let t = unsafe { &*(this as *const ComObj<IDirect3DTexture9Vtbl, Texture9Data>) };
    let ptr = ComObj::into_raw(
        &IDIRECT3D_SURFACE9_VTBL,
        Surface9Data {
            device: t.data.device,
            surface: t.data.surface.clone(),
            gpu: t.data.gpu.clone(),
            bgra_staging: Mutex::new(Vec::new()),
        },
    );
    unsafe { out.write_unaligned(ptr) };
    S_OK
}

unsafe extern "win64" fn tex9_lock_rect(
    this: *mut c_void,
    _lvl: u32,
    locked: *mut D3dLockedRect,
    _rect: *const D3dRect,
    _flags: u32,
) -> Hresult {
    if locked.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let t = unsafe { &*(this as *const ComObj<IDirect3DTexture9Vtbl, Texture9Data>) };
    let surf = t.data.surface.lock().unwrap();
    let mut staging = t.data.bgra_staging.lock().unwrap();
    sync_rgba_to_bgra(&surf, &mut staging);
    let pitch = (surf.width * 4) as i32;
    let ptr = staging.as_mut_ptr().cast();
    unsafe { locked.write_unaligned(D3dLockedRect { pitch, bits: ptr }) };
    S_OK
}

unsafe extern "win64" fn tex9_unlock_rect(this: *mut c_void, _lvl: u32) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let t = unsafe { &*(this as *const ComObj<IDirect3DTexture9Vtbl, Texture9Data>) };
    let staging = t.data.bgra_staging.lock().unwrap();
    if !staging.is_empty() {
        let mut surf = t.data.surface.lock().unwrap();
        sync_bgra_to_rgba(&staging, &mut surf);
        if let (Some(gc), Some(ref gt)) = (GpuContext::get(), &t.data.gpu) {
            gc.upload_rgba(gt, &surf.rgba);
        }
    }
    S_OK
}

unsafe extern "win64" fn tex9_add_dirty(_t: *mut c_void, _r: *const D3dRect) -> Hresult {
    S_OK
}

static IDIRECT3D_TEXTURE9_VTBL: IDirect3DTexture9Vtbl = IDirect3DTexture9Vtbl {
    query_interface: tex9_qi,
    add_ref: add_ref::<IDirect3DTexture9Vtbl, Texture9Data>,
    release: release::<IDirect3DTexture9Vtbl, Texture9Data>,
    get_device: tex9_get_dev,
    set_private_data: res9_set_priv,
    get_private_data: res9_get_priv,
    free_private_data: res9_free_priv,
    set_priority: res9_set_prio,
    get_priority: res9_get_prio,
    pre_load: res9_preload,
    get_type: tex9_get_type,
    set_lod: tex9_lod,
    get_lod: tex9_get_lod,
    get_level_count: tex9_level_count,
    set_autogen_filter: tex9_set_filt,
    get_autogen_filter: tex9_get_filt,
    gen_mip_sub_levels: tex9_gen_mip,
    get_level_desc: tex9_get_level_desc,
    get_surface_level: tex9_get_surface_level,
    lock_rect: tex9_lock_rect,
    unlock_rect: tex9_unlock_rect,
    add_dirty_rect: tex9_add_dirty,
};

#[repr(C)]
struct IDirect3DDecl9Vtbl {
    qi: unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    release: unsafe extern "win64" fn(*mut c_void) -> u32,
    get_device: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult,
    get_declaration: unsafe extern "win64" fn(*mut c_void, *mut D3dVertexElement9, *mut u32) -> Hresult,
}

unsafe extern "win64" fn decl9_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { query_iids::<IDirect3DDecl9Vtbl, Decl9Data>(this, riid, ppv, &[]) }
}

unsafe extern "win64" fn decl9_get_dev(_t: *mut c_void, out: *mut *mut c_void) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    S_OK
}

unsafe extern "win64" fn decl9_get_decl(
    this: *mut c_void,
    els: *mut D3dVertexElement9,
    num: *mut u32,
) -> Hresult {
    let d = unsafe { &*(this as *const ComObj<IDirect3DDecl9Vtbl, Decl9Data>) };
    if !num.is_null() {
        unsafe { num.write_unaligned(d.data.elements.len() as u32) };
    }
    if !els.is_null() {
        for (i, e) in d.data.elements.iter().enumerate() {
            unsafe { els.add(i).write_unaligned(*e) };
        }
    }
    S_OK
}

static IDIRECT3D_DECL9_VTBL: IDirect3DDecl9Vtbl = IDirect3DDecl9Vtbl {
    qi: decl9_qi,
    add_ref: add_ref::<IDirect3DDecl9Vtbl, Decl9Data>,
    release: release::<IDirect3DDecl9Vtbl, Decl9Data>,
    get_device: decl9_get_dev,
    get_declaration: decl9_get_decl,
};

#[repr(C)]
pub struct IDirect3DShader9Vtbl {
    pub qi: unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub get_device: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult,
    pub get_function: unsafe extern "win64" fn(*mut c_void, *mut c_void, *mut u32) -> Hresult,
}

unsafe extern "win64" fn shader9_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { query_iids::<IDirect3DShader9Vtbl, Shader9Data>(this, riid, ppv, &[]) }
}

unsafe extern "win64" fn shader9_get_dev(this: *mut c_void, out: *mut *mut c_void) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { (*(this as *const ComObj<IDirect3DShader9Vtbl, Shader9Data>)).data.device as *mut c_void };
    unsafe {
        add_ref::<IDirect3DDevice9Vtbl, Device9Data>(dev);
        out.write_unaligned(dev);
    }
    S_OK
}

unsafe extern "win64" fn shader9_get_func(
    this: *mut c_void,
    out: *mut c_void,
    size_bytes: *mut u32,
) -> Hresult {
    if this.is_null() || size_bytes.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let sh = unsafe { &*(this as *const ComObj<IDirect3DShader9Vtbl, Shader9Data>) };
    let byte_len = sh.data.inner.tokens.len() * 4;
    if out.is_null() {
        unsafe { size_bytes.write_unaligned(byte_len as u32) };
        return S_OK;
    }
    let cap = unsafe { size_bytes.read_unaligned() as usize };
    let copy_bytes = cap.min(byte_len);
    unsafe {
        std::ptr::copy_nonoverlapping(sh.data.inner.tokens.as_ptr() as *const u8, out.cast(), copy_bytes);
        size_bytes.write_unaligned(copy_bytes as u32);
    }
    S_OK
}

static IDIRECT3D_SHADER9_VTBL: IDirect3DShader9Vtbl = IDirect3DShader9Vtbl {
    qi: shader9_qi,
    add_ref: add_ref::<IDirect3DShader9Vtbl, Shader9Data>,
    release: release::<IDirect3DShader9Vtbl, Shader9Data>,
    get_device: shader9_get_dev,
    get_function: shader9_get_func,
};

fn read_d3d9_shader_tokens(fn_ptr: *const u32) -> (Vec<u32>, Vec<(u8, u8, u32)>) {
    if fn_ptr.is_null() {
        return (Vec::new(), Vec::new());
    }
    let mut tokens = Vec::new();
    let ver = unsafe { fn_ptr.read_unaligned() };
    tokens.push(ver);
    let mut idx = 1usize;
    while idx < 65536 {
        let tok = unsafe { fn_ptr.add(idx).read_unaligned() };
        tokens.push(tok);
        idx += 1;
        if tok == 0x0000_FFFF {
            break;
        }
        if (tok & 0xFFFF) == 0xFFFE {
            let cw = ((tok >> 16) & 0x7FFF) as usize;
            for _ in 0..cw {
                if idx >= 65536 {
                    break;
                }
                tokens.push(unsafe { fn_ptr.add(idx).read_unaligned() });
                idx += 1;
            }
        }
    }
    let mut decls = Vec::new();
    let mut i = 1usize;
    while i < tokens.len() {
        let tok = tokens[i];
        i += 1;
        let op = tok & 0xFFFF;
        if op == 0xFFFF {
            break;
        }
        if op == 0xFFFE {
            i = (i + ((tok >> 16) & 0x7FFF) as usize).min(tokens.len());
            continue;
        }
        if op == 0x1F && i + 2 <= tokens.len() {
            let info = tokens[i];
            let dst = tokens[i + 1];
            let reg_type = ((dst >> 28) & 0x7) | ((dst >> 8) & 0x18);
            let reg_num = dst & 0x7FF;
            if reg_type == 1 {
                let usage = (info & 0xF) as u8;
                let usage_idx = ((info >> 16) & 0xF) as u8;
                decls.push((usage, usage_idx, reg_num));
            }
            i += 2;
        }
    }
    (tokens, decls)
}

// ---------------------------------------------------------------- Device9 Implementation

unsafe extern "win64" fn dev9_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { query_iids::<IDirect3DDevice9Vtbl, Device9Data>(this, riid, ppv, &[IID_IDIRECT3DDEVICE9]) }
}

unsafe extern "win64" fn dev9_release(this: *mut c_void) -> u32 {
    if this.is_null() {
        return 0;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let prev = dev.refs.fetch_sub(1, std::sync::atomic::Ordering::Release);
    if prev == 1 {
        std::sync::atomic::fence(std::sync::atomic::Ordering::Acquire);
        let d3d = dev.data.d3d as *mut c_void;
        unsafe {
            drop(Box::from_raw(this as *mut ComObj<IDirect3DDevice9Vtbl, Device9Data>));
            release::<IDirect3D9Vtbl, Direct3D9Data>(d3d);
        }
    }
    prev.saturating_sub(1)
}

unsafe extern "win64" fn dev9_ok(_t: *mut c_void) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_vram(_t: *mut c_void) -> u32 {
    256 * 1024 * 1024
}

unsafe extern "win64" fn dev9_get_d3d(this: *mut c_void, out: *mut *mut c_void) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let d3d = unsafe { (*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>)).data.d3d as *mut c_void };
    unsafe {
        add_ref::<IDirect3D9Vtbl, Direct3D9Data>(d3d);
        out.write_unaligned(d3d);
    }
    S_OK
}

fn fill_caps9() -> D3dCaps9 {
    let mut words = [0xFFFFu32; 76];
    words[0] = 1; // DeviceType = HAL
    words[1] = 0; // AdapterOrdinal
    words[30] = 8192; // MaxTextureWidth
    words[31] = 8192; // MaxTextureHeight
    words[35] = 0x10_0000; // MaxPrimitiveCount
    words[36] = 0x10_0000; // MaxVertexIndex
    words[37] = 8; // MaxStreams
    words[38] = 1024; // MaxStreamStride
    words[39] = 0xFFFE_0300; // VS 3.0
    words[41] = 0xFFFF_0300; // PS 3.0
    D3dCaps9 { words }
}

unsafe extern "win64" fn dev9_get_caps(_t: *mut c_void, caps: *mut D3dCaps9) -> Hresult {
    if caps.is_null() {
        return D3DERR_INVALIDCALL;
    }
    unsafe { caps.write_unaligned(fill_caps9()) };
    S_OK
}

unsafe extern "win64" fn dev9_get_mode(
    this: *mut c_void,
    _sc: u32,
    mode: *mut D3dDisplayMode,
) -> Hresult {
    if mode.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let st = dev.data.state.lock().unwrap();
    unsafe {
        mode.write_unaligned(D3dDisplayMode {
            width: st.pp.back_buffer_width,
            height: st.pp.back_buffer_height,
            refresh_rate: 60,
            format: 21,
        });
    }
    S_OK
}

unsafe extern "win64" fn dev9_reset(
    this: *mut c_void,
    pp: *mut D3dPresentParameters,
) -> Hresult {
    if pp.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut new_pp = unsafe { pp.read_unaligned() };
    let (ww, hh) = if new_pp.back_buffer_width == 0 || new_pp.back_buffer_height == 0 {
        user::window_size(new_pp.device_window).unwrap_or((640, 480))
    } else {
        (new_pp.back_buffer_width, new_pp.back_buffer_height)
    };
    new_pp.back_buffer_width = ww.max(1);
    new_pp.back_buffer_height = hh.max(1);
    let mut st = dev.data.state.lock().unwrap();
    st.pp = new_pp;
    *st.backbuffer.lock().unwrap() = Surface2D::new(new_pp.back_buffer_width, new_pp.back_buffer_height);
    *st.depth.lock().unwrap() = DepthSurface::new(new_pp.back_buffer_width, new_pp.back_buffer_height);
    if let Some(gpu) = GpuContext::get() {
        let gbb = gpu.create_texture_2d(
            new_pp.back_buffer_width,
            new_pp.back_buffer_height,
            VK_FORMAT_R8G8B8A8_UNORM,
            false,
        );
        let gds = gpu.create_texture_2d(
            new_pp.back_buffer_width,
            new_pp.back_buffer_height,
            VK_FORMAT_D32_SFLOAT,
            true,
        );
        st.gpu_backbuffer = gbb.clone();
        st.gpu_rt = gbb;
        st.gpu_depth = gds;
    }
    if let Some(ref mut gsc) = st.gpu_swapchain {
        gsc.mark_resized(new_pp.back_buffer_width, new_pp.back_buffer_height);
    }
    st.pipeline.viewport = Viewport {
        x: 0.0,
        y: 0.0,
        width: new_pp.back_buffer_width as f32,
        height: new_pp.back_buffer_height as f32,
        min_depth: 0.0,
        max_depth: 1.0,
    };
    S_OK
}

unsafe extern "win64" fn dev9_end_scene(this: *mut c_void) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let sync = {
        let st = dev.data.state.lock().unwrap();
        if st.pp.device_window == 0 && !display::is_headless() {
            st.gpu_backbuffer.clone().map(|gt| (gt, st.backbuffer.clone()))
        } else {
            None
        }
    };
    if let (Some(gpu), Some((gt, surf_arc))) = (GpuContext::get(), sync) {
        let rgba = gpu.readback_rgba(&gt);
        let mut surf = surf_arc.lock().unwrap();
        let n = surf.rgba.len().min(rgba.len());
        surf.rgba[..n].copy_from_slice(&rgba[..n]);
    }
    S_OK
}

unsafe extern "win64" fn dev9_present(
    this: *mut c_void,
    _src: *const D3dRect,
    _dst: *const D3dRect,
    hwnd_override: usize,
    _dirty: *const c_void,
) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let (hwnd, vsync, gtex, bb_arc, w, h) = {
        let st = dev.data.state.lock().unwrap();
        let hwnd = if hwnd_override != 0 {
            hwnd_override
        } else {
            st.pp.device_window
        };
        let vsync = st.pp.presentation_interval != 0x8000_0000;
        let surf = st.backbuffer.lock().unwrap();
        (hwnd, vsync, st.gpu_backbuffer.clone(), st.backbuffer.clone(), surf.width, surf.height)
    };
    if let (Some(gpu), Some(gt)) = (GpuContext::get(), gtex) {
        if hwnd != 0 && !display::is_headless() {
            let mut st = dev.data.state.lock().unwrap();
            if st.gpu_swapchain.is_none() {
                st.gpu_swapchain = GpuSwapchain::new(&gpu, hwnd, gt.width, gt.height, vsync);
            }
            if let Some(ref mut gsc) = st.gpu_swapchain {
                gsc.present(&gt, u32::from(vsync));
                return S_OK;
            }
        }
        gpu.flush();
        if display::should_capture_screenshot_now() || hwnd == 0 {
            let rgba = gpu.readback_rgba(&gt);
            let mut surf = bb_arc.lock().unwrap();
            let n = surf.rgba.len().min(rgba.len());
            surf.rgba[..n].copy_from_slice(&rgba[..n]);
            drop(surf);
            user::present_rgba(hwnd, w, h, &rgba);
            return S_OK;
        }
        display::notify_frame_presented();
        return S_OK;
    }

    let rgba = bb_arc.lock().unwrap().rgba.clone();
    user::present_rgba(hwnd, w, h, &rgba);
    S_OK
}

unsafe extern "win64" fn dev9_get_back_buffer(
    this: *mut c_void,
    _sc: u32,
    _bb: u32,
    _ty: u32,
    out: *mut *mut c_void,
) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let (bb, gbb) = {
        let st = dev.data.state.lock().unwrap();
        (st.backbuffer.clone(), st.gpu_backbuffer.clone())
    };
    let ptr = ComObj::into_raw(
        &IDIRECT3D_SURFACE9_VTBL,
        Surface9Data {
            device: this as usize,
            surface: bb,
            gpu: gbb,
            bgra_staging: Mutex::new(Vec::new()),
        },
    );
    unsafe { out.write_unaligned(ptr) };
    S_OK
}

unsafe extern "win64" fn dev9_create_texture(
    this: *mut c_void,
    w: u32,
    h: u32,
    _levels: u32,
    _usage: u32,
    _fmt: u32,
    _pool: u32,
    out: *mut *mut c_void,
    _shared: *mut c_void,
) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let tw = w.clamp(1, 8192);
    let th = h.clamp(1, 8192);
    let gpu = GpuContext::get().and_then(|g| g.create_texture_2d(tw, th, VK_FORMAT_R8G8B8A8_UNORM, false));
    let ptr = ComObj::into_raw(
        &IDIRECT3D_TEXTURE9_VTBL,
        Texture9Data {
            device: this as usize,
            surface: Arc::new(Mutex::new(Surface2D::new(tw, th))),
            gpu,
            bgra_staging: Mutex::new(Vec::new()),
        },
    );
    unsafe { out.write_unaligned(ptr) };
    S_OK
}

unsafe extern "win64" fn dev9_create_vb(
    this: *mut c_void,
    length: u32,
    _usage: u32,
    _fvf: u32,
    _pool: u32,
    out: *mut *mut c_void,
    _shared: *mut c_void,
) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let byte_len = (length as usize).min(256 * 1024 * 1024);
    let gpu = GpuContext::get().and_then(|g| g.create_buffer(byte_len.max(16), None));
    let ptr = ComObj::into_raw(
        &IDIRECT3D_BUFFER9_VTBL,
        Buffer9Data {
            device: this as usize,
            inner: Arc::new(Buffer9Inner {
                is_index: false,
                format: 0,
                data: Mutex::new(vec![0u8; byte_len]),
                gpu,
            }),
        },
    );
    unsafe { out.write_unaligned(ptr) };
    S_OK
}

unsafe extern "win64" fn dev9_create_ib(
    this: *mut c_void,
    length: u32,
    _usage: u32,
    fmt: u32,
    _pool: u32,
    out: *mut *mut c_void,
    _shared: *mut c_void,
) -> Hresult {
    if out.is_null() || this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let byte_len = (length as usize).min(256 * 1024 * 1024);
    let gpu = GpuContext::get().and_then(|g| g.create_buffer(byte_len.max(16), None));
    let ptr = ComObj::into_raw(
        &IDIRECT3D_BUFFER9_VTBL,
        Buffer9Data {
            device: this as usize,
            inner: Arc::new(Buffer9Inner {
                is_index: true,
                format: fmt,
                data: Mutex::new(vec![0u8; byte_len]),
                gpu,
            }),
        },
    );
    unsafe { out.write_unaligned(ptr) };
    S_OK
}

unsafe extern "win64" fn dev9_set_rt(this: *mut c_void, idx: u32, surf: *mut c_void) -> Hresult {
    if this.is_null() || idx != 0 {
        return S_OK;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    if surf.is_null() {
        st.render_target = st.backbuffer.clone();
        st.gpu_rt = st.gpu_backbuffer.clone();
    } else {
        let s = unsafe { &*(surf as *const ComObj<IDirect3DSurface9Vtbl, Surface9Data>) };
        st.render_target = s.data.surface.clone();
        st.gpu_rt = s.data.gpu.clone();
    }
    S_OK
}

unsafe extern "win64" fn dev9_get_rt(
    this: *mut c_void,
    idx: u32,
    out: *mut *mut c_void,
) -> Hresult {
    if out.is_null() || this.is_null() || idx != 0 {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let (rt, grt) = {
        let st = dev.data.state.lock().unwrap();
        (st.render_target.clone(), st.gpu_rt.clone())
    };
    let ptr = ComObj::into_raw(
        &IDIRECT3D_SURFACE9_VTBL,
        Surface9Data {
            device: this as usize,
            surface: rt,
            gpu: grt,
            bgra_staging: Mutex::new(Vec::new()),
        },
    );
    unsafe { out.write_unaligned(ptr) };
    S_OK
}

unsafe extern "win64" fn dev9_clear(
    this: *mut c_void,
    _count: u32,
    _rects: *const D3dRect,
    flags: u32,
    color: u32,
    z: f32,
    _stencil: u32,
) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let (rt, ds, gpu_rt, gpu_ds) = {
        let st = dev.data.state.lock().unwrap();
        (
            st.render_target.clone(),
            st.depth.clone(),
            st.gpu_rt.clone(),
            st.gpu_depth.clone(),
        )
    };
    if let (Some(gpu), Some(grt)) = (GpuContext::get(), gpu_rt) {
        if (flags & 1) != 0 {
            let a = ((color >> 24) & 0xFF) as f32 / 255.0;
            let r = ((color >> 16) & 0xFF) as f32 / 255.0;
            let g = ((color >> 8) & 0xFF) as f32 / 255.0;
            let b = (color & 0xFF) as f32 / 255.0;
            gpu.clear_color(&grt, [r, g, b, a]);
        }
        if (flags & 2) != 0 {
            if let Some(ref gds) = gpu_ds {
                gpu.clear_depth(gds, z);
            }
        }
        return S_OK;
    }
    if (flags & 1) != 0 {
        let a = ((color >> 24) & 0xFF) as f32 / 255.0;
        let r = ((color >> 16) & 0xFF) as f32 / 255.0;
        let g = ((color >> 8) & 0xFF) as f32 / 255.0;
        let b = (color & 0xFF) as f32 / 255.0;
        rt.lock().unwrap().clear_color([r, g, b, a]);
    }
    if (flags & 2) != 0 {
        ds.lock().unwrap().clear(z);
    }
    S_OK
}

unsafe extern "win64" fn dev9_set_transform(
    this: *mut c_void,
    state: u32,
    mat: *const [f32; 16],
) -> Hresult {
    if this.is_null() || mat.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let m = Mat4(unsafe { mat.read_unaligned() });
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    match state {
        2 => st.view = m,
        3 => st.proj = m,
        256 => st.world = m,
        _ => {}
    }
    S_OK
}

unsafe extern "win64" fn dev9_get_transform(
    this: *mut c_void,
    state: u32,
    out: *mut [f32; 16],
) -> Hresult {
    if this.is_null() || out.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let st = dev.data.state.lock().unwrap();
    let m = match state {
        2 => st.view,
        3 => st.proj,
        _ => st.world,
    };
    unsafe { out.write_unaligned(m.0) };
    S_OK
}

unsafe extern "win64" fn dev9_mul_transform(
    this: *mut c_void,
    state: u32,
    mat: *const [f32; 16],
) -> Hresult {
    if this.is_null() || mat.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let rhs = Mat4(unsafe { mat.read_unaligned() });
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    match state {
        2 => st.view = st.view.mul_mat(&rhs),
        3 => st.proj = st.proj.mul_mat(&rhs),
        256 => st.world = st.world.mul_mat(&rhs),
        _ => {}
    }
    S_OK
}

unsafe extern "win64" fn dev9_set_vp(this: *mut c_void, vp: *const D3dViewport9) -> Hresult {
    if this.is_null() || vp.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let v = unsafe { vp.read_unaligned() };
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    dev.data.state.lock().unwrap().pipeline.viewport = Viewport {
        x: v.x as f32,
        y: v.y as f32,
        width: (v.width as f32).max(1.0),
        height: (v.height as f32).max(1.0),
        min_depth: v.min_z,
        max_depth: v.max_z,
    };
    S_OK
}

unsafe extern "win64" fn dev9_get_vp(this: *mut c_void, out: *mut D3dViewport9) -> Hresult {
    if this.is_null() || out.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let vp = dev.data.state.lock().unwrap().pipeline.viewport;
    unsafe {
        out.write_unaligned(D3dViewport9 {
            x: vp.x.max(0.0) as u32,
            y: vp.y.max(0.0) as u32,
            width: vp.width.max(1.0) as u32,
            height: vp.height.max(1.0) as u32,
            min_z: vp.min_depth,
            max_z: vp.max_depth,
        });
    }
    S_OK
}

unsafe extern "win64" fn dev9_set_mat(this: *mut c_void, m: *const D3dMaterial9) -> Hresult {
    if this.is_null() || m.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    dev.data.state.lock().unwrap().material = unsafe { m.read_unaligned() };
    S_OK
}

unsafe extern "win64" fn dev9_get_mat(this: *mut c_void, out: *mut D3dMaterial9) -> Hresult {
    if this.is_null() || out.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    unsafe { out.write_unaligned(dev.data.state.lock().unwrap().material) };
    S_OK
}

unsafe extern "win64" fn dev9_set_light(this: *mut c_void, idx: u32, l: *const D3dLight9) -> Hresult {
    if this.is_null() || l.is_null() {
        return D3DERR_INVALIDCALL;
    }
    if idx == 0 {
        let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
        dev.data.state.lock().unwrap().light0 = unsafe { l.read_unaligned() };
    }
    S_OK
}

unsafe extern "win64" fn dev9_get_light(this: *mut c_void, idx: u32, out: *mut D3dLight9) -> Hresult {
    if this.is_null() || out.is_null() || idx != 0 {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    unsafe { out.write_unaligned(dev.data.state.lock().unwrap().light0) };
    S_OK
}

unsafe extern "win64" fn dev9_light_enable(this: *mut c_void, idx: u32, enable: i32) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    if idx == 0 {
        let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
        dev.data.state.lock().unwrap().light0_enabled = enable != 0;
    }
    S_OK
}

unsafe extern "win64" fn dev9_get_light_enable(this: *mut c_void, idx: u32, out: *mut i32) -> Hresult {
    if this.is_null() || out.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let v = if idx == 0 && dev.data.state.lock().unwrap().light0_enabled { 1 } else { 0 };
    unsafe { out.write_unaligned(v) };
    S_OK
}

fn map_d3d9_blend(v: u32) -> BlendFactor {
    match v {
        1 => BlendFactor::Zero,
        2 => BlendFactor::One,
        3 => BlendFactor::SrcColor,
        4 => BlendFactor::InvSrcColor,
        5 => BlendFactor::SrcAlpha,
        6 => BlendFactor::InvSrcAlpha,
        7 => BlendFactor::DestAlpha,
        8 => BlendFactor::InvDestAlpha,
        9 => BlendFactor::DestColor,
        10 => BlendFactor::InvDestColor,
        _ => BlendFactor::One,
    }
}

fn map_d3d9_cmp(v: u32) -> CmpFunc {
    match v {
        1 => CmpFunc::Never,
        2 => CmpFunc::Less,
        3 => CmpFunc::Equal,
        4 => CmpFunc::LessEqual,
        5 => CmpFunc::Greater,
        6 => CmpFunc::NotEqual,
        7 => CmpFunc::GreaterEqual,
        _ => CmpFunc::Always,
    }
}

unsafe extern "win64" fn dev9_set_rs(this: *mut c_void, state: u32, val: u32) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    match state {
        7 => st.pipeline.depth_test = val != 0,
        8 => {
            st.pipeline.fill = if val == 2 {
                FillMode::Wireframe
            } else {
                FillMode::Solid
            }
        }
        14 => st.pipeline.depth_write = val != 0,
        19 => st.pipeline.src_blend = map_d3d9_blend(val),
        20 => st.pipeline.dst_blend = map_d3d9_blend(val),
        22 => {
            st.pipeline.cull = match val {
                1 => CullMode::None,
                2 => CullMode::Front,
                _ => CullMode::Back,
            }
        }
        23 => st.pipeline.depth_func = map_d3d9_cmp(val),
        24 => st.alpha_ref = (val & 0xFF) as u8,
        15 => st.alpha_test_enable = val != 0,
        27 => st.pipeline.blend_enable = val != 0,
        137 => st.lighting = val != 0,
        139 => {
            let a = ((val >> 24) & 0xFF) as f32 / 255.0;
            let r = ((val >> 16) & 0xFF) as f32 / 255.0;
            let g = ((val >> 8) & 0xFF) as f32 / 255.0;
            let b = (val & 0xFF) as f32 / 255.0;
            st.ambient = Vec4::new(r, g, b, a);
        }
        174 => {
            st.scissor_enable = val != 0;
            st.pipeline.scissor = if st.scissor_enable { st.scissor_rect } else { None };
        }
        207 => st.pipeline.src_alpha = map_d3d9_blend(val),
        208 => st.pipeline.dst_alpha = map_d3d9_blend(val),
        _ => {}
    }
    S_OK
}

unsafe extern "win64" fn dev9_get_rs(_t: *mut c_void, _s: u32, out: *mut u32) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(0) };
    }
    S_OK
}

unsafe extern "win64" fn dev9_set_texture(
    this: *mut c_void,
    stage: u32,
    tex: *mut c_void,
) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    if (stage as usize) < st.textures.len() {
        if tex.is_null() {
            st.textures[stage as usize] = None;
            st.gpu_textures[stage as usize] = None;
        } else {
            let t = unsafe { &*(tex as *const ComObj<IDirect3DTexture9Vtbl, Texture9Data>) };
            st.textures[stage as usize] = Some(t.data.surface.clone());
            st.gpu_textures[stage as usize] = t.data.gpu.clone();
        }
    }
    S_OK
}

unsafe extern "win64" fn dev9_set_sampler_state(
    this: *mut c_void,
    stage: u32,
    ty: u32,
    val: u32,
) -> Hresult {
    if this.is_null() || stage != 0 {
        return S_OK;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    let map_addr = |v: u32| match v {
        1 => AddressMode::Wrap,
        2 => AddressMode::Mirror,
        _ => AddressMode::Clamp,
    };
    match ty {
        1 => st.sampler.address_u = map_addr(val),
        2 => st.sampler.address_v = map_addr(val),
        5 | 6 => {
            st.sampler.filter = if val == 1 {
                FilterMode::Nearest
            } else {
                FilterMode::Linear
            };
        }
        _ => {}
    }
    S_OK
}

unsafe extern "win64" fn dev9_set_scissor(this: *mut c_void, r: *const D3dRect) -> Hresult {
    if this.is_null() || r.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let rr = unsafe { r.read_unaligned() };
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    st.scissor_rect = Some([rr.left, rr.top, rr.right, rr.bottom]);
    if st.scissor_enable {
        st.pipeline.scissor = st.scissor_rect;
    }
    S_OK
}

unsafe extern "win64" fn dev9_create_decl(
    _this: *mut c_void,
    els: *const D3dVertexElement9,
    out: *mut *mut c_void,
) -> Hresult {
    if out.is_null() || els.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let mut vec = Vec::new();
    for i in 0..64 {
        let e = unsafe { els.add(i).read_unaligned() };
        if e.stream == 0xFF {
            break;
        }
        vec.push(e);
    }
    let ptr = ComObj::into_raw(&IDIRECT3D_DECL9_VTBL, Decl9Data { elements: vec });
    unsafe { out.write_unaligned(ptr) };
    S_OK
}

unsafe extern "win64" fn dev9_set_decl(this: *mut c_void, decl: *mut c_void) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    if decl.is_null() {
        st.use_decl = false;
        st.decl.clear();
    } else {
        let d = unsafe { &*(decl as *const ComObj<IDirect3DDecl9Vtbl, Decl9Data>) };
        st.decl = d.data.elements.clone();
        st.use_decl = true;
    }
    S_OK
}

unsafe extern "win64" fn dev9_set_fvf(this: *mut c_void, fvf: u32) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    st.fvf = fvf;
    st.use_decl = false;
    S_OK
}

unsafe extern "win64" fn dev9_get_fvf(this: *mut c_void, out: *mut u32) -> Hresult {
    if this.is_null() || out.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    unsafe { out.write_unaligned(dev.data.state.lock().unwrap().fvf) };
    S_OK
}

unsafe extern "win64" fn dev9_set_stream(
    this: *mut c_void,
    stream: u32,
    vb: *mut c_void,
    off: u32,
    stride: u32,
) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    if (stream as usize) < st.streams.len() {
        st.streams[stream as usize] = if vb.is_null() {
            None
        } else {
            let b = unsafe { (&*(vb as *const ComObj<IDirect3DBuffer9Vtbl, Buffer9Data>)).data.inner.clone() };
            Some((b, off, stride))
        };
    }
    S_OK
}

unsafe extern "win64" fn dev9_set_indices(this: *mut c_void, ib: *mut c_void) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    st.indices = if ib.is_null() {
        None
    } else {
        Some(unsafe { (&*(ib as *const ComObj<IDirect3DBuffer9Vtbl, Buffer9Data>)).data.inner.clone() })
    };
    S_OK
}

unsafe extern "win64" fn dev9_create_vs(
    this: *mut c_void,
    fn_ptr: *const u32,
    out: *mut *mut c_void,
) -> Hresult {
    if this.is_null() || out.is_null() || fn_ptr.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let (tokens, input_decls) = read_d3d9_shader_tokens(fn_ptr);
    if tokens.is_empty() {
        return D3DERR_INVALIDCALL;
    }
    let ptr = ComObj::into_raw(
        &IDIRECT3D_SHADER9_VTBL,
        Shader9Data {
            device: this as usize,
            inner: Arc::new(Shader9Inner {
                tokens,
                input_decls,
                spirv: OnceLock::new(),
            }),
        },
    );
    unsafe { out.write_unaligned(ptr) };
    S_OK
}

unsafe extern "win64" fn dev9_set_vs(this: *mut c_void, vs: *mut c_void) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    st.vs = if vs.is_null() {
        None
    } else {
        Some(unsafe { (&*(vs as *const ComObj<IDirect3DShader9Vtbl, Shader9Data>)).data.inner.clone() })
    };
    S_OK
}

unsafe extern "win64" fn dev9_get_vs(this: *mut c_void, out: *mut *mut c_void) -> Hresult {
    if this.is_null() || out.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let vs = dev.data.state.lock().unwrap().vs.clone();
    let ptr = match vs {
        Some(inner) => ComObj::into_raw(&IDIRECT3D_SHADER9_VTBL, Shader9Data { device: this as usize, inner }),
        None => std::ptr::null_mut(),
    };
    unsafe { out.write_unaligned(ptr) };
    S_OK
}

unsafe extern "win64" fn dev9_set_vs_cf(
    this: *mut c_void,
    start_reg: u32,
    data: *const f32,
    vec4_count: u32,
) -> Hresult {
    if this.is_null() || data.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    for i in 0..vec4_count as usize {
        let slot = start_reg as usize + i;
        if slot >= st.vs_const_f.len() {
            break;
        }
        let base = i * 4;
        st.vs_const_f[slot] = unsafe {
            [
                *data.add(base),
                *data.add(base + 1),
                *data.add(base + 2),
                *data.add(base + 3),
            ]
        };
    }
    S_OK
}

unsafe extern "win64" fn dev9_get_vs_cf(
    this: *mut c_void,
    start_reg: u32,
    out: *mut f32,
    vec4_count: u32,
) -> Hresult {
    if this.is_null() || out.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let st = dev.data.state.lock().unwrap();
    for i in 0..vec4_count as usize {
        let v = st
            .vs_const_f
            .get(start_reg as usize + i)
            .copied()
            .unwrap_or([0.0; 4]);
        let base = i * 4;
        unsafe {
            out.add(base).write_unaligned(v[0]);
            out.add(base + 1).write_unaligned(v[1]);
            out.add(base + 2).write_unaligned(v[2]);
            out.add(base + 3).write_unaligned(v[3]);
        }
    }
    S_OK
}

unsafe extern "win64" fn dev9_create_ps(
    this: *mut c_void,
    fn_ptr: *const u32,
    out: *mut *mut c_void,
) -> Hresult {
    dev9_create_vs(this, fn_ptr, out)
}

unsafe extern "win64" fn dev9_set_ps(this: *mut c_void, ps: *mut c_void) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    st.ps = if ps.is_null() {
        None
    } else {
        Some(unsafe { (&*(ps as *const ComObj<IDirect3DShader9Vtbl, Shader9Data>)).data.inner.clone() })
    };
    S_OK
}

unsafe extern "win64" fn dev9_get_ps(this: *mut c_void, out: *mut *mut c_void) -> Hresult {
    if this.is_null() || out.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let ps = dev.data.state.lock().unwrap().ps.clone();
    let ptr = match ps {
        Some(inner) => ComObj::into_raw(&IDIRECT3D_SHADER9_VTBL, Shader9Data { device: this as usize, inner }),
        None => std::ptr::null_mut(),
    };
    unsafe { out.write_unaligned(ptr) };
    S_OK
}

unsafe extern "win64" fn dev9_set_ps_cf(
    this: *mut c_void,
    start_reg: u32,
    data: *const f32,
    vec4_count: u32,
) -> Hresult {
    if this.is_null() || data.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let mut st = dev.data.state.lock().unwrap();
    for i in 0..vec4_count as usize {
        let slot = start_reg as usize + i;
        if slot >= st.ps_const_f.len() {
            break;
        }
        let base = i * 4;
        st.ps_const_f[slot] = unsafe {
            [
                *data.add(base),
                *data.add(base + 1),
                *data.add(base + 2),
                *data.add(base + 3),
            ]
        };
    }
    S_OK
}

unsafe extern "win64" fn dev9_get_ps_cf(
    this: *mut c_void,
    start_reg: u32,
    out: *mut f32,
    vec4_count: u32,
) -> Hresult {
    if this.is_null() || out.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let st = dev.data.state.lock().unwrap();
    for i in 0..vec4_count as usize {
        let v = st
            .ps_const_f
            .get(start_reg as usize + i)
            .copied()
            .unwrap_or([0.0; 4]);
        let base = i * 4;
        unsafe {
            out.add(base).write_unaligned(v[0]);
            out.add(base + 1).write_unaligned(v[1]);
            out.add(base + 2).write_unaligned(v[2]);
            out.add(base + 3).write_unaligned(v[3]);
        }
    }
    S_OK
}

fn read_f32(b: &[u8], off: usize) -> f32 {
    b.get(off..off + 4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .unwrap_or(0.0)
}

fn read_d3dcolor(b: &[u8], off: usize) -> Vec4 {
    let c = b.get(off..off + 4).unwrap_or(&[255, 255, 255, 255]);
    // D3DCOLOR in little-endian memory is [B, G, R, A].
    Vec4::new(
        f32::from(c[2]) / 255.0,
        f32::from(c[1]) / 255.0,
        f32::from(c[0]) / 255.0,
        f32::from(c[3]) / 255.0,
    )
}

fn decode_fvf_vertex(buf: &[u8], off: usize, fvf: u32) -> (Vec4, bool, Vec4, Vec4, Vec4) {
    let mut cur = off;
    let is_rhw = (fvf & 0x004) != 0;
    let pos = if is_rhw {
        let p = Vec4::new(read_f32(buf, cur), read_f32(buf, cur + 4), read_f32(buf, cur + 8), read_f32(buf, cur + 12));
        cur += 16;
        p
    } else if (fvf & 0x002) != 0 {
        let p = Vec4::new(read_f32(buf, cur), read_f32(buf, cur + 4), read_f32(buf, cur + 8), 1.0);
        cur += 12;
        p
    } else {
        Vec4::new(0.0, 0.0, 0.0, 1.0)
    };
    let normal = if (fvf & 0x010) != 0 {
        let n = Vec4::new(read_f32(buf, cur), read_f32(buf, cur + 4), read_f32(buf, cur + 8), 0.0);
        cur += 12;
        n
    } else {
        Vec4::new(0.0, 0.0, -1.0, 0.0)
    };
    let color = if (fvf & 0x040) != 0 {
        let c = read_d3dcolor(buf, cur);
        cur += 4;
        c
    } else {
        Vec4::new(1.0, 1.0, 1.0, 1.0)
    };
    if (fvf & 0x080) != 0 {
        cur += 4;
    }
    let tex_count = (fvf & 0xF00) >> 8;
    let uv = if tex_count > 0 {
        Vec4::new(read_f32(buf, cur), read_f32(buf, cur + 4), 0.0, 0.0)
    } else {
        Vec4::ZERO
    };
    (pos, is_rhw, normal, color, uv)
}

fn prim_topo_and_count(ptype: u32, prim_count: u32) -> (Topology, usize) {
    match ptype {
        1 => (Topology::PointList, prim_count as usize),
        2 => (Topology::LineList, prim_count as usize * 2),
        3 => (Topology::LineStrip, prim_count as usize + 1),
        5 => (Topology::TriangleStrip, prim_count as usize + 2),
        6 => (Topology::TriangleList, prim_count as usize * 3), // fan expanded by caller
        _ => (Topology::TriangleList, prim_count as usize * 3),
    }
}

struct GpuIdxBind {
    ib: Arc<Buffer9Inner>,
    start_idx: u32,
    base_vert: i32,
}

fn ff_vs_spirv_cached() -> &'static (Vec<u32>, u64) {
    static CACHE: OnceLock<(Vec<u32>, u64)> = OnceLock::new();
    CACHE.get_or_init(|| {
        let w = spirv::build_d3d9_ff_vs_spirv();
        let h = vk_backend::hash_words(&w);
        (w, h)
    })
}

fn ff_ps_spirv_cached() -> &'static (Vec<u32>, u64) {
    static CACHE: OnceLock<(Vec<u32>, u64)> = OnceLock::new();
    CACHE.get_or_init(|| {
        let w = spirv::build_d3d9_ff_ps_spirv();
        let h = vk_backend::hash_words(&w);
        (w, h)
    })
}

fn d3d9_decl_type_to_vk(ty: u8) -> u32 {
    match ty {
        0 => VK_FORMAT_R32_SFLOAT,
        1 => VK_FORMAT_R32G32_SFLOAT,
        2 => VK_FORMAT_R32G32B32_SFLOAT,
        3 => VK_FORMAT_R32G32B32A32_SFLOAT,
        4 => VK_FORMAT_B8G8R8A8_UNORM,
        5 | 8 => VK_FORMAT_R8G8B8A8_UNORM,
        _ => VK_FORMAT_R32G32B32A32_SFLOAT,
    }
}

fn vec4_slice_as_bytes(v: &[[f32; 4]]) -> &[u8] {
    // SAFETY: `[[f32; 4]]` is plain POD float bytes with alignment 4.
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }
}

type FvfOffsets = (bool, Option<(u32, u32)>, Option<u32>, Option<u32>, Option<u32>);

fn fvf_offsets(fvf: u32) -> FvfOffsets {
    let mut cur = 0u32;
    let is_rhw = (fvf & 0x004) != 0;
    let pos = if is_rhw {
        cur += 16;
        Some((0, VK_FORMAT_R32G32B32A32_SFLOAT))
    } else if (fvf & 0x002) != 0 {
        cur += 12;
        Some((0, VK_FORMAT_R32G32B32_SFLOAT))
    } else {
        None
    };
    let norm = if (fvf & 0x010) != 0 {
        let o = cur;
        cur += 12;
        Some(o)
    } else {
        None
    };
    let diff = if (fvf & 0x040) != 0 {
        let o = cur;
        cur += 4;
        Some(o)
    } else {
        None
    };
    if (fvf & 0x080) != 0 {
        cur += 4;
    }
    let uv = if ((fvf & 0xF00) >> 8) > 0 {
        Some(cur)
    } else {
        None
    };
    (is_rhw, pos, norm, diff, uv)
}

#[allow(clippy::too_many_arguments)]
fn draw_d3d9_common(
    dev: &ComObj<IDirect3DDevice9Vtbl, Device9Data>,
    ptype: u32,
    prim_count: u32,
    up_verts: Option<&[u8]>,
    up_stride: u32,
    indices: Option<&[u32]>,
    gpu_ib: Option<GpuIdxBind>,
    base_vertex: usize,
) -> Hresult {
    if prim_count == 0 {
        return S_OK;
    }

    if let Some(gpu) = GpuContext::get() {
        let snap = {
            let st = dev.data.state.lock().unwrap();
            let stream0 = if up_verts.is_none() {
                st.streams[0].clone()
            } else {
                None
            };
            let has_vb = up_verts.is_some() || stream0.as_ref().is_some_and(|(b, _, _)| b.gpu.is_some());
            if let (Some(grt), true) = (st.gpu_rt.clone(), has_vb) {
                Some((
                    grt,
                    st.gpu_depth.clone(),
                    st.pipeline.clone(),
                    st.world.mul_mat(&st.view).mul_mat(&st.proj),
                    st.world,
                    st.lighting,
                    st.ambient,
                    st.light0,
                    st.light0_enabled,
                    st.alpha_test_enable,
                    st.alpha_ref,
                    st.fvf,
                    st.decl.clone(),
                    st.use_decl,
                    stream0,
                    st.gpu_textures[0].clone(),
                    st.sampler.clone(),
                    st.vs.clone(),
                    st.ps.clone(),
                    st.vs_const_f.clone(),
                    st.ps_const_f.clone(),
                ))
            } else {
                None
            }
        };

        if let Some((
            grt,
            gds,
            pipe,
            mvp,
            world,
            lighting,
            ambient,
            light0,
            light0_en,
            alpha_test_en,
            alpha_ref,
            fvf,
            decl,
            use_decl,
            stream0,
            tex0_gpu,
            sampler,
            custom_vs,
            custom_ps,
            vs_cf,
            ps_cf,
        )) = snap
        {
            let (topo, vert_count) = prim_topo_and_count(ptype, prim_count);
            if vert_count == 0 {
                return S_OK;
            }
            let expanded_fan: Option<Vec<u32>> = if ptype == 6 && gpu_ib.is_none() {
                let mut v = Vec::with_capacity(prim_count as usize * 3);
                for k in 0..prim_count as usize {
                    let idx = |n: usize| -> u32 {
                        indices.map(|s| s[n]).unwrap_or((base_vertex + n) as u32)
                    };
                    v.push(idx(0));
                    v.push(idx(k + 1));
                    v.push(idx(k + 2));
                }
                Some(v)
            } else {
                None
            };

            let (vb_bind_stride, vb_bind_src) = if let Some(up) = up_verts {
                (up_stride, GpuBufferSource::Slice(up))
            } else if let Some((ref buf, off, stride)) = stream0 {
                if let Some(ref gb) = buf.gpu {
                    (stride, GpuBufferSource::Buffer(gb, off as usize))
                } else {
                    return S_OK;
                }
            } else {
                return S_OK;
            };

            let custom_vs_compiled = custom_vs.as_ref().and_then(|s| s.compile_spirv());
            let custom_ps_compiled = custom_ps.as_ref().and_then(|s| s.compile_spirv());

            let mut is_rhw = false;
            let mut attrs = Vec::with_capacity(8);

            if let Some(vs_sh) = custom_vs.as_ref().filter(|_| custom_vs_compiled.is_some()) {
                if use_decl && !decl.is_empty() {
                    if vs_sh.input_decls.is_empty() {
                        for (i, el) in decl.iter().enumerate() {
                            attrs.push(GpuVertexAttr {
                                location: i as u32,
                                binding: el.stream as u32,
                                vk_format: d3d9_decl_type_to_vk(el.ty),
                                offset: u32::from(el.offset),
                            });
                        }
                    } else {
                        for &(usage, uidx, reg) in &vs_sh.input_decls {
                            if let Some(el) = decl.iter().find(|e| e.usage == usage && e.usage_index == uidx) {
                                attrs.push(GpuVertexAttr {
                                    location: reg,
                                    binding: 0,
                                    vk_format: d3d9_decl_type_to_vk(el.ty),
                                    offset: u32::from(el.offset),
                                });
                            } else {
                                attrs.push(GpuVertexAttr {
                                    location: reg,
                                    binding: 15,
                                    vk_format: VK_FORMAT_R32G32B32A32_SFLOAT,
                                    offset: 32,
                                });
                            }
                        }
                    }
                } else {
                    let (_rhw, pos, norm, diff, uv) = fvf_offsets(fvf);
                    if vs_sh.input_decls.is_empty() {
                        let mut loc = 0u32;
                        if let Some((off, fmt)) = pos {
                            attrs.push(GpuVertexAttr { location: loc, binding: 0, vk_format: fmt, offset: off });
                            loc += 1;
                        }
                        if let Some(off) = norm {
                            attrs.push(GpuVertexAttr { location: loc, binding: 0, vk_format: VK_FORMAT_R32G32B32_SFLOAT, offset: off });
                            loc += 1;
                        }
                        if let Some(off) = diff {
                            attrs.push(GpuVertexAttr { location: loc, binding: 0, vk_format: VK_FORMAT_B8G8R8A8_UNORM, offset: off });
                            loc += 1;
                        }
                        if let Some(off) = uv {
                            attrs.push(GpuVertexAttr { location: loc, binding: 0, vk_format: VK_FORMAT_R32G32_SFLOAT, offset: off });
                        }
                    } else {
                        for &(usage, _uidx, reg) in &vs_sh.input_decls {
                            let hit = match usage {
                                0 | 9 => pos.map(|(o, f)| (0u32, f, o)),
                                3 => norm.map(|o| (0u32, VK_FORMAT_R32G32B32_SFLOAT, o)),
                                10 => diff.map(|o| (0u32, VK_FORMAT_B8G8R8A8_UNORM, o)),
                                5 => uv.map(|o| (0u32, VK_FORMAT_R32G32_SFLOAT, o)),
                                _ => None,
                            };
                            let (binding, vk_format, offset) =
                                hit.unwrap_or((15, VK_FORMAT_R32G32B32A32_SFLOAT, 32));
                            attrs.push(GpuVertexAttr {
                                location: reg,
                                binding,
                                vk_format,
                                offset,
                            });
                        }
                    }
                }
            } else {
                // FFP VS expects loc 0=pos, loc 1=normal, loc 2=color, loc 3=uv
                if use_decl && !decl.is_empty() {
                    let mut got = [false; 4];
                    for el in &decl {
                        let slot = match el.usage {
                            0 => Some(0),
                            9 => {
                                is_rhw = true;
                                Some(0)
                            }
                            3 => Some(1),
                            10 if el.usage_index == 0 => Some(2),
                            5 if el.usage_index == 0 => Some(3),
                            _ => None,
                        };
                        if let Some(loc) = slot {
                            got[loc] = true;
                            attrs.push(GpuVertexAttr {
                                location: loc as u32,
                                binding: 0,
                                vk_format: d3d9_decl_type_to_vk(el.ty),
                                offset: u32::from(el.offset),
                            });
                        }
                    }
                    let defaults = [
                        (0u32, 32u32),
                        (1u32, 0u32),
                        (2u32, 16u32),
                        (3u32, 32u32),
                    ];
                    for &(loc, off) in &defaults {
                        if !got[loc as usize] {
                            attrs.push(GpuVertexAttr {
                                location: loc,
                                binding: 15,
                                vk_format: VK_FORMAT_R32G32B32A32_SFLOAT,
                                offset: off,
                            });
                        }
                    }
                } else {
                    let (rhw, pos, norm, diff, uv) = fvf_offsets(fvf);
                    is_rhw = rhw;
                    if let Some((off, fmt)) = pos {
                        attrs.push(GpuVertexAttr { location: 0, binding: 0, vk_format: fmt, offset: off });
                    } else {
                        attrs.push(GpuVertexAttr { location: 0, binding: 15, vk_format: VK_FORMAT_R32G32B32A32_SFLOAT, offset: 32 });
                    }
                    if let Some(off) = norm {
                        attrs.push(GpuVertexAttr { location: 1, binding: 0, vk_format: VK_FORMAT_R32G32B32_SFLOAT, offset: off });
                    } else {
                        attrs.push(GpuVertexAttr { location: 1, binding: 15, vk_format: VK_FORMAT_R32G32B32A32_SFLOAT, offset: 0 });
                    }
                    if let Some(off) = diff {
                        attrs.push(GpuVertexAttr { location: 2, binding: 0, vk_format: VK_FORMAT_B8G8R8A8_UNORM, offset: off });
                    } else {
                        attrs.push(GpuVertexAttr { location: 2, binding: 15, vk_format: VK_FORMAT_R32G32B32A32_SFLOAT, offset: 16 });
                    }
                    if let Some(off) = uv {
                        attrs.push(GpuVertexAttr { location: 3, binding: 0, vk_format: VK_FORMAT_R32G32_SFLOAT, offset: off });
                    } else {
                        attrs.push(GpuVertexAttr { location: 3, binding: 15, vk_format: VK_FORMAT_R32G32B32A32_SFLOAT, offset: 32 });
                    }
                }
            }

            let mut ffp_vs_ubo = [0.0f32; 64];
            ffp_vs_ubo[0..16].copy_from_slice(&mvp.0);
            ffp_vs_ubo[16..32].copy_from_slice(&world.0);
            ffp_vs_ubo[32] = pipe.viewport.width.max(1.0);
            ffp_vs_ubo[33] = pipe.viewport.height.max(1.0);
            ffp_vs_ubo[34] = if is_rhw { 1.0 } else { 0.0 };
            ffp_vs_ubo[35] = if lighting && light0_en { 1.0 } else { 0.0 };
            ffp_vs_ubo[36..40].copy_from_slice(&[ambient.x, ambient.y, ambient.z, ambient.w]);
            let lx = -light0.direction[0];
            let ly = -light0.direction[1];
            let lz = -light0.direction[2];
            let llen = (lx * lx + ly * ly + lz * lz).sqrt().max(1e-6);
            ffp_vs_ubo[40..44].copy_from_slice(&[lx / llen, ly / llen, lz / llen, 0.0]);
            ffp_vs_ubo[44..48].copy_from_slice(&light0.diffuse);

            let ffp_ps_ubo: [f32; 16] = [
                if tex0_gpu.is_some() { 1.0 } else { 0.0 },
                if alpha_test_en { 1.0 } else { 0.0 },
                f32::from(alpha_ref) / 255.0,
                0.0,
                0.0, 0.0, 0.0, 0.0,
                0.0, 0.0, 0.0, 0.0,
                0.0, 0.0, 0.0, 0.0,
            ];

            let ffp_vs = ff_vs_spirv_cached();
            let ffp_ps = ff_ps_spirv_cached();
            let (vs_spirv, vs_hash, vs_ubo_bytes) = if let Some((w, h)) = custom_vs_compiled {
                (w.as_slice(), *h, vec4_slice_as_bytes(&vs_cf))
            } else {
                let bytes = unsafe {
                    std::slice::from_raw_parts(ffp_vs_ubo.as_ptr() as *const u8, std::mem::size_of_val(&ffp_vs_ubo))
                };
                (ffp_vs.0.as_slice(), ffp_vs.1, bytes)
            };
            let (ps_spirv, ps_hash, ps_ubo_bytes) = if let Some((w, h)) = custom_ps_compiled {
                (w.as_slice(), *h, vec4_slice_as_bytes(&ps_cf))
            } else {
                let bytes = unsafe {
                    std::slice::from_raw_parts(ffp_ps_ubo.as_ptr() as *const u8, std::mem::size_of_val(&ffp_ps_ubo))
                };
                (ffp_ps.0.as_slice(), ffp_ps.1, bytes)
            };

            let ib_bytes: Option<&[u8]>;
            let (ib_param, first_index, vertex_offset, first_vertex) = if let Some(ref fan) = expanded_fan {
                ib_bytes = Some(unsafe {
                    std::slice::from_raw_parts(fan.as_ptr() as *const u8, std::mem::size_of_val(fan.as_slice()))
                });
                (Some((GpuBufferSource::Slice(ib_bytes.unwrap()), false)), 0, 0, 0)
            } else if let Some(idxs) = indices {
                ib_bytes = Some(unsafe {
                    std::slice::from_raw_parts(idxs.as_ptr() as *const u8, std::mem::size_of_val(idxs))
                });
                (Some((GpuBufferSource::Slice(ib_bytes.unwrap()), false)), 0, 0, 0)
            } else if let Some(ref gib) = gpu_ib {
                if let Some(ref gb) = gib.ib.gpu {
                    let is_16 = gib.ib.format == 101;
                    (Some((GpuBufferSource::Buffer(gb, 0), is_16)), gib.start_idx, gib.base_vert, 0)
                } else {
                    return S_OK;
                }
            } else {
                (None, 0, 0, base_vertex as u32)
            };

            let vbs = [Some(GpuVertexBufferBind {
                src: vb_bind_src,
                stride: vb_bind_stride,
            })];
            let vs_cbs = [vs_ubo_bytes];
            let ps_cbs = [ps_ubo_bytes];
            let textures = [tex0_gpu.as_deref()];
            let samplers = [sampler];

            gpu.draw(&GpuDrawCmd {
                rtv: &grt,
                dsv: gds.as_deref(),
                vs_spirv,
                vs_hash,
                ps_spirv,
                ps_hash,
                topology: topo,
                attrs: &attrs,
                vbs: &vbs,
                ib: ib_param,
                vs_cbs: &vs_cbs,
                ps_cbs: &ps_cbs,
                textures: &textures,
                samplers: &samplers,
                viewport: (
                    pipe.viewport.x,
                    pipe.viewport.y,
                    pipe.viewport.width,
                    pipe.viewport.height,
                    pipe.viewport.min_depth,
                    pipe.viewport.max_depth,
                ),
                scissor: pipe.scissor,
                raster: GpuRasterState {
                    fill_mode: pipe.fill,
                    cull_mode: pipe.cull,
                    front_ccw: pipe.front_ccw,
                },
                depth: GpuDepthState {
                    test: pipe.depth_test,
                    write: pipe.depth_write,
                    func: pipe.depth_func,
                },
                blend: GpuBlendState {
                    enable: pipe.blend_enable,
                    src_color: pipe.src_blend,
                    dst_color: pipe.dst_blend,
                    src_alpha: pipe.src_alpha,
                    dst_alpha: pipe.dst_alpha,
                    write_mask: 0xF,
                },
                count: vert_count as u32,
                first_vertex,
                vertex_offset,
                first_index,
                instance_count: 1,
                first_instance: 0,
            });
            return S_OK;
        }
    }

    let (
        rt,
        ds,
        pipe,
        mvp,
        world,
        lighting,
        ambient,
        light0,
        light0_en,
        fvf,
        decl,
        use_decl,
        vb_opt,
        tex0_opt,
        sampler,
    ) = {
        let st = dev.data.state.lock().unwrap();
        let vb_opt = if up_verts.is_none() {
            st.streams[0]
                .as_ref()
                .map(|(b, off, stride)| (b.data.lock().unwrap().clone(), *off as usize, *stride as usize))
        } else {
            None
        };
        (
            st.render_target.clone(),
            st.depth.clone(),
            st.pipeline.clone(),
            st.world.mul_mat(&st.view).mul_mat(&st.proj),
            st.world,
            st.lighting,
            st.ambient,
            st.light0,
            st.light0_enabled,
            st.fvf,
            st.decl.clone(),
            st.use_decl,
            vb_opt,
            st.textures[0].as_ref().map(|t| t.lock().unwrap().clone()),
            st.sampler.clone(),
        )
    };

    let (topo, vert_count) = prim_topo_and_count(ptype, prim_count);
    let expanded_fan: Option<Vec<u32>> = if ptype == 6 {
        let mut v = Vec::with_capacity(prim_count as usize * 3);
        for k in 0..prim_count as usize {
            let idx = |n: usize| -> u32 {
                indices.map(|s| s[n]).unwrap_or((base_vertex + n) as u32)
            };
            v.push(idx(0));
            v.push(idx(k + 1));
            v.push(idx(k + 2));
        }
        Some(v)
    } else {
        None
    };

    let final_indices = expanded_fan.as_deref().or(indices);
    let (vbytes, base_off, stride) = if let Some(up) = up_verts {
        (up, 0usize, up_stride as usize)
    } else if let Some((ref buf, off, st_sz)) = vb_opt {
        (buf.as_slice(), off, st_sz)
    } else {
        return S_OK;
    };

    let vs_fn = |vert_idx: usize| -> VsOutput {
        let idx = if final_indices.is_some() { vert_idx } else { base_vertex + vert_idx };
        let voff = base_off + idx * stride;
        let (pos_in, is_rhw, normal, mut col, uv) = if use_decl && !decl.is_empty() {
            let mut p = Vec4::new(0.0, 0.0, 0.0, 1.0);
            let mut n = Vec4::new(0.0, 0.0, -1.0, 0.0);
            let mut c = Vec4::new(1.0, 1.0, 1.0, 1.0);
            let mut t = Vec4::ZERO;
            let mut rhw = false;
            for el in &decl {
                let eo = voff + el.offset as usize;
                match el.usage {
                    0 => {
                        p = Vec4::new(read_f32(vbytes, eo), read_f32(vbytes, eo + 4), read_f32(vbytes, eo + 8), 1.0);
                    }
                    9 => {
                        rhw = true;
                        p = Vec4::new(read_f32(vbytes, eo), read_f32(vbytes, eo + 4), read_f32(vbytes, eo + 8), read_f32(vbytes, eo + 12));
                    }
                    3 => {
                        n = Vec4::new(read_f32(vbytes, eo), read_f32(vbytes, eo + 4), read_f32(vbytes, eo + 8), 0.0);
                    }
                    10 => {
                        if el.ty == 4 {
                            c = read_d3dcolor(vbytes, eo);
                        } else {
                            c = Vec4::new(read_f32(vbytes, eo), read_f32(vbytes, eo + 4), read_f32(vbytes, eo + 8), read_f32(vbytes, eo + 12));
                        }
                    }
                    5 => {
                        t = Vec4::new(read_f32(vbytes, eo), read_f32(vbytes, eo + 4), 0.0, 0.0);
                    }
                    _ => {}
                }
            }
            (p, rhw, n, c, t)
        } else {
            decode_fvf_vertex(vbytes, voff, fvf)
        };

        let out_pos = if is_rhw {
            let ndc_x = (pos_in.x / pipe.viewport.width.max(1.0)) * 2.0 - 1.0;
            let ndc_y = 1.0 - (pos_in.y / pipe.viewport.height.max(1.0)) * 2.0;
            Vec4::new(ndc_x, ndc_y, pos_in.z, 1.0)
        } else {
            mvp.mul_row_vec4(pos_in)
        };

        if lighting && light0_en {
            let wn = world.mul_row_vec4(normal);
            let len = (wn.x * wn.x + wn.y * wn.y + wn.z * wn.z).sqrt().max(1e-6);
            let n = Vec4::new(wn.x / len, wn.y / len, wn.z / len, 0.0);
            let ld = Vec4::new(-light0.direction[0], -light0.direction[1], -light0.direction[2], 0.0);
            let llen = (ld.x * ld.x + ld.y * ld.y + ld.z * ld.z).sqrt().max(1e-6);
            let ndotl = (n.dot3(Vec4::new(ld.x / llen, ld.y / llen, ld.z / llen, 0.0))).max(0.0);
            col = Vec4::new(
                (ambient.x + light0.diffuse[0] * ndotl).clamp(0.0, 1.0),
                (ambient.y + light0.diffuse[1] * ndotl).clamp(0.0, 1.0),
                (ambient.z + light0.diffuse[2] * ndotl).clamp(0.0, 1.0),
                col.w,
            );
        }

        let mut vars = [Vec4::ZERO; MAX_VARYINGS];
        vars[0] = col;
        vars[1] = uv;
        VsOutput { pos: out_pos, varyings: vars }
    };

    let ps_fn = |vars: &[Vec4; MAX_VARYINGS]| -> Option<Vec4> {
        let mut c = vars[0];
        if let Some(ref tex) = tex0_opt {
            let t = tex.sample(vars[1].x, vars[1].y, &sampler);
            c = c.mul(t);
        }
        Some(c)
    };

    let mut target = rt.lock().unwrap();
    let mut depth_guard = ds.lock().unwrap();
    draw_primitives(
        &mut target,
        Some(&mut depth_guard),
        &pipe,
        topo,
        final_indices,
        vert_count,
        &vs_fn,
        &ps_fn,
    );
    S_OK
}

unsafe extern "win64" fn dev9_draw_prim(
    this: *mut c_void,
    ptype: u32,
    start_vert: u32,
    prim_count: u32,
) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    draw_d3d9_common(dev, ptype, prim_count, None, 0, None, None, start_vert as usize)
}

unsafe extern "win64" fn dev9_draw_idx_prim(
    this: *mut c_void,
    ptype: u32,
    base_vert: i32,
    _min_v: u32,
    _num_v: u32,
    start_idx: u32,
    prim_count: u32,
) -> Hresult {
    if this.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let ib_opt = dev.data.state.lock().unwrap().indices.clone();
    let Some(ib) = ib_opt else {
        return S_OK;
    };
    if GpuContext::get().is_some() && ptype != 6 && ib.gpu.is_some() {
        return draw_d3d9_common(
            dev,
            ptype,
            prim_count,
            None,
            0,
            None,
            Some(GpuIdxBind {
                ib,
                start_idx,
                base_vert,
            }),
            0,
        );
    }
    let (_, count) = prim_topo_and_count(ptype, prim_count);
    let raw = ib.data.lock().unwrap();
    let is_16 = ib.format == 101;
    let stride = if is_16 { 2 } else { 4 };
    let mut idxs = Vec::with_capacity(count);
    for i in 0..count {
        let off = (start_idx as usize + i) * stride;
        let v = if is_16 {
            raw.get(off..off + 2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]) as i64)
                .unwrap_or(0)
        } else {
            raw.get(off..off + 4)
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as i64)
                .unwrap_or(0)
        };
        idxs.push((v + base_vert as i64).max(0) as u32);
    }
    drop(raw);
    draw_d3d9_common(dev, ptype, prim_count, None, 0, Some(&idxs), None, 0)
}

unsafe extern "win64" fn dev9_draw_prim_up(
    this: *mut c_void,
    ptype: u32,
    prim_count: u32,
    data: *const c_void,
    stride: u32,
) -> Hresult {
    if this.is_null() || data.is_null() || stride == 0 {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let (_, count) = prim_topo_and_count(ptype, prim_count);
    let bytes = unsafe { std::slice::from_raw_parts(data as *const u8, count * stride as usize) };
    draw_d3d9_common(dev, ptype, prim_count, Some(bytes), stride, None, None, 0)
}

unsafe extern "win64" fn dev9_draw_idx_prim_up(
    this: *mut c_void,
    ptype: u32,
    _min_v: u32,
    num_v: u32,
    prim_count: u32,
    idx_data: *const c_void,
    idx_fmt: u32,
    vert_data: *const c_void,
    stride: u32,
) -> Hresult {
    if this.is_null() || idx_data.is_null() || vert_data.is_null() || stride == 0 {
        return D3DERR_INVALIDCALL;
    }
    let dev = unsafe { &*(this as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>) };
    let (_, count) = prim_topo_and_count(ptype, prim_count);
    let is_16 = idx_fmt == 101;
    let istride = if is_16 { 2 } else { 4 };
    let raw_i = unsafe { std::slice::from_raw_parts(idx_data as *const u8, count * istride) };
    let mut idxs = Vec::with_capacity(count);
    let mut max_idx = num_v as usize;
    for i in 0..count {
        let off = i * istride;
        let v = if is_16 {
            u16::from_le_bytes([raw_i[off], raw_i[off + 1]]) as u32
        } else {
            u32::from_le_bytes([raw_i[off], raw_i[off + 1], raw_i[off + 2], raw_i[off + 3]])
        };
        max_idx = max_idx.max(v as usize + 1);
        idxs.push(v);
    }
    let vbytes = unsafe { std::slice::from_raw_parts(vert_data as *const u8, max_idx * stride as usize) };
    draw_d3d9_common(dev, ptype, prim_count, Some(vbytes), stride, Some(&idxs), None, 0)
}

unsafe extern "win64" fn dev9_stub_ok(_t: *mut c_void) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_zero(_t: *mut c_void) -> u32 {
    1
}
unsafe extern "win64" fn dev9_stub_ptr2(_t: *mut c_void, _a: *mut D3dPresentParameters, _b: *mut *mut c_void) -> Hresult {
    D3DERR_INVALIDCALL
}
unsafe extern "win64" fn dev9_stub_u_ptr(_t: *mut c_void, _a: u32, _b: *mut *mut c_void) -> Hresult {
    D3DERR_INVALIDCALL
}
unsafe extern "win64" fn dev9_stub_u_p(_t: *mut c_void, _a: u32, _b: *mut c_void) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_2(_t: *mut c_void, _a: u32, _b: u32, _c: *mut c_void) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_pos(_t: *mut c_void, _a: i32, _b: i32, _c: u32) {}
unsafe extern "win64" fn dev9_stub_bool(_t: *mut c_void, _a: i32) -> i32 {
    0
}
unsafe extern "win64" fn dev9_stub_2void(_t: *mut c_void, _a: u32, _b: u32, _c: *const c_void) {}
unsafe extern "win64" fn dev9_stub_1m(_t: *mut c_void, _a: u32, _b: *mut c_void) {}
unsafe extern "win64" fn dev9_stub_p_out(_t: *mut c_void, out: *mut *mut c_void) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    S_OK
}
unsafe extern "win64" fn dev9_stub_3u(_t: *mut c_void, _a: u32, _b: u32, _c: u32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_2u(_t: *mut c_void, _a: u32, _b: u32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_2u_mu(_t: *mut c_void, _a: u32, _b: u32, _c: *mut u32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_i32_m(_t: *mut c_void, _a: u32, _b: *const i32, _c: u32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_i32_o(_t: *mut c_void, _a: u32, _b: *mut i32, _c: u32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_f32_2(_t: *mut c_void, _a: u32, _b: *const f32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_f32_2o(_t: *mut c_void, _a: u32, _b: *mut f32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_rect_o(_t: *mut c_void, _a: *mut D3dRect) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_f32_0(_t: *mut c_void) -> f32 {
    0.0
}
unsafe extern "win64" fn dev9_stub_f32_1(_t: *mut c_void, _f: f32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_u(_t: *mut c_void, _u: u32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_i(_t: *mut c_void, _i: i32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_i0(_t: *mut c_void) -> i32 {
    0
}
unsafe extern "win64" fn dev9_stub_u_mu(_t: *mut c_void, _a: u32, _b: *mut u32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev9_stub_mu(_t: *mut c_void, out: *mut u32) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(1) };
    }
    S_OK
}
unsafe extern "win64" fn dev9_stub_stream_get(
    _t: *mut c_void,
    _s: u32,
    out: *mut *mut c_void,
    _off: *mut u32,
    _str: *mut u32,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    S_OK
}
unsafe extern "win64" fn dev9_stub_ptr_set(_t: *mut c_void, _p: *mut c_void) -> Hresult {
    S_OK
}

static IDIRECT3D_DEVICE9_VTBL: IDirect3DDevice9Vtbl = IDirect3DDevice9Vtbl {
    query_interface: dev9_qi,
    add_ref: add_ref::<IDirect3DDevice9Vtbl, Device9Data>,
    release: dev9_release,
    test_cooperative_level: dev9_ok,
    get_available_texture_mem: dev9_vram,
    evict_managed_resources: dev9_ok,
    get_direct3d: dev9_get_d3d,
    get_device_caps: dev9_get_caps,
    get_display_mode: dev9_get_mode,
    get_creation_parameters: dev9_stub_ptr_set,
    set_cursor_props: dev9_stub_2,
    set_cursor_pos: dev9_stub_pos,
    show_cursor: dev9_stub_bool,
    create_additional_swap_chain: dev9_stub_ptr2,
    get_swap_chain: dev9_stub_u_ptr,
    get_number_of_swap_chains: dev9_stub_zero,
    reset: dev9_reset,
    present: dev9_present,
    get_back_buffer: dev9_get_back_buffer,
    get_raster_status: dev9_stub_u_p,
    set_dialog_box_mode: dev9_stub_i,
    set_gamma_ramp: dev9_stub_2void,
    get_gamma_ramp: dev9_stub_1m,
    create_texture: dev9_create_texture,
    create_vol_tex: dev9_stub_ok,
    create_cube_tex: dev9_stub_ok,
    create_vertex_buffer: dev9_create_vb,
    create_index_buffer: dev9_create_ib,
    create_rt: dev9_stub_ok,
    create_ds: dev9_stub_ok,
    update_surface: dev9_stub_ok,
    update_texture: dev9_stub_ok,
    get_rt_data: dev9_stub_ok,
    get_fb_data: dev9_stub_ok,
    stretch_rect: dev9_stub_ok,
    color_fill: dev9_stub_ok,
    create_offscreen: dev9_stub_ok,
    set_render_target: dev9_set_rt,
    get_render_target: dev9_get_rt,
    set_depth_stencil_surface: dev9_stub_ptr_set,
    get_depth_stencil_surface: dev9_stub_p_out,
    begin_scene: dev9_ok,
    end_scene: dev9_end_scene,
    clear: dev9_clear,
    set_transform: dev9_set_transform,
    get_transform: dev9_get_transform,
    multiply_transform: dev9_mul_transform,
    set_viewport: dev9_set_vp,
    get_viewport: dev9_get_vp,
    set_material: dev9_set_mat,
    get_material: dev9_get_mat,
    set_light: dev9_set_light,
    get_light: dev9_get_light,
    light_enable: dev9_light_enable,
    get_light_enable: dev9_get_light_enable,
    set_clip_plane: dev9_stub_f32_2,
    get_clip_plane: dev9_stub_f32_2o,
    set_render_state: dev9_set_rs,
    get_render_state: dev9_get_rs,
    create_sb: dev9_stub_ok,
    begin_sb: dev9_stub_ok,
    end_sb: dev9_stub_ok,
    set_clip_status: dev9_stub_ok,
    get_clip_status: dev9_stub_ok,
    get_texture: dev9_stub_u_ptr,
    set_texture: dev9_set_texture,
    get_tss: dev9_stub_2u_mu,
    set_tss: dev9_stub_3u,
    get_sampler_state: dev9_stub_2u_mu,
    set_sampler_state: dev9_set_sampler_state,
    validate_device: dev9_stub_mu,
    set_pal: dev9_stub_ok,
    get_pal: dev9_stub_ok,
    set_cur_pal: dev9_stub_ok,
    get_cur_pal: dev9_stub_ok,
    set_scissor_rect: dev9_set_scissor,
    get_scissor_rect: dev9_stub_rect_o,
    set_sw_vp: dev9_stub_i,
    get_sw_vp: dev9_stub_i0,
    set_npatch: dev9_stub_f32_1,
    get_npatch: dev9_stub_f32_0,
    draw_primitive: dev9_draw_prim,
    draw_indexed_primitive: dev9_draw_idx_prim,
    draw_primitive_up: dev9_draw_prim_up,
    draw_indexed_primitive_up: dev9_draw_idx_prim_up,
    process_vertices: dev9_stub_ok,
    create_vertex_declaration: dev9_create_decl,
    set_vertex_declaration: dev9_set_decl,
    get_vertex_declaration: dev9_stub_p_out,
    set_fvf: dev9_set_fvf,
    get_fvf: dev9_get_fvf,
    create_vs: dev9_create_vs,
    set_vs: dev9_set_vs,
    get_vs: dev9_get_vs,
    set_vs_cf: dev9_set_vs_cf,
    get_vs_cf: dev9_get_vs_cf,
    set_vs_ci: dev9_stub_i32_m,
    get_vs_ci: dev9_stub_i32_o,
    set_vs_cb: dev9_stub_i32_m,
    get_vs_cb: dev9_stub_i32_o,
    set_stream_source: dev9_set_stream,
    get_stream_source: dev9_stub_stream_get,
    set_stream_freq: dev9_stub_2u,
    get_stream_freq: dev9_stub_u_mu,
    set_indices: dev9_set_indices,
    get_indices: dev9_stub_p_out,
    create_ps: dev9_create_ps,
    set_ps: dev9_set_ps,
    get_ps: dev9_get_ps,
    set_ps_cf: dev9_set_ps_cf,
    get_ps_cf: dev9_get_ps_cf,
    set_ps_ci: dev9_stub_i32_m,
    get_ps_ci: dev9_stub_i32_o,
    set_ps_cb: dev9_stub_i32_m,
    get_ps_cb: dev9_stub_i32_o,
    draw_rect_patch: dev9_stub_ok,
    draw_tri_patch: dev9_stub_ok,
    delete_patch: dev9_stub_u,
    create_query: dev9_stub_u_ptr,
};

// ---------------------------------------------------------------- IDirect3D9 Implementation

unsafe extern "win64" fn d3d9_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { query_iids::<IDirect3D9Vtbl, Direct3D9Data>(this, riid, ppv, &[IID_IDIRECT3D9]) }
}

unsafe extern "win64" fn d3d9_reg_sw(_t: *mut c_void, _p: *mut c_void) -> Hresult {
    S_OK
}
unsafe extern "win64" fn d3d9_adapter_count(_t: *mut c_void) -> u32 {
    1
}

unsafe extern "win64" fn d3d9_adapter_ident(
    _t: *mut c_void,
    adapter: u32,
    _flags: u32,
    ident: *mut D3dAdapterIdentifier9,
) -> Hresult {
    if ident.is_null() || adapter != 0 {
        return D3DERR_INVALIDCALL;
    }
    let info = crate::gfx::vulkan::query_adapter_info();
    let (name, vid, did) = match info {
        Some(a) => (a.name, a.vendor_id, a.device_id),
        None => ("Verdigris D3D9 Adapter".into(), 0x1414, 0x008C),
    };
    let mut out = D3dAdapterIdentifier9 {
        driver: [0; 512],
        description: [0; 512],
        device_name: [0; 32],
        driver_version_low: 1,
        driver_version_high: 9,
        vendor_id: vid,
        device_id: did,
        sub_sys_id: 0,
        revision: 1,
        device_identifier: IID_IDIRECT3D9,
        whql_level: 1,
    };
    for (dst, &b) in out.description.iter_mut().zip(name.as_bytes()) {
        *dst = b;
    }
    for (dst, &b) in out.driver.iter_mut().zip(b"verdigrisd3d9.dll") {
        *dst = b;
    }
    for (dst, &b) in out.device_name.iter_mut().zip(b"\\\\.\\DISPLAY1") {
        *dst = b;
    }
    unsafe { ident.write_unaligned(out) };
    S_OK
}

unsafe extern "win64" fn d3d9_mode_count(_t: *mut c_void, _a: u32, _fmt: u32) -> u32 {
    1
}

unsafe extern "win64" fn d3d9_enum_modes(
    _t: *mut c_void,
    _a: u32,
    fmt: u32,
    mode_idx: u32,
    out: *mut D3dDisplayMode,
) -> Hresult {
    if out.is_null() || mode_idx != 0 {
        return D3DERR_INVALIDCALL;
    }
    let (w, h) = crate::display::screen_size();
    unsafe {
        out.write_unaligned(D3dDisplayMode {
            width: w as u32,
            height: h as u32,
            refresh_rate: 60,
            format: fmt,
        });
    }
    S_OK
}

unsafe extern "win64" fn d3d9_get_mode(
    _t: *mut c_void,
    _a: u32,
    out: *mut D3dDisplayMode,
) -> Hresult {
    if out.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let (w, h) = crate::display::screen_size();
    unsafe {
        out.write_unaligned(D3dDisplayMode {
            width: w as u32,
            height: h as u32,
            refresh_rate: 60,
            format: 21,
        });
    }
    S_OK
}

unsafe extern "win64" fn d3d9_check_dev_type(
    _t: *mut c_void,
    _a: u32,
    _dt: u32,
    _af: u32,
    _bf: u32,
    _w: i32,
) -> Hresult {
    S_OK
}
unsafe extern "win64" fn d3d9_check_dev_fmt(
    _t: *mut c_void,
    _a: u32,
    _dt: u32,
    _af: u32,
    _u: u32,
    _rt: u32,
    _cf: u32,
) -> Hresult {
    S_OK
}
unsafe extern "win64" fn d3d9_check_msaa(
    _t: *mut c_void,
    _a: u32,
    _dt: u32,
    _sf: u32,
    _w: i32,
    _mst: u32,
    ql: *mut u32,
) -> Hresult {
    if !ql.is_null() {
        unsafe { ql.write_unaligned(1) };
    }
    S_OK
}
unsafe extern "win64" fn d3d9_check_ds(
    _t: *mut c_void,
    _a: u32,
    _dt: u32,
    _af: u32,
    _rtf: u32,
    _dsf: u32,
) -> Hresult {
    S_OK
}
unsafe extern "win64" fn d3d9_check_conv(
    _t: *mut c_void,
    _a: u32,
    _dt: u32,
    _sf: u32,
    _tf: u32,
) -> Hresult {
    S_OK
}
unsafe extern "win64" fn d3d9_get_caps(
    _t: *mut c_void,
    _a: u32,
    _dt: u32,
    caps: *mut D3dCaps9,
) -> Hresult {
    if caps.is_null() {
        return D3DERR_INVALIDCALL;
    }
    unsafe { caps.write_unaligned(fill_caps9()) };
    S_OK
}
unsafe extern "win64" fn d3d9_get_mon(_t: *mut c_void, _a: u32) -> usize {
    1
}

unsafe extern "win64" fn d3d9_create_device(
    this: *mut c_void,
    _adapter: u32,
    _dev_type: u32,
    hwnd: usize,
    _flags: u32,
    pp_ptr: *mut D3dPresentParameters,
    out_dev: *mut *mut c_void,
) -> Hresult {
    if out_dev.is_null() || pp_ptr.is_null() {
        return D3DERR_INVALIDCALL;
    }
    let mut pp = unsafe { pp_ptr.read_unaligned() };
    if pp.device_window == 0 {
        pp.device_window = hwnd;
    }
    let (ww, hh) = if pp.back_buffer_width == 0 || pp.back_buffer_height == 0 {
        user::window_size(pp.device_window).unwrap_or((640, 480))
    } else {
        (pp.back_buffer_width, pp.back_buffer_height)
    };
    pp.back_buffer_width = ww.max(1);
    pp.back_buffer_height = hh.max(1);

    let bb = Arc::new(Mutex::new(Surface2D::new(pp.back_buffer_width, pp.back_buffer_height)));
    let ds = Arc::new(Mutex::new(DepthSurface::new(pp.back_buffer_width, pp.back_buffer_height)));
    let (gpu_bb, gpu_ds) = if let Some(gpu) = GpuContext::get() {
        (
            gpu.create_texture_2d(pp.back_buffer_width, pp.back_buffer_height, VK_FORMAT_R8G8B8A8_UNORM, false),
            gpu.create_texture_2d(pp.back_buffer_width, pp.back_buffer_height, VK_FORMAT_D32_SFLOAT, true),
        )
    } else {
        (None, None)
    };
    let pipe = PipelineState {
        viewport: Viewport {
            x: 0.0,
            y: 0.0,
            width: pp.back_buffer_width as f32,
            height: pp.back_buffer_height as f32,
            min_depth: 0.0,
            max_depth: 1.0,
        },
        depth_test: pp.enable_auto_depth_stencil != 0,
        ..Default::default()
    };

    unsafe { add_ref::<IDirect3D9Vtbl, Direct3D9Data>(this) };
    let dev = ComObj::into_raw(
        &IDIRECT3D_DEVICE9_VTBL,
        Device9Data {
            d3d: this as usize,
            state: Mutex::new(Device9State {
                pp,
                backbuffer: bb.clone(),
                render_target: bb,
                depth: ds,
                gpu_backbuffer: gpu_bb.clone(),
                gpu_rt: gpu_bb,
                gpu_depth: gpu_ds,
                gpu_swapchain: None,
                world: Mat4::identity(),
                view: Mat4::identity(),
                proj: Mat4::identity(),
                pipeline: pipe,
                scissor_enable: false,
                scissor_rect: None,
                alpha_test_enable: false,
                alpha_ref: 0,
                lighting: false,
                ambient: Vec4::new(0.2, 0.2, 0.2, 1.0),
                light0: D3dLight9::default(),
                light0_enabled: false,
                material: D3dMaterial9::default(),
                fvf: 0,
                decl: Vec::new(),
                use_decl: false,
                streams: Default::default(),
                indices: None,
                textures: Default::default(),
                gpu_textures: Default::default(),
                sampler: SamplerDesc::default(),
                vs: None,
                ps: None,
                vs_const_f: vec![[0.0; 4]; 256],
                ps_const_f: vec![[0.0; 4]; 224],
            }),
        },
    );
    unsafe { out_dev.write_unaligned(dev) };
    S_OK
}

static IDIRECT3D9_VTBL: IDirect3D9Vtbl = IDirect3D9Vtbl {
    query_interface: d3d9_qi,
    add_ref: add_ref::<IDirect3D9Vtbl, Direct3D9Data>,
    release: release::<IDirect3D9Vtbl, Direct3D9Data>,
    register_software_device: d3d9_reg_sw,
    get_adapter_count: d3d9_adapter_count,
    get_adapter_identifier: d3d9_adapter_ident,
    get_adapter_mode_count: d3d9_mode_count,
    enum_adapter_modes: d3d9_enum_modes,
    get_adapter_display_mode: d3d9_get_mode,
    check_device_type: d3d9_check_dev_type,
    check_device_format: d3d9_check_dev_fmt,
    check_device_msaa: d3d9_check_msaa,
    check_depth_stencil_match: d3d9_check_ds,
    check_device_fmt_conv: d3d9_check_conv,
    get_device_caps: d3d9_get_caps,
    get_adapter_monitor: d3d9_get_mon,
    create_device: d3d9_create_device,
};

pub extern "win64" fn direct3d_create9(_sdk_version: u32) -> *mut c_void {
    ComObj::into_raw(&IDIRECT3D9_VTBL, Direct3D9Data)
}

pub extern "win64" fn direct3d_create9_ex(
    sdk_version: u32,
    pp_d3d: *mut *mut c_void,
) -> Hresult {
    if pp_d3d.is_null() {
        return E_POINTER;
    }
    let ptr = direct3d_create9(sdk_version);
    unsafe { pp_d3d.write_unaligned(ptr) };
    S_OK
}

pub fn exports() -> Vec<Export> {
    vec![
        Export::named("d3d9.dll", "Direct3DCreate9", direct3d_create9 as *const () as usize),
        Export::named("d3d9.dll", "Direct3DCreate9Ex", direct3d_create9_ex as *const () as usize),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vtable_slot_counts_and_structs_match_win64() {
        let p = std::mem::size_of::<usize>();
        assert_eq!(std::mem::size_of::<IDirect3D9Vtbl>(), 17 * p);
        assert_eq!(std::mem::size_of::<IDirect3DDevice9Vtbl>(), 119 * p);
        assert_eq!(std::mem::size_of::<IDirect3DBuffer9Vtbl>(), 14 * p);
        assert_eq!(std::mem::size_of::<IDirect3DTexture9Vtbl>(), 22 * p);
        assert_eq!(std::mem::size_of::<IDirect3DSurface9Vtbl>(), 17 * p);
        assert_eq!(std::mem::size_of::<IDirect3DShader9Vtbl>(), 5 * p);

        assert_eq!(std::mem::size_of::<D3dPresentParameters>(), 64);
        assert_eq!(std::mem::size_of::<D3dViewport9>(), 24);
        assert_eq!(std::mem::size_of::<D3dDisplayMode>(), 16);
        assert_eq!(std::mem::size_of::<D3dVertexElement9>(), 8);
        assert_eq!(std::mem::size_of::<D3dCaps9>(), 304);
        assert_eq!(std::mem::size_of::<D3dLockedRect>(), 16);
    }

    #[test]
    fn offscreen_draw_primitive_up_renders_triangle() {
        let d3d = direct3d_create9(32);
        assert!(!d3d.is_null());
        let mut pp = D3dPresentParameters {
            back_buffer_width: 64,
            back_buffer_height: 64,
            back_buffer_format: 21,
            back_buffer_count: 1,
            windowed: 1,
            ..Default::default()
        };
        let mut dev: *mut c_void = std::ptr::null_mut();
        unsafe {
            let dvt = *(d3d as *const *const IDirect3D9Vtbl);
            assert_eq!(((*dvt).create_device)(d3d, 0, 1, 0, 0x20, &mut pp, &mut dev), S_OK);
            let vt = *(dev as *const *const IDirect3DDevice9Vtbl);
            ((*vt).clear)(dev, 0, std::ptr::null(), 1, 0xFF00_0000, 1.0, 0);
            ((*vt).begin_scene)(dev);
            ((*vt).set_fvf)(dev, 0x004 | 0x040); // XYZRHW | DIFFUSE

            #[repr(C, packed)]
            struct V {
                x: f32,
                y: f32,
                z: f32,
                rhw: f32,
                color: u32,
            }
            let verts = [
                V { x: 32.0, y: 6.0, z: 0.5, rhw: 1.0, color: 0xFFFF_0000 },
                V { x: 58.0, y: 58.0, z: 0.5, rhw: 1.0, color: 0xFF00_FF00 },
                V { x: 6.0, y: 58.0, z: 0.5, rhw: 1.0, color: 0xFF00_00FF },
            ];
            ((*vt).draw_primitive_up)(dev, 4, 1, verts.as_ptr().cast(), std::mem::size_of::<V>() as u32);
            ((*vt).end_scene)(dev);

            let obj = &*(dev as *const ComObj<IDirect3DDevice9Vtbl, Device9Data>);
            let st = obj.data.state.lock().unwrap();
            let bb = st.backbuffer.lock().unwrap();
            let px = (32 * 64 + 32) * 4;
            assert!(bb.rgba[px] > 20 || bb.rgba[px + 1] > 20 || bb.rgba[px + 2] > 20);
            drop(bb);
            drop(st);
            ((*vt).release)(dev);
            ((*dvt).release)(d3d);
        }
    }
}
