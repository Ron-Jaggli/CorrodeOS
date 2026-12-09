//! `d3d11.dll` translation: full COM vtable hierarchy for `ID3D11Device`,
//! `ID3D11DeviceContext`, buffers, textures, views, shaders, input layouts, and
//! pipeline states, rendering via `gfx::dxbc` + `gfx::raster` into `dxgi` surfaces.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::gfx::com::{
    add_ref, query_iids, release, ComObj, Guid, Hresult, E_FAIL, E_INVALIDARG, E_NOINTERFACE,
    E_POINTER, IID_ID3D11BUFFER, IID_ID3D11DEPTHSTENCILVIEW, IID_ID3D11DEVICE,
    IID_ID3D11DEVICECONTEXT, IID_ID3D11RENDERTARGETVIEW, IID_ID3D11SHADERRESOURCEVIEW,
    IID_ID3D11TEXTURE2D, S_OK,
};
use crate::gfx::dxbc::{self, ExecutionEnv, Program, VmState};
use crate::gfx::dxgi::{
    create_swap_chain_for_device, DxgiSampleDesc, DxgiSwapChainDesc,
};
use crate::gfx::raster::{
    draw_primitives, AddressMode, BlendFactor, CmpFunc, CullMode, DepthSurface, FillMode,
    FilterMode, PipelineState, SamplerDesc, Surface2D, Topology, Vec4, Viewport, VsOutput,
    MAX_VARYINGS,
};
use crate::gfx::spirv;
use crate::gfx::vk_backend::{
    dxgi_vertex_to_vk_format, hash_words, GpuBlendState, GpuBuffer, GpuBufferSource, GpuComputeCmd,
    GpuContext, GpuDepthState, GpuDrawCmd, GpuRasterState, GpuTexture2D, GpuVertexAttr,
    GpuVertexBufferBind, VK_FORMAT_D32_SFLOAT, VK_FORMAT_R8G8B8A8_UNORM,
};
use crate::k32;
use crate::translate::Export;

static NEXT_SHADER_ID: AtomicU64 = AtomicU64::new(1);

pub const D3D_FEATURE_LEVEL_11_0: u32 = 0xB000;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d11BufferDesc {
    pub byte_width: u32,
    pub usage: u32,
    pub bind_flags: u32,
    pub cpu_access_flags: u32,
    pub misc_flags: u32,
    pub structure_byte_stride: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d11Texture2dDesc {
    pub width: u32,
    pub height: u32,
    pub mip_levels: u32,
    pub array_size: u32,
    pub format: u32,
    pub sample_desc: DxgiSampleDesc,
    pub usage: u32,
    pub bind_flags: u32,
    pub cpu_access_flags: u32,
    pub misc_flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d11SubresourceData {
    pub sys_mem: *const u8,
    pub sys_mem_pitch: u32,
    pub sys_mem_slice_pitch: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d11MappedSubresource {
    pub data: *mut u8,
    pub row_pitch: u32,
    pub depth_pitch: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d11InputElementDesc {
    pub semantic_name: *const u8,
    pub semantic_index: u32,
    pub format: u32,
    pub input_slot: u32,
    pub aligned_byte_offset: u32,
    pub input_slot_class: u32,
    pub instance_data_step_rate: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d11Viewport {
    pub top_left_x: f32,
    pub top_left_y: f32,
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d11Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d11RasterizerDesc {
    pub fill_mode: i32,
    pub cull_mode: i32,
    pub front_counter_clockwise: i32,
    pub depth_bias: i32,
    pub depth_bias_clamp: f32,
    pub slope_scaled_depth_bias: f32,
    pub depth_clip_enable: i32,
    pub scissor_enable: i32,
    pub multisample_enable: i32,
    pub antialiased_line_enable: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d11DepthStencilOpDesc {
    pub stencil_fail_op: i32,
    pub stencil_depth_fail_op: i32,
    pub stencil_pass_op: i32,
    pub stencil_func: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d11DepthStencilDesc {
    pub depth_enable: i32,
    pub depth_write_mask: u32,
    pub depth_func: i32,
    pub stencil_enable: i32,
    pub stencil_read_mask: u8,
    pub stencil_write_mask: u8,
    pub _pad: [u8; 2],
    pub front_face: D3d11DepthStencilOpDesc,
    pub back_face: D3d11DepthStencilOpDesc,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d11RenderTargetBlendDesc {
    pub blend_enable: i32,
    pub src_blend: i32,
    pub dest_blend: i32,
    pub blend_op: i32,
    pub src_blend_alpha: i32,
    pub dest_blend_alpha: i32,
    pub blend_op_alpha: i32,
    pub render_target_write_mask: u8,
    pub _pad: [u8; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d11BlendDesc {
    pub alpha_to_coverage_enable: i32,
    pub independent_blend_enable: i32,
    pub render_target: [D3d11RenderTargetBlendDesc; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d11SamplerDesc {
    pub filter: i32,
    pub address_u: i32,
    pub address_v: i32,
    pub address_w: i32,
    pub mip_lod_bias: f32,
    pub max_anisotropy: u32,
    pub comparison_func: i32,
    pub border_color: [f32; 4],
    pub min_lod: f32,
    pub max_lod: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d11RenderTargetViewDesc {
    pub format: u32,
    pub view_dimension: u32,
    pub data: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d11DepthStencilViewDesc {
    pub format: u32,
    pub view_dimension: u32,
    pub flags: u32,
    pub data: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d11ShaderResourceViewDesc {
    pub format: u32,
    pub view_dimension: u32,
    pub data: [u32; 4],
}

// ---------------------------------------------------------------- Internal Resources

#[derive(Clone, Copy, PartialEq, Eq)]
enum ResourceKind {
    Buffer = 1,
    Texture2D = 3,
}

pub struct BufferInner {
    pub desc: D3d11BufferDesc,
    pub data: Mutex<Arc<Vec<u8>>>,
    pub gpu: Option<Arc<GpuBuffer>>,
}

pub struct Texture2dInner {
    pub desc: D3d11Texture2dDesc,
    pub surface: Arc<Mutex<Surface2D>>,
    pub depth: Option<Arc<Mutex<DepthSurface>>>,
    pub gpu: Option<Arc<GpuTexture2D>>,
    pub depth_gpu: Option<Arc<GpuTexture2D>>,
    pub offscreen_sync: bool,
}

pub struct ViewInner {
    pub surface: Option<Arc<Mutex<Surface2D>>>,
    pub depth: Option<Arc<Mutex<DepthSurface>>>,
    pub gpu_tex: Option<Arc<GpuTexture2D>>,
    pub gpu_depth: Option<Arc<GpuTexture2D>>,
    pub uav_buf: Option<Arc<BufferInner>>,
    pub offscreen_sync: bool,
}

#[derive(Clone)]
pub struct InputElement {
    pub semantic: String,
    pub semantic_index: u32,
    pub format: u32,
    pub input_slot: u32,
    pub offset: u32,
}

pub struct InputLayoutInner {
    pub elements: Vec<InputElement>,
}

pub type SpirvCacheMap = Mutex<HashMap<Vec<(u32, u32)>, (u64, Vec<u32>)>>;

pub struct ShaderInner {
    pub id: u64,
    pub program: Program,
    pub spirv_cache: SpirvCacheMap,
}

impl ShaderInner {
    fn get_or_compile_spirv(&self, varying_map: &[(u32, u32)]) -> Option<(u64, Vec<u32>)> {
        let mut cache = self.spirv_cache.lock().unwrap();
        if let Some(entry) = cache.get(varying_map) {
            return Some(entry.clone());
        }
        let arg = if varying_map.is_empty() {
            None
        } else {
            Some(varying_map)
        };
        let spv = spirv::compile_dxbc_to_spirv(&self.program, arg).ok()?;
        let h = hash_words(&spv) ^ (self.id.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let entry = (h, spv);
        cache.insert(varying_map.to_vec(), entry.clone());
        Some(entry)
    }
}

pub struct SamplerInner {
    pub desc: D3d11SamplerDesc,
    pub sampler: SamplerDesc,
}

enum ComTag {
    Buffer(Arc<BufferInner>),
    Texture2D(Arc<Texture2dInner>),
}

pub struct ResourceComData {
    device: usize,
    inner: ComTag,
}

pub struct ViewComData {
    device: usize,
    inner: ViewInner,
}

pub struct LayoutComData {
    device: usize,
    inner: Arc<InputLayoutInner>,
}

pub struct ShaderComData {
    device: usize,
    inner: Arc<ShaderInner>,
}

pub enum StateTag {
    Rasterizer(D3d11RasterizerDesc),
    DepthStencil(D3d11DepthStencilDesc),
    Blend(Box<D3d11BlendDesc>),
    Sampler(SamplerInner),
}

pub struct StateComData {
    device: usize,
    tag: StateTag,
}

// ---------------------------------------------------------------- Vtables

#[repr(C)]
pub struct ID3D11DeviceVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub create_buffer: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d11BufferDesc,
        *const D3d11SubresourceData,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_texture1d: unsafe extern "win64" fn(
        *mut c_void,
        *const c_void,
        *const c_void,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_texture2d: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d11Texture2dDesc,
        *const D3d11SubresourceData,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_texture3d: unsafe extern "win64" fn(
        *mut c_void,
        *const c_void,
        *const c_void,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_shader_resource_view: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        *const D3d11ShaderResourceViewDesc,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_unordered_access_view: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        *const c_void,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_render_target_view: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        *const D3d11RenderTargetViewDesc,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_depth_stencil_view: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        *const D3d11DepthStencilViewDesc,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_input_layout: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d11InputElementDesc,
        u32,
        *const u8,
        usize,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_vertex_shader: unsafe extern "win64" fn(
        *mut c_void,
        *const u8,
        usize,
        *mut c_void,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_geometry_shader: unsafe extern "win64" fn(
        *mut c_void,
        *const u8,
        usize,
        *mut c_void,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_geometry_shader_so: unsafe extern "win64" fn(
        *mut c_void,
        *const u8,
        usize,
        *const c_void,
        u32,
        *const u32,
        u32,
        u32,
        *mut c_void,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_pixel_shader: unsafe extern "win64" fn(
        *mut c_void,
        *const u8,
        usize,
        *mut c_void,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_hull_shader: unsafe extern "win64" fn(
        *mut c_void,
        *const u8,
        usize,
        *mut c_void,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_domain_shader: unsafe extern "win64" fn(
        *mut c_void,
        *const u8,
        usize,
        *mut c_void,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_compute_shader: unsafe extern "win64" fn(
        *mut c_void,
        *const u8,
        usize,
        *mut c_void,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_class_linkage: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult,
    pub create_blend_state: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d11BlendDesc,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_depth_stencil_state: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d11DepthStencilDesc,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_rasterizer_state: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d11RasterizerDesc,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_sampler_state: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d11SamplerDesc,
        *mut *mut c_void,
    ) -> Hresult,
    pub create_query:
        unsafe extern "win64" fn(*mut c_void, *const c_void, *mut *mut c_void) -> Hresult,
    pub create_predicate:
        unsafe extern "win64" fn(*mut c_void, *const c_void, *mut *mut c_void) -> Hresult,
    pub create_counter:
        unsafe extern "win64" fn(*mut c_void, *const c_void, *mut *mut c_void) -> Hresult,
    pub create_deferred_context:
        unsafe extern "win64" fn(*mut c_void, u32, *mut *mut c_void) -> Hresult,
    pub open_shared_resource:
        unsafe extern "win64" fn(*mut c_void, usize, *const Guid, *mut *mut c_void) -> Hresult,
    pub check_format_support: unsafe extern "win64" fn(*mut c_void, u32, *mut u32) -> Hresult,
    pub check_msaa_quality: unsafe extern "win64" fn(*mut c_void, u32, u32, *mut u32) -> Hresult,
    pub check_counter_info: unsafe extern "win64" fn(*mut c_void, *mut c_void),
    pub check_counter: unsafe extern "win64" fn(
        *mut c_void,
        *const c_void,
        *mut u32,
        *mut u32,
        *mut u8,
        *mut u32,
        *mut u8,
        *mut u32,
        *mut u8,
        *mut u32,
    ) -> Hresult,
    pub check_feature_support:
        unsafe extern "win64" fn(*mut c_void, u32, *mut c_void, u32) -> Hresult,
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult,
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult,
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult,
    pub get_feature_level: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub get_creation_flags: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub get_device_removed_reason: unsafe extern "win64" fn(*mut c_void) -> Hresult,
    pub get_immediate_context: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void),
    pub set_exception_mode: unsafe extern "win64" fn(*mut c_void, u32) -> Hresult,
    pub get_exception_mode: unsafe extern "win64" fn(*mut c_void) -> u32,
}

#[repr(C)]
pub struct ID3D11DeviceContextVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_device: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void), // 3
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult, // 4
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult, // 5
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult, // 6
    pub vs_set_constant_buffers:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 7
    pub ps_set_shader_resources:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 8
    pub ps_set_shader: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const *mut c_void, u32), // 9
    pub ps_set_samplers: unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 10
    pub vs_set_shader: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const *mut c_void, u32), // 11
    pub draw_indexed: unsafe extern "win64" fn(*mut c_void, u32, u32, i32), // 12
    pub draw: unsafe extern "win64" fn(*mut c_void, u32, u32), // 13
    pub map: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        u32,
        u32,
        u32,
        *mut D3d11MappedSubresource,
    ) -> Hresult, // 14
    pub unmap: unsafe extern "win64" fn(*mut c_void, *mut c_void, u32), // 15
    pub ps_set_constant_buffers:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 16
    pub ia_set_input_layout: unsafe extern "win64" fn(*mut c_void, *mut c_void), // 17
    pub ia_set_vertex_buffers: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        u32,
        *const *mut c_void,
        *const u32,
        *const u32,
    ), // 18
    pub ia_set_index_buffer: unsafe extern "win64" fn(*mut c_void, *mut c_void, u32, u32), // 19
    pub draw_indexed_instanced:
        unsafe extern "win64" fn(*mut c_void, u32, u32, u32, i32, u32), // 20
    pub draw_instanced: unsafe extern "win64" fn(*mut c_void, u32, u32, u32, u32), // 21
    pub gs_set_constant_buffers:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 22
    pub gs_set_shader: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const *mut c_void, u32), // 23
    pub ia_set_primitive_topology: unsafe extern "win64" fn(*mut c_void, u32), // 24
    pub vs_set_shader_resources:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 25
    pub vs_set_samplers: unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 26
    pub begin: unsafe extern "win64" fn(*mut c_void, *mut c_void), // 27
    pub end: unsafe extern "win64" fn(*mut c_void, *mut c_void), // 28
    pub get_data:
        unsafe extern "win64" fn(*mut c_void, *mut c_void, *mut c_void, u32, u32) -> Hresult, // 29
    pub set_predication: unsafe extern "win64" fn(*mut c_void, *mut c_void, i32), // 30
    pub gs_set_shader_resources:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 31
    pub gs_set_samplers: unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 32
    pub om_set_render_targets:
        unsafe extern "win64" fn(*mut c_void, u32, *const *mut c_void, *mut c_void), // 33
    pub om_set_rtvs_and_uavs: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        *const *mut c_void,
        *mut c_void,
        u32,
        u32,
        *const *mut c_void,
        *const u32,
    ), // 34
    pub om_set_blend_state: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const f32, u32), // 35
    pub om_set_depth_stencil_state: unsafe extern "win64" fn(*mut c_void, *mut c_void, u32), // 36
    pub so_set_targets:
        unsafe extern "win64" fn(*mut c_void, u32, *const *mut c_void, *const u32), // 37
    pub draw_auto: unsafe extern "win64" fn(*mut c_void), // 38
    pub draw_indexed_instanced_indirect: unsafe extern "win64" fn(*mut c_void, *mut c_void, u32), // 39
    pub draw_instanced_indirect: unsafe extern "win64" fn(*mut c_void, *mut c_void, u32), // 40
    pub dispatch: unsafe extern "win64" fn(*mut c_void, u32, u32, u32), // 41
    pub dispatch_indirect: unsafe extern "win64" fn(*mut c_void, *mut c_void, u32), // 42
    pub rs_set_state: unsafe extern "win64" fn(*mut c_void, *mut c_void), // 43
    pub rs_set_viewports: unsafe extern "win64" fn(*mut c_void, u32, *const D3d11Viewport), // 44
    pub rs_set_scissor_rects: unsafe extern "win64" fn(*mut c_void, u32, *const D3d11Rect), // 45
    pub copy_subresource_region: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        u32,
        u32,
        u32,
        u32,
        *mut c_void,
        u32,
        *const c_void,
    ), // 46
    pub copy_resource: unsafe extern "win64" fn(*mut c_void, *mut c_void, *mut c_void), // 47
    pub update_subresource: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        u32,
        *const c_void,
        *const u8,
        u32,
        u32,
    ), // 48
    pub copy_structure_count:
        unsafe extern "win64" fn(*mut c_void, *mut c_void, u32, *mut c_void), // 49
    pub clear_render_target_view: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const f32), // 50
    pub clear_uav_uint: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const u32), // 51
    pub clear_uav_float: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const f32), // 52
    pub clear_depth_stencil_view:
        unsafe extern "win64" fn(*mut c_void, *mut c_void, u32, f32, u8), // 53
    pub generate_mips: unsafe extern "win64" fn(*mut c_void, *mut c_void), // 54
    pub set_res_min_lod: unsafe extern "win64" fn(*mut c_void, *mut c_void, f32), // 55
    pub get_res_min_lod: unsafe extern "win64" fn(*mut c_void, *mut c_void) -> f32, // 56
    pub resolve_subresource:
        unsafe extern "win64" fn(*mut c_void, *mut c_void, u32, *mut c_void, u32, u32), // 57
    pub execute_command_list: unsafe extern "win64" fn(*mut c_void, *mut c_void, i32), // 58
    pub hs_set_srvs: unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 59
    pub hs_set_shader: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const *mut c_void, u32), // 60
    pub hs_set_samplers: unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 61
    pub hs_set_cbs: unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 62
    pub ds_set_srvs: unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 63
    pub ds_set_shader: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const *mut c_void, u32), // 64
    pub ds_set_samplers: unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 65
    pub ds_set_cbs: unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 66
    pub cs_set_srvs: unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 67
    pub cs_set_uavs:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void, *const u32), // 68
    pub cs_set_shader: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const *mut c_void, u32), // 69
    pub cs_set_samplers: unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 70
    pub cs_set_cbs: unsafe extern "win64" fn(*mut c_void, u32, u32, *const *mut c_void), // 71
    pub getters_pad: [unsafe extern "win64" fn(*mut c_void); 38], // 72..=109
    pub clear_state: unsafe extern "win64" fn(*mut c_void),       // 110
    pub flush: unsafe extern "win64" fn(*mut c_void),             // 111
    pub get_type: unsafe extern "win64" fn(*mut c_void) -> u32,   // 112
    pub get_context_flags: unsafe extern "win64" fn(*mut c_void) -> u32, // 113
    pub finish_command_list:
        unsafe extern "win64" fn(*mut c_void, i32, *mut *mut c_void) -> Hresult, // 114
}

#[repr(C)]
pub struct ID3D11ResourceVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub get_device: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void),
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult,
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult,
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult,
    pub get_type: unsafe extern "win64" fn(*mut c_void, *mut u32),
    pub set_eviction_priority: unsafe extern "win64" fn(*mut c_void, u32),
    pub get_eviction_priority: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub get_desc: unsafe extern "win64" fn(*mut c_void, *mut c_void),
}

#[repr(C)]
pub struct ID3D11ViewVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub get_device: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void),
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult,
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult,
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult,
    pub get_resource: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void),
    pub get_desc: unsafe extern "win64" fn(*mut c_void, *mut c_void),
}

#[repr(C)]
pub struct ID3D11ChildVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub get_device: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void),
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult,
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult,
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult,
}

#[repr(C)]
pub struct ID3D11StateVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub get_device: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void),
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult,
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult,
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult,
    pub get_desc: unsafe extern "win64" fn(*mut c_void, *mut c_void),
}

// ---------------------------------------------------------------- Common Method Helpers

unsafe extern "win64" fn child_get_private(
    _this: *mut c_void,
    _guid: *const Guid,
    _sz: *mut u32,
    _data: *mut c_void,
) -> Hresult {
    E_NOINTERFACE
}

unsafe extern "win64" fn child_set_private(
    _this: *mut c_void,
    _guid: *const Guid,
    _sz: u32,
    _data: *const c_void,
) -> Hresult {
    S_OK
}

unsafe extern "win64" fn child_set_private_iface(
    _this: *mut c_void,
    _guid: *const Guid,
    _iface: *const c_void,
) -> Hresult {
    S_OK
}

unsafe extern "win64" fn res_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    // SAFETY: valid `ComObj<ID3D11ResourceVtbl, ResourceComData>`.
    let obj = unsafe { &*(this as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
    let iid = match obj.data.inner {
        ComTag::Buffer(_) => IID_ID3D11BUFFER,
        ComTag::Texture2D(_) => IID_ID3D11TEXTURE2D,
    };
    // SAFETY: valid COM object.
    unsafe { query_iids::<ID3D11ResourceVtbl, ResourceComData>(this, riid, ppv, &[iid]) }
}

unsafe extern "win64" fn res_get_device(this: *mut c_void, out: *mut *mut c_void) {
    if out.is_null() || this.is_null() {
        return;
    }
    // SAFETY: valid COM object.
    let obj = unsafe { &*(this as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
    let dev = obj.data.device as *mut c_void;
    if !dev.is_null() {
        // SAFETY: valid device pointer.
        unsafe { add_ref::<ID3D11DeviceVtbl, DeviceData>(dev) };
    }
    // SAFETY: writable pointer.
    unsafe { out.write_unaligned(dev) };
}

unsafe extern "win64" fn res_get_type(this: *mut c_void, out: *mut u32) {
    if out.is_null() || this.is_null() {
        return;
    }
    // SAFETY: valid COM object.
    let obj = unsafe { &*(this as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
    let kind = match obj.data.inner {
        ComTag::Buffer(_) => ResourceKind::Buffer as u32,
        ComTag::Texture2D(_) => ResourceKind::Texture2D as u32,
    };
    // SAFETY: writable pointer.
    unsafe { out.write_unaligned(kind) };
}

unsafe extern "win64" fn res_set_evict(_this: *mut c_void, _p: u32) {}
unsafe extern "win64" fn res_get_evict(_this: *mut c_void) -> u32 {
    0
}

unsafe extern "win64" fn res_get_desc(this: *mut c_void, out: *mut c_void) {
    if out.is_null() || this.is_null() {
        return;
    }
    // SAFETY: valid COM object.
    let obj = unsafe { &*(this as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
    match &obj.data.inner {
        ComTag::Buffer(b) => unsafe { (out as *mut D3d11BufferDesc).write_unaligned(b.desc) },
        ComTag::Texture2D(t) => unsafe {
            (out as *mut D3d11Texture2dDesc).write_unaligned(t.desc)
        },
    }
}

static ID3D11_RESOURCE_VTBL: ID3D11ResourceVtbl = ID3D11ResourceVtbl {
    query_interface: res_qi,
    add_ref: add_ref::<ID3D11ResourceVtbl, ResourceComData>,
    release: release::<ID3D11ResourceVtbl, ResourceComData>,
    get_device: res_get_device,
    get_private_data: child_get_private,
    set_private_data: child_set_private,
    set_private_data_interface: child_set_private_iface,
    get_type: res_get_type,
    set_eviction_priority: res_set_evict,
    get_eviction_priority: res_get_evict,
    get_desc: res_get_desc,
};

unsafe extern "win64" fn view_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    // SAFETY: valid view COM object.
    unsafe {
        query_iids::<ID3D11ViewVtbl, ViewComData>(
            this,
            riid,
            ppv,
            &[
                IID_ID3D11RENDERTARGETVIEW,
                IID_ID3D11DEPTHSTENCILVIEW,
                IID_ID3D11SHADERRESOURCEVIEW,
            ],
        )
    }
}

unsafe extern "win64" fn view_get_device(this: *mut c_void, out: *mut *mut c_void) {
    if out.is_null() || this.is_null() {
        return;
    }
    // SAFETY: valid COM object.
    let obj = unsafe { &*(this as *const ComObj<ID3D11ViewVtbl, ViewComData>) };
    let dev = obj.data.device as *mut c_void;
    if !dev.is_null() {
        // SAFETY: valid device pointer.
        unsafe { add_ref::<ID3D11DeviceVtbl, DeviceData>(dev) };
    }
    // SAFETY: writable pointer.
    unsafe { out.write_unaligned(dev) };
}

unsafe extern "win64" fn view_get_resource(_this: *mut c_void, out: *mut *mut c_void) {
    if !out.is_null() {
        // SAFETY: writable pointer.
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
}

unsafe extern "win64" fn view_get_desc(_this: *mut c_void, _out: *mut c_void) {}

static ID3D11_VIEW_VTBL: ID3D11ViewVtbl = ID3D11ViewVtbl {
    query_interface: view_qi,
    add_ref: add_ref::<ID3D11ViewVtbl, ViewComData>,
    release: release::<ID3D11ViewVtbl, ViewComData>,
    get_device: view_get_device,
    get_private_data: child_get_private,
    set_private_data: child_set_private,
    set_private_data_interface: child_set_private_iface,
    get_resource: view_get_resource,
    get_desc: view_get_desc,
};

unsafe extern "win64" fn layout_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    // SAFETY: valid COM object.
    unsafe { query_iids::<ID3D11ChildVtbl, LayoutComData>(this, riid, ppv, &[]) }
}

unsafe extern "win64" fn layout_get_device(this: *mut c_void, out: *mut *mut c_void) {
    if out.is_null() || this.is_null() {
        return;
    }
    // SAFETY: valid COM object.
    let obj = unsafe { &*(this as *const ComObj<ID3D11ChildVtbl, LayoutComData>) };
    let dev = obj.data.device as *mut c_void;
    if !dev.is_null() {
        // SAFETY: valid device pointer.
        unsafe { add_ref::<ID3D11DeviceVtbl, DeviceData>(dev) };
    }
    // SAFETY: writable pointer.
    unsafe { out.write_unaligned(dev) };
}

static ID3D11_LAYOUT_VTBL: ID3D11ChildVtbl = ID3D11ChildVtbl {
    query_interface: layout_qi,
    add_ref: add_ref::<ID3D11ChildVtbl, LayoutComData>,
    release: release::<ID3D11ChildVtbl, LayoutComData>,
    get_device: layout_get_device,
    get_private_data: child_get_private,
    set_private_data: child_set_private,
    set_private_data_interface: child_set_private_iface,
};

unsafe extern "win64" fn shader_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    // SAFETY: valid COM object.
    unsafe { query_iids::<ID3D11ChildVtbl, ShaderComData>(this, riid, ppv, &[]) }
}

unsafe extern "win64" fn shader_get_device(this: *mut c_void, out: *mut *mut c_void) {
    if out.is_null() || this.is_null() {
        return;
    }
    // SAFETY: valid COM object.
    let obj = unsafe { &*(this as *const ComObj<ID3D11ChildVtbl, ShaderComData>) };
    let dev = obj.data.device as *mut c_void;
    if !dev.is_null() {
        // SAFETY: valid device pointer.
        unsafe { add_ref::<ID3D11DeviceVtbl, DeviceData>(dev) };
    }
    // SAFETY: writable pointer.
    unsafe { out.write_unaligned(dev) };
}

static ID3D11_SHADER_VTBL: ID3D11ChildVtbl = ID3D11ChildVtbl {
    query_interface: shader_qi,
    add_ref: add_ref::<ID3D11ChildVtbl, ShaderComData>,
    release: release::<ID3D11ChildVtbl, ShaderComData>,
    get_device: shader_get_device,
    get_private_data: child_get_private,
    set_private_data: child_set_private,
    set_private_data_interface: child_set_private_iface,
};

unsafe extern "win64" fn state_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    // SAFETY: valid COM object.
    unsafe { query_iids::<ID3D11StateVtbl, StateComData>(this, riid, ppv, &[]) }
}

unsafe extern "win64" fn state_get_device(this: *mut c_void, out: *mut *mut c_void) {
    if out.is_null() || this.is_null() {
        return;
    }
    // SAFETY: valid COM object.
    let obj = unsafe { &*(this as *const ComObj<ID3D11StateVtbl, StateComData>) };
    let dev = obj.data.device as *mut c_void;
    if !dev.is_null() {
        // SAFETY: valid device pointer.
        unsafe { add_ref::<ID3D11DeviceVtbl, DeviceData>(dev) };
    }
    // SAFETY: writable pointer.
    unsafe { out.write_unaligned(dev) };
}

unsafe extern "win64" fn state_get_desc(this: *mut c_void, out: *mut c_void) {
    if out.is_null() || this.is_null() {
        return;
    }
    // SAFETY: valid COM object.
    let obj = unsafe { &*(this as *const ComObj<ID3D11StateVtbl, StateComData>) };
    match &obj.data.tag {
        StateTag::Rasterizer(d) => unsafe { (out as *mut D3d11RasterizerDesc).write_unaligned(*d) },
        StateTag::DepthStencil(d) => unsafe {
            (out as *mut D3d11DepthStencilDesc).write_unaligned(*d)
        },
        StateTag::Blend(d) => unsafe { (out as *mut D3d11BlendDesc).write_unaligned(**d) },
        StateTag::Sampler(s) => unsafe { (out as *mut D3d11SamplerDesc).write_unaligned(s.desc) },
    }
}

static ID3D11_STATE_VTBL: ID3D11StateVtbl = ID3D11StateVtbl {
    query_interface: state_qi,
    add_ref: add_ref::<ID3D11StateVtbl, StateComData>,
    release: release::<ID3D11StateVtbl, StateComData>,
    get_device: state_get_device,
    get_private_data: child_get_private,
    set_private_data: child_set_private,
    set_private_data_interface: child_set_private_iface,
    get_desc: state_get_desc,
};

// ---------------------------------------------------------------- Device & Context State

struct ContextState {
    topology: Topology,
    input_layout: Option<Arc<InputLayoutInner>>,
    vertex_buffers: [Option<(Arc<BufferInner>, u32, u32)>; 8],
    index_buffer: Option<(Arc<BufferInner>, u32, u32)>,
    vs: Option<Arc<ShaderInner>>,
    ps: Option<Arc<ShaderInner>>,
    cs: Option<Arc<ShaderInner>>,
    vs_cbs: [Option<Arc<BufferInner>>; 8],
    ps_cbs: [Option<Arc<BufferInner>>; 8],
    cs_cbs: [Option<Arc<BufferInner>>; 8],
    ps_srvs: [Option<Arc<Mutex<Surface2D>>>; 8],
    ps_srv_gpus: [Option<Arc<GpuTexture2D>>; 8],
    cs_srvs: [Option<Arc<GpuTexture2D>>; 8],
    cs_uavs: [Option<Arc<BufferInner>>; 8],
    ps_samplers: [SamplerDesc; 8],
    cs_samplers: [SamplerDesc; 8],
    rtv: Option<Arc<Mutex<Surface2D>>>,
    rtv_gpu: Option<Arc<GpuTexture2D>>,
    rtv_offscreen_sync: bool,
    dsv: Option<Arc<Mutex<DepthSurface>>>,
    dsv_gpu: Option<Arc<GpuTexture2D>>,
    pipeline: PipelineState,
    scissor_rect: Option<[i32; 4]>,
    scissor_enabled: bool,
}

impl Default for ContextState {
    fn default() -> Self {
        Self {
            topology: Topology::TriangleList,
            input_layout: None,
            vertex_buffers: Default::default(),
            index_buffer: None,
            vs: None,
            ps: None,
            cs: None,
            vs_cbs: Default::default(),
            ps_cbs: Default::default(),
            cs_cbs: Default::default(),
            ps_srvs: Default::default(),
            ps_srv_gpus: Default::default(),
            cs_srvs: Default::default(),
            cs_uavs: Default::default(),
            ps_samplers: std::array::from_fn(|_| SamplerDesc::default()),
            cs_samplers: std::array::from_fn(|_| SamplerDesc::default()),
            rtv: None,
            rtv_gpu: None,
            rtv_offscreen_sync: false,
            dsv: None,
            dsv_gpu: None,
            pipeline: PipelineState::default(),
            scissor_rect: None,
            scissor_enabled: false,
        }
    }
}

pub struct ContextInner {
    pub device: usize,
    state: Mutex<ContextState>,
}

pub struct ContextData {
    inner: Arc<ContextInner>,
}

pub struct DeviceData {
    context: *mut c_void,
    feature_level: u32,
    flags: u32,
}

type DeviceCom = ComObj<ID3D11DeviceVtbl, DeviceData>;
type ContextCom = ComObj<ID3D11DeviceContextVtbl, ContextData>;

pub fn query_device_interface(
    device: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    // SAFETY: valid `DeviceCom`.
    unsafe { query_iids::<ID3D11DeviceVtbl, DeviceData>(device, riid, ppv, &[IID_ID3D11DEVICE]) }
}

pub fn wrap_swapchain_backbuffer(
    device: *mut c_void,
    width: u32,
    height: u32,
    format: u32,
    surface: Arc<Mutex<Surface2D>>,
    gpu_tex: Option<Arc<GpuTexture2D>>,
    offscreen_sync: bool,
) -> *mut c_void {
    let tex = Arc::new(Texture2dInner {
        desc: D3d11Texture2dDesc {
            width,
            height,
            mip_levels: 1,
            array_size: 1,
            format,
            sample_desc: DxgiSampleDesc { count: 1, quality: 0 },
            usage: 0,
            bind_flags: 0x20,
            cpu_access_flags: 0,
            misc_flags: 0,
        },
        surface,
        depth: None,
        gpu: gpu_tex,
        depth_gpu: None,
        offscreen_sync,
    });
    ComObj::into_raw(
        &ID3D11_RESOURCE_VTBL,
        ResourceComData {
            device: device as usize,
            inner: ComTag::Texture2D(tex),
        },
    )
}

// ---------------------------------------------------------------- Texture Decode Helpers

fn format_byte_size(fmt: u32) -> u32 {
    match fmt {
        2 => 16,
        6 => 12,
        10 | 16 => 8,
        28 | 29 | 41 | 42 | 45 | 87 | 91 => 4,
        57 => 2,
        _ => 4,
    }
}

fn decode_vertex_attrib(bytes: &[u8], off: usize, fmt: u32) -> Vec4 {
    let f = |i: usize| -> f32 {
        bytes
            .get(off + i * 4..off + i * 4 + 4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .unwrap_or(0.0)
    };
    match fmt {
        2 => Vec4::new(f(0), f(1), f(2), f(3)),           // R32G32B32A32_FLOAT
        6 => Vec4::new(f(0), f(1), f(2), 1.0),            // R32G32B32_FLOAT
        16 => Vec4::new(f(0), f(1), 0.0, 1.0),            // R32G32_FLOAT
        41 => Vec4::new(f(0), 0.0, 0.0, 1.0),             // R32_FLOAT
        28 | 29 => {
            // R8G8B8A8_UNORM
            let c = bytes.get(off..off + 4).unwrap_or(&[0, 0, 0, 255]);
            Vec4::new(
                f32::from(c[0]) / 255.0,
                f32::from(c[1]) / 255.0,
                f32::from(c[2]) / 255.0,
                f32::from(c[3]) / 255.0,
            )
        }
        87 | 91 => {
            // B8G8R8A8_UNORM
            let c = bytes.get(off..off + 4).unwrap_or(&[0, 0, 0, 255]);
            Vec4::new(
                f32::from(c[2]) / 255.0,
                f32::from(c[1]) / 255.0,
                f32::from(c[0]) / 255.0,
                f32::from(c[3]) / 255.0,
            )
        }
        _ => Vec4::new(f(0), f(1), f(2), f(3)),
    }
}

fn upload_texture_rows(surf: &mut Surface2D, fmt: u32, src: *const u8, row_pitch: u32) {
    if src.is_null() {
        return;
    }
    let w = surf.width as usize;
    let h = surf.height as usize;
    let bpp = format_byte_size(fmt) as usize;
    let pitch = if row_pitch == 0 { w * bpp } else { row_pitch as usize };
    for y in 0..h {
        // SAFETY: caller supplied `pSysMem` with at least `h * pitch` bytes.
        let row = unsafe { std::slice::from_raw_parts(src.add(y * pitch), (w * bpp).min(pitch)) };
        for x in 0..w {
            let dst_idx = (y * w + x) * 4;
            let src_idx = x * bpp;
            if src_idx + 4 <= row.len() {
                match fmt {
                    87 | 91 => {
                        surf.rgba[dst_idx] = row[src_idx + 2];
                        surf.rgba[dst_idx + 1] = row[src_idx + 1];
                        surf.rgba[dst_idx + 2] = row[src_idx];
                        surf.rgba[dst_idx + 3] = row[src_idx + 3];
                    }
                    2 if src_idx + 16 <= row.len() => {
                        for k in 0..4 {
                            let val = f32::from_le_bytes([
                                row[src_idx + k * 4],
                                row[src_idx + k * 4 + 1],
                                row[src_idx + k * 4 + 2],
                                row[src_idx + k * 4 + 3],
                            ]);
                            surf.rgba[dst_idx + k] = (val.clamp(0.0, 1.0) * 255.0).round() as u8;
                        }
                    }
                    _ => {
                        surf.rgba[dst_idx..dst_idx + 4].copy_from_slice(&row[src_idx..src_idx + 4]);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- ID3D11Device Implementation

unsafe extern "win64" fn dev_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    // SAFETY: valid `DeviceCom`.
    unsafe { query_iids::<ID3D11DeviceVtbl, DeviceData>(this, riid, ppv, &[IID_ID3D11DEVICE]) }
}

unsafe extern "win64" fn dev_create_buffer(
    this: *mut c_void,
    desc: *const D3d11BufferDesc,
    init: *const D3d11SubresourceData,
    pp_buf: *mut *mut c_void,
) -> Hresult {
    if pp_buf.is_null() || desc.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: caller pointers checked.
    let d = unsafe { desc.read_unaligned() };
    let size = (d.byte_width as usize).min(256 * 1024 * 1024);
    let mut data = vec![0u8; size];
    if !init.is_null() {
        // SAFETY: readable initial data struct.
        let s = unsafe { init.read_unaligned() };
        if !s.sys_mem.is_null() && size > 0 {
            // SAFETY: caller supplied `size` bytes.
            let slice = unsafe { std::slice::from_raw_parts(s.sys_mem, size) };
            data.copy_from_slice(slice);
        }
    }
    let gpu_buf = GpuContext::get().and_then(|ctx| ctx.create_buffer(size, Some(&data)));
    let buf = Arc::new(BufferInner {
        desc: d,
        data: Mutex::new(Arc::new(data)),
        gpu: gpu_buf,
    });
    let obj = ComObj::into_raw(
        &ID3D11_RESOURCE_VTBL,
        ResourceComData {
            device: this as usize,
            inner: ComTag::Buffer(buf),
        },
    );
    // SAFETY: out ptr.
    unsafe { pp_buf.write_unaligned(obj) };
    S_OK
}

unsafe extern "win64" fn dev_create_tex1d(
    _this: *mut c_void,
    _desc: *const c_void,
    _init: *const c_void,
    pp_tex: *mut *mut c_void,
) -> Hresult {
    if !pp_tex.is_null() {
        unsafe { pp_tex.write_unaligned(std::ptr::null_mut()) };
    }
    E_INVALIDARG
}

unsafe extern "win64" fn dev_create_tex2d(
    this: *mut c_void,
    desc: *const D3d11Texture2dDesc,
    init: *const D3d11SubresourceData,
    pp_tex: *mut *mut c_void,
) -> Hresult {
    if pp_tex.is_null() || desc.is_null() {
        return E_INVALIDARG;
    }
    // SAFETY: readable descriptor.
    let d = unsafe { desc.read_unaligned() };
    let w = d.width.clamp(1, 8192);
    let h = d.height.clamp(1, 8192);
    let mut surf = Surface2D::new(w, h);
    if !init.is_null() {
        // SAFETY: readable subresource descriptor.
        let s = unsafe { init.read_unaligned() };
        upload_texture_rows(&mut surf, d.format, s.sys_mem, s.sys_mem_pitch);
    }
    let is_depth = (d.bind_flags & 0x40) != 0 || matches!(d.format, 45 | 55 | 20 | 40);
    let gpu_ctx = GpuContext::get();
    let (gpu, depth_gpu) = if let Some(ref gc) = gpu_ctx {
        if is_depth {
            (None, gc.create_texture_2d(w, h, VK_FORMAT_D32_SFLOAT, true))
        } else {
            let gt = gc.create_texture_2d(w, h, VK_FORMAT_R8G8B8A8_UNORM, false);
            if let (Some(ref tex), true) = (&gt, !init.is_null()) {
                gc.upload_rgba(tex, &surf.rgba);
            }
            (gt, None)
        }
    } else {
        (None, None)
    };
    let inner = Arc::new(Texture2dInner {
        desc: d,
        surface: Arc::new(Mutex::new(surf)),
        depth: is_depth.then(|| Arc::new(Mutex::new(DepthSurface::new(w, h)))),
        gpu,
        depth_gpu,
        offscreen_sync: false,
    });
    let obj = ComObj::into_raw(
        &ID3D11_RESOURCE_VTBL,
        ResourceComData {
            device: this as usize,
            inner: ComTag::Texture2D(inner),
        },
    );
    // SAFETY: out ptr.
    unsafe { pp_tex.write_unaligned(obj) };
    S_OK
}

unsafe extern "win64" fn dev_create_tex3d(
    _this: *mut c_void,
    _desc: *const c_void,
    _init: *const c_void,
    pp_tex: *mut *mut c_void,
) -> Hresult {
    if !pp_tex.is_null() {
        unsafe { pp_tex.write_unaligned(std::ptr::null_mut()) };
    }
    E_INVALIDARG
}

unsafe fn extract_tex2d(res: *mut c_void) -> Option<Arc<Texture2dInner>> {
    if res.is_null() {
        return None;
    }
    // SAFETY: caller passed an ID3D11Resource*
    let obj = unsafe { &*(res as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
    match &obj.data.inner {
        ComTag::Texture2D(t) => Some(t.clone()),
        _ => None,
    }
}

unsafe fn extract_buffer(res: *mut c_void) -> Option<Arc<BufferInner>> {
    if res.is_null() {
        return None;
    }
    let obj = unsafe { &*(res as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
    match &obj.data.inner {
        ComTag::Buffer(b) => Some(b.clone()),
        _ => None,
    }
}

unsafe extern "win64" fn dev_create_srv(
    this: *mut c_void,
    res: *mut c_void,
    _desc: *const D3d11ShaderResourceViewDesc,
    pp_view: *mut *mut c_void,
) -> Hresult {
    if pp_view.is_null() {
        return E_POINTER;
    }
    let Some(t) = (unsafe { extract_tex2d(res) }) else {
        return E_INVALIDARG;
    };
    let view = ComObj::into_raw(
        &ID3D11_VIEW_VTBL,
        ViewComData {
            device: this as usize,
            inner: ViewInner {
                surface: Some(t.surface.clone()),
                depth: t.depth.clone(),
                gpu_tex: t.gpu.clone(),
                gpu_depth: t.depth_gpu.clone(),
                uav_buf: None,
                offscreen_sync: t.offscreen_sync,
            },
        },
    );
    unsafe { pp_view.write_unaligned(view) };
    S_OK
}

unsafe extern "win64" fn dev_create_uav(
    this: *mut c_void,
    res: *mut c_void,
    _desc: *const c_void,
    pp_view: *mut *mut c_void,
) -> Hresult {
    if pp_view.is_null() {
        return E_POINTER;
    }
    if let Some(b) = unsafe { extract_buffer(res) } {
        let view = ComObj::into_raw(
            &ID3D11_VIEW_VTBL,
            ViewComData {
                device: this as usize,
                inner: ViewInner {
                    surface: None,
                    depth: None,
                    gpu_tex: None,
                    gpu_depth: None,
                    uav_buf: Some(b),
                    offscreen_sync: false,
                },
            },
        );
        unsafe { pp_view.write_unaligned(view) };
        return S_OK;
    }
    unsafe { pp_view.write_unaligned(std::ptr::null_mut()) };
    E_INVALIDARG
}

unsafe extern "win64" fn dev_create_rtv(
    this: *mut c_void,
    res: *mut c_void,
    _desc: *const D3d11RenderTargetViewDesc,
    pp_view: *mut *mut c_void,
) -> Hresult {
    if pp_view.is_null() {
        return E_POINTER;
    }
    let Some(t) = (unsafe { extract_tex2d(res) }) else {
        return E_INVALIDARG;
    };
    let view = ComObj::into_raw(
        &ID3D11_VIEW_VTBL,
        ViewComData {
            device: this as usize,
            inner: ViewInner {
                surface: Some(t.surface.clone()),
                depth: None,
                gpu_tex: t.gpu.clone(),
                gpu_depth: None,
                uav_buf: None,
                offscreen_sync: t.offscreen_sync,
            },
        },
    );
    unsafe { pp_view.write_unaligned(view) };
    S_OK
}

unsafe extern "win64" fn dev_create_dsv(
    this: *mut c_void,
    res: *mut c_void,
    _desc: *const D3d11DepthStencilViewDesc,
    pp_view: *mut *mut c_void,
) -> Hresult {
    if pp_view.is_null() {
        return E_POINTER;
    }
    let Some(t) = (unsafe { extract_tex2d(res) }) else {
        return E_INVALIDARG;
    };
    let ds = t.depth.clone().unwrap_or_else(|| {
        let s = t.surface.lock().unwrap();
        Arc::new(Mutex::new(DepthSurface::new(s.width, s.height)))
    });
    let gd = t.depth_gpu.clone().or_else(|| {
        let s = t.surface.lock().unwrap();
        GpuContext::get().and_then(|gc| gc.create_texture_2d(s.width, s.height, VK_FORMAT_D32_SFLOAT, true))
    });
    let view = ComObj::into_raw(
        &ID3D11_VIEW_VTBL,
        ViewComData {
            device: this as usize,
            inner: ViewInner {
                surface: None,
                depth: Some(ds),
                gpu_tex: None,
                gpu_depth: gd,
                uav_buf: None,
                offscreen_sync: false,
            },
        },
    );
    unsafe { pp_view.write_unaligned(view) };
    S_OK
}

unsafe extern "win64" fn dev_create_input_layout(
    this: *mut c_void,
    descs: *const D3d11InputElementDesc,
    num: u32,
    _bytecode: *const u8,
    _bytecode_len: usize,
    pp_layout: *mut *mut c_void,
) -> Hresult {
    if pp_layout.is_null() || descs.is_null() {
        return E_INVALIDARG;
    }
    let mut elements = Vec::with_capacity((num as usize).min(64));
    let mut slot_offsets: HashMap<u32, u32> = HashMap::new();
    for i in 0..(num as usize).min(64) {
        // SAFETY: bounded by `num`.
        let d = unsafe { descs.add(i).read_unaligned() };
        let sem = unsafe { k32::cstr_to_string(d.semantic_name) }
            .unwrap_or_default()
            .to_ascii_uppercase();
        let cur_off = slot_offsets.entry(d.input_slot).or_insert(0);
        let offset = if d.aligned_byte_offset == u32::MAX {
            *cur_off
        } else {
            d.aligned_byte_offset
        };
        *cur_off = offset + format_byte_size(d.format);
        elements.push(InputElement {
            semantic: sem,
            semantic_index: d.semantic_index,
            format: d.format,
            input_slot: d.input_slot,
            offset,
        });
    }
    let obj = ComObj::into_raw(
        &ID3D11_LAYOUT_VTBL,
        LayoutComData {
            device: this as usize,
            inner: Arc::new(InputLayoutInner { elements }),
        },
    );
    unsafe { pp_layout.write_unaligned(obj) };
    S_OK
}

unsafe fn create_shader_common(
    device: *mut c_void,
    bytecode: *const u8,
    len: usize,
    pp_shader: *mut *mut c_void,
) -> Hresult {
    if pp_shader.is_null() || bytecode.is_null() || !(32..=16 * 1024 * 1024).contains(&len) {
        return E_INVALIDARG;
    }
    // SAFETY: caller supplied `len` bytes.
    let bytes = unsafe { std::slice::from_raw_parts(bytecode, len) };
    let Ok(program) = dxbc::parse(bytes) else {
        return E_INVALIDARG;
    };
    let obj = ComObj::into_raw(
        &ID3D11_SHADER_VTBL,
        ShaderComData {
            device: device as usize,
            inner: Arc::new(ShaderInner {
                id: NEXT_SHADER_ID.fetch_add(1, Ordering::Relaxed),
                program,
                spirv_cache: Mutex::new(HashMap::new()),
            }),
        },
    );
    unsafe { pp_shader.write_unaligned(obj) };
    S_OK
}

unsafe extern "win64" fn dev_create_vs(
    this: *mut c_void,
    bc: *const u8,
    len: usize,
    _cl: *mut c_void,
    out: *mut *mut c_void,
) -> Hresult {
    unsafe { create_shader_common(this, bc, len, out) }
}

unsafe extern "win64" fn dev_create_ps(
    this: *mut c_void,
    bc: *const u8,
    len: usize,
    _cl: *mut c_void,
    out: *mut *mut c_void,
) -> Hresult {
    unsafe { create_shader_common(this, bc, len, out) }
}

unsafe extern "win64" fn dev_create_gs(
    this: *mut c_void,
    bc: *const u8,
    len: usize,
    _cl: *mut c_void,
    out: *mut *mut c_void,
) -> Hresult {
    unsafe { create_shader_common(this, bc, len, out) }
}

unsafe extern "win64" fn dev_create_gs_so(
    _this: *mut c_void,
    _bc: *const u8,
    _len: usize,
    _so: *const c_void,
    _n: u32,
    _s: *const u32,
    _ns: u32,
    _r: u32,
    _cl: *mut c_void,
    out: *mut *mut c_void,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    E_INVALIDARG
}

unsafe extern "win64" fn dev_create_hs(
    _this: *mut c_void,
    _bc: *const u8,
    _len: usize,
    _cl: *mut c_void,
    out: *mut *mut c_void,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    E_INVALIDARG
}

unsafe extern "win64" fn dev_create_ds(
    _this: *mut c_void,
    _bc: *const u8,
    _len: usize,
    _cl: *mut c_void,
    out: *mut *mut c_void,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    E_INVALIDARG
}

unsafe extern "win64" fn dev_create_cs(
    this: *mut c_void,
    bc: *const u8,
    len: usize,
    _cl: *mut c_void,
    out: *mut *mut c_void,
) -> Hresult {
    unsafe { create_shader_common(this, bc, len, out) }
}

unsafe extern "win64" fn dev_create_class_linkage(
    _this: *mut c_void,
    out: *mut *mut c_void,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    E_INVALIDARG
}

unsafe extern "win64" fn dev_create_blend(
    this: *mut c_void,
    desc: *const D3d11BlendDesc,
    out: *mut *mut c_void,
) -> Hresult {
    if out.is_null() || desc.is_null() {
        return E_INVALIDARG;
    }
    let d = unsafe { desc.read_unaligned() };
    let obj = ComObj::into_raw(
        &ID3D11_STATE_VTBL,
        StateComData {
            device: this as usize,
            tag: StateTag::Blend(Box::new(d)),
        },
    );
    unsafe { out.write_unaligned(obj) };
    S_OK
}

unsafe extern "win64" fn dev_create_ds_state(
    this: *mut c_void,
    desc: *const D3d11DepthStencilDesc,
    out: *mut *mut c_void,
) -> Hresult {
    if out.is_null() || desc.is_null() {
        return E_INVALIDARG;
    }
    let d = unsafe { desc.read_unaligned() };
    let obj = ComObj::into_raw(
        &ID3D11_STATE_VTBL,
        StateComData {
            device: this as usize,
            tag: StateTag::DepthStencil(d),
        },
    );
    unsafe { out.write_unaligned(obj) };
    S_OK
}

unsafe extern "win64" fn dev_create_rast(
    this: *mut c_void,
    desc: *const D3d11RasterizerDesc,
    out: *mut *mut c_void,
) -> Hresult {
    if out.is_null() || desc.is_null() {
        return E_INVALIDARG;
    }
    let d = unsafe { desc.read_unaligned() };
    let obj = ComObj::into_raw(
        &ID3D11_STATE_VTBL,
        StateComData {
            device: this as usize,
            tag: StateTag::Rasterizer(d),
        },
    );
    unsafe { out.write_unaligned(obj) };
    S_OK
}

fn map_address_mode(m: i32) -> AddressMode {
    match m {
        2 => AddressMode::Mirror,
        3..=5 => AddressMode::Clamp,
        _ => AddressMode::Wrap,
    }
}

unsafe extern "win64" fn dev_create_sampler(
    this: *mut c_void,
    desc: *const D3d11SamplerDesc,
    out: *mut *mut c_void,
) -> Hresult {
    if out.is_null() || desc.is_null() {
        return E_INVALIDARG;
    }
    let d = unsafe { desc.read_unaligned() };
    let filter = if d.filter == 0 {
        FilterMode::Nearest
    } else {
        FilterMode::Linear
    };
    let s = SamplerInner {
        desc: d,
        sampler: SamplerDesc {
            filter,
            address_u: map_address_mode(d.address_u),
            address_v: map_address_mode(d.address_v),
        },
    };
    let obj = ComObj::into_raw(
        &ID3D11_STATE_VTBL,
        StateComData {
            device: this as usize,
            tag: StateTag::Sampler(s),
        },
    );
    unsafe { out.write_unaligned(obj) };
    S_OK
}

unsafe extern "win64" fn dev_create_misc(
    _this: *mut c_void,
    _desc: *const c_void,
    out: *mut *mut c_void,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    E_INVALIDARG
}

unsafe extern "win64" fn dev_create_deferred(
    _this: *mut c_void,
    _flags: u32,
    out: *mut *mut c_void,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    E_INVALIDARG
}

unsafe extern "win64" fn dev_open_shared(
    _this: *mut c_void,
    _h: usize,
    _riid: *const Guid,
    out: *mut *mut c_void,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    E_INVALIDARG
}

unsafe extern "win64" fn dev_check_fmt(
    _this: *mut c_void,
    _fmt: u32,
    out: *mut u32,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(0xFFFF) };
    }
    S_OK
}

unsafe extern "win64" fn dev_check_msaa(
    _this: *mut c_void,
    _fmt: u32,
    _sc: u32,
    out: *mut u32,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(1) };
    }
    S_OK
}

unsafe extern "win64" fn dev_check_counter_info(_this: *mut c_void, _out: *mut c_void) {}
unsafe extern "win64" fn dev_check_counter(
    _this: *mut c_void,
    _d: *const c_void,
    _t: *mut u32,
    _a: *mut u32,
    _n: *mut u8,
    _nl: *mut u32,
    _u: *mut u8,
    _ul: *mut u32,
    _ds: *mut u8,
    _dl: *mut u32,
) -> Hresult {
    E_INVALIDARG
}

unsafe extern "win64" fn dev_check_feature(
    _this: *mut c_void,
    _f: u32,
    data: *mut c_void,
    sz: u32,
) -> Hresult {
    if !data.is_null() && sz > 0 {
        // SAFETY: zero-initialize caller feature struct.
        unsafe { std::ptr::write_bytes(data as *mut u8, 0, sz as usize) };
    }
    S_OK
}

unsafe extern "win64" fn dev_get_feature_level(this: *mut c_void) -> u32 {
    if this.is_null() {
        return D3D_FEATURE_LEVEL_11_0;
    }
    // SAFETY: valid `DeviceCom`.
    unsafe { (*(this as *const DeviceCom)).data.feature_level }
}

unsafe extern "win64" fn dev_get_creation_flags(this: *mut c_void) -> u32 {
    if this.is_null() {
        return 0;
    }
    // SAFETY: valid `DeviceCom`.
    unsafe { (*(this as *const DeviceCom)).data.flags }
}

unsafe extern "win64" fn dev_removed_reason(_this: *mut c_void) -> Hresult {
    S_OK
}

unsafe extern "win64" fn dev_get_immediate_context(this: *mut c_void, out: *mut *mut c_void) {
    if out.is_null() || this.is_null() {
        return;
    }
    // SAFETY: valid `DeviceCom`.
    let dev = unsafe { &*(this as *const DeviceCom) };
    let ctx = dev.data.context;
    // SAFETY: valid context pointer.
    unsafe { add_ref::<ID3D11DeviceContextVtbl, ContextData>(ctx) };
    // SAFETY: out pointer.
    unsafe { out.write_unaligned(ctx) };
}

unsafe extern "win64" fn dev_set_exc(_this: *mut c_void, _m: u32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev_get_exc(_this: *mut c_void) -> u32 {
    0
}

unsafe extern "win64" fn dev_release(this: *mut c_void) -> u32 {
    if this.is_null() {
        return 0;
    }
    // SAFETY: valid `DeviceCom`.
    let ctx = unsafe { (*(this as *const DeviceCom)).data.context };
    let prev = unsafe { (&*(this as *const DeviceCom)).refs.fetch_sub(1, std::sync::atomic::Ordering::Release) };
    if prev == 1 {
        std::sync::atomic::fence(std::sync::atomic::Ordering::Acquire);
        // SAFETY: last reference dropped.
        unsafe {
            release::<ID3D11DeviceContextVtbl, ContextData>(ctx);
            drop(Box::from_raw(this as *mut DeviceCom));
        }
    }
    prev.saturating_sub(1)
}

static ID3D11_DEVICE_VTBL: ID3D11DeviceVtbl = ID3D11DeviceVtbl {
    query_interface: dev_qi,
    add_ref: add_ref::<ID3D11DeviceVtbl, DeviceData>,
    release: dev_release,
    create_buffer: dev_create_buffer,
    create_texture1d: dev_create_tex1d,
    create_texture2d: dev_create_tex2d,
    create_texture3d: dev_create_tex3d,
    create_shader_resource_view: dev_create_srv,
    create_unordered_access_view: dev_create_uav,
    create_render_target_view: dev_create_rtv,
    create_depth_stencil_view: dev_create_dsv,
    create_input_layout: dev_create_input_layout,
    create_vertex_shader: dev_create_vs,
    create_geometry_shader: dev_create_gs,
    create_geometry_shader_so: dev_create_gs_so,
    create_pixel_shader: dev_create_ps,
    create_hull_shader: dev_create_hs,
    create_domain_shader: dev_create_ds,
    create_compute_shader: dev_create_cs,
    create_class_linkage: dev_create_class_linkage,
    create_blend_state: dev_create_blend,
    create_depth_stencil_state: dev_create_ds_state,
    create_rasterizer_state: dev_create_rast,
    create_sampler_state: dev_create_sampler,
    create_query: dev_create_misc,
    create_predicate: dev_create_misc,
    create_counter: dev_create_misc,
    create_deferred_context: dev_create_deferred,
    open_shared_resource: dev_open_shared,
    check_format_support: dev_check_fmt,
    check_msaa_quality: dev_check_msaa,
    check_counter_info: dev_check_counter_info,
    check_counter: dev_check_counter,
    check_feature_support: dev_check_feature,
    get_private_data: child_get_private,
    set_private_data: child_set_private,
    set_private_data_interface: child_set_private_iface,
    get_feature_level: dev_get_feature_level,
    get_creation_flags: dev_get_creation_flags,
    get_device_removed_reason: dev_removed_reason,
    get_immediate_context: dev_get_immediate_context,
    set_exception_mode: dev_set_exc,
    get_exception_mode: dev_get_exc,
};

// ---------------------------------------------------------------- ID3D11DeviceContext Implementation

unsafe extern "win64" fn ctx_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    // SAFETY: valid `ContextCom`.
    unsafe { query_iids::<ID3D11DeviceContextVtbl, ContextData>(this, riid, ppv, &[IID_ID3D11DEVICECONTEXT]) }
}

unsafe extern "win64" fn ctx_get_device(this: *mut c_void, out: *mut *mut c_void) {
    if out.is_null() || this.is_null() {
        return;
    }
    // SAFETY: valid `ContextCom`.
    let ctx = unsafe { &*(this as *const ContextCom) };
    let dev = ctx.data.inner.device as *mut c_void;
    if !dev.is_null() {
        unsafe { add_ref::<ID3D11DeviceVtbl, DeviceData>(dev) };
    }
    unsafe { out.write_unaligned(dev) };
}

unsafe fn set_cbuffers(
    dst: &mut [Option<Arc<BufferInner>>; 8],
    start: u32,
    num: u32,
    cbs: *const *mut c_void,
) {
    if cbs.is_null() {
        return;
    }
    for i in 0..num {
        let slot = (start + i) as usize;
        if slot >= dst.len() {
            break;
        }
        let ptr = unsafe { *cbs.add(i as usize) };
        if ptr.is_null() {
            dst[slot] = None;
        } else {
            let obj = unsafe { &*(ptr as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
            if let ComTag::Buffer(b) = &obj.data.inner {
                dst[slot] = Some(b.clone());
            }
        }
    }
}

unsafe extern "win64" fn ctx_vs_set_cbs(
    this: *mut c_void,
    start: u32,
    num: u32,
    cbs: *const *mut c_void,
) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    unsafe { set_cbuffers(&mut st.vs_cbs, start, num, cbs) };
}

unsafe extern "win64" fn ctx_ps_set_cbs(
    this: *mut c_void,
    start: u32,
    num: u32,
    cbs: *const *mut c_void,
) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    unsafe { set_cbuffers(&mut st.ps_cbs, start, num, cbs) };
}

unsafe extern "win64" fn ctx_ps_set_srvs(
    this: *mut c_void,
    start: u32,
    num: u32,
    srvs: *const *mut c_void,
) {
    if this.is_null() || srvs.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    for i in 0..num {
        let slot = (start + i) as usize;
        if slot >= st.ps_srvs.len() {
            break;
        }
        let ptr = unsafe { *srvs.add(i as usize) };
        if ptr.is_null() {
            st.ps_srvs[slot] = None;
            st.ps_srv_gpus[slot] = None;
        } else {
            let obj = unsafe { &*(ptr as *const ComObj<ID3D11ViewVtbl, ViewComData>) };
            st.ps_srvs[slot] = obj.data.inner.surface.clone();
            st.ps_srv_gpus[slot] = obj.data.inner.gpu_tex.clone();
        }
    }
}

unsafe extern "win64" fn ctx_ps_set_samplers(
    this: *mut c_void,
    start: u32,
    num: u32,
    samplers: *const *mut c_void,
) {
    if this.is_null() || samplers.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    for i in 0..num {
        let slot = (start + i) as usize;
        if slot >= st.ps_samplers.len() {
            break;
        }
        let ptr = unsafe { *samplers.add(i as usize) };
        if ptr.is_null() {
            st.ps_samplers[slot] = SamplerDesc::default();
        } else {
            let obj = unsafe { &*(ptr as *const ComObj<ID3D11StateVtbl, StateComData>) };
            if let StateTag::Sampler(ref s) = obj.data.tag {
                st.ps_samplers[slot] = s.sampler.clone();
            }
        }
    }
}

unsafe extern "win64" fn ctx_ps_set_shader(
    this: *mut c_void,
    shader: *mut c_void,
    _ci: *const *mut c_void,
    _nci: u32,
) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    st.ps = if shader.is_null() {
        None
    } else {
        Some(unsafe { (&*(shader as *const ComObj<ID3D11ChildVtbl, ShaderComData>)).data.inner.clone() })
    };
}

unsafe extern "win64" fn ctx_vs_set_shader(
    this: *mut c_void,
    shader: *mut c_void,
    _ci: *const *mut c_void,
    _nci: u32,
) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    st.vs = if shader.is_null() {
        None
    } else {
        Some(unsafe { (&*(shader as *const ComObj<ID3D11ChildVtbl, ShaderComData>)).data.inner.clone() })
    };
}

unsafe extern "win64" fn ctx_ia_set_layout(this: *mut c_void, layout: *mut c_void) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    st.input_layout = if layout.is_null() {
        None
    } else {
        Some(unsafe { (&*(layout as *const ComObj<ID3D11ChildVtbl, LayoutComData>)).data.inner.clone() })
    };
}

unsafe extern "win64" fn ctx_ia_set_vbs(
    this: *mut c_void,
    start: u32,
    num: u32,
    vbs: *const *mut c_void,
    strides: *const u32,
    offsets: *const u32,
) {
    if this.is_null() || vbs.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    for i in 0..num {
        let slot = (start + i) as usize;
        if slot >= st.vertex_buffers.len() {
            break;
        }
        let ptr = unsafe { *vbs.add(i as usize) };
        if ptr.is_null() {
            st.vertex_buffers[slot] = None;
        } else {
            let obj = unsafe { &*(ptr as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
            if let ComTag::Buffer(b) = &obj.data.inner {
                let stride = if strides.is_null() { 0 } else { unsafe { *strides.add(i as usize) } };
                let off = if offsets.is_null() { 0 } else { unsafe { *offsets.add(i as usize) } };
                st.vertex_buffers[slot] = Some((b.clone(), stride, off));
            }
        }
    }
}

unsafe extern "win64" fn ctx_ia_set_ib(
    this: *mut c_void,
    ib: *mut c_void,
    format: u32,
    offset: u32,
) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    if ib.is_null() {
        st.index_buffer = None;
    } else {
        let obj = unsafe { &*(ib as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
        if let ComTag::Buffer(b) = &obj.data.inner {
            st.index_buffer = Some((b.clone(), format, offset));
        }
    }
}

unsafe extern "win64" fn ctx_ia_set_topology(this: *mut c_void, topo: u32) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    st.topology = match topo {
        1 => Topology::PointList,
        2 => Topology::LineList,
        3 => Topology::LineStrip,
        5 => Topology::TriangleStrip,
        _ => Topology::TriangleList,
    };
}

unsafe extern "win64" fn ctx_om_set_rtvs(
    this: *mut c_void,
    num: u32,
    rtvs: *const *mut c_void,
    dsv: *mut c_void,
) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    if num > 0 && !rtvs.is_null() {
        let first = unsafe { *rtvs };
        if first.is_null() {
            st.rtv = None;
            st.rtv_gpu = None;
            st.rtv_offscreen_sync = false;
        } else {
            let obj = unsafe { &*(first as *const ComObj<ID3D11ViewVtbl, ViewComData>) };
            st.rtv = obj.data.inner.surface.clone();
            st.rtv_gpu = obj.data.inner.gpu_tex.clone();
            st.rtv_offscreen_sync = obj.data.inner.offscreen_sync;
        }
    } else {
        st.rtv = None;
        st.rtv_gpu = None;
        st.rtv_offscreen_sync = false;
    }
    if dsv.is_null() {
        st.dsv = None;
        st.dsv_gpu = None;
    } else {
        let obj = unsafe { &*(dsv as *const ComObj<ID3D11ViewVtbl, ViewComData>) };
        st.dsv = obj.data.inner.depth.clone();
        st.dsv_gpu = obj.data.inner.gpu_depth.clone();
    }
}

unsafe extern "win64" fn ctx_om_set_rtvs_uavs(
    this: *mut c_void,
    num: u32,
    rtvs: *const *mut c_void,
    dsv: *mut c_void,
    _uav_start: u32,
    _uav_num: u32,
    _uavs: *const *mut c_void,
    _counts: *const u32,
) {
    unsafe { ctx_om_set_rtvs(this, num, rtvs, dsv) };
}

fn map_blend_factor(f: i32) -> BlendFactor {
    match f {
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

fn map_cmp_func(f: i32) -> CmpFunc {
    match f {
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

unsafe extern "win64" fn ctx_om_set_blend(
    this: *mut c_void,
    state: *mut c_void,
    _factor: *const f32,
    _mask: u32,
) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    if state.is_null() {
        st.pipeline.blend_enable = false;
    } else {
        let obj = unsafe { &*(state as *const ComObj<ID3D11StateVtbl, StateComData>) };
        if let StateTag::Blend(ref d) = obj.data.tag {
            let rt = d.render_target[0];
            st.pipeline.blend_enable = rt.blend_enable != 0;
            st.pipeline.src_blend = map_blend_factor(rt.src_blend);
            st.pipeline.dst_blend = map_blend_factor(rt.dest_blend);
            st.pipeline.src_alpha = map_blend_factor(rt.src_blend_alpha);
            st.pipeline.dst_alpha = map_blend_factor(rt.dest_blend_alpha);
        }
    }
}

unsafe extern "win64" fn ctx_om_set_ds(this: *mut c_void, state: *mut c_void, _ref: u32) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    if state.is_null() {
        st.pipeline.depth_test = false;
        st.pipeline.depth_write = false;
    } else {
        let obj = unsafe { &*(state as *const ComObj<ID3D11StateVtbl, StateComData>) };
        if let StateTag::DepthStencil(d) = obj.data.tag {
            st.pipeline.depth_test = d.depth_enable != 0;
            st.pipeline.depth_write = d.depth_write_mask != 0;
            st.pipeline.depth_func = map_cmp_func(d.depth_func);
        }
    }
}

unsafe extern "win64" fn ctx_rs_set_state(this: *mut c_void, state: *mut c_void) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    if state.is_null() {
        st.pipeline.cull = CullMode::Back;
        st.pipeline.fill = FillMode::Solid;
        st.pipeline.front_ccw = false;
        st.scissor_enabled = false;
    } else {
        let obj = unsafe { &*(state as *const ComObj<ID3D11StateVtbl, StateComData>) };
        if let StateTag::Rasterizer(d) = obj.data.tag {
            st.pipeline.fill = if d.fill_mode == 2 {
                FillMode::Wireframe
            } else {
                FillMode::Solid
            };
            st.pipeline.cull = match d.cull_mode {
                1 => CullMode::None,
                2 => CullMode::Front,
                _ => CullMode::Back,
            };
            st.pipeline.front_ccw = d.front_counter_clockwise != 0;
            st.scissor_enabled = d.scissor_enable != 0;
        }
    }
    st.pipeline.scissor = if st.scissor_enabled {
        st.scissor_rect
    } else {
        None
    };
}

unsafe extern "win64" fn ctx_rs_set_viewports(
    this: *mut c_void,
    num: u32,
    vps: *const D3d11Viewport,
) {
    if this.is_null() || num == 0 || vps.is_null() {
        return;
    }
    let vp = unsafe { vps.read_unaligned() };
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    st.pipeline.viewport = Viewport {
        x: vp.top_left_x,
        y: vp.top_left_y,
        width: vp.width.max(1.0),
        height: vp.height.max(1.0),
        min_depth: vp.min_depth,
        max_depth: vp.max_depth,
    };
}

unsafe extern "win64" fn ctx_rs_set_scissor(
    this: *mut c_void,
    num: u32,
    rects: *const D3d11Rect,
) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    st.scissor_rect = if num > 0 && !rects.is_null() {
        let r = unsafe { rects.read_unaligned() };
        Some([r.left, r.top, r.right, r.bottom])
    } else {
        None
    };
    st.pipeline.scissor = if st.scissor_enabled {
        st.scissor_rect
    } else {
        None
    };
}

unsafe extern "win64" fn ctx_map(
    _this: *mut c_void,
    res: *mut c_void,
    _sub: u32,
    map_type: u32,
    _flags: u32,
    mapped: *mut D3d11MappedSubresource,
) -> Hresult {
    if res.is_null() || mapped.is_null() {
        return E_INVALIDARG;
    }
    let obj = unsafe { &*(res as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
    match &obj.data.inner {
        ComTag::Buffer(b) => {
            let mut arc = b.data.lock().unwrap();
            let data = Arc::make_mut(&mut arc);
            if matches!(map_type, 1 | 3) {
                if let Some(ref gbuf) = b.gpu {
                    gbuf.read(0, data);
                }
            }
            let len = data.len() as u32;
            let ptr = data.as_mut_ptr();
            unsafe {
                mapped.write_unaligned(D3d11MappedSubresource {
                    data: ptr,
                    row_pitch: len,
                    depth_pitch: len,
                });
            }
            S_OK
        }
        ComTag::Texture2D(t) => {
            if matches!(map_type, 1 | 3) {
                if let (Some(gc), Some(ref gt)) = (GpuContext::get(), &t.gpu) {
                    let rgba = gc.readback_rgba(gt);
                    let mut surf = t.surface.lock().unwrap();
                    let n = surf.rgba.len().min(rgba.len());
                    surf.rgba[..n].copy_from_slice(&rgba[..n]);
                }
            }
            let mut surf = t.surface.lock().unwrap();
            let row_pitch = surf.width * 4;
            let ptr = surf.rgba.as_mut_ptr();
            unsafe {
                mapped.write_unaligned(D3d11MappedSubresource {
                    data: ptr,
                    row_pitch,
                    depth_pitch: row_pitch * surf.height,
                });
            }
            S_OK
        }
    }
}

unsafe extern "win64" fn ctx_unmap(_this: *mut c_void, res: *mut c_void, _sub: u32) {
    if res.is_null() {
        return;
    }
    let obj = unsafe { &*(res as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
    match &obj.data.inner {
        ComTag::Buffer(b) => {
            if let Some(ref gbuf) = b.gpu {
                let data = b.data.lock().unwrap();
                gbuf.write(0, &data);
            }
        }
        ComTag::Texture2D(t) => {
            if let (Some(gc), Some(ref gt)) = (GpuContext::get(), &t.gpu) {
                let surf = t.surface.lock().unwrap();
                gc.upload_rgba(gt, &surf.rgba);
            }
        }
    }
}

unsafe extern "win64" fn ctx_update_subresource(
    _this: *mut c_void,
    dst_res: *mut c_void,
    _dst_sub: u32,
    _dst_box: *const c_void,
    src_data: *const u8,
    src_row_pitch: u32,
    _src_depth_pitch: u32,
) {
    if dst_res.is_null() || src_data.is_null() {
        return;
    }
    let obj = unsafe { &*(dst_res as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
    match &obj.data.inner {
        ComTag::Buffer(b) => {
            let mut arc = b.data.lock().unwrap();
            let data = Arc::make_mut(&mut arc);
            let len = data.len();
            if len > 0 {
                let src = unsafe { std::slice::from_raw_parts(src_data, len) };
                data.copy_from_slice(src);
                if let Some(ref gbuf) = b.gpu {
                    gbuf.write(0, src);
                }
            }
        }
        ComTag::Texture2D(t) => {
            let mut surf = t.surface.lock().unwrap();
            upload_texture_rows(&mut surf, t.desc.format, src_data, src_row_pitch);
            if let (Some(gc), Some(ref gt)) = (GpuContext::get(), &t.gpu) {
                gc.upload_rgba(gt, &surf.rgba);
            }
        }
    }
}

unsafe extern "win64" fn ctx_clear_rtv(
    _this: *mut c_void,
    rtv: *mut c_void,
    rgba: *const f32,
) {
    if rtv.is_null() || rgba.is_null() {
        return;
    }
    let obj = unsafe { &*(rtv as *const ComObj<ID3D11ViewVtbl, ViewComData>) };
    let color = unsafe { [*rgba, *rgba.add(1), *rgba.add(2), *rgba.add(3)] };
    if let (Some(gc), Some(ref gt)) = (GpuContext::get(), &obj.data.inner.gpu_tex) {
        gc.clear_color(gt, color);
        if !obj.data.inner.offscreen_sync {
            return;
        }
    }
    if let Some(ref s) = obj.data.inner.surface {
        s.lock().unwrap().clear_color(color);
    }
}

unsafe extern "win64" fn ctx_clear_dsv(
    _this: *mut c_void,
    dsv: *mut c_void,
    flags: u32,
    depth: f32,
    _stencil: u8,
) {
    if dsv.is_null() || (flags & 1) == 0 {
        return;
    }
    let obj = unsafe { &*(dsv as *const ComObj<ID3D11ViewVtbl, ViewComData>) };
    if let (Some(gc), Some(ref gd)) = (GpuContext::get(), &obj.data.inner.gpu_depth) {
        gc.clear_depth(gd, depth);
        return;
    }
    if let Some(ref ds) = obj.data.inner.depth {
        ds.lock().unwrap().clear(depth);
    }
}

#[allow(clippy::too_many_arguments)]
fn execute_draw(
    ctx: &ContextCom,
    vertex_count: u32,
    start_vertex: u32,
    indexed: bool,
    start_index: u32,
    base_vertex: i32,
    inst_count: u32,
    start_inst: u32,
) {
    let (
        rtv,
        rtv_gpu,
        rtv_offscreen_sync,
        dsv,
        dsv_gpu,
        vs,
        ps,
        layout,
        vbs,
        ib,
        vs_cb_bufs,
        ps_cb_bufs,
        ps_tex_arcs,
        ps_srv_gpus,
        ps_samplers,
        mut pipe,
        topo,
    ) = {
        let st = ctx.data.inner.state.lock().unwrap();
        let Some(rtv) = st.rtv.clone() else {
            return;
        };
        let Some(vs) = st.vs.clone() else {
            return;
        };
        (
            rtv,
            st.rtv_gpu.clone(),
            st.rtv_offscreen_sync,
            st.dsv.clone(),
            st.dsv_gpu.clone(),
            vs,
            st.ps.clone(),
            st.input_layout.clone(),
            st.vertex_buffers.clone(),
            st.index_buffer.clone(),
            st.vs_cbs.clone(),
            st.ps_cbs.clone(),
            st.ps_srvs.clone(),
            st.ps_srv_gpus.clone(),
            st.ps_samplers.clone(),
            st.pipeline.clone(),
            st.topology,
        )
    };

    // Map VS outputs -> (pos_reg, varying_map) and PS inputs <- VS outputs
    let pos_reg = vs
        .program
        .outputs
        .iter()
        .find(|p| p.semantic_name.eq_ignore_ascii_case("SV_POSITION") || p.semantic_name.eq_ignore_ascii_case("POSITION"))
        .map(|p| p.register as usize)
        .unwrap_or(0);
    let mut varying_out_regs: Vec<(usize, String, u32)> = Vec::new();
    for outp in &vs.program.outputs {
        let r = outp.register as usize;
        if r != pos_reg && varying_out_regs.len() < MAX_VARYINGS {
            varying_out_regs.push((r, outp.semantic_name.clone(), outp.semantic_index));
        }
    }
    let ps_in_map: Vec<(usize, usize)> = if let Some(ref ps_prog) = ps {
        ps_prog
            .program
            .inputs
            .iter()
            .filter_map(|pin| {
                varying_out_regs
                    .iter()
                    .position(|(_, name, idx)| name.eq_ignore_ascii_case(&pin.semantic_name) && *idx == pin.semantic_index)
                    .map(|slot| (pin.register as usize, slot))
            })
            .collect()
    } else {
        Vec::new()
    };

    if let (Some(gpu), Some(ref g_rtv)) = (GpuContext::get(), rtv_gpu) {
        let spv_map: Vec<(u32, u32)> = ps_in_map.iter().map(|&(a, b)| (a as u32, b as u32)).collect();
        if let Some((vs_hash, vs_spv)) = vs.get_or_compile_spirv(&[]) {
            let ps_compiled = match ps {
                Some(ref p) => p.get_or_compile_spirv(&spv_map),
                None => {
                    let s = spirv::build_passthrough_ps_spirv();
                    Some((hash_words(&s), s))
                }
            };
            if let Some((ps_hash, ps_spv)) = ps_compiled {
                let vs_cbs_raw: Vec<Option<Arc<Vec<u8>>>> = vs_cb_bufs
                    .iter()
                    .map(|o| o.as_ref().map(|b| Arc::clone(&*b.data.lock().unwrap())))
                    .collect();
                let ps_cbs_raw: Vec<Option<Arc<Vec<u8>>>> = ps_cb_bufs
                    .iter()
                    .map(|o| o.as_ref().map(|b| Arc::clone(&*b.data.lock().unwrap())))
                    .collect();
                let vs_cb_refs: Vec<&[u8]> = vs_cbs_raw
                    .iter()
                    .map(|o| o.as_deref().map_or(&[][..], |v| v.as_slice()))
                    .collect();
                let ps_cb_refs: Vec<&[u8]> = ps_cbs_raw
                    .iter()
                    .map(|o| o.as_deref().map_or(&[][..], |v| v.as_slice()))
                    .collect();

                type VbRawEntry = (Option<Arc<Vec<u8>>>, Option<Arc<GpuBuffer>>, u32, u32);
                let mut vb_raws: Vec<Option<VbRawEntry>> =
                    Vec::with_capacity(vbs.len());
                for o in &vbs {
                    if let Some((b, stride, off)) = o {
                        let d = if b.gpu.is_none() {
                            Some(Arc::clone(&*b.data.lock().unwrap()))
                        } else {
                            None
                        };
                        vb_raws.push(Some((d, b.gpu.clone(), *stride, *off)));
                    } else {
                        vb_raws.push(None);
                    }
                }
                let gpu_vbs: Vec<Option<GpuVertexBufferBind<'_>>> = vb_raws
                    .iter()
                    .map(|o| {
                        o.as_ref().map(|(bytes, gbuf, stride, off)| GpuVertexBufferBind {
                            src: match gbuf {
                                Some(ref gb) => GpuBufferSource::Buffer(gb, *off as usize),
                                None => GpuBufferSource::Slice(
                                    bytes.as_deref().and_then(|v| v.get(*off as usize..)).unwrap_or(&[]),
                                ),
                            },
                            stride: *stride,
                        })
                    })
                    .collect();

                let mut attrs = Vec::new();
                if let Some(ref il) = layout {
                    for (elem_idx, el) in il.elements.iter().enumerate() {
                        let target_reg = vs
                            .program
                            .inputs
                            .iter()
                            .find(|p| p.semantic_name.eq_ignore_ascii_case(&el.semantic) && p.semantic_index == el.semantic_index)
                            .map(|p| p.register)
                            .unwrap_or(elem_idx as u32);
                        attrs.push(GpuVertexAttr {
                            location: target_reg,
                            binding: el.input_slot,
                            vk_format: dxgi_vertex_to_vk_format(el.format),
                            offset: el.offset,
                        });
                    }
                }

                let ib_raw = if indexed {
                    ib.as_ref().map(|(b, fmt, off)| {
                        let d = if b.gpu.is_none() {
                            Arc::clone(&*b.data.lock().unwrap())
                        } else {
                            Arc::new(Vec::new())
                        };
                        (d, b.gpu.clone(), *fmt == 57, *off)
                    })
                } else {
                    None
                };
                let ib_bind = ib_raw.as_ref().map(|(bytes, gbuf, is_u16, off)| {
                    let src = match gbuf {
                        Some(ref gb) => GpuBufferSource::Buffer(gb, *off as usize),
                        None => GpuBufferSource::Slice(bytes.get(*off as usize..).unwrap_or(&[])),
                    };
                    (src, *is_u16)
                });
                let tex_refs: Vec<Option<&GpuTexture2D>> =
                    ps_srv_gpus.iter().map(|o| o.as_deref()).collect();
                let vp_w = if pipe.viewport.width <= 0.0 { g_rtv.width as f32 } else { pipe.viewport.width };
                let vp_h = if pipe.viewport.height <= 0.0 { g_rtv.height as f32 } else { pipe.viewport.height };

                gpu.draw(&GpuDrawCmd {
                    rtv: g_rtv,
                    dsv: dsv_gpu.as_deref(),
                    vs_spirv: &vs_spv,
                    vs_hash,
                    ps_spirv: &ps_spv,
                    ps_hash,
                    topology: topo,
                    attrs: &attrs,
                    vbs: &gpu_vbs,
                    ib: ib_bind,
                    vs_cbs: &vs_cb_refs,
                    ps_cbs: &ps_cb_refs,
                    textures: &tex_refs,
                    samplers: &ps_samplers,
                    viewport: (
                        pipe.viewport.x,
                        pipe.viewport.y,
                        vp_w,
                        vp_h,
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
                    count: vertex_count,
                    first_vertex: start_vertex,
                    vertex_offset: base_vertex,
                    first_index: start_index,
                    instance_count: inst_count.max(1),
                    first_instance: start_inst,
                });
                if rtv_offscreen_sync {
                    let rgba = gpu.readback_rgba(g_rtv);
                    let mut s = rtv.lock().unwrap();
                    let n = s.rgba.len().min(rgba.len());
                    s.rgba[..n].copy_from_slice(&rgba[..n]);
                }
                return;
            }
        }
    }

    type VertexStreamSlot = Option<(Arc<Vec<u8>>, u32, u32)>;
    let vb_data: Vec<VertexStreamSlot> = vbs
        .iter()
        .map(|o| o.as_ref().map(|(b, s, off)| (Arc::clone(&*b.data.lock().unwrap()), *s, *off)))
        .collect();
    let vs_cbs_raw: Vec<Option<Arc<Vec<u8>>>> = vs_cb_bufs
        .iter()
        .map(|o| o.as_ref().map(|b| Arc::clone(&*b.data.lock().unwrap())))
        .collect();
    let ps_cbs_raw: Vec<Option<Arc<Vec<u8>>>> = ps_cb_bufs
        .iter()
        .map(|o| o.as_ref().map(|b| Arc::clone(&*b.data.lock().unwrap())))
        .collect();
    let vs_cb_refs: Vec<&[u8]> = vs_cbs_raw
        .iter()
        .map(|o| o.as_deref().map_or(&[][..], |v| v.as_slice()))
        .collect();
    let ps_cb_refs: Vec<&[u8]> = ps_cbs_raw
        .iter()
        .map(|o| o.as_deref().map_or(&[][..], |v| v.as_slice()))
        .collect();

    let tex_clones: Vec<Option<Surface2D>> = ps_tex_arcs
        .iter()
        .map(|o| o.as_ref().map(|s| s.lock().unwrap().clone()))
        .collect();
    let tex_refs: Vec<Option<&Surface2D>> = tex_clones.iter().map(|o| o.as_ref()).collect();

    let indices_vec: Option<Vec<u32>> = if indexed {
        let Some((ib_buf, fmt, ib_off)) = ib else {
            return;
        };
        let bytes = ib_buf.data.lock().unwrap();
        let stride = if fmt == 57 { 2usize } else { 4usize };
        let mut out = Vec::with_capacity(vertex_count as usize);
        for k in 0..vertex_count as usize {
            let off = ib_off as usize + (start_index as usize + k) * stride;
            let idx_val = if stride == 2 {
                bytes
                    .get(off..off + 2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]) as i64)
                    .unwrap_or(0)
            } else {
                bytes
                    .get(off..off + 4)
                    .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as i64)
                    .unwrap_or(0)
            };
            out.push((idx_val + base_vertex as i64).max(0) as u32);
        }
        Some(out)
    } else {
        None
    };

    let vs_env = ExecutionEnv {
        cbuffers: &vs_cb_refs,
        textures: &[],
        samplers: &[],
    };
    let ps_env = ExecutionEnv {
        cbuffers: &ps_cb_refs,
        textures: &tex_refs,
        samplers: &ps_samplers,
    };

    let vs_fn = |vert_id: usize| -> VsOutput {
        let v_idx = if indexed { vert_id } else { start_vertex as usize + vert_id };
        let mut vm = VmState::new(vs.program.temp_count);
        if let Some(ref il) = layout {
            for (elem_idx, el) in il.elements.iter().enumerate() {
                let target_reg = vs
                    .program
                    .inputs
                    .iter()
                    .find(|p| p.semantic_name.eq_ignore_ascii_case(&el.semantic) && p.semantic_index == el.semantic_index)
                    .map(|p| p.register as usize)
                    .unwrap_or(elem_idx);
                if let Some(Some((buf, stride, base_off))) = vb_data.get(el.input_slot as usize) {
                    let voff = *base_off as usize + v_idx * (*stride as usize) + el.offset as usize;
                    vm.set_input(target_reg, decode_vertex_attrib(buf, voff, el.format));
                }
            }
        }
        vm.execute(&vs.program, &vs_env);
        let mut out = VsOutput {
            pos: vm.output_vec4(pos_reg),
            varyings: [Vec4::ZERO; MAX_VARYINGS],
        };
        for (slot, (reg, _, _)) in varying_out_regs.iter().enumerate() {
            out.varyings[slot] = vm.output_vec4(*reg);
        }
        out
    };

    let ps_fn = |vars: &[Vec4; MAX_VARYINGS]| -> Option<Vec4> {
        let Some(ref ps_prog) = ps else {
            return Some(vars[0]);
        };
        let mut vm = VmState::new(ps_prog.program.temp_count);
        for &(ps_reg, slot) in &ps_in_map {
            vm.set_input(ps_reg, vars[slot]);
        }
        vm.execute(&ps_prog.program, &ps_env);
        if vm.discarded {
            None
        } else {
            Some(vm.output_vec4(0))
        }
    };

    let mut surf = rtv.lock().unwrap();
    if pipe.viewport.width <= 0.0 || pipe.viewport.height <= 0.0 {
        pipe.viewport.width = surf.width as f32;
        pipe.viewport.height = surf.height as f32;
    }
    let mut ds_guard = dsv.as_ref().map(|d| d.lock().unwrap());
    draw_primitives(
        &mut surf,
        ds_guard.as_deref_mut(),
        &pipe,
        topo,
        indices_vec.as_deref(),
        vertex_count as usize,
        &vs_fn,
        &ps_fn,
    );
}

unsafe extern "win64" fn ctx_draw(this: *mut c_void, vert_count: u32, start_vert: u32) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    execute_draw(ctx, vert_count, start_vert, false, 0, 0, 1, 0);
}

unsafe extern "win64" fn ctx_draw_indexed(
    this: *mut c_void,
    idx_count: u32,
    start_idx: u32,
    base_vert: i32,
) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    execute_draw(ctx, idx_count, 0, true, start_idx, base_vert, 1, 0);
}

unsafe extern "win64" fn ctx_draw_instanced(
    this: *mut c_void,
    v_per_inst: u32,
    inst_count: u32,
    start_vert: u32,
    start_inst: u32,
) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    execute_draw(ctx, v_per_inst, start_vert, false, 0, 0, inst_count, start_inst);
}

unsafe extern "win64" fn ctx_draw_indexed_instanced(
    this: *mut c_void,
    i_per_inst: u32,
    inst_count: u32,
    start_idx: u32,
    base_vert: i32,
    start_inst: u32,
) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    execute_draw(ctx, i_per_inst, 0, true, start_idx, base_vert, inst_count, start_inst);
}

unsafe extern "win64" fn ctx_copy_resource(
    _this: *mut c_void,
    dst: *mut c_void,
    src: *mut c_void,
) {
    if dst.is_null() || src.is_null() {
        return;
    }
    let d = unsafe { &*(dst as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
    let s = unsafe { &*(src as *const ComObj<ID3D11ResourceVtbl, ResourceComData>) };
    match (&d.data.inner, &s.data.inner) {
        (ComTag::Texture2D(dt), ComTag::Texture2D(st)) => {
            if let (Some(gc), Some(ref dg), Some(ref sg)) = (GpuContext::get(), &dt.gpu, &st.gpu) {
                gc.copy_texture(dg, sg);
            }
            let src_clone = st.surface.lock().unwrap().clone();
            let mut ds = dt.surface.lock().unwrap();
            let n = ds.rgba.len().min(src_clone.rgba.len());
            ds.rgba[..n].copy_from_slice(&src_clone.rgba[..n]);
        }
        (ComTag::Buffer(db), ComTag::Buffer(sb)) => {
            if let (Some(gc), Some(ref dg), Some(ref sg)) = (GpuContext::get(), &db.gpu, &sb.gpu) {
                let n = db.desc.byte_width.min(sb.desc.byte_width) as u64;
                gc.copy_buffer(dg, 0, sg, 0, n);
            }
            let src_clone = Arc::clone(&*sb.data.lock().unwrap());
            let mut dbuf_arc = db.data.lock().unwrap();
            let dbuf = Arc::make_mut(&mut dbuf_arc);
            let n = dbuf.len().min(src_clone.len());
            dbuf[..n].copy_from_slice(&src_clone[..n]);
        }
        _ => {}
    }
}

unsafe extern "win64" fn ctx_clear_state(this: *mut c_void) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    *ctx.data.inner.state.lock().unwrap() = ContextState::default();
}

unsafe extern "win64" fn ctx_noop(_this: *mut c_void) {}
unsafe extern "win64" fn ctx_noop_shader(
    _this: *mut c_void,
    _s: *mut c_void,
    _ci: *const *mut c_void,
    _n: u32,
) {
}
unsafe extern "win64" fn ctx_noop_slots(
    _this: *mut c_void,
    _s: u32,
    _n: u32,
    _p: *const *mut c_void,
) {
}
unsafe extern "win64" fn ctx_noop_begin(_this: *mut c_void, _q: *mut c_void) {}
unsafe extern "win64" fn ctx_get_data(
    _this: *mut c_void,
    _q: *mut c_void,
    _d: *mut c_void,
    _s: u32,
    _f: u32,
) -> Hresult {
    S_OK
}
unsafe extern "win64" fn ctx_pred(_this: *mut c_void, _q: *mut c_void, _v: i32) {}
unsafe extern "win64" fn ctx_so(
    _this: *mut c_void,
    _n: u32,
    _t: *const *mut c_void,
    _o: *const u32,
) {
}
unsafe extern "win64" fn ctx_indirect(_this: *mut c_void, _b: *mut c_void, _o: u32) {}
unsafe extern "win64" fn ctx_cs_set_shader(
    this: *mut c_void,
    shader: *mut c_void,
    _ci: *const *mut c_void,
    _nci: u32,
) {
    if this.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    st.cs = if shader.is_null() {
        None
    } else {
        Some(unsafe { (&*(shader as *const ComObj<ID3D11ChildVtbl, ShaderComData>)).data.inner.clone() })
    };
}

unsafe extern "win64" fn ctx_cs_set_cbs(this: *mut c_void, start: u32, num: u32, cbs: *const *mut c_void) {
    if this.is_null() || cbs.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    unsafe { set_cbuffers(&mut st.cs_cbs, start, num, cbs) };
}

unsafe extern "win64" fn ctx_cs_set_srvs(this: *mut c_void, start: u32, num: u32, srvs: *const *mut c_void) {
    if this.is_null() || srvs.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    for i in 0..num {
        let slot = (start + i) as usize;
        if slot >= st.cs_srvs.len() {
            break;
        }
        let ptr = unsafe { *srvs.add(i as usize) };
        st.cs_srvs[slot] = if ptr.is_null() {
            None
        } else {
            unsafe { (&*(ptr as *const ComObj<ID3D11ViewVtbl, ViewComData>)).data.inner.gpu_tex.clone() }
        };
    }
}

unsafe extern "win64" fn ctx_cs_set_samplers(this: *mut c_void, start: u32, num: u32, samplers: *const *mut c_void) {
    if this.is_null() || samplers.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    for i in 0..num {
        let slot = (start + i) as usize;
        if slot >= st.cs_samplers.len() {
            break;
        }
        let ptr = unsafe { *samplers.add(i as usize) };
        if ptr.is_null() {
            st.cs_samplers[slot] = SamplerDesc::default();
        } else {
            let obj = unsafe { &*(ptr as *const ComObj<ID3D11StateVtbl, StateComData>) };
            if let StateTag::Sampler(ref s) = obj.data.tag {
                st.cs_samplers[slot] = s.sampler.clone();
            }
        }
    }
}

unsafe extern "win64" fn ctx_cs_set_uavs(
    this: *mut c_void,
    start: u32,
    num: u32,
    uavs: *const *mut c_void,
    _counts: *const u32,
) {
    if this.is_null() || uavs.is_null() {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let mut st = ctx.data.inner.state.lock().unwrap();
    for i in 0..num {
        let slot = (start + i) as usize;
        if slot >= st.cs_uavs.len() {
            break;
        }
        let ptr = unsafe { *uavs.add(i as usize) };
        st.cs_uavs[slot] = if ptr.is_null() {
            None
        } else {
            unsafe { (&*(ptr as *const ComObj<ID3D11ViewVtbl, ViewComData>)).data.inner.uav_buf.clone() }
        };
    }
}

unsafe extern "win64" fn ctx_dispatch(this: *mut c_void, x: u32, y: u32, z: u32) {
    if this.is_null() || x == 0 || y == 0 || z == 0 {
        return;
    }
    let ctx = unsafe { &*(this as *const ContextCom) };
    let (cs_opt, cbs, uavs, srvs, samplers) = {
        let st = ctx.data.inner.state.lock().unwrap();
        (
            st.cs.clone(),
            st.cs_cbs.clone(),
            st.cs_uavs.clone(),
            st.cs_srvs.clone(),
            st.cs_samplers.clone(),
        )
    };
    let (Some(gpu), Some(cs)) = (GpuContext::get(), cs_opt) else {
        return;
    };
    let Some((cs_hash, cs_spv)) = cs.get_or_compile_spirv(&[]) else {
        return;
    };
    let cb_raws: Vec<Option<Arc<Vec<u8>>>> = cbs
        .iter()
        .map(|o| o.as_ref().map(|b| Arc::clone(&*b.data.lock().unwrap())))
        .collect();
    let cb_refs: Vec<&[u8]> = cb_raws
        .iter()
        .map(|o| o.as_deref().map_or(&[][..], |v| v.as_slice()))
        .collect();
    let uav_refs: Vec<Option<&GpuBuffer>> = uavs
        .iter()
        .map(|o| o.as_ref().and_then(|b| b.gpu.as_deref()))
        .collect();
    let srv_refs: Vec<Option<&GpuTexture2D>> = srvs.iter().map(|o| o.as_deref()).collect();
    gpu.dispatch_compute(&GpuComputeCmd {
        cs_spirv: &cs_spv,
        cs_hash,
        cbs: &cb_refs,
        uavs: &uav_refs,
        textures: &srv_refs,
        samplers: &samplers,
        groups: [x, y, z],
    });
}
unsafe extern "win64" fn ctx_copy_sub(
    _this: *mut c_void,
    _d: *mut c_void,
    _ds: u32,
    _dx: u32,
    _dy: u32,
    _dz: u32,
    _s: *mut c_void,
    _ss: u32,
    _sb: *const c_void,
) {
}
unsafe extern "win64" fn ctx_copy_count(
    _this: *mut c_void,
    _d: *mut c_void,
    _o: u32,
    _u: *mut c_void,
) {
}
unsafe extern "win64" fn ctx_clear_uav(_this: *mut c_void, _u: *mut c_void, _v: *const u32) {}
unsafe extern "win64" fn ctx_clear_uavf(_this: *mut c_void, _u: *mut c_void, _v: *const f32) {}
unsafe extern "win64" fn ctx_gen_mips(_this: *mut c_void, _srv: *mut c_void) {}
unsafe extern "win64" fn ctx_set_min_lod(_this: *mut c_void, _r: *mut c_void, _l: f32) {}
unsafe extern "win64" fn ctx_get_min_lod(_this: *mut c_void, _r: *mut c_void) -> f32 {
    0.0
}
unsafe extern "win64" fn ctx_resolve(
    _this: *mut c_void,
    _d: *mut c_void,
    _ds: u32,
    _s: *mut c_void,
    _ss: u32,
    _f: u32,
) {
}
unsafe extern "win64" fn ctx_exec_cmd(_this: *mut c_void, _cl: *mut c_void, _r: i32) {}
unsafe extern "win64" fn ctx_get_type(_this: *mut c_void) -> u32 {
    0
}
unsafe extern "win64" fn ctx_finish_cmd(
    _this: *mut c_void,
    _r: i32,
    out: *mut *mut c_void,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    E_FAIL
}

static ID3D11_CONTEXT_VTBL: ID3D11DeviceContextVtbl = ID3D11DeviceContextVtbl {
    query_interface: ctx_qi,
    add_ref: add_ref::<ID3D11DeviceContextVtbl, ContextData>,
    release: release::<ID3D11DeviceContextVtbl, ContextData>,
    get_device: ctx_get_device,
    get_private_data: child_get_private,
    set_private_data: child_set_private,
    set_private_data_interface: child_set_private_iface,
    vs_set_constant_buffers: ctx_vs_set_cbs,
    ps_set_shader_resources: ctx_ps_set_srvs,
    ps_set_shader: ctx_ps_set_shader,
    ps_set_samplers: ctx_ps_set_samplers,
    vs_set_shader: ctx_vs_set_shader,
    draw_indexed: ctx_draw_indexed,
    draw: ctx_draw,
    map: ctx_map,
    unmap: ctx_unmap,
    ps_set_constant_buffers: ctx_ps_set_cbs,
    ia_set_input_layout: ctx_ia_set_layout,
    ia_set_vertex_buffers: ctx_ia_set_vbs,
    ia_set_index_buffer: ctx_ia_set_ib,
    draw_indexed_instanced: ctx_draw_indexed_instanced,
    draw_instanced: ctx_draw_instanced,
    gs_set_constant_buffers: ctx_noop_slots,
    gs_set_shader: ctx_noop_shader,
    ia_set_primitive_topology: ctx_ia_set_topology,
    vs_set_shader_resources: ctx_noop_slots,
    vs_set_samplers: ctx_noop_slots,
    begin: ctx_noop_begin,
    end: ctx_noop_begin,
    get_data: ctx_get_data,
    set_predication: ctx_pred,
    gs_set_shader_resources: ctx_noop_slots,
    gs_set_samplers: ctx_noop_slots,
    om_set_render_targets: ctx_om_set_rtvs,
    om_set_rtvs_and_uavs: ctx_om_set_rtvs_uavs,
    om_set_blend_state: ctx_om_set_blend,
    om_set_depth_stencil_state: ctx_om_set_ds,
    so_set_targets: ctx_so,
    draw_auto: ctx_noop,
    draw_indexed_instanced_indirect: ctx_indirect,
    draw_instanced_indirect: ctx_indirect,
    dispatch: ctx_dispatch,
    dispatch_indirect: ctx_indirect,
    rs_set_state: ctx_rs_set_state,
    rs_set_viewports: ctx_rs_set_viewports,
    rs_set_scissor_rects: ctx_rs_set_scissor,
    copy_subresource_region: ctx_copy_sub,
    copy_resource: ctx_copy_resource,
    update_subresource: ctx_update_subresource,
    copy_structure_count: ctx_copy_count,
    clear_render_target_view: ctx_clear_rtv,
    clear_uav_uint: ctx_clear_uav,
    clear_uav_float: ctx_clear_uavf,
    clear_depth_stencil_view: ctx_clear_dsv,
    generate_mips: ctx_gen_mips,
    set_res_min_lod: ctx_set_min_lod,
    get_res_min_lod: ctx_get_min_lod,
    resolve_subresource: ctx_resolve,
    execute_command_list: ctx_exec_cmd,
    hs_set_srvs: ctx_noop_slots,
    hs_set_shader: ctx_noop_shader,
    hs_set_samplers: ctx_noop_slots,
    hs_set_cbs: ctx_noop_slots,
    ds_set_srvs: ctx_noop_slots,
    ds_set_shader: ctx_noop_shader,
    ds_set_samplers: ctx_noop_slots,
    ds_set_cbs: ctx_noop_slots,
    cs_set_srvs: ctx_cs_set_srvs,
    cs_set_uavs: ctx_cs_set_uavs,
    cs_set_shader: ctx_cs_set_shader,
    cs_set_samplers: ctx_cs_set_samplers,
    cs_set_cbs: ctx_cs_set_cbs,
    getters_pad: [ctx_noop; 38],
    clear_state: ctx_clear_state,
    flush: ctx_noop,
    get_type: ctx_get_type,
    get_context_flags: ctx_get_type,
    finish_command_list: ctx_finish_cmd,
};

// ---------------------------------------------------------------- Entry Points

#[allow(non_snake_case)]
pub extern "win64" fn d3d11_create_device(
    _adapter: *mut c_void,
    _driver_type: u32,
    _software: usize,
    flags: u32,
    feature_levels: *const u32,
    num_feature_levels: u32,
    _sdk_version: u32,
    pp_device: *mut *mut c_void,
    p_feature_level: *mut u32,
    pp_immediate_context: *mut *mut c_void,
) -> Hresult {
    let fl = if !feature_levels.is_null() && num_feature_levels > 0 {
        // SAFETY: readable caller array.
        unsafe { feature_levels.read_unaligned() }
    } else {
        D3D_FEATURE_LEVEL_11_0
    };
    if !p_feature_level.is_null() {
        // SAFETY: writable pointer.
        unsafe { p_feature_level.write_unaligned(fl) };
    }

    let ctx_inner = Arc::new(ContextInner {
        device: 0,
        state: Mutex::new(ContextState::default()),
    });
    let ctx_ptr = ComObj::into_raw(
        &ID3D11_CONTEXT_VTBL,
        ContextData {
            inner: ctx_inner.clone(),
        },
    );
    let dev_ptr = ComObj::into_raw(
        &ID3D11_DEVICE_VTBL,
        DeviceData {
            context: ctx_ptr,
            feature_level: fl,
            flags,
        },
    );
    // Patch device back-pointer cleanly before handing out pointers.
    // SAFETY: newly allocated `ContextInner` only referenced here.
    unsafe {
        let mut_ptr = Arc::as_ptr(&ctx_inner) as *mut ContextInner;
        (&mut *mut_ptr).device = dev_ptr as usize;
    }

    if !pp_immediate_context.is_null() {
        // SAFETY: valid context COM ptr.
        unsafe { add_ref::<ID3D11DeviceContextVtbl, ContextData>(ctx_ptr) };
        // SAFETY: writable pointer.
        unsafe { pp_immediate_context.write_unaligned(ctx_ptr) };
    }
    if !pp_device.is_null() {
        // SAFETY: writable pointer.
        unsafe { pp_device.write_unaligned(dev_ptr) };
    } else {
        // SAFETY: release creation ref if caller didn't request device.
        unsafe { dev_release(dev_ptr) };
    }
    S_OK
}

#[allow(non_snake_case)]
pub extern "win64" fn d3d11_create_device_and_swap_chain(
    adapter: *mut c_void,
    driver_type: u32,
    software: usize,
    flags: u32,
    feature_levels: *const u32,
    num_feature_levels: u32,
    sdk_version: u32,
    swap_chain_desc: *const DxgiSwapChainDesc,
    pp_swap_chain: *mut *mut c_void,
    pp_device: *mut *mut c_void,
    p_feature_level: *mut u32,
    pp_immediate_context: *mut *mut c_void,
) -> Hresult {
    let mut dev_out: *mut c_void = std::ptr::null_mut();
    let hr = d3d11_create_device(
        adapter,
        driver_type,
        software,
        flags,
        feature_levels,
        num_feature_levels,
        sdk_version,
        &mut dev_out,
        p_feature_level,
        pp_immediate_context,
    );
    if hr < 0 {
        return hr;
    }
    if !pp_swap_chain.is_null() && !swap_chain_desc.is_null() {
        // SAFETY: caller readable descriptor.
        let desc = unsafe { swap_chain_desc.read_unaligned() };
        let sc = create_swap_chain_for_device(dev_out, &desc);
        // SAFETY: writable pointer.
        unsafe { pp_swap_chain.write_unaligned(sc) };
    }
    if !pp_device.is_null() {
        // SAFETY: writable pointer.
        unsafe { pp_device.write_unaligned(dev_out) };
    } else if !dev_out.is_null() {
        // SAFETY: release temp device ref.
        unsafe { dev_release(dev_out) };
    }
    S_OK
}

pub fn exports() -> Vec<Export> {
    vec![
        Export::named("d3d11.dll", "D3D11CreateDevice", d3d11_create_device as *const () as usize),
        Export::named(
            "d3d11.dll",
            "D3D11CreateDeviceAndSwapChain",
            d3d11_create_device_and_swap_chain as *const () as usize,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::d3dcompiler::{d3d_compile, read_blob_bytes};

    #[test]
    fn vtable_slot_counts_and_descs_match_win64() {
        let p = std::mem::size_of::<usize>();
        assert_eq!(std::mem::size_of::<ID3D11DeviceVtbl>(), 43 * p);
        assert_eq!(std::mem::size_of::<ID3D11DeviceContextVtbl>(), 115 * p);
        assert_eq!(std::mem::size_of::<ID3D11ResourceVtbl>(), 11 * p);
        assert_eq!(std::mem::size_of::<ID3D11ViewVtbl>(), 9 * p);
        assert_eq!(std::mem::size_of::<ID3D11ChildVtbl>(), 7 * p);
        assert_eq!(std::mem::size_of::<ID3D11StateVtbl>(), 8 * p);

        assert_eq!(std::mem::size_of::<D3d11BufferDesc>(), 24);
        assert_eq!(std::mem::size_of::<D3d11Texture2dDesc>(), 44);
        assert_eq!(std::mem::size_of::<D3d11SubresourceData>(), 16);
        assert_eq!(std::mem::size_of::<D3d11MappedSubresource>(), 16);
        assert_eq!(std::mem::size_of::<D3d11InputElementDesc>(), 32);
        assert_eq!(std::mem::size_of::<D3d11Viewport>(), 24);
        assert_eq!(std::mem::size_of::<D3d11RasterizerDesc>(), 40);
        assert_eq!(std::mem::size_of::<D3d11DepthStencilDesc>(), 52);
        assert_eq!(std::mem::size_of::<D3d11BlendDesc>(), 264);
        assert_eq!(std::mem::size_of::<D3d11SamplerDesc>(), 52);
    }

    #[test]
    fn offscreen_triangle_renders_center_pixel() {
        let mut dev: *mut c_void = std::ptr::null_mut();
        let mut ctx: *mut c_void = std::ptr::null_mut();
        let mut sc: *mut c_void = std::ptr::null_mut();
        let sc_desc = DxgiSwapChainDesc {
            buffer_desc: crate::gfx::dxgi::DxgiModeDesc {
                width: 64,
                height: 64,
                format: 28,
                ..Default::default()
            },
            sample_desc: DxgiSampleDesc { count: 1, quality: 0 },
            buffer_usage: 0x20,
            buffer_count: 1,
            output_window: 0,
            windowed: 1,
            swap_effect: 0,
            flags: 0,
        };
        let hr = d3d11_create_device_and_swap_chain(
            std::ptr::null_mut(),
            1,
            0,
            0,
            std::ptr::null(),
            0,
            7,
            &sc_desc,
            &mut sc,
            &mut dev,
            std::ptr::null_mut(),
            &mut ctx,
        );
        assert_eq!(hr, S_OK);

        let vs_src = b"
            struct In { float3 pos : POSITION; float4 col : COLOR; };
            struct Out { float4 pos : SV_POSITION; float4 col : COLOR; };
            Out VSMain(In i) {
                Out o;
                o.pos = float4(i.pos, 1.0);
                o.col = i.col;
                return o;
            }
        ";
        let ps_src = b"
            struct In { float4 pos : SV_POSITION; float4 col : COLOR; };
            float4 PSMain(In i) : SV_TARGET { return i.col; }
        ";
        let mut vs_blob = std::ptr::null_mut();
        let mut ps_blob = std::ptr::null_mut();
        assert_eq!(
            d3d_compile(
                vs_src.as_ptr(),
                vs_src.len(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                c"VSMain".as_ptr().cast(),
                c"vs_4_0".as_ptr().cast(),
                0,
                0,
                &mut vs_blob,
                std::ptr::null_mut(),
            ),
            S_OK
        );
        assert_eq!(
            d3d_compile(
                ps_src.as_ptr(),
                ps_src.len(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                c"PSMain".as_ptr().cast(),
                c"ps_4_0".as_ptr().cast(),
                0,
                0,
                &mut ps_blob,
                std::ptr::null_mut(),
            ),
            S_OK
        );

        unsafe {
            let dev_vt = *(dev as *const *const ID3D11DeviceVtbl);
            let ctx_vt = *(ctx as *const *const ID3D11DeviceContextVtbl);
            let sc_vt = *(sc as *const *const crate::gfx::dxgi::IDXGISwapChainVtbl);

            let vs_bytes = read_blob_bytes(vs_blob).unwrap();
            let ps_bytes = read_blob_bytes(ps_blob).unwrap();
            let mut vs = std::ptr::null_mut();
            let mut ps = std::ptr::null_mut();
            assert_eq!(((*dev_vt).create_vertex_shader)(dev, vs_bytes.as_ptr(), vs_bytes.len(), std::ptr::null_mut(), &mut vs), S_OK);
            assert_eq!(((*dev_vt).create_pixel_shader)(dev, ps_bytes.as_ptr(), ps_bytes.len(), std::ptr::null_mut(), &mut ps), S_OK);

            let elems = [
                D3d11InputElementDesc {
                    semantic_name: c"POSITION".as_ptr().cast(),
                    semantic_index: 0,
                    format: 6,
                    input_slot: 0,
                    aligned_byte_offset: 0,
                    input_slot_class: 0,
                    instance_data_step_rate: 0,
                },
                D3d11InputElementDesc {
                    semantic_name: c"COLOR".as_ptr().cast(),
                    semantic_index: 0,
                    format: 2,
                    input_slot: 0,
                    aligned_byte_offset: 12,
                    input_slot_class: 0,
                    instance_data_step_rate: 0,
                },
            ];
            let mut il = std::ptr::null_mut();
            assert_eq!(((*dev_vt).create_input_layout)(dev, elems.as_ptr(), 2, vs_bytes.as_ptr(), vs_bytes.len(), &mut il), S_OK);

            let verts: [f32; 21] = [
                 0.0,  0.8, 0.5,  1.0, 0.0, 0.0, 1.0,
                 0.8, -0.8, 0.5,  0.0, 1.0, 0.0, 1.0,
                -0.8, -0.8, 0.5,  0.0, 0.0, 1.0, 1.0,
            ];
            let vb_desc = D3d11BufferDesc {
                byte_width: std::mem::size_of_val(&verts) as u32,
                usage: 0,
                bind_flags: 1,
                ..Default::default()
            };
            let vb_init = D3d11SubresourceData {
                sys_mem: verts.as_ptr().cast(),
                sys_mem_pitch: 0,
                sys_mem_slice_pitch: 0,
            };
            let mut vb = std::ptr::null_mut();
            assert_eq!(((*dev_vt).create_buffer)(dev, &vb_desc, &vb_init, &mut vb), S_OK);

            let mut backbuf = std::ptr::null_mut();
            assert_eq!(((*sc_vt).get_buffer)(sc, 0, &IID_ID3D11TEXTURE2D, &mut backbuf), S_OK);
            let mut rtv = std::ptr::null_mut();
            assert_eq!(((*dev_vt).create_render_target_view)(dev, backbuf, std::ptr::null(), &mut rtv), S_OK);

            let vp = D3d11Viewport {
                top_left_x: 0.0,
                top_left_y: 0.0,
                width: 64.0,
                height: 64.0,
                min_depth: 0.0,
                max_depth: 1.0,
            };
            let clear = [0.0f32, 0.0, 0.0, 1.0];
            ((*ctx_vt).om_set_render_targets)(ctx, 1, &rtv, std::ptr::null_mut());
            ((*ctx_vt).rs_set_viewports)(ctx, 1, &vp);
            ((*ctx_vt).clear_render_target_view)(ctx, rtv, clear.as_ptr());
            ((*ctx_vt).ia_set_input_layout)(ctx, il);
            let stride = 28u32;
            let offset = 0u32;
            ((*ctx_vt).ia_set_vertex_buffers)(ctx, 0, 1, &vb, &stride, &offset);
            ((*ctx_vt).ia_set_primitive_topology)(ctx, 4);
            ((*ctx_vt).vs_set_shader)(ctx, vs, std::ptr::null(), 0);
            ((*ctx_vt).ps_set_shader)(ctx, ps, std::ptr::null(), 0);
            ((*ctx_vt).draw)(ctx, 3, 0);

            // Inspect center pixel via SwapChain backbuffer texture.
            let bb_obj = &*(backbuf as *const ComObj<ID3D11ResourceVtbl, ResourceComData>);
            if let ComTag::Texture2D(t) = &bb_obj.data.inner {
                let s = t.surface.lock().unwrap();
                let idx = (32 * 64 + 32) * 4;
                assert!(s.rgba[idx] > 20 || s.rgba[idx + 1] > 20 || s.rgba[idx + 2] > 20);
            } else {
                panic!("expected Texture2D");
            }

            ((*ctx_vt).release)(ctx);
            ((*dev_vt).release)(dev);
            ((*sc_vt).release)(sc);
        }
    }
}
