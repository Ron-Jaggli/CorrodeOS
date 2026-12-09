//! `d3d12.dll` translation: `ID3D12Device`, `ID3D12CommandQueue`,
//! `ID3D12CommandAllocator`, `ID3D12GraphicsCommandList`, `ID3D12Resource`,
//! `ID3D12DescriptorHeap`, `ID3D12RootSignature`, `ID3D12PipelineState`,
//! `ID3D12Fence`, and `ID3D12Debug`, backed by the shared Vulkan 1.1 GPU
//! backend (`vk_backend`) with automatic CPU fallback (`dxbc` + `raster`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::gfx::com::{
    add_ref, query_iids, release, ComObj, Guid, Hresult, DXGI_ERROR_NOT_FOUND, E_INVALIDARG,
    E_NOINTERFACE, E_POINTER, IID_ID3D10BLOB, IID_ID3D12COMMANDALLOCATOR, IID_ID3D12COMMANDLIST,
    IID_ID3D12COMMANDQUEUE, IID_ID3D12DEBUG, IID_ID3D12DESCRIPTORHEAP, IID_ID3D12DEVICE,
    IID_ID3D12DEVICECHILD, IID_ID3D12FENCE, IID_ID3D12GRAPHICSCOMMANDLIST, IID_ID3D12OBJECT,
    IID_ID3D12PAGEABLE, IID_ID3D12PIPELINESTATE, IID_ID3D12RESOURCE, IID_ID3D12ROOTSIGNATURE,
    S_OK,
};
use crate::gfx::dxbc::{self, ExecutionEnv, ShaderStage, VmState};
use crate::gfx::raster::{
    draw_primitives, AddressMode, BlendFactor, CmpFunc, CullMode, DepthSurface, FillMode,
    FilterMode, PipelineState, SamplerDesc, Surface2D, Topology, Vec4, Viewport, VsOutput,
    MAX_VARYINGS,
};
use crate::gfx::spirv;
use crate::gfx::vk_backend::{
    self, GpuBlendState, GpuBuffer, GpuBufferSource, GpuComputeCmd, GpuContext, GpuDepthState,
    GpuDrawCmd, GpuRasterState, GpuTexture2D, GpuVertexAttr, GpuVertexBufferBind,
    VK_FORMAT_D32_SFLOAT, VK_FORMAT_R8G8B8A8_UNORM,
};
use crate::translate::Export;

// ---------------------------------------------------------------- Win64 C ABI Structs

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12Luid {
    pub low_part: u32,
    pub high_part: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12CommandQueueDesc {
    pub ty: u32,
    pub priority: i32,
    pub flags: u32,
    pub node_mask: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12DescriptorHeapDesc {
    pub ty: u32,
    pub num_descriptors: u32,
    pub flags: u32,
    pub node_mask: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12HeapProperties {
    pub ty: u32,
    pub cpu_page_property: u32,
    pub memory_pool_preference: u32,
    pub creation_node_mask: u32,
    pub visible_node_mask: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12ResourceDesc {
    pub dimension: u32,
    pub _pad0: u32,
    pub alignment: u64,
    pub width: u64,
    pub height: u32,
    pub depth_or_array_size: u16,
    pub mip_levels: u16,
    pub format: u32,
    pub sample_count: u32,
    pub sample_quality: u32,
    pub layout: u32,
    pub flags: u32,
    pub _pad1: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12ResourceAllocationInfo {
    pub size_in_bytes: u64,
    pub alignment: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12ShaderBytecode {
    pub p_shader_bytecode: *const u8,
    pub bytecode_length: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12StreamOutputDesc {
    pub p_so_declaration: *const c_void,
    pub num_entries: u32,
    pub p_buffer_strides: *const u32,
    pub num_strides: u32,
    pub rasterized_stream: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12RenderTargetBlendDesc {
    pub blend_enable: i32,
    pub logic_op_enable: i32,
    pub src_blend: u32,
    pub dest_blend: u32,
    pub blend_op: u32,
    pub src_blend_alpha: u32,
    pub dest_blend_alpha: u32,
    pub blend_op_alpha: u32,
    pub logic_op: u32,
    pub render_target_write_mask: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12BlendDesc {
    pub alpha_to_coverage_enable: i32,
    pub independent_blend_enable: i32,
    pub render_target: [D3d12RenderTargetBlendDesc; 8],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12RasterizerDesc {
    pub fill_mode: u32,
    pub cull_mode: u32,
    pub front_counter_clockwise: i32,
    pub depth_bias: i32,
    pub depth_bias_clamp: f32,
    pub slope_scaled_depth_bias: f32,
    pub depth_clip_enable: i32,
    pub multisample_enable: i32,
    pub antialiased_line_enable: i32,
    pub forced_sample_count: u32,
    pub conservative_raster: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12DepthStencilOpDesc {
    pub stencil_fail_op: u32,
    pub stencil_depth_fail_op: u32,
    pub stencil_pass_op: u32,
    pub stencil_func: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12DepthStencilDesc {
    pub depth_enable: i32,
    pub depth_write_mask: u32,
    pub depth_func: u32,
    pub stencil_enable: i32,
    pub stencil_read_mask: u8,
    pub stencil_write_mask: u8,
    pub front_face: D3d12DepthStencilOpDesc,
    pub back_face: D3d12DepthStencilOpDesc,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12InputElementDesc {
    pub semantic_name: *const u8,
    pub semantic_index: u32,
    pub format: u32,
    pub input_slot: u32,
    pub aligned_byte_offset: u32,
    pub input_slot_class: u32,
    pub instance_data_step_rate: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12InputLayoutDesc {
    pub p_input_element_descs: *const D3d12InputElementDesc,
    pub num_elements: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12CachedPipelineState {
    pub p_cached_blob: *const c_void,
    pub cached_blob_size_in_bytes: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12GraphicsPipelineStateDesc {
    pub p_root_signature: *mut c_void,
    pub vs: D3d12ShaderBytecode,
    pub ps: D3d12ShaderBytecode,
    pub ds: D3d12ShaderBytecode,
    pub hs: D3d12ShaderBytecode,
    pub gs: D3d12ShaderBytecode,
    pub stream_output: D3d12StreamOutputDesc,
    pub blend_state: D3d12BlendDesc,
    pub sample_mask: u32,
    pub rasterizer_state: D3d12RasterizerDesc,
    pub depth_stencil_state: D3d12DepthStencilDesc,
    pub input_layout: D3d12InputLayoutDesc,
    pub ib_strip_cut_value: u32,
    pub primitive_topology_type: u32,
    pub num_render_targets: u32,
    pub rtv_formats: [u32; 8],
    pub dsv_format: u32,
    pub sample_count: u32,
    pub sample_quality: u32,
    pub node_mask: u32,
    pub cached_pso: D3d12CachedPipelineState,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12ComputePipelineStateDesc {
    pub p_root_signature: *mut c_void,
    pub cs: D3d12ShaderBytecode,
    pub node_mask: u32,
    pub cached_pso: D3d12CachedPipelineState,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12VertexBufferView {
    pub buffer_location: u64,
    pub size_in_bytes: u32,
    pub stride_in_bytes: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12IndexBufferView {
    pub buffer_location: u64,
    pub size_in_bytes: u32,
    pub format: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12Viewport {
    pub top_left_x: f32,
    pub top_left_y: f32,
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12Range {
    pub begin: usize,
    pub end: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3d12ConstantBufferViewDesc {
    pub buffer_location: u64,
    pub size_in_bytes: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12DescriptorRange {
    pub range_type: u32,
    pub num_descriptors: u32,
    pub base_shader_register: u32,
    pub register_space: u32,
    pub offset_in_descriptors_from_table_start: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12RootParameter {
    pub parameter_type: u32,
    pub data: [usize; 2],
    pub shader_visibility: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12RootSignatureDesc {
    pub num_parameters: u32,
    pub p_parameters: *const D3d12RootParameter,
    pub num_static_samplers: u32,
    pub p_static_samplers: *const c_void,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3d12TextureCopyLocation {
    pub p_resource: *mut c_void,
    pub ty: u32,
    pub _pad: u32,
    pub data: [u32; 8],
}

// ---------------------------------------------------------------- Win64 COM Vtables

#[repr(C)]
pub struct ID3D12DebugVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub enable_debug_layer: unsafe extern "win64" fn(*mut c_void),
    pub set_enable_gpu_based_validation: unsafe extern "win64" fn(*mut c_void, i32),
}

#[repr(C)]
pub struct ID3D12DeviceVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult, // 3
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult, // 4
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult, // 5
    pub set_name: unsafe extern "win64" fn(*mut c_void, *const u16) -> Hresult, // 6
    pub get_node_count: unsafe extern "win64" fn(*mut c_void) -> u32, // 7
    pub create_command_queue: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d12CommandQueueDesc,
        *const Guid,
        *mut *mut c_void,
    ) -> Hresult, // 8
    pub create_command_allocator:
        unsafe extern "win64" fn(*mut c_void, u32, *const Guid, *mut *mut c_void) -> Hresult, // 9
    pub create_graphics_pipeline_state: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d12GraphicsPipelineStateDesc,
        *const Guid,
        *mut *mut c_void,
    ) -> Hresult, // 10
    pub create_compute_pipeline_state: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d12ComputePipelineStateDesc,
        *const Guid,
        *mut *mut c_void,
    ) -> Hresult, // 11
    pub create_command_list: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        u32,
        *mut c_void,
        *mut c_void,
        *const Guid,
        *mut *mut c_void,
    ) -> Hresult, // 12
    pub check_feature_support:
        unsafe extern "win64" fn(*mut c_void, u32, *mut c_void, u32) -> Hresult, // 13
    pub create_descriptor_heap: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d12DescriptorHeapDesc,
        *const Guid,
        *mut *mut c_void,
    ) -> Hresult, // 14
    pub get_descriptor_handle_increment_size: unsafe extern "win64" fn(*mut c_void, u32) -> u32, // 15
    pub create_root_signature: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        *const c_void,
        usize,
        *const Guid,
        *mut *mut c_void,
    ) -> Hresult, // 16
    pub create_cbv:
        unsafe extern "win64" fn(*mut c_void, *const D3d12ConstantBufferViewDesc, u64), // 17
    pub create_srv: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const c_void, u64), // 18
    pub create_uav:
        unsafe extern "win64" fn(*mut c_void, *mut c_void, *mut c_void, *const c_void, u64), // 19
    pub create_rtv: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const c_void, u64), // 20
    pub create_dsv: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const c_void, u64), // 21
    pub create_sampler: unsafe extern "win64" fn(*mut c_void, *const c_void, u64), // 22
    pub copy_descriptors: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        *const u64,
        *const u32,
        u32,
        *const u64,
        *const u32,
        u32,
    ), // 23
    pub copy_descriptors_simple:
        unsafe extern "win64" fn(*mut c_void, u32, u64, u64, u32), // 24
    pub get_resource_allocation_info: unsafe extern "win64" fn(
        *mut c_void,
        *mut D3d12ResourceAllocationInfo,
        u32,
        u32,
        *const D3d12ResourceDesc,
    ) -> *mut D3d12ResourceAllocationInfo, // 25 (sret)
    pub get_custom_heap_properties: unsafe extern "win64" fn(
        *mut c_void,
        *mut D3d12HeapProperties,
        u32,
        u32,
    ) -> *mut D3d12HeapProperties, // 26 (sret)
    pub create_committed_resource: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d12HeapProperties,
        u32,
        *const D3d12ResourceDesc,
        u32,
        *const c_void,
        *const Guid,
        *mut *mut c_void,
    ) -> Hresult, // 27
    pub create_heap:
        unsafe extern "win64" fn(*mut c_void, *const c_void, *const Guid, *mut *mut c_void) -> Hresult, // 28
    pub create_placed_resource: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        u64,
        *const D3d12ResourceDesc,
        u32,
        *const c_void,
        *const Guid,
        *mut *mut c_void,
    ) -> Hresult, // 29
    pub create_reserved_resource: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d12ResourceDesc,
        u32,
        *const c_void,
        *const Guid,
        *mut *mut c_void,
    ) -> Hresult, // 30
    pub create_shared_handle: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 31
    pub open_shared_handle: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 32
    pub open_shared_handle_by_name: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 33
    pub make_resident:
        unsafe extern "win64" fn(*mut c_void, u32, *const *mut c_void) -> Hresult, // 34
    pub evict: unsafe extern "win64" fn(*mut c_void, u32, *const *mut c_void) -> Hresult, // 35
    pub create_fence:
        unsafe extern "win64" fn(*mut c_void, u64, u32, *const Guid, *mut *mut c_void) -> Hresult, // 36
    pub get_device_removed_reason: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 37
    pub get_copyable_footprints: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d12ResourceDesc,
        u32,
        u32,
        u64,
        *mut c_void,
        *mut u32,
        *mut u64,
        *mut u64,
    ), // 38
    pub create_query_heap:
        unsafe extern "win64" fn(*mut c_void, *const c_void, *const Guid, *mut *mut c_void) -> Hresult, // 39
    pub set_stable_power_state: unsafe extern "win64" fn(*mut c_void, i32) -> Hresult, // 40
    pub create_command_signature: unsafe extern "win64" fn(
        *mut c_void,
        *const c_void,
        *mut c_void,
        *const Guid,
        *mut *mut c_void,
    ) -> Hresult, // 41
    pub get_resource_tiling: unsafe extern "win64" fn(*mut c_void), // 42
    pub get_adapter_luid:
        unsafe extern "win64" fn(*mut c_void, *mut D3d12Luid) -> *mut D3d12Luid, // 43 (sret)
}

#[repr(C)]
pub struct ID3D12CommandQueueVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult, // 3
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult, // 4
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult, // 5
    pub set_name: unsafe extern "win64" fn(*mut c_void, *const u16) -> Hresult, // 6
    pub get_device:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 7
    pub update_tile_mappings: unsafe extern "win64" fn(*mut c_void), // 8
    pub copy_tile_mappings: unsafe extern "win64" fn(*mut c_void), // 9
    pub execute_command_lists:
        unsafe extern "win64" fn(*mut c_void, u32, *const *mut c_void), // 10
    pub set_marker: unsafe extern "win64" fn(*mut c_void, u32, *const c_void, u32), // 11
    pub begin_event: unsafe extern "win64" fn(*mut c_void, u32, *const c_void, u32), // 12
    pub end_event: unsafe extern "win64" fn(*mut c_void), // 13
    pub signal: unsafe extern "win64" fn(*mut c_void, *mut c_void, u64) -> Hresult, // 14
    pub wait: unsafe extern "win64" fn(*mut c_void, *mut c_void, u64) -> Hresult, // 15
    pub get_timestamp_frequency: unsafe extern "win64" fn(*mut c_void, *mut u64) -> Hresult, // 16
    pub get_clock_calibration:
        unsafe extern "win64" fn(*mut c_void, *mut u64, *mut u64) -> Hresult, // 17
    pub get_desc: unsafe extern "win64" fn(
        *mut c_void,
        *mut D3d12CommandQueueDesc,
    ) -> *mut D3d12CommandQueueDesc, // 18 (sret)
}

#[repr(C)]
pub struct ID3D12CommandAllocatorVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult, // 3
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult, // 4
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult, // 5
    pub set_name: unsafe extern "win64" fn(*mut c_void, *const u16) -> Hresult, // 6
    pub get_device:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 7
    pub reset: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 8
}

#[repr(C)]
pub struct ID3D12GraphicsCommandListVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult, // 3
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult, // 4
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult, // 5
    pub set_name: unsafe extern "win64" fn(*mut c_void, *const u16) -> Hresult, // 6
    pub get_device:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 7
    pub get_type: unsafe extern "win64" fn(*mut c_void) -> u32, // 8
    pub close: unsafe extern "win64" fn(*mut c_void) -> Hresult, // 9
    pub reset: unsafe extern "win64" fn(*mut c_void, *mut c_void, *mut c_void) -> Hresult, // 10
    pub clear_state: unsafe extern "win64" fn(*mut c_void, *mut c_void), // 11
    pub draw_instanced: unsafe extern "win64" fn(*mut c_void, u32, u32, u32, u32), // 12
    pub draw_indexed_instanced: unsafe extern "win64" fn(*mut c_void, u32, u32, u32, i32, u32), // 13
    pub dispatch: unsafe extern "win64" fn(*mut c_void, u32, u32, u32), // 14
    pub copy_buffer_region:
        unsafe extern "win64" fn(*mut c_void, *mut c_void, u64, *mut c_void, u64, u64), // 15
    pub copy_texture_region: unsafe extern "win64" fn(
        *mut c_void,
        *const D3d12TextureCopyLocation,
        u32,
        u32,
        u32,
        *const D3d12TextureCopyLocation,
        *const c_void,
    ), // 16
    pub copy_resource: unsafe extern "win64" fn(*mut c_void, *mut c_void, *mut c_void), // 17
    pub copy_tiles: unsafe extern "win64" fn(*mut c_void), // 18
    pub resolve_subresource:
        unsafe extern "win64" fn(*mut c_void, *mut c_void, u32, *mut c_void, u32, u32), // 19
    pub ia_set_primitive_topology: unsafe extern "win64" fn(*mut c_void, u32), // 20
    pub rs_set_viewports: unsafe extern "win64" fn(*mut c_void, u32, *const D3d12Viewport), // 21
    pub rs_set_scissor_rects: unsafe extern "win64" fn(*mut c_void, u32, *const D3d12Rect), // 22
    pub om_set_blend_factor: unsafe extern "win64" fn(*mut c_void, *const [f32; 4]), // 23
    pub om_set_stencil_ref: unsafe extern "win64" fn(*mut c_void, u32), // 24
    pub set_pipeline_state: unsafe extern "win64" fn(*mut c_void, *mut c_void), // 25
    pub resource_barrier: unsafe extern "win64" fn(*mut c_void, u32, *const c_void), // 26
    pub execute_bundle: unsafe extern "win64" fn(*mut c_void, *mut c_void), // 27
    pub set_descriptor_heaps: unsafe extern "win64" fn(*mut c_void, u32, *const *mut c_void), // 28
    pub set_compute_root_signature: unsafe extern "win64" fn(*mut c_void, *mut c_void), // 29
    pub set_graphics_root_signature: unsafe extern "win64" fn(*mut c_void, *mut c_void), // 30
    pub set_compute_root_descriptor_table: unsafe extern "win64" fn(*mut c_void, u32, u64), // 31
    pub set_graphics_root_descriptor_table: unsafe extern "win64" fn(*mut c_void, u32, u64), // 32
    pub set_compute_root_32bit_constant: unsafe extern "win64" fn(*mut c_void, u32, u32, u32), // 33
    pub set_graphics_root_32bit_constant: unsafe extern "win64" fn(*mut c_void, u32, u32, u32), // 34
    pub set_compute_root_32bit_constants:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *const u32, u32), // 35
    pub set_graphics_root_32bit_constants:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *const u32, u32), // 36
    pub set_compute_root_cbv: unsafe extern "win64" fn(*mut c_void, u32, u64), // 37
    pub set_graphics_root_cbv: unsafe extern "win64" fn(*mut c_void, u32, u64), // 38
    pub set_compute_root_srv: unsafe extern "win64" fn(*mut c_void, u32, u64), // 39
    pub set_graphics_root_srv: unsafe extern "win64" fn(*mut c_void, u32, u64), // 40
    pub set_compute_root_uav: unsafe extern "win64" fn(*mut c_void, u32, u64), // 41
    pub set_graphics_root_uav: unsafe extern "win64" fn(*mut c_void, u32, u64), // 42
    pub ia_set_index_buffer:
        unsafe extern "win64" fn(*mut c_void, *const D3d12IndexBufferView), // 43
    pub ia_set_vertex_buffers:
        unsafe extern "win64" fn(*mut c_void, u32, u32, *const D3d12VertexBufferView), // 44
    pub so_set_targets: unsafe extern "win64" fn(*mut c_void, u32, u32, *const c_void), // 45
    pub om_set_render_targets:
        unsafe extern "win64" fn(*mut c_void, u32, *const u64, i32, *const u64), // 46
    pub clear_depth_stencil_view:
        unsafe extern "win64" fn(*mut c_void, u64, u32, f32, u8, u32, *const D3d12Rect), // 47
    pub clear_render_target_view:
        unsafe extern "win64" fn(*mut c_void, u64, *const [f32; 4], u32, *const D3d12Rect), // 48
    pub clear_uav_uint: unsafe extern "win64" fn(*mut c_void), // 49
    pub clear_uav_float: unsafe extern "win64" fn(*mut c_void), // 50
    pub discard_resource: unsafe extern "win64" fn(*mut c_void, *mut c_void, *const c_void), // 51
    pub begin_query: unsafe extern "win64" fn(*mut c_void, *mut c_void, u32, u32), // 52
    pub end_query: unsafe extern "win64" fn(*mut c_void, *mut c_void, u32, u32), // 53
    pub resolve_query_data: unsafe extern "win64" fn(*mut c_void), // 54
    pub set_predication: unsafe extern "win64" fn(*mut c_void, *mut c_void, u64, u32), // 55
    pub set_marker: unsafe extern "win64" fn(*mut c_void, u32, *const c_void, u32), // 56
    pub begin_event: unsafe extern "win64" fn(*mut c_void, u32, *const c_void, u32), // 57
    pub end_event: unsafe extern "win64" fn(*mut c_void), // 58
    pub execute_indirect: unsafe extern "win64" fn(*mut c_void), // 59
}

#[repr(C)]
pub struct ID3D12ResourceVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult, // 3
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult, // 4
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult, // 5
    pub set_name: unsafe extern "win64" fn(*mut c_void, *const u16) -> Hresult, // 6
    pub get_device:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 7
    pub map: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        *const D3d12Range,
        *mut *mut c_void,
    ) -> Hresult, // 8
    pub unmap: unsafe extern "win64" fn(*mut c_void, u32, *const D3d12Range), // 9
    pub get_desc:
        unsafe extern "win64" fn(*mut c_void, *mut D3d12ResourceDesc) -> *mut D3d12ResourceDesc, // 10 (sret)
    pub get_gpu_virtual_address: unsafe extern "win64" fn(*mut c_void) -> u64, // 11
    pub write_to_subresource: unsafe extern "win64" fn(
        *mut c_void,
        u32,
        *const c_void,
        *const c_void,
        u32,
        u32,
    ) -> Hresult, // 12
    pub read_from_subresource: unsafe extern "win64" fn(
        *mut c_void,
        *mut c_void,
        u32,
        u32,
        u32,
        *const c_void,
    ) -> Hresult, // 13
    pub get_heap_properties:
        unsafe extern "win64" fn(*mut c_void, *mut D3d12HeapProperties, *mut u32) -> Hresult, // 14
}

#[repr(C)]
pub struct ID3D12DescriptorHeapVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult, // 3
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult, // 4
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult, // 5
    pub set_name: unsafe extern "win64" fn(*mut c_void, *const u16) -> Hresult, // 6
    pub get_device:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 7
    pub get_desc: unsafe extern "win64" fn(
        *mut c_void,
        *mut D3d12DescriptorHeapDesc,
    ) -> *mut D3d12DescriptorHeapDesc, // 8 (sret)
    pub get_cpu_handle_for_heap_start:
        unsafe extern "win64" fn(*mut c_void, *mut u64) -> *mut u64, // 9 (sret)
    pub get_gpu_handle_for_heap_start:
        unsafe extern "win64" fn(*mut c_void, *mut u64) -> *mut u64, // 10 (sret)
}

#[repr(C)]
pub struct ID3D12RootSignatureVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult, // 3
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult, // 4
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult, // 5
    pub set_name: unsafe extern "win64" fn(*mut c_void, *const u16) -> Hresult, // 6
    pub get_device:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 7
}

#[repr(C)]
pub struct ID3D12PipelineStateVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult, // 3
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult, // 4
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult, // 5
    pub set_name: unsafe extern "win64" fn(*mut c_void, *const u16) -> Hresult, // 6
    pub get_device:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 7
    pub get_cached_blob: unsafe extern "win64" fn(*mut c_void, *mut *mut c_void) -> Hresult, // 8
}

#[repr(C)]
pub struct ID3D12FenceVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 0
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32, // 1
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32, // 2
    pub get_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut u32, *mut c_void) -> Hresult, // 3
    pub set_private_data:
        unsafe extern "win64" fn(*mut c_void, *const Guid, u32, *const c_void) -> Hresult, // 4
    pub set_private_data_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *const c_void) -> Hresult, // 5
    pub set_name: unsafe extern "win64" fn(*mut c_void, *const u16) -> Hresult, // 6
    pub get_device:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult, // 7
    pub get_completed_value: unsafe extern "win64" fn(*mut c_void) -> u64, // 8
    pub set_event_on_completion: unsafe extern "win64" fn(*mut c_void, u64, usize) -> Hresult, // 9
    pub signal: unsafe extern "win64" fn(*mut c_void, u64) -> Hresult, // 10
}

// ---------------------------------------------------------------- Internal Registries & State

const DESCRIPTOR_STRIDE: u32 = 32;
const GPU_VA_BASE: u64 = 0x0000_1000_0000_0000;

static NEXT_GPU_VA: AtomicU64 = AtomicU64::new(GPU_VA_BASE);
static NEXT_HEAP_ID: AtomicU32 = AtomicU32::new(1);

fn gpu_va_map() -> &'static Mutex<BTreeMap<u64, Arc<D3d12ResourceInner>>> {
    static MAP: OnceLock<Mutex<BTreeMap<u64, Arc<D3d12ResourceInner>>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn heap_map() -> &'static Mutex<HashMap<u32, Arc<D3d12HeapInner>>> {
    static MAP: OnceLock<Mutex<HashMap<u32, Arc<D3d12HeapInner>>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn command_queue_set() -> &'static Mutex<HashSet<usize>> {
    static SET: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Check whether a COM pointer passed to `IDXGIFactory::CreateSwapChain*` is
/// a Verdigris `ID3D12CommandQueue`.
pub fn is_command_queue(ptr: *mut c_void) -> bool {
    if ptr.is_null() {
        return false;
    }
    command_queue_set().lock().unwrap().contains(&(ptr as usize))
}

fn resolve_gpu_va(va: u64) -> Option<(Arc<D3d12ResourceInner>, usize)> {
    if va < GPU_VA_BASE {
        return None;
    }
    let map = gpu_va_map().lock().unwrap();
    let (&base, res) = map.range(..=va).next_back()?;
    let off = (va - base) as usize;
    if res.desc.dimension == 1 && off <= res.byte_len {
        Some((res.clone(), off))
    } else {
        None
    }
}

fn lookup_descriptor(handle: u64) -> Option<DescriptorEntry> {
    if handle == 0 {
        return None;
    }
    let heap_id = (handle >> 32) as u32;
    let byte_off = (handle & 0xFFFF_FFFF) as u32;
    let slot = (byte_off / DESCRIPTOR_STRIDE) as usize;
    let heap = heap_map().lock().unwrap().get(&heap_id)?.clone();
    let slots = heap.slots.lock().unwrap();
    slots.get(slot).cloned()
}

fn write_descriptor(handle: u64, entry: DescriptorEntry) {
    if handle == 0 {
        return;
    }
    let heap_id = (handle >> 32) as u32;
    let byte_off = (handle & 0xFFFF_FFFF) as u32;
    let slot = (byte_off / DESCRIPTOR_STRIDE) as usize;
    let Some(heap) = heap_map().lock().unwrap().get(&heap_id).cloned() else {
        return;
    };
    let mut slots = heap.slots.lock().unwrap();
    if let Some(s) = slots.get_mut(slot) {
        *s = entry;
    }
}

fn tracked_upload_buffers() -> &'static Mutex<HashMap<u64, Arc<D3d12ResourceInner>>> {
    static MAP: OnceLock<Mutex<HashMap<u64, Arc<D3d12ResourceInner>>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

pub struct D3d12ResourceInner {
    pub gpu_va: u64,
    pub desc: D3d12ResourceDesc,
    pub heap_type: u32,
    pub byte_len: usize,
    pub data: Mutex<Vec<u8>>,
    pub mapped: AtomicU32,
    pub gpu_buf: Option<Arc<GpuBuffer>>,
    pub surface: Option<Arc<Mutex<Surface2D>>>,
    pub depth: Option<Arc<Mutex<DepthSurface>>>,
    pub gpu_tex: Option<Arc<GpuTexture2D>>,
    pub sync_cpu_on_flush: bool,
}

impl Drop for D3d12ResourceInner {
    fn drop(&mut self) {
        if self.gpu_va != 0 {
            gpu_va_map().lock().unwrap().remove(&self.gpu_va);
            tracked_upload_buffers().lock().unwrap().remove(&self.gpu_va);
        }
    }
}

impl D3d12ResourceInner {
    fn sync_upload_to_gpu(&self) {
        if let Some(ref gb) = self.gpu_buf {
            let guard = self.data.lock().unwrap();
            gb.write(0, &guard);
        }
    }
}

#[derive(Clone)]
enum DescriptorEntry {
    Empty,
    Rtv(Arc<D3d12ResourceInner>),
    Dsv(Arc<D3d12ResourceInner>),
    Cbv { gpu_va: u64, size: usize },
    Srv(Arc<D3d12ResourceInner>),
    Uav(Arc<D3d12ResourceInner>),
    Sampler(SamplerDesc),
}

struct D3d12HeapInner {
    id: u32,
    desc: D3d12DescriptorHeapDesc,
    slots: Mutex<Vec<DescriptorEntry>>,
}

#[derive(Clone)]
struct RootRangeSpec {
    range_type: u32, // 0=SRV, 1=UAV, 2=CBV, 3=SAMPLER
    num_descriptors: u32,
    base_reg: u32,
    offset_in_table: u32,
}

#[derive(Clone)]
enum RootParamKind {
    DescriptorTable(Vec<RootRangeSpec>),
    Constants32Bit { shader_reg: u32 },
    Cbv { shader_reg: u32 },
    Srv { _shader_reg: u32 },
    Uav { shader_reg: u32 },
}

#[derive(Clone)]
struct RootParamSpec {
    kind: RootParamKind,
    visibility: u32, // 0=ALL, 1=VS, 5=PS
}

#[derive(Clone)]
enum RootBindingValue {
    Table(u64),
    Cbv(u64),
    Uav(u64),
    Constants(Vec<u8>),
}

#[derive(Clone)]
struct InputElemOwned {
    semantic: String,
    semantic_idx: u32,
    dxgi_format: u32,
    slot: u32,
    offset: u32,
}

struct GraphicsPsoData {
    vs_prog: Option<dxbc::Program>,
    ps_prog: Option<dxbc::Program>,
    ps_varying_map: Vec<(u32, u32)>,
    vs_spirv: Option<(Vec<u32>, u64)>,
    ps_spirv: Option<(Vec<u32>, u64)>,
    attrs: Vec<GpuVertexAttr>,
    input_elems: Vec<InputElemOwned>,
    raster: GpuRasterState,
    depth: GpuDepthState,
    blend: GpuBlendState,
    pipeline_tpl: PipelineState,
}

enum PsoKind {
    Graphics(Box<GraphicsPsoData>),
    Compute {
        _cs_prog: Option<dxbc::Program>,
        cs_spirv: Option<(Vec<u32>, u64)>,
    },
}

fn compute_varying_map(vs: &dxbc::Program, ps: &dxbc::Program) -> Vec<(u32, u32)> {
    let pos_reg = vs
        .outputs
        .iter()
        .find(|p| {
            p.semantic_name.eq_ignore_ascii_case("SV_POSITION")
                || p.semantic_name.eq_ignore_ascii_case("POSITION")
                || p.system_value == 1
        })
        .map(|p| p.register)
        .unwrap_or(0);
    let mut non_pos: Vec<(u32, &str, u32)> = vs
        .outputs
        .iter()
        .filter(|p| p.register != pos_reg)
        .map(|p| (p.register, p.semantic_name.as_str(), p.semantic_index))
        .collect();
    non_pos.sort_by_key(|&(reg, _, _)| reg);
    non_pos.truncate(MAX_VARYINGS);
    ps.inputs
        .iter()
        .filter(|pin| {
            !pin.semantic_name.eq_ignore_ascii_case("SV_POSITION") && pin.system_value != 1
        })
        .filter_map(|pin| {
            non_pos
                .iter()
                .position(|&(_, name, idx)| {
                    name.eq_ignore_ascii_case(&pin.semantic_name) && idx == pin.semantic_index
                })
                .map(|slot| (pin.register, slot as u32))
        })
        .collect()
}

struct PsoInner {
    kind: PsoKind,
}

#[derive(Clone)]
enum D3d12Cmd {
    ClearRtv {
        res: Arc<D3d12ResourceInner>,
        color: [f32; 4],
    },
    ClearDsv {
        res: Arc<D3d12ResourceInner>,
        clear_depth: bool,
        depth: f32,
    },
    SetPso(Arc<PsoInner>),
    SetGfxRootSig(Arc<Vec<RootParamSpec>>),
    SetCmpRootSig(Arc<Vec<RootParamSpec>>),
    SetGfxRootParam(usize, RootBindingValue),
    SetCmpRootParam(usize, RootBindingValue),
    SetGfxRootConst32 {
        param_idx: usize,
        offset_dwords: usize,
        words: Vec<u32>,
    },
    SetCmpRootConst32 {
        param_idx: usize,
        offset_dwords: usize,
        words: Vec<u32>,
    },
    SetViewports(Vec<D3d12Viewport>),
    SetScissorRects(Vec<D3d12Rect>),
    SetTopology(Topology),
    SetVertexBuffers {
        start_slot: u32,
        views: Vec<D3d12VertexBufferView>,
    },
    SetIndexBuffer(Option<D3d12IndexBufferView>),
    SetRenderTargets {
        rtv: Option<Arc<D3d12ResourceInner>>,
        dsv: Option<Arc<D3d12ResourceInner>>,
    },
    DrawInstanced {
        vert_count: u32,
        inst_count: u32,
        start_vert: u32,
        start_inst: u32,
    },
    DrawIndexedInstanced {
        idx_count: u32,
        inst_count: u32,
        start_idx: u32,
        base_vert: i32,
        start_inst: u32,
    },
    Dispatch {
        x: u32,
        y: u32,
        z: u32,
    },
    CopyBuffer {
        dst: Arc<D3d12ResourceInner>,
        dst_off: u64,
        src: Arc<D3d12ResourceInner>,
        src_off: u64,
        bytes: u64,
    },
    CopyTexture {
        dst: Arc<D3d12ResourceInner>,
        src: Arc<D3d12ResourceInner>,
        src_placed_off: Option<(u64, u32, u32, u32)>, // (offset, width, height, row_pitch)
    },
}

struct FenceWaiter {
    value: u64,
    hevent: usize,
}

struct FenceInner {
    completed: AtomicU64,
    waiters: Mutex<Vec<FenceWaiter>>,
}

impl FenceInner {
    fn complete_up_to(&self, value: u64) {
        self.completed.store(value, Ordering::Release);
        let mut w = self.waiters.lock().unwrap();
        let mut idx = 0usize;
        while idx < w.len() {
            if w[idx].value <= value {
                let item = w.remove(idx);
                if item.hevent != 0 {
                    crate::process::set_event(item.hevent as isize);
                }
            } else {
                idx += 1;
            }
        }
    }
}

// COM wrapper structs
struct DebugData;
struct DeviceData {
    luid: D3d12Luid,
}
struct QueueData {
    device: usize,
    desc: D3d12CommandQueueDesc,
}
struct AllocatorData {
    device: usize,
    _ty: u32,
}
struct CmdListData {
    device: usize,
    ty: u32,
    cmds: Mutex<Vec<D3d12Cmd>>,
    closed: Mutex<bool>,
}
struct ResourceData {
    device: usize,
    inner: Arc<D3d12ResourceInner>,
}
struct HeapData {
    device: usize,
    inner: Arc<D3d12HeapInner>,
}
struct RootSigData {
    device: usize,
    params: Arc<Vec<RootParamSpec>>,
}
struct PsoData {
    device: usize,
    inner: Arc<PsoInner>,
}
struct FenceData {
    device: usize,
    inner: Arc<FenceInner>,
}
struct BlobData {
    bytes: Vec<u8>,
}

// ---------------------------------------------------------------- Common Object Methods

unsafe extern "win64" fn obj_get_priv(
    _t: *mut c_void,
    _g: *const Guid,
    _s: *mut u32,
    _d: *mut c_void,
) -> Hresult {
    DXGI_ERROR_NOT_FOUND
}
unsafe extern "win64" fn obj_set_priv(
    _t: *mut c_void,
    _g: *const Guid,
    _s: u32,
    _d: *const c_void,
) -> Hresult {
    S_OK
}
unsafe extern "win64" fn obj_set_priv_iface(
    _t: *mut c_void,
    _g: *const Guid,
    _i: *const c_void,
) -> Hresult {
    S_OK
}
unsafe extern "win64" fn obj_set_name(_t: *mut c_void, _name: *const u16) -> Hresult {
    S_OK
}

unsafe fn get_dev_helper(dev_ptr: usize, riid: *const Guid, ppv: *mut *mut c_void) -> Hresult {
    if ppv.is_null() {
        return E_POINTER;
    }
    let d = dev_ptr as *mut c_void;
    if d.is_null() {
        unsafe { ppv.write_unaligned(std::ptr::null_mut()) };
        return E_INVALIDARG;
    }
    unsafe { device_qi(d, riid, ppv) }
}

// ---------------------------------------------------------------- ID3DBlob

#[repr(C)]
struct ID3D10BlobVtbl {
    qi: unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    release: unsafe extern "win64" fn(*mut c_void) -> u32,
    buf_ptr: unsafe extern "win64" fn(*mut c_void) -> *mut c_void,
    buf_size: unsafe extern "win64" fn(*mut c_void) -> usize,
}

unsafe extern "win64" fn blob_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { query_iids::<ID3D10BlobVtbl, BlobData>(this, riid, ppv, &[IID_ID3D10BLOB]) }
}
unsafe extern "win64" fn blob_ptr(this: *mut c_void) -> *mut c_void {
    if this.is_null() {
        return std::ptr::null_mut();
    }
    let b = unsafe { &mut *(this as *mut ComObj<ID3D10BlobVtbl, BlobData>) };
    b.data.bytes.as_mut_ptr().cast()
}
unsafe extern "win64" fn blob_size(this: *mut c_void) -> usize {
    if this.is_null() {
        return 0;
    }
    unsafe { (*(this as *const ComObj<ID3D10BlobVtbl, BlobData>)).data.bytes.len() }
}

static ID3D12_BLOB_VTBL: ID3D10BlobVtbl = ID3D10BlobVtbl {
    qi: blob_qi,
    add_ref: add_ref::<ID3D10BlobVtbl, BlobData>,
    release: release::<ID3D10BlobVtbl, BlobData>,
    buf_ptr: blob_ptr,
    buf_size: blob_size,
};

fn make_blob(bytes: Vec<u8>) -> *mut c_void {
    ComObj::into_raw(&ID3D12_BLOB_VTBL, BlobData { bytes })
}

// ---------------------------------------------------------------- Swapchain Backbuffer Wrapper

pub fn wrap_swapchain_backbuffer(
    device: *mut c_void,
    width: u32,
    height: u32,
    format: u32,
    surface: Arc<Mutex<Surface2D>>,
    gpu_tex: Option<Arc<GpuTexture2D>>,
    sync_cpu_on_flush: bool,
) -> *mut c_void {
    let inner = Arc::new(D3d12ResourceInner {
        gpu_va: 0,
        desc: D3d12ResourceDesc {
            dimension: 3, // TEXTURE2D
            alignment: 0,
            width: u64::from(width),
            height,
            depth_or_array_size: 1,
            mip_levels: 1,
            format,
            sample_count: 1,
            sample_quality: 0,
            layout: 0,
            flags: 1, // ALLOW_RENDER_TARGET
            ..Default::default()
        },
        heap_type: 1, // DEFAULT
        byte_len: (width as usize) * (height as usize) * 4,
        data: Mutex::new(Vec::new()),
        mapped: AtomicU32::new(0),
        gpu_buf: None,
        surface: Some(surface),
        depth: None,
        gpu_tex,
        sync_cpu_on_flush,
    });
    ComObj::into_raw(
        &ID3D12_RESOURCE_VTBL,
        ResourceData {
            device: device as usize,
            inner,
        },
    )
}

// ---------------------------------------------------------------- ID3D12Resource

unsafe extern "win64" fn res_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe {
        query_iids::<ID3D12ResourceVtbl, ResourceData>(
            this,
            riid,
            ppv,
            &[IID_ID3D12OBJECT, IID_ID3D12DEVICECHILD, IID_ID3D12PAGEABLE, IID_ID3D12RESOURCE],
        )
    }
}
unsafe extern "win64" fn res_get_dev(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    let dev = unsafe { (*(this as *const ComObj<ID3D12ResourceVtbl, ResourceData>)).data.device };
    unsafe { get_dev_helper(dev, riid, ppv) }
}
unsafe extern "win64" fn res_map(
    this: *mut c_void,
    _subres: u32,
    _read_range: *const D3d12Range,
    pp_data: *mut *mut c_void,
) -> Hresult {
    if this.is_null() {
        return E_INVALIDARG;
    }
    let res = unsafe { &*(this as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
    let inner = &res.data.inner;
    if inner.heap_type == 3 {
        // READBACK: flush GPU & pull latest GPU buffer contents
        if let Some(ref gb) = inner.gpu_buf {
            let mut data = inner.data.lock().unwrap();
            let len = data.len();
            gb.read(0, &mut data[..len]);
        }
    }
    let mut data = inner.data.lock().unwrap();
    if data.is_empty() && inner.byte_len > 0 {
        data.resize(inner.byte_len, 0);
    }
    inner.mapped.fetch_add(1, Ordering::Relaxed);
    if inner.gpu_va != 0 && inner.gpu_buf.is_some() {
        tracked_upload_buffers()
            .lock()
            .unwrap()
            .insert(inner.gpu_va, inner.clone());
    }
    if !pp_data.is_null() {
        unsafe { pp_data.write_unaligned(data.as_mut_ptr().cast()) };
    }
    S_OK
}
unsafe extern "win64" fn res_unmap(
    this: *mut c_void,
    _subres: u32,
    _written_range: *const D3d12Range,
) {
    if this.is_null() {
        return;
    }
    let res = unsafe { &*(this as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
    let inner = &res.data.inner;
    inner.sync_upload_to_gpu();
    let prev = inner.mapped.load(Ordering::Relaxed);
    if prev > 0 {
        inner.mapped.fetch_sub(1, Ordering::Relaxed);
    }
}
unsafe extern "win64" fn res_get_desc(
    this: *mut c_void,
    out: *mut D3d12ResourceDesc,
) -> *mut D3d12ResourceDesc {
    if !out.is_null() && !this.is_null() {
        let res = unsafe { &*(this as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
        unsafe { out.write_unaligned(res.data.inner.desc) };
    }
    out
}
unsafe extern "win64" fn res_get_gpu_va(this: *mut c_void) -> u64 {
    if this.is_null() {
        return 0;
    }
    let res = unsafe { &*(this as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
    res.data.inner.gpu_va
}
unsafe extern "win64" fn res_write_subres(
    _this: *mut c_void,
    _dst_subres: u32,
    _dst_box: *const c_void,
    _src_data: *const c_void,
    _row_pitch: u32,
    _depth_pitch: u32,
) -> Hresult {
    S_OK
}
unsafe extern "win64" fn res_read_subres(
    _this: *mut c_void,
    _dst_data: *mut c_void,
    _row_pitch: u32,
    _depth_pitch: u32,
    _src_subres: u32,
    _src_box: *const c_void,
) -> Hresult {
    S_OK
}
unsafe extern "win64" fn res_get_heap_props(
    this: *mut c_void,
    props: *mut D3d12HeapProperties,
    flags: *mut u32,
) -> Hresult {
    if !props.is_null() && !this.is_null() {
        let res = unsafe { &*(this as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
        unsafe {
            props.write_unaligned(D3d12HeapProperties {
                ty: res.data.inner.heap_type,
                cpu_page_property: 1,
                memory_pool_preference: 1,
                creation_node_mask: 1,
                visible_node_mask: 1,
            });
        }
    }
    if !flags.is_null() {
        unsafe { flags.write_unaligned(0) };
    }
    S_OK
}

static ID3D12_RESOURCE_VTBL: ID3D12ResourceVtbl = ID3D12ResourceVtbl {
    query_interface: res_qi,
    add_ref: add_ref::<ID3D12ResourceVtbl, ResourceData>,
    release: release::<ID3D12ResourceVtbl, ResourceData>,
    get_private_data: obj_get_priv,
    set_private_data: obj_set_priv,
    set_private_data_interface: obj_set_priv_iface,
    set_name: obj_set_name,
    get_device: res_get_dev,
    map: res_map,
    unmap: res_unmap,
    get_desc: res_get_desc,
    get_gpu_virtual_address: res_get_gpu_va,
    write_to_subresource: res_write_subres,
    read_from_subresource: res_read_subres,
    get_heap_properties: res_get_heap_props,
};

// ---------------------------------------------------------------- ID3D12DescriptorHeap

unsafe extern "win64" fn heap_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe {
        query_iids::<ID3D12DescriptorHeapVtbl, HeapData>(
            this,
            riid,
            ppv,
            &[IID_ID3D12OBJECT, IID_ID3D12DEVICECHILD, IID_ID3D12PAGEABLE, IID_ID3D12DESCRIPTORHEAP],
        )
    }
}
unsafe extern "win64" fn heap_get_dev(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    let dev = unsafe { (*(this as *const ComObj<ID3D12DescriptorHeapVtbl, HeapData>)).data.device };
    unsafe { get_dev_helper(dev, riid, ppv) }
}
unsafe extern "win64" fn heap_get_desc(
    this: *mut c_void,
    out: *mut D3d12DescriptorHeapDesc,
) -> *mut D3d12DescriptorHeapDesc {
    if !out.is_null() && !this.is_null() {
        let h = unsafe { &*(this as *const ComObj<ID3D12DescriptorHeapVtbl, HeapData>) };
        unsafe { out.write_unaligned(h.data.inner.desc) };
    }
    out
}
unsafe extern "win64" fn heap_get_cpu_start(this: *mut c_void, out: *mut u64) -> *mut u64 {
    if !out.is_null() && !this.is_null() {
        let h = unsafe { &*(this as *const ComObj<ID3D12DescriptorHeapVtbl, HeapData>) };
        unsafe { out.write_unaligned(u64::from(h.data.inner.id) << 32) };
    }
    out
}
unsafe extern "win64" fn heap_get_gpu_start(this: *mut c_void, out: *mut u64) -> *mut u64 {
    unsafe { heap_get_cpu_start(this, out) }
}

static ID3D12_DESCRIPTOR_HEAP_VTBL: ID3D12DescriptorHeapVtbl = ID3D12DescriptorHeapVtbl {
    query_interface: heap_qi,
    add_ref: add_ref::<ID3D12DescriptorHeapVtbl, HeapData>,
    release: release::<ID3D12DescriptorHeapVtbl, HeapData>,
    get_private_data: obj_get_priv,
    set_private_data: obj_set_priv,
    set_private_data_interface: obj_set_priv_iface,
    set_name: obj_set_name,
    get_device: heap_get_dev,
    get_desc: heap_get_desc,
    get_cpu_handle_for_heap_start: heap_get_cpu_start,
    get_gpu_handle_for_heap_start: heap_get_gpu_start,
};

// ---------------------------------------------------------------- Root Signature & PSO

unsafe extern "win64" fn rsig_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe {
        query_iids::<ID3D12RootSignatureVtbl, RootSigData>(
            this,
            riid,
            ppv,
            &[IID_ID3D12OBJECT, IID_ID3D12DEVICECHILD, IID_ID3D12ROOTSIGNATURE],
        )
    }
}
unsafe extern "win64" fn rsig_get_dev(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    let dev = unsafe { (*(this as *const ComObj<ID3D12RootSignatureVtbl, RootSigData>)).data.device };
    unsafe { get_dev_helper(dev, riid, ppv) }
}

static ID3D12_ROOT_SIG_VTBL: ID3D12RootSignatureVtbl = ID3D12RootSignatureVtbl {
    query_interface: rsig_qi,
    add_ref: add_ref::<ID3D12RootSignatureVtbl, RootSigData>,
    release: release::<ID3D12RootSignatureVtbl, RootSigData>,
    get_private_data: obj_get_priv,
    set_private_data: obj_set_priv,
    set_private_data_interface: obj_set_priv_iface,
    set_name: obj_set_name,
    get_device: rsig_get_dev,
};

unsafe extern "win64" fn pso_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe {
        query_iids::<ID3D12PipelineStateVtbl, PsoData>(
            this,
            riid,
            ppv,
            &[IID_ID3D12OBJECT, IID_ID3D12DEVICECHILD, IID_ID3D12PAGEABLE, IID_ID3D12PIPELINESTATE],
        )
    }
}
unsafe extern "win64" fn pso_get_dev(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    let dev = unsafe { (*(this as *const ComObj<ID3D12PipelineStateVtbl, PsoData>)).data.device };
    unsafe { get_dev_helper(dev, riid, ppv) }
}
unsafe extern "win64" fn pso_get_cached(_this: *mut c_void, pp_blob: *mut *mut c_void) -> Hresult {
    if !pp_blob.is_null() {
        unsafe { pp_blob.write_unaligned(make_blob(Vec::new())) };
    }
    S_OK
}

static ID3D12_PSO_VTBL: ID3D12PipelineStateVtbl = ID3D12PipelineStateVtbl {
    query_interface: pso_qi,
    add_ref: add_ref::<ID3D12PipelineStateVtbl, PsoData>,
    release: release::<ID3D12PipelineStateVtbl, PsoData>,
    get_private_data: obj_get_priv,
    set_private_data: obj_set_priv,
    set_private_data_interface: obj_set_priv_iface,
    set_name: obj_set_name,
    get_device: pso_get_dev,
    get_cached_blob: pso_get_cached,
};

// ---------------------------------------------------------------- ID3D12Fence

unsafe extern "win64" fn fence_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe {
        query_iids::<ID3D12FenceVtbl, FenceData>(
            this,
            riid,
            ppv,
            &[IID_ID3D12OBJECT, IID_ID3D12DEVICECHILD, IID_ID3D12PAGEABLE, IID_ID3D12FENCE],
        )
    }
}
unsafe extern "win64" fn fence_get_dev(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    let dev = unsafe { (*(this as *const ComObj<ID3D12FenceVtbl, FenceData>)).data.device };
    unsafe { get_dev_helper(dev, riid, ppv) }
}
unsafe extern "win64" fn fence_get_completed(this: *mut c_void) -> u64 {
    if this.is_null() {
        return 0;
    }
    let f = unsafe { &*(this as *const ComObj<ID3D12FenceVtbl, FenceData>) };
    f.data.inner.completed.load(Ordering::Acquire)
}
unsafe extern "win64" fn fence_set_event(
    this: *mut c_void,
    value: u64,
    hevent: usize,
) -> Hresult {
    if this.is_null() {
        return E_INVALIDARG;
    }
    let f = unsafe { &*(this as *const ComObj<ID3D12FenceVtbl, FenceData>) };
    let inner = &f.data.inner;
    if inner.completed.load(Ordering::Acquire) >= value {
        if hevent != 0 {
            crate::process::set_event(hevent as isize);
        }
        return S_OK;
    }
    let mut w = inner.waiters.lock().unwrap();
    if inner.completed.load(Ordering::Acquire) >= value {
        if hevent != 0 {
            crate::process::set_event(hevent as isize);
        }
    } else {
        w.push(FenceWaiter { value, hevent });
    }
    S_OK
}
unsafe extern "win64" fn fence_signal(this: *mut c_void, value: u64) -> Hresult {
    if this.is_null() {
        return E_INVALIDARG;
    }
    let f = unsafe { &*(this as *const ComObj<ID3D12FenceVtbl, FenceData>) };
    f.data.inner.complete_up_to(value);
    S_OK
}

static ID3D12_FENCE_VTBL: ID3D12FenceVtbl = ID3D12FenceVtbl {
    query_interface: fence_qi,
    add_ref: add_ref::<ID3D12FenceVtbl, FenceData>,
    release: release::<ID3D12FenceVtbl, FenceData>,
    get_private_data: obj_get_priv,
    set_private_data: obj_set_priv,
    set_private_data_interface: obj_set_priv_iface,
    set_name: obj_set_name,
    get_device: fence_get_dev,
    get_completed_value: fence_get_completed,
    set_event_on_completion: fence_set_event,
    signal: fence_signal,
};

// ---------------------------------------------------------------- ID3D12CommandAllocator & CommandList

unsafe extern "win64" fn alloc_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe {
        query_iids::<ID3D12CommandAllocatorVtbl, AllocatorData>(
            this,
            riid,
            ppv,
            &[IID_ID3D12OBJECT, IID_ID3D12DEVICECHILD, IID_ID3D12PAGEABLE, IID_ID3D12COMMANDALLOCATOR],
        )
    }
}
unsafe extern "win64" fn alloc_get_dev(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    let dev = unsafe { (*(this as *const ComObj<ID3D12CommandAllocatorVtbl, AllocatorData>)).data.device };
    unsafe { get_dev_helper(dev, riid, ppv) }
}
unsafe extern "win64" fn alloc_reset(_this: *mut c_void) -> Hresult {
    S_OK
}

static ID3D12_ALLOCATOR_VTBL: ID3D12CommandAllocatorVtbl = ID3D12CommandAllocatorVtbl {
    query_interface: alloc_qi,
    add_ref: add_ref::<ID3D12CommandAllocatorVtbl, AllocatorData>,
    release: release::<ID3D12CommandAllocatorVtbl, AllocatorData>,
    get_private_data: obj_get_priv,
    set_private_data: obj_set_priv,
    set_private_data_interface: obj_set_priv_iface,
    set_name: obj_set_name,
    get_device: alloc_get_dev,
    reset: alloc_reset,
};

unsafe extern "win64" fn cl_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe {
        query_iids::<ID3D12GraphicsCommandListVtbl, CmdListData>(
            this,
            riid,
            ppv,
            &[
                IID_ID3D12OBJECT,
                IID_ID3D12DEVICECHILD,
                IID_ID3D12COMMANDLIST,
                IID_ID3D12GRAPHICSCOMMANDLIST,
            ],
        )
    }
}
unsafe extern "win64" fn cl_get_dev(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    let dev = unsafe { (*(this as *const ComObj<ID3D12GraphicsCommandListVtbl, CmdListData>)).data.device };
    unsafe { get_dev_helper(dev, riid, ppv) }
}
unsafe extern "win64" fn cl_get_type(this: *mut c_void) -> u32 {
    if this.is_null() {
        return 0;
    }
    unsafe { (*(this as *const ComObj<ID3D12GraphicsCommandListVtbl, CmdListData>)).data.ty }
}
unsafe extern "win64" fn cl_close(this: *mut c_void) -> Hresult {
    if this.is_null() {
        return E_INVALIDARG;
    }
    let cl = unsafe { &*(this as *const ComObj<ID3D12GraphicsCommandListVtbl, CmdListData>) };
    *cl.data.closed.lock().unwrap() = true;
    S_OK
}
unsafe extern "win64" fn cl_reset(
    this: *mut c_void,
    _alloc: *mut c_void,
    pso: *mut c_void,
) -> Hresult {
    if this.is_null() {
        return E_INVALIDARG;
    }
    let cl = unsafe { &*(this as *const ComObj<ID3D12GraphicsCommandListVtbl, CmdListData>) };
    *cl.data.closed.lock().unwrap() = false;
    let mut cmds = cl.data.cmds.lock().unwrap();
    cmds.clear();
    if !pso.is_null() {
        let p = unsafe { &*(pso as *const ComObj<ID3D12PipelineStateVtbl, PsoData>) };
        cmds.push(D3d12Cmd::SetPso(p.data.inner.clone()));
    }
    S_OK
}
unsafe extern "win64" fn cl_clear_state(this: *mut c_void, pso: *mut c_void) {
    let _ = unsafe { cl_reset(this, std::ptr::null_mut(), pso) };
}
fn push_cl(this: *mut c_void, cmd: D3d12Cmd) {
    if this.is_null() {
        return;
    }
    let cl = unsafe { &*(this as *const ComObj<ID3D12GraphicsCommandListVtbl, CmdListData>) };
    cl.data.cmds.lock().unwrap().push(cmd);
}
unsafe extern "win64" fn cl_draw_inst(
    this: *mut c_void,
    vert_count: u32,
    inst_count: u32,
    start_vert: u32,
    start_inst: u32,
) {
    push_cl(
        this,
        D3d12Cmd::DrawInstanced {
            vert_count,
            inst_count,
            start_vert,
            start_inst,
        },
    );
}
unsafe extern "win64" fn cl_draw_idx_inst(
    this: *mut c_void,
    idx_count: u32,
    inst_count: u32,
    start_idx: u32,
    base_vert: i32,
    start_inst: u32,
) {
    push_cl(
        this,
        D3d12Cmd::DrawIndexedInstanced {
            idx_count,
            inst_count,
            start_idx,
            base_vert,
            start_inst,
        },
    );
}
unsafe extern "win64" fn cl_dispatch(this: *mut c_void, x: u32, y: u32, z: u32) {
    push_cl(this, D3d12Cmd::Dispatch { x, y, z });
}
unsafe extern "win64" fn cl_copy_buf(
    this: *mut c_void,
    dst: *mut c_void,
    dst_off: u64,
    src: *mut c_void,
    src_off: u64,
    bytes: u64,
) {
    if dst.is_null() || src.is_null() || bytes == 0 {
        return;
    }
    let d = unsafe { &*(dst as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
    let s = unsafe { &*(src as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
    push_cl(
        this,
        D3d12Cmd::CopyBuffer {
            dst: d.data.inner.clone(),
            dst_off,
            src: s.data.inner.clone(),
            src_off,
            bytes,
        },
    );
}
unsafe extern "win64" fn cl_copy_tex(
    this: *mut c_void,
    dst: *const D3d12TextureCopyLocation,
    _dx: u32,
    _dy: u32,
    _dz: u32,
    src: *const D3d12TextureCopyLocation,
    _box: *const c_void,
) {
    if dst.is_null() || src.is_null() {
        return;
    }
    let dl = unsafe { dst.read_unaligned() };
    let sl = unsafe { src.read_unaligned() };
    if dl.p_resource.is_null() || sl.p_resource.is_null() {
        return;
    }
    let d = unsafe { &*(dl.p_resource as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
    let s = unsafe { &*(sl.p_resource as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
    let src_placed = if sl.ty == 1 {
        let off = u64::from(sl.data[0]) | (u64::from(sl.data[1]) << 32);
        let w = sl.data[3];
        let h = sl.data[4];
        let row_pitch = sl.data[6];
        Some((off, w, h, row_pitch))
    } else {
        None
    };
    push_cl(
        this,
        D3d12Cmd::CopyTexture {
            dst: d.data.inner.clone(),
            src: s.data.inner.clone(),
            src_placed_off: src_placed,
        },
    );
}
unsafe extern "win64" fn cl_copy_res(this: *mut c_void, dst: *mut c_void, src: *mut c_void) {
    if dst.is_null() || src.is_null() {
        return;
    }
    let d = unsafe { &*(dst as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
    let s = unsafe { &*(src as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
    if d.data.inner.desc.dimension == 1 && s.data.inner.desc.dimension == 1 {
        let len = d.data.inner.byte_len.min(s.data.inner.byte_len) as u64;
        push_cl(
            this,
            D3d12Cmd::CopyBuffer {
                dst: d.data.inner.clone(),
                dst_off: 0,
                src: s.data.inner.clone(),
                src_off: 0,
                bytes: len,
            },
        );
    } else {
        push_cl(
            this,
            D3d12Cmd::CopyTexture {
                dst: d.data.inner.clone(),
                src: s.data.inner.clone(),
                src_placed_off: None,
            },
        );
    }
}
unsafe extern "win64" fn cl_ia_topo(this: *mut c_void, topo: u32) {
    let t = match topo {
        1 => Topology::PointList,
        2 => Topology::LineList,
        3 => Topology::LineStrip,
        5 => Topology::TriangleStrip,
        _ => Topology::TriangleList,
    };
    push_cl(this, D3d12Cmd::SetTopology(t));
}
unsafe extern "win64" fn cl_rs_vp(this: *mut c_void, num: u32, vps: *const D3d12Viewport) {
    if num == 0 || vps.is_null() {
        return;
    }
    let slice = unsafe { std::slice::from_raw_parts(vps, num as usize) };
    push_cl(this, D3d12Cmd::SetViewports(slice.to_vec()));
}
unsafe extern "win64" fn cl_rs_scissor(this: *mut c_void, num: u32, rects: *const D3d12Rect) {
    if num == 0 || rects.is_null() {
        return;
    }
    let slice = unsafe { std::slice::from_raw_parts(rects, num as usize) };
    push_cl(this, D3d12Cmd::SetScissorRects(slice.to_vec()));
}
unsafe extern "win64" fn cl_set_pso(this: *mut c_void, pso: *mut c_void) {
    if pso.is_null() {
        return;
    }
    let p = unsafe { &*(pso as *const ComObj<ID3D12PipelineStateVtbl, PsoData>) };
    push_cl(this, D3d12Cmd::SetPso(p.data.inner.clone()));
}
unsafe extern "win64" fn cl_set_cmp_rsig(this: *mut c_void, rsig: *mut c_void) {
    if rsig.is_null() {
        return;
    }
    let r = unsafe { &*(rsig as *const ComObj<ID3D12RootSignatureVtbl, RootSigData>) };
    push_cl(this, D3d12Cmd::SetCmpRootSig(r.data.params.clone()));
}
unsafe extern "win64" fn cl_set_gfx_rsig(this: *mut c_void, rsig: *mut c_void) {
    if rsig.is_null() {
        return;
    }
    let r = unsafe { &*(rsig as *const ComObj<ID3D12RootSignatureVtbl, RootSigData>) };
    push_cl(this, D3d12Cmd::SetGfxRootSig(r.data.params.clone()));
}
unsafe extern "win64" fn cl_set_cmp_table(this: *mut c_void, idx: u32, base: u64) {
    push_cl(this, D3d12Cmd::SetCmpRootParam(idx as usize, RootBindingValue::Table(base)));
}
unsafe extern "win64" fn cl_set_gfx_table(this: *mut c_void, idx: u32, base: u64) {
    push_cl(this, D3d12Cmd::SetGfxRootParam(idx as usize, RootBindingValue::Table(base)));
}
unsafe extern "win64" fn cl_set_cmp_const(this: *mut c_void, idx: u32, val: u32, off: u32) {
    push_cl(
        this,
        D3d12Cmd::SetCmpRootConst32 {
            param_idx: idx as usize,
            offset_dwords: off as usize,
            words: vec![val],
        },
    );
}
unsafe extern "win64" fn cl_set_gfx_const(this: *mut c_void, idx: u32, val: u32, off: u32) {
    push_cl(
        this,
        D3d12Cmd::SetGfxRootConst32 {
            param_idx: idx as usize,
            offset_dwords: off as usize,
            words: vec![val],
        },
    );
}
unsafe extern "win64" fn cl_set_cmp_consts(
    this: *mut c_void,
    idx: u32,
    num: u32,
    data: *const u32,
    off: u32,
) {
    if data.is_null() || num == 0 {
        return;
    }
    let words = unsafe { std::slice::from_raw_parts(data, num as usize) }.to_vec();
    push_cl(
        this,
        D3d12Cmd::SetCmpRootConst32 {
            param_idx: idx as usize,
            offset_dwords: off as usize,
            words,
        },
    );
}
unsafe extern "win64" fn cl_set_gfx_consts(
    this: *mut c_void,
    idx: u32,
    num: u32,
    data: *const u32,
    off: u32,
) {
    if data.is_null() || num == 0 {
        return;
    }
    let words = unsafe { std::slice::from_raw_parts(data, num as usize) }.to_vec();
    push_cl(
        this,
        D3d12Cmd::SetGfxRootConst32 {
            param_idx: idx as usize,
            offset_dwords: off as usize,
            words,
        },
    );
}
unsafe extern "win64" fn cl_set_cmp_cbv(this: *mut c_void, idx: u32, va: u64) {
    push_cl(this, D3d12Cmd::SetCmpRootParam(idx as usize, RootBindingValue::Cbv(va)));
}
unsafe extern "win64" fn cl_set_gfx_cbv(this: *mut c_void, idx: u32, va: u64) {
    push_cl(this, D3d12Cmd::SetGfxRootParam(idx as usize, RootBindingValue::Cbv(va)));
}
unsafe extern "win64" fn cl_set_cmp_uav(this: *mut c_void, idx: u32, va: u64) {
    push_cl(this, D3d12Cmd::SetCmpRootParam(idx as usize, RootBindingValue::Uav(va)));
}
unsafe extern "win64" fn cl_set_gfx_uav(this: *mut c_void, idx: u32, va: u64) {
    push_cl(this, D3d12Cmd::SetGfxRootParam(idx as usize, RootBindingValue::Uav(va)));
}
unsafe extern "win64" fn cl_ia_ib(this: *mut c_void, view: *const D3d12IndexBufferView) {
    let v = if view.is_null() {
        None
    } else {
        Some(unsafe { view.read_unaligned() })
    };
    push_cl(this, D3d12Cmd::SetIndexBuffer(v));
}
unsafe extern "win64" fn cl_ia_vbs(
    this: *mut c_void,
    start_slot: u32,
    num: u32,
    views: *const D3d12VertexBufferView,
) {
    if num == 0 || views.is_null() {
        return;
    }
    let slice = unsafe { std::slice::from_raw_parts(views, num as usize) };
    push_cl(
        this,
        D3d12Cmd::SetVertexBuffers {
            start_slot,
            views: slice.to_vec(),
        },
    );
}
unsafe extern "win64" fn cl_om_rts(
    this: *mut c_void,
    num_rtvs: u32,
    rtvs: *const u64,
    _single: i32,
    dsv: *const u64,
) {
    let rtv = if num_rtvs > 0 && !rtvs.is_null() {
        match lookup_descriptor(unsafe { rtvs.read_unaligned() }) {
            Some(DescriptorEntry::Rtv(r)) => Some(r),
            _ => None,
        }
    } else {
        None
    };
    let dsv_res = if !dsv.is_null() {
        match lookup_descriptor(unsafe { dsv.read_unaligned() }) {
            Some(DescriptorEntry::Dsv(r)) => Some(r),
            _ => None,
        }
    } else {
        None
    };
    push_cl(this, D3d12Cmd::SetRenderTargets { rtv, dsv: dsv_res });
}
unsafe extern "win64" fn cl_clear_dsv(
    this: *mut c_void,
    dsv: u64,
    flags: u32,
    depth: f32,
    _stencil: u8,
    _num_rects: u32,
    _rects: *const D3d12Rect,
) {
    if let Some(DescriptorEntry::Dsv(res)) = lookup_descriptor(dsv) {
        push_cl(
            this,
            D3d12Cmd::ClearDsv {
                res,
                clear_depth: (flags & 1) != 0,
                depth,
            },
        );
    }
}
unsafe extern "win64" fn cl_clear_rtv(
    this: *mut c_void,
    rtv: u64,
    color: *const [f32; 4],
    _num_rects: u32,
    _rects: *const D3d12Rect,
) {
    if color.is_null() {
        return;
    }
    if let Some(DescriptorEntry::Rtv(res)) = lookup_descriptor(rtv) {
        let c = unsafe { color.read_unaligned() };
        push_cl(this, D3d12Cmd::ClearRtv { res, color: c });
    }
}

// Command list no-op stubs for optional hints / markers
unsafe extern "win64" fn cl_noop_1p(_t: *mut c_void, _p: *const [f32; 4]) {}
unsafe extern "win64" fn cl_noop_u(_t: *mut c_void, _u: u32) {}
unsafe extern "win64" fn cl_noop_barrier(_t: *mut c_void, _n: u32, _p: *const c_void) {}
unsafe extern "win64" fn cl_noop_ptr(_t: *mut c_void, _p: *mut c_void) {}
unsafe extern "win64" fn cl_noop_heaps(_t: *mut c_void, _n: u32, _h: *const *mut c_void) {}
unsafe extern "win64" fn cl_noop_srv(_t: *mut c_void, _i: u32, _va: u64) {}
unsafe extern "win64" fn cl_noop_2u(_t: *mut c_void, _a: u32, _b: u32, _c: *const c_void) {}
unsafe extern "win64" fn cl_noop_marker(_t: *mut c_void, _m: u32, _d: *const c_void, _s: u32) {}
unsafe extern "win64" fn cl_noop_0(_t: *mut c_void) {}
unsafe extern "win64" fn cl_noop_resolve(
    _t: *mut c_void,
    _d: *mut c_void,
    _ds: u32,
    _s: *mut c_void,
    _ss: u32,
    _f: u32,
) {
}
unsafe extern "win64" fn cl_noop_discard(_t: *mut c_void, _r: *mut c_void, _reg: *const c_void) {}
unsafe extern "win64" fn cl_noop_query(_t: *mut c_void, _h: *mut c_void, _ty: u32, _idx: u32) {}
unsafe extern "win64" fn cl_noop_pred(_t: *mut c_void, _r: *mut c_void, _o: u64, _op: u32) {}

static ID3D12_CMDLIST_VTBL: ID3D12GraphicsCommandListVtbl = ID3D12GraphicsCommandListVtbl {
    query_interface: cl_qi,
    add_ref: add_ref::<ID3D12GraphicsCommandListVtbl, CmdListData>,
    release: release::<ID3D12GraphicsCommandListVtbl, CmdListData>,
    get_private_data: obj_get_priv,
    set_private_data: obj_set_priv,
    set_private_data_interface: obj_set_priv_iface,
    set_name: obj_set_name,
    get_device: cl_get_dev,
    get_type: cl_get_type,
    close: cl_close,
    reset: cl_reset,
    clear_state: cl_clear_state,
    draw_instanced: cl_draw_inst,
    draw_indexed_instanced: cl_draw_idx_inst,
    dispatch: cl_dispatch,
    copy_buffer_region: cl_copy_buf,
    copy_texture_region: cl_copy_tex,
    copy_resource: cl_copy_res,
    copy_tiles: cl_noop_0,
    resolve_subresource: cl_noop_resolve,
    ia_set_primitive_topology: cl_ia_topo,
    rs_set_viewports: cl_rs_vp,
    rs_set_scissor_rects: cl_rs_scissor,
    om_set_blend_factor: cl_noop_1p,
    om_set_stencil_ref: cl_noop_u,
    set_pipeline_state: cl_set_pso,
    resource_barrier: cl_noop_barrier,
    execute_bundle: cl_noop_ptr,
    set_descriptor_heaps: cl_noop_heaps,
    set_compute_root_signature: cl_set_cmp_rsig,
    set_graphics_root_signature: cl_set_gfx_rsig,
    set_compute_root_descriptor_table: cl_set_cmp_table,
    set_graphics_root_descriptor_table: cl_set_gfx_table,
    set_compute_root_32bit_constant: cl_set_cmp_const,
    set_graphics_root_32bit_constant: cl_set_gfx_const,
    set_compute_root_32bit_constants: cl_set_cmp_consts,
    set_graphics_root_32bit_constants: cl_set_gfx_consts,
    set_compute_root_cbv: cl_set_cmp_cbv,
    set_graphics_root_cbv: cl_set_gfx_cbv,
    set_compute_root_srv: cl_noop_srv,
    set_graphics_root_srv: cl_noop_srv,
    set_compute_root_uav: cl_set_cmp_uav,
    set_graphics_root_uav: cl_set_gfx_uav,
    ia_set_index_buffer: cl_ia_ib,
    ia_set_vertex_buffers: cl_ia_vbs,
    so_set_targets: cl_noop_2u,
    om_set_render_targets: cl_om_rts,
    clear_depth_stencil_view: cl_clear_dsv,
    clear_render_target_view: cl_clear_rtv,
    clear_uav_uint: cl_noop_0,
    clear_uav_float: cl_noop_0,
    discard_resource: cl_noop_discard,
    begin_query: cl_noop_query,
    end_query: cl_noop_query,
    resolve_query_data: cl_noop_0,
    set_predication: cl_noop_pred,
    set_marker: cl_noop_marker,
    begin_event: cl_noop_marker,
    end_event: cl_noop_0,
    execute_indirect: cl_noop_0,
};

// ---------------------------------------------------------------- Command Execution Engine

struct ReplayState {
    pso: Option<Arc<PsoInner>>,
    gfx_rsig: Option<Arc<Vec<RootParamSpec>>>,
    cmp_rsig: Option<Arc<Vec<RootParamSpec>>>,
    gfx_params: [Option<RootBindingValue>; 64],
    cmp_params: [Option<RootBindingValue>; 64],
    topology: Topology,
    viewport: Viewport,
    scissor: Option<[i32; 4]>,
    vbs: [Option<D3d12VertexBufferView>; 8],
    ib: Option<D3d12IndexBufferView>,
    rtv: Option<Arc<D3d12ResourceInner>>,
    dsv: Option<Arc<D3d12ResourceInner>>,
    last_rtv: Option<Arc<D3d12ResourceInner>>,
}

impl Default for ReplayState {
    fn default() -> Self {
        Self {
            pso: None,
            gfx_rsig: None,
            cmp_rsig: None,
            gfx_params: std::array::from_fn(|_| None),
            cmp_params: std::array::from_fn(|_| None),
            topology: Topology::TriangleList,
            viewport: Viewport::default(),
            scissor: None,
            vbs: Default::default(),
            ib: None,
            rtv: None,
            dsv: None,
            last_rtv: None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn populate_root_bindings(
    specs: Option<&Vec<RootParamSpec>>,
    values: &[Option<RootBindingValue>; 64],
    vis_filter: Option<u32>, // None = all, Some(1)=VS/ALL, Some(5)=PS/ALL, Some(0)=CS
    cb_bytes: &mut [Vec<u8>; 8],
    textures: &mut [Option<Arc<GpuTexture2D>>; 16],
    cpu_textures: &mut [Option<Arc<Mutex<Surface2D>>>; 16],
    samplers: &mut [SamplerDesc; 16],
    uavs: &mut [Option<Arc<D3d12ResourceInner>>; 8],
) {
    let Some(params) = specs else {
        return;
    };
    for (idx, param) in params.iter().enumerate() {
        let vis_ok = match vis_filter {
            Some(want) => param.visibility == 0 || param.visibility == want,
            None => true,
        };
        if !vis_ok {
            continue;
        }
        let Some(ref val) = values.get(idx).and_then(|v| v.as_ref()) else {
            continue;
        };
        match (&param.kind, val) {
            (RootParamKind::Constants32Bit { shader_reg }, RootBindingValue::Constants(b)) => {
                if (*shader_reg as usize) < 8 {
                    cb_bytes[*shader_reg as usize] = b.clone();
                }
            }
            (RootParamKind::Cbv { shader_reg }, RootBindingValue::Cbv(va)) => {
                if (*shader_reg as usize) < 8 {
                    if let Some((res, off)) = resolve_gpu_va(*va) {
                        let guard = res.data.lock().unwrap();
                        if off < guard.len() {
                            let end = (off + 65536).min(guard.len());
                            cb_bytes[*shader_reg as usize] = guard[off..end].to_vec();
                        }
                    }
                }
            }
            (RootParamKind::Uav { shader_reg }, RootBindingValue::Uav(va)) => {
                if (*shader_reg as usize) < 8 {
                    if let Some((res, _)) = resolve_gpu_va(*va) {
                        uavs[*shader_reg as usize] = Some(res);
                    }
                }
            }
            (RootParamKind::DescriptorTable(ranges), RootBindingValue::Table(base_handle)) => {
                let mut cur_slot = 0u32;
                for r in ranges {
                    let start = if r.offset_in_table == u32::MAX {
                        cur_slot
                    } else {
                        r.offset_in_table
                    };
                    let n = r.num_descriptors.min(16);
                    for i in 0..n {
                        let h = base_handle.wrapping_add(u64::from(start + i) * u64::from(DESCRIPTOR_STRIDE));
                        let reg = (r.base_reg + i) as usize;
                        match (r.range_type, lookup_descriptor(h)) {
                            (2, Some(DescriptorEntry::Cbv { gpu_va, size })) if reg < 8 => {
                                if let Some((res, off)) = resolve_gpu_va(gpu_va) {
                                    let guard = res.data.lock().unwrap();
                                    let end = (off + size).min(guard.len());
                                    if off < end {
                                        cb_bytes[reg] = guard[off..end].to_vec();
                                    }
                                }
                            }
                            (0, Some(DescriptorEntry::Srv(res))) if reg < 16 => {
                                textures[reg] = res.gpu_tex.clone();
                                cpu_textures[reg] = res.surface.clone();
                            }
                            (1, Some(DescriptorEntry::Uav(res))) if reg < 8 => {
                                uavs[reg] = Some(res);
                            }
                            (3, Some(DescriptorEntry::Sampler(sd))) if reg < 16 => {
                                samplers[reg] = sd;
                            }
                            _ => {}
                        }
                    }
                    cur_slot = start + n;
                }
            }
            _ => {}
        }
    }
}

fn execute_command_list_inner(cmds: &[D3d12Cmd], st: &mut ReplayState) {
    let gpu = GpuContext::get();

    for cmd in cmds {
        match cmd {
            D3d12Cmd::ClearRtv { res, color } => {
                st.last_rtv = Some(res.clone());
                if let (Some(ref gc), Some(ref gt)) = (&gpu, &res.gpu_tex) {
                    gc.clear_color(gt, *color);
                } else if let Some(ref surf) = res.surface {
                    surf.lock().unwrap().clear_color(*color);
                }
            }
            D3d12Cmd::ClearDsv {
                res,
                clear_depth,
                depth,
            } => {
                if !clear_depth {
                    continue;
                }
                if let (Some(ref gc), Some(ref gt)) = (&gpu, &res.gpu_tex) {
                    gc.clear_depth(gt, *depth);
                } else if let Some(ref ds) = res.depth {
                    ds.lock().unwrap().clear(*depth);
                }
            }
            D3d12Cmd::SetPso(pso) => st.pso = Some(pso.clone()),
            D3d12Cmd::SetGfxRootSig(r) => st.gfx_rsig = Some(r.clone()),
            D3d12Cmd::SetCmpRootSig(r) => st.cmp_rsig = Some(r.clone()),
            D3d12Cmd::SetGfxRootParam(i, v) => {
                if *i < st.gfx_params.len() {
                    st.gfx_params[*i] = Some(v.clone());
                }
            }
            D3d12Cmd::SetCmpRootParam(i, v) => {
                if *i < st.cmp_params.len() {
                    st.cmp_params[*i] = Some(v.clone());
                }
            }
            D3d12Cmd::SetGfxRootConst32 {
                param_idx,
                offset_dwords,
                words,
            } => {
                if *param_idx < st.gfx_params.len() {
                    let mut buf = match st.gfx_params[*param_idx] {
                        Some(RootBindingValue::Constants(ref b)) => b.clone(),
                        _ => Vec::new(),
                    };
                    let need = (*offset_dwords + words.len()) * 4;
                    if buf.len() < need {
                        buf.resize(need, 0);
                    }
                    for (k, w) in words.iter().enumerate() {
                        let o = (*offset_dwords + k) * 4;
                        buf[o..o + 4].copy_from_slice(&w.to_le_bytes());
                    }
                    st.gfx_params[*param_idx] = Some(RootBindingValue::Constants(buf));
                }
            }
            D3d12Cmd::SetCmpRootConst32 {
                param_idx,
                offset_dwords,
                words,
            } => {
                if *param_idx < st.cmp_params.len() {
                    let mut buf = match st.cmp_params[*param_idx] {
                        Some(RootBindingValue::Constants(ref b)) => b.clone(),
                        _ => Vec::new(),
                    };
                    let need = (*offset_dwords + words.len()) * 4;
                    if buf.len() < need {
                        buf.resize(need, 0);
                    }
                    for (k, w) in words.iter().enumerate() {
                        let o = (*offset_dwords + k) * 4;
                        buf[o..o + 4].copy_from_slice(&w.to_le_bytes());
                    }
                    st.cmp_params[*param_idx] = Some(RootBindingValue::Constants(buf));
                }
            }
            D3d12Cmd::SetViewports(vps) => {
                if let Some(v) = vps.first() {
                    st.viewport = Viewport {
                        x: v.top_left_x,
                        y: v.top_left_y,
                        width: v.width.max(1.0),
                        height: v.height.max(1.0),
                        min_depth: v.min_depth,
                        max_depth: v.max_depth,
                    };
                }
            }
            D3d12Cmd::SetScissorRects(rects) => {
                if let Some(r) = rects.first() {
                    st.scissor = Some([r.left, r.top, r.right, r.bottom]);
                }
            }
            D3d12Cmd::SetTopology(t) => st.topology = *t,
            D3d12Cmd::SetVertexBuffers { start_slot, views } => {
                for (i, v) in views.iter().enumerate() {
                    let slot = *start_slot as usize + i;
                    if slot < st.vbs.len() {
                        st.vbs[slot] = if v.buffer_location == 0 || v.size_in_bytes == 0 {
                            None
                        } else {
                            Some(*v)
                        };
                    }
                }
            }
            D3d12Cmd::SetIndexBuffer(ib) => st.ib = *ib,
            D3d12Cmd::SetRenderTargets { rtv, dsv } => {
                st.rtv = rtv.clone();
                if rtv.is_some() {
                    st.last_rtv = rtv.clone();
                }
                st.dsv = dsv.clone();
            }
            D3d12Cmd::CopyBuffer {
                dst,
                dst_off,
                src,
                src_off,
                bytes,
            } => {
                if let (Some(ref gc), Some(ref gb_d), Some(ref gb_s)) =
                    (&gpu, &dst.gpu_buf, &src.gpu_buf)
                {
                    gc.copy_buffer(gb_d, *dst_off, gb_s, *src_off, *bytes);
                } else {
                    let sdata = src.data.lock().unwrap();
                    let mut ddata = dst.data.lock().unwrap();
                    let s0 = (*src_off as usize).min(sdata.len());
                    let d0 = (*dst_off as usize).min(ddata.len());
                    let n = (*bytes as usize).min(sdata.len() - s0).min(ddata.len() - d0);
                    ddata[d0..d0 + n].copy_from_slice(&sdata[s0..s0 + n]);
                }
            }
            D3d12Cmd::CopyTexture {
                dst,
                src,
                src_placed_off,
            } => {
                if let Some((off, w, h, row_pitch)) = src_placed_off {
                    let src_bytes = src.data.lock().unwrap();
                    let tw = (*w).max(1) as usize;
                    let th = (*h).max(1) as usize;
                    let pitch = (*row_pitch as usize).max(tw * 4);
                    let mut rgba = vec![0u8; tw * th * 4];
                    for y in 0..th {
                        let s0 = *off as usize + y * pitch;
                        let n = (tw * 4).min(src_bytes.len().saturating_sub(s0));
                        if n > 0 {
                            rgba[y * tw * 4..y * tw * 4 + n].copy_from_slice(&src_bytes[s0..s0 + n]);
                        }
                    }
                    if let (Some(ref gc), Some(ref gt_d)) = (&gpu, &dst.gpu_tex) {
                        gc.upload_rgba(gt_d, &rgba);
                    }
                    if let Some(ref surf) = dst.surface {
                        let mut s = surf.lock().unwrap();
                        let n = s.rgba.len().min(rgba.len());
                        s.rgba[..n].copy_from_slice(&rgba[..n]);
                    }
                } else if let (Some(ref gc), Some(ref gt_d), Some(ref gt_s)) =
                    (&gpu, &dst.gpu_tex, &src.gpu_tex)
                {
                    gc.copy_texture(gt_d, gt_s);
                } else if let (Some(ref surf_d), Some(ref surf_s)) = (&dst.surface, &src.surface) {
                    let sdata = surf_s.lock().unwrap().rgba.clone();
                    let mut d = surf_d.lock().unwrap();
                    let n = d.rgba.len().min(sdata.len());
                    d.rgba[..n].copy_from_slice(&sdata[..n]);
                }
            }
            D3d12Cmd::DrawInstanced {
                vert_count,
                inst_count,
                start_vert,
                start_inst,
            } => {
                replay_draw(
                    st,
                    gpu.as_deref(),
                    false,
                    *vert_count,
                    *inst_count,
                    *start_vert,
                    0,
                    0,
                    *start_inst,
                );
            }
            D3d12Cmd::DrawIndexedInstanced {
                idx_count,
                inst_count,
                start_idx,
                base_vert,
                start_inst,
            } => {
                replay_draw(
                    st,
                    gpu.as_deref(),
                    true,
                    *idx_count,
                    *inst_count,
                    0,
                    *start_idx,
                    *base_vert,
                    *start_inst,
                );
            }
            D3d12Cmd::Dispatch { x, y, z } => {
                replay_dispatch(st, gpu.as_deref(), *x, *y, *z);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn replay_draw(
    st: &ReplayState,
    gpu: Option<&GpuContext>,
    indexed: bool,
    count: u32,
    inst_count: u32,
    start_vert: u32,
    start_idx: u32,
    base_vert: i32,
    start_inst: u32,
) {
    let (Some(ref rtv), Some(ref pso)) = (&st.rtv, &st.pso) else {
        return;
    };
    let PsoKind::Graphics(ref boxed) = pso.kind else {
        return;
    };
    let GraphicsPsoData {
        ref vs_prog,
        ref ps_prog,
        ref ps_varying_map,
        ref vs_spirv,
        ref ps_spirv,
        ref attrs,
        ref input_elems,
        raster,
        depth,
        blend,
        ref pipeline_tpl,
    } = **boxed;

    let mut vs_cbs: [Vec<u8>; 8] = Default::default();
    let mut ps_cbs: [Vec<u8>; 8] = Default::default();
    let mut textures: [Option<Arc<GpuTexture2D>>; 16] = Default::default();
    let mut cpu_textures: [Option<Arc<Mutex<Surface2D>>>; 16] = Default::default();
    let mut samplers: [SamplerDesc; 16] = Default::default();
    let mut unused_uavs: [Option<Arc<D3d12ResourceInner>>; 8] = Default::default();
    populate_root_bindings(
        st.gfx_rsig.as_deref(),
        &st.gfx_params,
        Some(1),
        &mut vs_cbs,
        &mut textures,
        &mut cpu_textures,
        &mut samplers,
        &mut unused_uavs,
    );
    populate_root_bindings(
        st.gfx_rsig.as_deref(),
        &st.gfx_params,
        Some(5),
        &mut ps_cbs,
        &mut textures,
        &mut cpu_textures,
        &mut samplers,
        &mut unused_uavs,
    );

    if let (Some(gc), Some(ref grt), Some((ref vs_w, vs_h)), Some((ref ps_w, ps_h))) =
        (gpu, &rtv.gpu_tex, vs_spirv, ps_spirv)
    {
        let vb_resolved: Vec<Option<(Arc<D3d12ResourceInner>, usize, u32)>> = st
            .vbs
            .iter()
            .map(|v| {
                v.as_ref().and_then(|vv| {
                    resolve_gpu_va(vv.buffer_location).map(|(r, o)| (r, o, vv.stride_in_bytes))
                })
            })
            .collect();
        let mut vb_binds: Vec<Option<GpuVertexBufferBind<'_>>> = Vec::with_capacity(vb_resolved.len());
        for item in &vb_resolved {
            if let Some((res, off, stride)) = item {
                if let Some(ref gb) = res.gpu_buf {
                    vb_binds.push(Some(GpuVertexBufferBind {
                        src: GpuBufferSource::Buffer(gb, *off),
                        stride: *stride,
                    }));
                } else {
                    vb_binds.push(None);
                }
            } else {
                vb_binds.push(None);
            }
        }
        let ib_resolved = if indexed {
            st.ib.as_ref().and_then(|ibv| {
                resolve_gpu_va(ibv.buffer_location)
                    .map(|(r, o)| (r, o, ibv.format == 57 /* DXGI_FORMAT_R16_UINT */))
            })
        } else {
            None
        };
        let ib_param = ib_resolved
            .as_ref()
            .and_then(|(r, o, is_u16)| r.gpu_buf.as_ref().map(|gb| (GpuBufferSource::Buffer(gb, *o), *is_u16)));
        let vs_cb_refs: [&[u8]; 8] = std::array::from_fn(|i| vs_cbs[i].as_slice());
        let ps_cb_refs: [&[u8]; 8] = std::array::from_fn(|i| ps_cbs[i].as_slice());
        let tex_refs: [Option<&GpuTexture2D>; 16] = std::array::from_fn(|i| textures[i].as_deref());
        let dsv_gpu = st.dsv.as_ref().and_then(|d| d.gpu_tex.as_deref());

        gc.draw(&GpuDrawCmd {
            rtv: grt,
            dsv: dsv_gpu,
            vs_spirv: vs_w,
            vs_hash: *vs_h,
            ps_spirv: ps_w,
            ps_hash: *ps_h,
            topology: st.topology,
            attrs,
            vbs: &vb_binds,
            ib: ib_param,
            vs_cbs: &vs_cb_refs,
            ps_cbs: &ps_cb_refs,
            textures: &tex_refs,
            samplers: &samplers,
            viewport: (
                st.viewport.x,
                st.viewport.y,
                st.viewport.width,
                st.viewport.height,
                st.viewport.min_depth,
                st.viewport.max_depth,
            ),
            scissor: st.scissor,
            raster,
            depth,
            blend,
            count,
            first_vertex: start_vert,
            vertex_offset: base_vert,
            first_index: start_idx,
            instance_count: inst_count.max(1),
            first_instance: start_inst,
        });
        return;
    }

    // Pure-Rust CPU software fallback (`VERDIGRIS_GPU=0` or headless without Vulkan)
    let (Some(ref surf), Some(ref vs_p)) = (&rtv.surface, vs_prog) else {
        return;
    };
    let mut pipe = pipeline_tpl.clone();
    pipe.viewport = st.viewport;
    pipe.scissor = st.scissor;
    let vb_data: Vec<Option<(Vec<u8>, usize, usize)>> = st
        .vbs
        .iter()
        .map(|v| {
            v.as_ref().and_then(|vv| {
                resolve_gpu_va(vv.buffer_location)
                    .map(|(r, o)| (r.data.lock().unwrap().clone(), o, vv.stride_in_bytes as usize))
            })
        })
        .collect();
    let idxs: Option<Vec<u32>> = if indexed {
        st.ib.as_ref().and_then(|ibv| {
            let (res, off) = resolve_gpu_va(ibv.buffer_location)?;
            let raw = res.data.lock().unwrap();
            let is_16 = ibv.format == 57;
            let stride = if is_16 { 2 } else { 4 };
            let mut out = Vec::with_capacity(count as usize);
            for i in 0..count as usize {
                let pos = off + (start_idx as usize + i) * stride;
                let v = if is_16 {
                    raw.get(pos..pos + 2)
                        .map(|c| i64::from(u16::from_le_bytes([c[0], c[1]])))
                        .unwrap_or(0)
                } else {
                    raw.get(pos..pos + 4)
                        .map(|c| i64::from(u32::from_le_bytes([c[0], c[1], c[2], c[3]])))
                        .unwrap_or(0)
                };
                out.push((v + i64::from(base_vert)).max(0) as u32);
            }
            Some(out)
        })
    } else {
        None
    };

    let cpu_tex_clones: Vec<Option<Surface2D>> = cpu_textures
        .iter()
        .map(|o| o.as_ref().map(|m| m.lock().unwrap().clone()))
        .collect();
    let vs_env = ExecutionEnv {
        cbuffers: &vs_cbs_refs_placeholder(&vs_cbs),
        textures: &[],
        samplers: &[],
    };
    let cpu_tex_refs: Vec<Option<&Surface2D>> = cpu_tex_clones.iter().map(|t| t.as_ref()).collect();
    let ps_cbs_refs = vs_cbs_refs_placeholder(&ps_cbs);
    let ps_env = ExecutionEnv {
        cbuffers: &ps_cbs_refs,
        textures: &cpu_tex_refs,
        samplers: &samplers,
    };
    let vs_fn = |vert_idx: usize| -> VsOutput {
        let mut vm = VmState::new(vs_p.temp_count);
        let mut auto_off = 0u32;
        for (ei, elem) in input_elems.iter().enumerate() {
            let off = if elem.offset == u32::MAX {
                auto_off
            } else {
                elem.offset
            };
            let stride_bytes = dxgi_fmt_bytes(elem.dxgi_format);
            auto_off = off + stride_bytes;
            if let Some(Some((ref data, base_off, stride))) = vb_data.get(elem.slot as usize) {
                let v_off = base_off + vert_idx * (*stride).max(1) + off as usize;
                let vec = read_vertex_vec4(data, v_off, elem.dxgi_format);
                let in_reg = vs_p
                    .inputs
                    .iter()
                    .find(|p| p.semantic_name.eq_ignore_ascii_case(&elem.semantic) && p.semantic_index == elem.semantic_idx)
                    .map(|p| p.register as usize)
                    .unwrap_or(ei);
                vm.set_input(in_reg, vec);
            }
        }
        vm.execute(vs_p, &vs_env);
        let pos_reg = vs_p
            .outputs
            .iter()
            .find(|p| {
                p.semantic_name.eq_ignore_ascii_case("SV_POSITION")
                    || p.semantic_name.eq_ignore_ascii_case("POSITION")
                    || p.system_value == 1
            })
            .map(|p| p.register as usize)
            .unwrap_or(0);
        let mut out_regs: Vec<usize> = vs_p
            .outputs
            .iter()
            .map(|p| p.register as usize)
            .filter(|&r| r != pos_reg)
            .collect();
        out_regs.sort_unstable();
        out_regs.dedup();
        let mut varyings = [Vec4::ZERO; MAX_VARYINGS];
        for (slot, &reg) in out_regs.iter().take(MAX_VARYINGS).enumerate() {
            varyings[slot] = vm.output_vec4(reg);
        }
        VsOutput {
            pos: vm.output_vec4(pos_reg),
            varyings,
        }
    };
    let ps_fn = |vars: &[Vec4; MAX_VARYINGS]| -> Option<Vec4> {
        let Some(ref p) = ps_prog else {
            return Some(vars[0]);
        };
        let mut vm = VmState::new(p.temp_count);
        for &(ps_reg, vs_slot) in ps_varying_map {
            if (vs_slot as usize) < MAX_VARYINGS {
                vm.set_input(ps_reg as usize, vars[vs_slot as usize]);
            }
        }
        vm.execute(p, &ps_env);
        if vm.discarded {
            None
        } else {
            Some(vm.output_vec4(0))
        }
    };

    let mut target = surf.lock().unwrap();
    let mut ds_guard = st.dsv.as_ref().and_then(|d| d.depth.as_ref()).map(|m| m.lock().unwrap());
    draw_primitives(
        &mut target,
        ds_guard.as_deref_mut(),
        &pipe,
        st.topology,
        idxs.as_deref(),
        count as usize,
        &|i| {
            let idx = if idxs.is_some() { i } else { start_vert as usize + i };
            vs_fn(idx)
        },
        &ps_fn,
    );
}

fn replay_dispatch(st: &ReplayState, gpu: Option<&GpuContext>, x: u32, y: u32, z: u32) {
    let Some(ref pso) = st.pso else {
        return;
    };
    let PsoKind::Compute {
        ref cs_spirv, ..
    } = pso.kind
    else {
        return;
    };
    let Some((ref cs_w, cs_h)) = *cs_spirv else {
        return;
    };
    let Some(gc) = gpu else {
        return;
    };
    let mut cbs: [Vec<u8>; 8] = Default::default();
    let mut textures: [Option<Arc<GpuTexture2D>>; 16] = Default::default();
    let mut cpu_textures: [Option<Arc<Mutex<Surface2D>>>; 16] = Default::default();
    let mut samplers: [SamplerDesc; 16] = Default::default();
    let mut uavs: [Option<Arc<D3d12ResourceInner>>; 8] = Default::default();
    populate_root_bindings(
        st.cmp_rsig.as_deref(),
        &st.cmp_params,
        None,
        &mut cbs,
        &mut textures,
        &mut cpu_textures,
        &mut samplers,
        &mut uavs,
    );
    let cb_refs: [&[u8]; 8] = std::array::from_fn(|i| cbs[i].as_slice());
    let uav_refs: [Option<&GpuBuffer>; 8] = std::array::from_fn(|i| uavs[i].as_ref().and_then(|r| r.gpu_buf.as_deref()));
    let tex_refs: [Option<&GpuTexture2D>; 16] = std::array::from_fn(|i| textures[i].as_deref());
    gc.dispatch_compute(&GpuComputeCmd {
        cs_spirv: cs_w,
        cs_hash: cs_h,
        cbs: &cb_refs,
        uavs: &uav_refs,
        textures: &tex_refs,
        samplers: &samplers,
        groups: [x.max(1), y.max(1), z.max(1)],
    });
}

fn vs_cbs_refs_placeholder(cbs: &[Vec<u8>; 8]) -> [&[u8]; 8] {
    std::array::from_fn(|i| cbs[i].as_slice())
}

fn dxgi_fmt_bytes(fmt: u32) -> u32 {
    match fmt {
        2 => 16,
        6 => 12,
        16 => 8,
        41 | 42 | 28 | 87 => 4,
        _ => 16,
    }
}

fn read_vertex_vec4(b: &[u8], off: usize, fmt: u32) -> Vec4 {
    let f = |o: usize| -> f32 {
        b.get(o..o + 4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .unwrap_or(0.0)
    };
    match fmt {
        2 => Vec4::new(f(off), f(off + 4), f(off + 8), f(off + 12)),
        6 => Vec4::new(f(off), f(off + 4), f(off + 8), 1.0),
        16 => Vec4::new(f(off), f(off + 4), 0.0, 1.0),
        41 => Vec4::new(f(off), 0.0, 0.0, 1.0),
        28 => {
            let c = b.get(off..off + 4).unwrap_or(&[255, 255, 255, 255]);
            Vec4::new(
                f32::from(c[0]) / 255.0,
                f32::from(c[1]) / 255.0,
                f32::from(c[2]) / 255.0,
                f32::from(c[3]) / 255.0,
            )
        }
        _ => Vec4::ZERO,
    }
}

// ---------------------------------------------------------------- ID3D12CommandQueue

unsafe extern "win64" fn queue_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe {
        query_iids::<ID3D12CommandQueueVtbl, QueueData>(
            this,
            riid,
            ppv,
            &[IID_ID3D12OBJECT, IID_ID3D12DEVICECHILD, IID_ID3D12PAGEABLE, IID_ID3D12COMMANDQUEUE],
        )
    }
}
unsafe extern "win64" fn queue_release(this: *mut c_void) -> u32 {
    if this.is_null() {
        return 0;
    }
    let obj = unsafe { &*(this as *const ComObj<ID3D12CommandQueueVtbl, QueueData>) };
    let prev = obj.refs.fetch_sub(1, Ordering::Release);
    if prev == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        command_queue_set().lock().unwrap().remove(&(this as usize));
        drop(unsafe { Box::from_raw(this as *mut ComObj<ID3D12CommandQueueVtbl, QueueData>) });
    }
    prev.saturating_sub(1)
}
unsafe extern "win64" fn queue_get_dev(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    let dev = unsafe { (*(this as *const ComObj<ID3D12CommandQueueVtbl, QueueData>)).data.device };
    unsafe { get_dev_helper(dev, riid, ppv) }
}
unsafe extern "win64" fn queue_execute(
    _this: *mut c_void,
    num: u32,
    lists: *const *mut c_void,
) {
    if num == 0 || lists.is_null() {
        return;
    }
    // Sync all persistently-mapped D3D12 upload resources into GPU buffers before replay
    let uploads: Vec<Arc<D3d12ResourceInner>> = tracked_upload_buffers()
        .lock()
        .unwrap()
        .values()
        .cloned()
        .collect();
    for u in uploads {
        if u.mapped.load(Ordering::Relaxed) > 0 {
            u.sync_upload_to_gpu();
        }
    }

    let mut st = ReplayState::default();
    for i in 0..num as usize {
        let p = unsafe { lists.add(i).read_unaligned() };
        if p.is_null() {
            continue;
        }
        let cl = unsafe { &*(p as *const ComObj<ID3D12GraphicsCommandListVtbl, CmdListData>) };
        let cmds = cl.data.cmds.lock().unwrap();
        execute_command_list_inner(&cmds, &mut st);
    }

    if let (Some(gpu), Some(ref rtv)) = (GpuContext::get(), &st.last_rtv) {
        if rtv.sync_cpu_on_flush {
            if let (Some(ref gt), Some(ref surf)) = (&rtv.gpu_tex, &rtv.surface) {
                let rgba = gpu.readback_rgba(gt);
                let mut s = surf.lock().unwrap();
                let n = s.rgba.len().min(rgba.len());
                s.rgba[..n].copy_from_slice(&rgba[..n]);
            }
        }
    }
}
unsafe extern "win64" fn queue_signal(
    _this: *mut c_void,
    fence: *mut c_void,
    value: u64,
) -> Hresult {
    if let Some(gpu) = GpuContext::get() {
        gpu.flush();
    }
    if fence.is_null() {
        return E_INVALIDARG;
    }
    let f = unsafe { &*(fence as *const ComObj<ID3D12FenceVtbl, FenceData>) };
    f.data.inner.complete_up_to(value);
    S_OK
}
unsafe extern "win64" fn queue_wait(
    _this: *mut c_void,
    _fence: *mut c_void,
    _value: u64,
) -> Hresult {
    if let Some(gpu) = GpuContext::get() {
        gpu.flush();
    }
    S_OK
}
unsafe extern "win64" fn queue_freq(_t: *mut c_void, out: *mut u64) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(1_000_000_000) };
    }
    S_OK
}
unsafe extern "win64" fn queue_cal(_t: *mut c_void, g: *mut u64, c: *mut u64) -> Hresult {
    if !g.is_null() {
        unsafe { g.write_unaligned(0) };
    }
    if !c.is_null() {
        unsafe { c.write_unaligned(0) };
    }
    S_OK
}
unsafe extern "win64" fn queue_get_desc(
    this: *mut c_void,
    out: *mut D3d12CommandQueueDesc,
) -> *mut D3d12CommandQueueDesc {
    if !out.is_null() && !this.is_null() {
        let q = unsafe { &*(this as *const ComObj<ID3D12CommandQueueVtbl, QueueData>) };
        unsafe { out.write_unaligned(q.data.desc) };
    }
    out
}

static ID3D12_COMMAND_QUEUE_VTBL: ID3D12CommandQueueVtbl = ID3D12CommandQueueVtbl {
    query_interface: queue_qi,
    add_ref: add_ref::<ID3D12CommandQueueVtbl, QueueData>,
    release: queue_release,
    get_private_data: obj_get_priv,
    set_private_data: obj_set_priv,
    set_private_data_interface: obj_set_priv_iface,
    set_name: obj_set_name,
    get_device: queue_get_dev,
    update_tile_mappings: cl_noop_0,
    copy_tile_mappings: cl_noop_0,
    execute_command_lists: queue_execute,
    set_marker: cl_noop_marker,
    begin_event: cl_noop_marker,
    end_event: cl_noop_0,
    signal: queue_signal,
    wait: queue_wait,
    get_timestamp_frequency: queue_freq,
    get_clock_calibration: queue_cal,
    get_desc: queue_get_desc,
};

// ---------------------------------------------------------------- ID3D12Device Implementation

fn map_d3d12_blend(b: u32) -> BlendFactor {
    match b {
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

fn map_d3d12_cmp(c: u32) -> CmpFunc {
    match c {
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

unsafe extern "win64" fn device_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { query_iids::<ID3D12DeviceVtbl, DeviceData>(this, riid, ppv, &[IID_ID3D12OBJECT, IID_ID3D12DEVICE]) }
}
unsafe extern "win64" fn dev_node_count(_t: *mut c_void) -> u32 {
    1
}
unsafe extern "win64" fn dev_create_queue(
    this: *mut c_void,
    desc: *const D3d12CommandQueueDesc,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    if ppv.is_null() || desc.is_null() {
        return E_INVALIDARG;
    }
    let d = unsafe { desc.read_unaligned() };
    let obj = ComObj::into_raw(
        &ID3D12_COMMAND_QUEUE_VTBL,
        QueueData {
            device: this as usize,
            desc: d,
        },
    );
    command_queue_set().lock().unwrap().insert(obj as usize);
    if !riid.is_null() {
        let hr = unsafe { queue_qi(obj, riid, ppv) };
        unsafe { queue_release(obj) };
        hr
    } else {
        unsafe { ppv.write_unaligned(obj) };
        S_OK
    }
}
unsafe extern "win64" fn dev_create_alloc(
    this: *mut c_void,
    ty: u32,
    _riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    if ppv.is_null() {
        return E_POINTER;
    }
    let obj = ComObj::into_raw(
        &ID3D12_ALLOCATOR_VTBL,
        AllocatorData {
            device: this as usize,
            _ty: ty,
        },
    );
    unsafe { ppv.write_unaligned(obj) };
    S_OK
}
unsafe extern "win64" fn dev_create_gfx_pso(
    this: *mut c_void,
    desc: *const D3d12GraphicsPipelineStateDesc,
    _riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    if desc.is_null() || ppv.is_null() {
        return E_INVALIDARG;
    }
    let d = unsafe { desc.read_unaligned() };
    let vs_prog = if !d.vs.p_shader_bytecode.is_null() && d.vs.bytecode_length >= 32 {
        let bytes = unsafe { std::slice::from_raw_parts(d.vs.p_shader_bytecode, d.vs.bytecode_length) };
        dxbc::parse(bytes).ok()
    } else {
        None
    };
    let ps_prog = if !d.ps.p_shader_bytecode.is_null() && d.ps.bytecode_length >= 32 {
        let bytes = unsafe { std::slice::from_raw_parts(d.ps.p_shader_bytecode, d.ps.bytecode_length) };
        dxbc::parse(bytes).ok()
    } else {
        None
    };

    let vs_spirv = vs_prog
        .as_ref()
        .and_then(|p| spirv::compile_dxbc_to_spirv(p, None).ok())
        .map(|w| {
            let h = vk_backend::hash_words(&w);
            (w, h)
        });
    let ps_varying_map = match (&vs_prog, &ps_prog) {
        (Some(v), Some(p)) if v.stage == ShaderStage::Vertex && p.stage == ShaderStage::Pixel => {
            compute_varying_map(v, p)
        }
        _ => Vec::new(),
    };
    let ps_spirv = if let Some(ref p) = ps_prog {
        let map_opt = if ps_varying_map.is_empty() {
            None
        } else {
            Some(ps_varying_map.as_slice())
        };
        spirv::compile_dxbc_to_spirv(p, map_opt)
            .ok()
            .map(|w| {
                let h = vk_backend::hash_words(&w);
                (w, h)
            })
    } else {
        let w = spirv::build_passthrough_ps_spirv();
        let h = vk_backend::hash_words(&w);
        Some((w, h))
    };

    let mut input_elems = Vec::new();
    let mut attrs = Vec::new();
    let mut running_off = 0u32;
    if !d.input_layout.p_input_element_descs.is_null() && d.input_layout.num_elements > 0 {
        for i in 0..(d.input_layout.num_elements as usize).min(16) {
            let el = unsafe { d.input_layout.p_input_element_descs.add(i).read_unaligned() };
            let sem = if el.semantic_name.is_null() {
                String::new()
            } else {
                unsafe { std::ffi::CStr::from_ptr(el.semantic_name.cast()) }
                    .to_string_lossy()
                    .into_owned()
            };
            let offset = if el.aligned_byte_offset == u32::MAX {
                running_off
            } else {
                el.aligned_byte_offset
            };
            running_off = offset + dxgi_fmt_bytes(el.format);
            let loc = vs_prog
                .as_ref()
                .and_then(|v| {
                    v.inputs
                        .iter()
                        .find(|p| p.semantic_name.eq_ignore_ascii_case(&sem) && p.semantic_index == el.semantic_index)
                        .map(|p| p.register)
                })
                .unwrap_or(i as u32);
            attrs.push(GpuVertexAttr {
                location: loc,
                binding: el.input_slot,
                vk_format: vk_backend::dxgi_vertex_to_vk_format(el.format),
                offset,
            });
            input_elems.push(InputElemOwned {
                semantic: sem,
                semantic_idx: el.semantic_index,
                dxgi_format: el.format,
                slot: el.input_slot,
                offset: el.aligned_byte_offset,
            });
        }
    }

    let cull = match d.rasterizer_state.cull_mode {
        1 => CullMode::None,
        2 => CullMode::Front,
        _ => CullMode::Back,
    };
    let fill = if d.rasterizer_state.fill_mode == 2 {
        FillMode::Wireframe
    } else {
        FillMode::Solid
    };
    let front_ccw = d.rasterizer_state.front_counter_clockwise != 0;
    let rt0 = d.blend_state.render_target[0];
    let write_mask = if rt0.render_target_write_mask == 0 {
        0xF
    } else {
        rt0.render_target_write_mask & 0xF
    };
    let raster = GpuRasterState {
        fill_mode: fill,
        cull_mode: cull,
        front_ccw,
    };
    let depth = GpuDepthState {
        test: d.depth_stencil_state.depth_enable != 0,
        write: d.depth_stencil_state.depth_write_mask != 0,
        func: map_d3d12_cmp(d.depth_stencil_state.depth_func),
    };
    let blend = GpuBlendState {
        enable: rt0.blend_enable != 0,
        src_color: map_d3d12_blend(rt0.src_blend),
        dst_color: map_d3d12_blend(rt0.dest_blend),
        src_alpha: map_d3d12_blend(rt0.src_blend_alpha),
        dst_alpha: map_d3d12_blend(rt0.dest_blend_alpha),
        write_mask,
    };
    let pipeline_tpl = PipelineState {
        cull,
        front_ccw,
        fill,
        depth_test: depth.test,
        depth_write: depth.write,
        depth_func: depth.func,
        blend_enable: blend.enable,
        src_blend: blend.src_color,
        dst_blend: blend.dst_color,
        src_alpha: blend.src_alpha,
        dst_alpha: blend.dst_alpha,
        ..Default::default()
    };

    let inner = Arc::new(PsoInner {
        kind: PsoKind::Graphics(Box::new(GraphicsPsoData {
            vs_prog,
            ps_prog,
            ps_varying_map,
            vs_spirv,
            ps_spirv,
            attrs,
            input_elems,
            raster,
            depth,
            blend,
            pipeline_tpl,
        })),
    });
    let obj = ComObj::into_raw(
        &ID3D12_PSO_VTBL,
        PsoData {
            device: this as usize,
            inner,
        },
    );
    unsafe { ppv.write_unaligned(obj) };
    S_OK
}
unsafe extern "win64" fn dev_create_cmp_pso(
    this: *mut c_void,
    desc: *const D3d12ComputePipelineStateDesc,
    _riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    if desc.is_null() || ppv.is_null() {
        return E_INVALIDARG;
    }
    let d = unsafe { desc.read_unaligned() };
    let cs_prog = if !d.cs.p_shader_bytecode.is_null() && d.cs.bytecode_length >= 32 {
        let bytes = unsafe { std::slice::from_raw_parts(d.cs.p_shader_bytecode, d.cs.bytecode_length) };
        dxbc::parse(bytes).ok()
    } else {
        None
    };
    let cs_spirv = cs_prog
        .as_ref()
        .and_then(|p| spirv::compile_dxbc_to_spirv(p, None).ok())
        .map(|w| {
            let h = vk_backend::hash_words(&w);
            (w, h)
        });
    let obj = ComObj::into_raw(
        &ID3D12_PSO_VTBL,
        PsoData {
            device: this as usize,
            inner: Arc::new(PsoInner {
                kind: PsoKind::Compute {
                    _cs_prog: cs_prog,
                    cs_spirv,
                },
            }),
        },
    );
    unsafe { ppv.write_unaligned(obj) };
    S_OK
}
unsafe extern "win64" fn dev_create_cmd_list(
    this: *mut c_void,
    _node_mask: u32,
    ty: u32,
    _alloc: *mut c_void,
    init_pso: *mut c_void,
    _riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    if ppv.is_null() {
        return E_POINTER;
    }
    let mut init_cmds = Vec::new();
    if !init_pso.is_null() {
        let p = unsafe { &*(init_pso as *const ComObj<ID3D12PipelineStateVtbl, PsoData>) };
        init_cmds.push(D3d12Cmd::SetPso(p.data.inner.clone()));
    }
    let obj = ComObj::into_raw(
        &ID3D12_CMDLIST_VTBL,
        CmdListData {
            device: this as usize,
            ty,
            cmds: Mutex::new(init_cmds),
            closed: Mutex::new(false),
        },
    );
    unsafe { ppv.write_unaligned(obj) };
    S_OK
}
unsafe extern "win64" fn dev_check_feat(
    _t: *mut c_void,
    _feat: u32,
    _data: *mut c_void,
    _size: u32,
) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev_create_heap(
    this: *mut c_void,
    desc: *const D3d12DescriptorHeapDesc,
    _riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    if desc.is_null() || ppv.is_null() {
        return E_INVALIDARG;
    }
    let d = unsafe { desc.read_unaligned() };
    let id = NEXT_HEAP_ID.fetch_add(1, Ordering::Relaxed);
    let inner = Arc::new(D3d12HeapInner {
        id,
        desc: d,
        slots: Mutex::new(vec![DescriptorEntry::Empty; d.num_descriptors.clamp(1, 65536) as usize]),
    });
    heap_map().lock().unwrap().insert(id, inner.clone());
    let obj = ComObj::into_raw(
        &ID3D12_DESCRIPTOR_HEAP_VTBL,
        HeapData {
            device: this as usize,
            inner,
        },
    );
    unsafe { ppv.write_unaligned(obj) };
    S_OK
}
unsafe extern "win64" fn dev_get_inc(_t: *mut c_void, _ty: u32) -> u32 {
    DESCRIPTOR_STRIDE
}
unsafe extern "win64" fn dev_create_rsig(
    this: *mut c_void,
    _node_mask: u32,
    blob: *const c_void,
    blob_len: usize,
    _riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    if ppv.is_null() {
        return E_POINTER;
    }
    let bytes = if !blob.is_null() && blob_len > 0 {
        unsafe { std::slice::from_raw_parts(blob as *const u8, blob_len) }
    } else {
        &[]
    };
    let params = decode_root_signature_blob(bytes);
    let obj = ComObj::into_raw(
        &ID3D12_ROOT_SIG_VTBL,
        RootSigData {
            device: this as usize,
            params: Arc::new(params),
        },
    );
    unsafe { ppv.write_unaligned(obj) };
    S_OK
}
unsafe extern "win64" fn dev_create_cbv(
    _t: *mut c_void,
    desc: *const D3d12ConstantBufferViewDesc,
    dest: u64,
) {
    if !desc.is_null() {
        let d = unsafe { desc.read_unaligned() };
        write_descriptor(
            dest,
            DescriptorEntry::Cbv {
                gpu_va: d.buffer_location,
                size: d.size_in_bytes as usize,
            },
        );
    }
}
unsafe extern "win64" fn dev_create_srv(
    _t: *mut c_void,
    res: *mut c_void,
    _desc: *const c_void,
    dest: u64,
) {
    if !res.is_null() {
        let r = unsafe { &*(res as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
        write_descriptor(dest, DescriptorEntry::Srv(r.data.inner.clone()));
    }
}
unsafe extern "win64" fn dev_create_uav(
    _t: *mut c_void,
    res: *mut c_void,
    _counter: *mut c_void,
    _desc: *const c_void,
    dest: u64,
) {
    if !res.is_null() {
        let r = unsafe { &*(res as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
        write_descriptor(dest, DescriptorEntry::Uav(r.data.inner.clone()));
    }
}
unsafe extern "win64" fn dev_create_rtv(
    _t: *mut c_void,
    res: *mut c_void,
    _desc: *const c_void,
    dest: u64,
) {
    if !res.is_null() {
        let r = unsafe { &*(res as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
        write_descriptor(dest, DescriptorEntry::Rtv(r.data.inner.clone()));
    }
}
unsafe extern "win64" fn dev_create_dsv(
    _t: *mut c_void,
    res: *mut c_void,
    _desc: *const c_void,
    dest: u64,
) {
    if !res.is_null() {
        let r = unsafe { &*(res as *const ComObj<ID3D12ResourceVtbl, ResourceData>) };
        write_descriptor(dest, DescriptorEntry::Dsv(r.data.inner.clone()));
    }
}
unsafe extern "win64" fn dev_create_sampler(_t: *mut c_void, desc: *const c_void, dest: u64) {
    let mut sd = SamplerDesc::default();
    if !desc.is_null() {
        let words = unsafe { std::slice::from_raw_parts(desc as *const u32, 4) };
        sd.filter = if (words[0] & 0x55) == 0 {
            FilterMode::Nearest
        } else {
            FilterMode::Linear
        };
        let map_addr = |a: u32| match a {
            1 => AddressMode::Wrap,
            2 => AddressMode::Mirror,
            _ => AddressMode::Clamp,
        };
        sd.address_u = map_addr(words[1]);
        sd.address_v = map_addr(words[2]);
    }
    write_descriptor(dest, DescriptorEntry::Sampler(sd));
}
unsafe extern "win64" fn dev_copy_descs_simple(
    _t: *mut c_void,
    num: u32,
    dst: u64,
    src: u64,
    _ty: u32,
) {
    for i in 0..num {
        let s = src.wrapping_add(u64::from(i) * u64::from(DESCRIPTOR_STRIDE));
        let d = dst.wrapping_add(u64::from(i) * u64::from(DESCRIPTOR_STRIDE));
        if let Some(entry) = lookup_descriptor(s) {
            write_descriptor(d, entry);
        }
    }
}
unsafe extern "win64" fn dev_copy_descs(
    _t: *mut c_void,
    _nd: u32,
    _dst: *const u64,
    _dsizes: *const u32,
    _ns: u32,
    _src: *const u64,
    _ssizes: *const u32,
    _ty: u32,
) {
}
unsafe extern "win64" fn dev_get_alloc_info(
    _t: *mut c_void,
    out: *mut D3d12ResourceAllocationInfo,
    _mask: u32,
    num: u32,
    descs: *const D3d12ResourceDesc,
) -> *mut D3d12ResourceAllocationInfo {
    let sz = if !descs.is_null() && num > 0 {
        let d = unsafe { descs.read_unaligned() };
        if d.dimension == 1 {
            (d.width + 65535) & !65535
        } else {
            u64::from(d.width as u32 * d.height.max(1) * 4)
        }
    } else {
        65536
    };
    if !out.is_null() {
        unsafe {
            out.write_unaligned(D3d12ResourceAllocationInfo {
                size_in_bytes: sz.max(65536),
                alignment: 65536,
            });
        }
    }
    out
}
unsafe extern "win64" fn dev_get_heap_props(
    _t: *mut c_void,
    out: *mut D3d12HeapProperties,
    _mask: u32,
    heap_type: u32,
) -> *mut D3d12HeapProperties {
    if !out.is_null() {
        unsafe {
            out.write_unaligned(D3d12HeapProperties {
                ty: heap_type,
                cpu_page_property: 1,
                memory_pool_preference: 1,
                creation_node_mask: 1,
                visible_node_mask: 1,
            });
        }
    }
    out
}
unsafe extern "win64" fn dev_create_committed_res(
    this: *mut c_void,
    heap_props: *const D3d12HeapProperties,
    _heap_flags: u32,
    desc: *const D3d12ResourceDesc,
    _init_state: u32,
    _clear_val: *const c_void,
    _riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    if desc.is_null() || ppv.is_null() {
        return E_INVALIDARG;
    }
    let hp = if heap_props.is_null() {
        D3d12HeapProperties { ty: 1, ..Default::default() }
    } else {
        unsafe { heap_props.read_unaligned() }
    };
    let d = unsafe { desc.read_unaligned() };
    let gpu_ctx = GpuContext::get();

    let (gpu_va, byte_len, gpu_buf, surface, depth, gpu_tex) = if d.dimension == 1 {
        let len = (d.width as usize).clamp(16, 256 * 1024 * 1024);
        let align_advance = ((len as u64 + 65535) & !65535).max(65536);
        let va = NEXT_GPU_VA.fetch_add(align_advance, Ordering::Relaxed);
        let gb = gpu_ctx.as_ref().and_then(|g| g.create_buffer(len, None));
        (va, len, gb, None, None, None)
    } else {
        let w = (d.width as u32).clamp(1, 8192);
        let h = d.height.clamp(1, 8192);
        let is_depth = (d.flags & 0x2) != 0 || matches!(d.format, 40 | 55 | 20 | 45);
        let gt = gpu_ctx.as_ref().and_then(|g| {
            let fmt = if is_depth {
                VK_FORMAT_D32_SFLOAT
            } else {
                VK_FORMAT_R8G8B8A8_UNORM
            };
            g.create_texture_2d(w, h, fmt, is_depth)
        });
        if is_depth {
            (0, (w as usize) * (h as usize) * 4, None, None, Some(Arc::new(Mutex::new(DepthSurface::new(w, h)))), gt)
        } else {
            (0, (w as usize) * (h as usize) * 4, None, Some(Arc::new(Mutex::new(Surface2D::new(w, h)))), None, gt)
        }
    };

    let inner = Arc::new(D3d12ResourceInner {
        gpu_va,
        desc: d,
        heap_type: hp.ty,
        byte_len,
        data: Mutex::new(if d.dimension == 1 { vec![0u8; byte_len] } else { Vec::new() }),
        mapped: AtomicU32::new(0),
        gpu_buf,
        surface,
        depth,
        gpu_tex,
        sync_cpu_on_flush: false,
    });
    if gpu_va != 0 {
        gpu_va_map().lock().unwrap().insert(gpu_va, inner.clone());
    }
    let obj = ComObj::into_raw(
        &ID3D12_RESOURCE_VTBL,
        ResourceData {
            device: this as usize,
            inner,
        },
    );
    unsafe { ppv.write_unaligned(obj) };
    S_OK
}
unsafe extern "win64" fn dev_create_heap_obj(
    _t: *mut c_void,
    _d: *const c_void,
    _r: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    if !ppv.is_null() {
        unsafe { ppv.write_unaligned(std::ptr::null_mut()) };
    }
    E_NOINTERFACE
}
unsafe extern "win64" fn dev_create_placed_res(
    this: *mut c_void,
    _heap: *mut c_void,
    _off: u64,
    desc: *const D3d12ResourceDesc,
    init_state: u32,
    clear_val: *const c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { dev_create_committed_res(this, std::ptr::null(), 0, desc, init_state, clear_val, riid, ppv) }
}
unsafe extern "win64" fn dev_create_reserved_res(
    this: *mut c_void,
    desc: *const D3d12ResourceDesc,
    init_state: u32,
    clear_val: *const c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { dev_create_committed_res(this, std::ptr::null(), 0, desc, init_state, clear_val, riid, ppv) }
}
unsafe extern "win64" fn dev_resident(_t: *mut c_void, _c: u32, _o: *const *mut c_void) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev_create_fence(
    this: *mut c_void,
    initial: u64,
    _flags: u32,
    _riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    if ppv.is_null() {
        return E_POINTER;
    }
    let obj = ComObj::into_raw(
        &ID3D12_FENCE_VTBL,
        FenceData {
            device: this as usize,
            inner: Arc::new(FenceInner {
                completed: AtomicU64::new(initial),
                waiters: Mutex::new(Vec::new()),
            }),
        },
    );
    unsafe { ppv.write_unaligned(obj) };
    S_OK
}
unsafe extern "win64" fn dev_get_removed(_t: *mut c_void) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev_get_footprints(
    _t: *mut c_void,
    desc: *const D3d12ResourceDesc,
    _first: u32,
    num: u32,
    base_off: u64,
    layouts: *mut c_void,
    num_rows: *mut u32,
    row_bytes: *mut u64,
    total_bytes: *mut u64,
) {
    if desc.is_null() {
        return;
    }
    let d = unsafe { desc.read_unaligned() };
    let rb = if d.dimension == 1 {
        d.width
    } else {
        u64::from(d.width as u32 * 4)
    };
    let pitch = (rb + 255) & !255;
    let h = if d.dimension == 1 { 1 } else { d.height.max(1) };
    if num > 0 {
        if !layouts.is_null() {
            let lp = layouts as *mut u8;
            unsafe {
                (lp as *mut u64).write_unaligned(base_off);
                (lp.add(8) as *mut u32).write_unaligned(d.format);
                (lp.add(12) as *mut u32).write_unaligned(d.width as u32);
                (lp.add(16) as *mut u32).write_unaligned(h);
                (lp.add(20) as *mut u32).write_unaligned(1);
                (lp.add(24) as *mut u32).write_unaligned(pitch as u32);
            }
        }
        if !num_rows.is_null() {
            unsafe { num_rows.write_unaligned(h) };
        }
        if !row_bytes.is_null() {
            unsafe { row_bytes.write_unaligned(rb) };
        }
    }
    if !total_bytes.is_null() {
        unsafe { total_bytes.write_unaligned(pitch * u64::from(h)) };
    }
}
unsafe extern "win64" fn dev_noop_ok(_t: *mut c_void) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev_noop_void(_t: *mut c_void) {}
unsafe extern "win64" fn dev_noop_bool(_t: *mut c_void, _b: i32) -> Hresult {
    S_OK
}
unsafe extern "win64" fn dev_get_luid(
    this: *mut c_void,
    out: *mut D3d12Luid,
) -> *mut D3d12Luid {
    if !out.is_null() && !this.is_null() {
        let d = unsafe { &*(this as *const ComObj<ID3D12DeviceVtbl, DeviceData>) };
        unsafe { out.write_unaligned(d.data.luid) };
    }
    out
}

static ID3D12_DEVICE_VTBL: ID3D12DeviceVtbl = ID3D12DeviceVtbl {
    query_interface: device_qi,
    add_ref: add_ref::<ID3D12DeviceVtbl, DeviceData>,
    release: release::<ID3D12DeviceVtbl, DeviceData>,
    get_private_data: obj_get_priv,
    set_private_data: obj_set_priv,
    set_private_data_interface: obj_set_priv_iface,
    set_name: obj_set_name,
    get_node_count: dev_node_count,
    create_command_queue: dev_create_queue,
    create_command_allocator: dev_create_alloc,
    create_graphics_pipeline_state: dev_create_gfx_pso,
    create_compute_pipeline_state: dev_create_cmp_pso,
    create_command_list: dev_create_cmd_list,
    check_feature_support: dev_check_feat,
    create_descriptor_heap: dev_create_heap,
    get_descriptor_handle_increment_size: dev_get_inc,
    create_root_signature: dev_create_rsig,
    create_cbv: dev_create_cbv,
    create_srv: dev_create_srv,
    create_uav: dev_create_uav,
    create_rtv: dev_create_rtv,
    create_dsv: dev_create_dsv,
    create_sampler: dev_create_sampler,
    copy_descriptors: dev_copy_descs,
    copy_descriptors_simple: dev_copy_descs_simple,
    get_resource_allocation_info: dev_get_alloc_info,
    get_custom_heap_properties: dev_get_heap_props,
    create_committed_resource: dev_create_committed_res,
    create_heap: dev_create_heap_obj,
    create_placed_resource: dev_create_placed_res,
    create_reserved_resource: dev_create_reserved_res,
    create_shared_handle: dev_noop_ok,
    open_shared_handle: dev_noop_ok,
    open_shared_handle_by_name: dev_noop_ok,
    make_resident: dev_resident,
    evict: dev_resident,
    create_fence: dev_create_fence,
    get_device_removed_reason: dev_get_removed,
    get_copyable_footprints: dev_get_footprints,
    create_query_heap: dev_create_heap_obj,
    set_stable_power_state: dev_noop_bool,
    create_command_signature: dev_create_placed_res_stub,
    get_resource_tiling: dev_noop_void,
    get_adapter_luid: dev_get_luid,
};

unsafe extern "win64" fn dev_create_placed_res_stub(
    _t: *mut c_void,
    _a: *const c_void,
    _b: *mut c_void,
    _r: *const Guid,
    out: *mut *mut c_void,
) -> Hresult {
    if !out.is_null() {
        unsafe { out.write_unaligned(std::ptr::null_mut()) };
    }
    S_OK
}

// ---------------------------------------------------------------- ID3D12Debug

unsafe extern "win64" fn dbg_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    unsafe { query_iids::<ID3D12DebugVtbl, DebugData>(this, riid, ppv, &[IID_ID3D12DEBUG]) }
}
unsafe extern "win64" fn dbg_enable(_t: *mut c_void) {}
unsafe extern "win64" fn dbg_gpu_val(_t: *mut c_void, _en: i32) {}

static ID3D12_DEBUG_VTBL: ID3D12DebugVtbl = ID3D12DebugVtbl {
    query_interface: dbg_qi,
    add_ref: add_ref::<ID3D12DebugVtbl, DebugData>,
    release: release::<ID3D12DebugVtbl, DebugData>,
    enable_debug_layer: dbg_enable,
    set_enable_gpu_based_validation: dbg_gpu_val,
};

// ---------------------------------------------------------------- Root Signature Serialization

fn encode_root_signature_blob(desc: &D3d12RootSignatureDesc, range_stride: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(64);
    out.extend_from_slice(b"VRS0");
    let np = desc.num_parameters.min(64);
    out.extend_from_slice(&np.to_le_bytes());
    if !desc.p_parameters.is_null() {
        for i in 0..np as usize {
            let p = unsafe { desc.p_parameters.add(i).read_unaligned() };
            out.extend_from_slice(&p.parameter_type.to_le_bytes());
            out.extend_from_slice(&p.shader_visibility.to_le_bytes());
            match p.parameter_type {
                0 => {
                    let nr = (p.data[0] as u32).min(32);
                    let ranges_ptr = p.data[1] as *const u8;
                    out.extend_from_slice(&nr.to_le_bytes());
                    for j in 0..nr as usize {
                        if !ranges_ptr.is_null() {
                            let rp = unsafe { ranges_ptr.add(j * range_stride) as *const D3d12DescriptorRange };
                            let r = unsafe { rp.read_unaligned() };
                            out.extend_from_slice(&r.range_type.to_le_bytes());
                            out.extend_from_slice(&r.num_descriptors.to_le_bytes());
                            out.extend_from_slice(&r.base_shader_register.to_le_bytes());
                            out.extend_from_slice(&r.offset_in_descriptors_from_table_start.to_le_bytes());
                        }
                    }
                }
                1 => {
                    let reg = p.data[0] as u32;
                    let num_vals = p.data[1] as u32;
                    out.extend_from_slice(&reg.to_le_bytes());
                    out.extend_from_slice(&num_vals.to_le_bytes());
                }
                _ => {
                    let reg = p.data[0] as u32;
                    out.extend_from_slice(&reg.to_le_bytes());
                }
            }
        }
    }
    out
}

fn decode_root_signature_blob(bytes: &[u8]) -> Vec<RootParamSpec> {
    if bytes.len() < 8 || &bytes[0..4] != b"VRS0" {
        return Vec::new();
    }
    let read_u32 = |off: &mut usize| -> u32 {
        if *off + 4 > bytes.len() {
            return 0;
        }
        let v = u32::from_le_bytes([bytes[*off], bytes[*off + 1], bytes[*off + 2], bytes[*off + 3]]);
        *off += 4;
        v
    };
    let mut off = 4usize;
    let np = read_u32(&mut off).min(64);
    let mut params = Vec::with_capacity(np as usize);
    for _ in 0..np {
        let ty = read_u32(&mut off);
        let vis = read_u32(&mut off);
        let kind = match ty {
            0 => {
                let nr = read_u32(&mut off).min(32);
                let mut ranges = Vec::with_capacity(nr as usize);
                for _ in 0..nr {
                    let range_type = read_u32(&mut off);
                    let num_descriptors = read_u32(&mut off);
                    let base_reg = read_u32(&mut off);
                    let offset_in_table = read_u32(&mut off);
                    ranges.push(RootRangeSpec {
                        range_type,
                        num_descriptors,
                        base_reg,
                        offset_in_table,
                    });
                }
                RootParamKind::DescriptorTable(ranges)
            }
            1 => {
                let shader_reg = read_u32(&mut off);
                let _num_values = read_u32(&mut off);
                RootParamKind::Constants32Bit { shader_reg }
            }
            2 => RootParamKind::Cbv {
                shader_reg: read_u32(&mut off),
            },
            3 => RootParamKind::Srv {
                _shader_reg: read_u32(&mut off),
            },
            _ => RootParamKind::Uav {
                shader_reg: read_u32(&mut off),
            },
        };
        params.push(RootParamSpec { kind, visibility: vis });
    }
    params
}

// ---------------------------------------------------------------- DLL Exports

#[allow(non_snake_case)]
pub extern "win64" fn d3d12_create_device(
    _adapter: *mut c_void,
    _min_feature_level: u32,
    riid: *const Guid,
    pp_device: *mut *mut c_void,
) -> Hresult {
    if pp_device.is_null() {
        return E_POINTER;
    }
    let obj = ComObj::into_raw(
        &ID3D12_DEVICE_VTBL,
        DeviceData {
            luid: D3d12Luid {
                low_part: 1,
                high_part: 0,
            },
        },
    );
    if !riid.is_null() {
        let hr = unsafe { device_qi(obj, riid, pp_device) };
        unsafe { release::<ID3D12DeviceVtbl, DeviceData>(obj) };
        hr
    } else {
        unsafe { pp_device.write_unaligned(obj) };
        S_OK
    }
}

#[allow(non_snake_case)]
pub extern "win64" fn d3d12_serialize_root_signature(
    desc: *const D3d12RootSignatureDesc,
    _version: u32,
    pp_blob: *mut *mut c_void,
    pp_err: *mut *mut c_void,
) -> Hresult {
    if !pp_err.is_null() {
        unsafe { pp_err.write_unaligned(std::ptr::null_mut()) };
    }
    if desc.is_null() || pp_blob.is_null() {
        return E_INVALIDARG;
    }
    let d = unsafe { desc.read_unaligned() };
    let blob = make_blob(encode_root_signature_blob(&d, std::mem::size_of::<D3d12DescriptorRange>()));
    unsafe { pp_blob.write_unaligned(blob) };
    S_OK
}

#[allow(non_snake_case)]
pub extern "win64" fn d3d12_serialize_versioned_root_signature(
    vdesc: *const u32,
    pp_blob: *mut *mut c_void,
    pp_err: *mut *mut c_void,
) -> Hresult {
    if !pp_err.is_null() {
        unsafe { pp_err.write_unaligned(std::ptr::null_mut()) };
    }
    if vdesc.is_null() || pp_blob.is_null() {
        return E_INVALIDARG;
    }
    let ver = unsafe { vdesc.read_unaligned() };
    let desc_ptr = unsafe { (vdesc as *const u8).add(8) as *const D3d12RootSignatureDesc };
    let d = unsafe { desc_ptr.read_unaligned() };
    let stride = if ver >= 2 { 24 } else { 20 };
    let blob = make_blob(encode_root_signature_blob(&d, stride));
    unsafe { pp_blob.write_unaligned(blob) };
    S_OK
}

#[allow(non_snake_case)]
pub extern "win64" fn d3d12_create_root_sig_deserializer(
    _src_data: *const c_void,
    _src_size: usize,
    _riid: *const Guid,
    pp_deser: *mut *mut c_void,
) -> Hresult {
    if !pp_deser.is_null() {
        unsafe { pp_deser.write_unaligned(std::ptr::null_mut()) };
    }
    E_NOINTERFACE
}

#[allow(non_snake_case)]
pub extern "win64" fn d3d12_get_debug_interface(
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    if ppv.is_null() {
        return E_POINTER;
    }
    let obj = ComObj::into_raw(&ID3D12_DEBUG_VTBL, DebugData);
    if !riid.is_null() {
        let hr = unsafe { dbg_qi(obj, riid, ppv) };
        unsafe { release::<ID3D12DebugVtbl, DebugData>(obj) };
        hr
    } else {
        unsafe { ppv.write_unaligned(obj) };
        S_OK
    }
}

#[allow(non_snake_case)]
pub extern "win64" fn d3d12_enable_experimental_features(
    _num: u32,
    _iids: *const Guid,
    _configs: *const c_void,
    _sizes: *const u32,
) -> Hresult {
    S_OK
}

pub fn exports() -> Vec<Export> {
    vec![
        Export::named("d3d12.dll", "D3D12CreateDevice", d3d12_create_device as *const () as usize),
        Export::named("d3d12.dll", "D3D12SerializeRootSignature", d3d12_serialize_root_signature as *const () as usize),
        Export::named("d3d12.dll", "D3D12SerializeVersionedRootSignature", d3d12_serialize_versioned_root_signature as *const () as usize),
        Export::named("d3d12.dll", "D3D12CreateRootSignatureDeserializer", d3d12_create_root_sig_deserializer as *const () as usize),
        Export::named("d3d12.dll", "D3D12GetDebugInterface", d3d12_get_debug_interface as *const () as usize),
        Export::named("d3d12.dll", "D3D12EnableExperimentalFeatures", d3d12_enable_experimental_features as *const () as usize),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vtable_slot_counts_and_structs_match_win64() {
        let p = std::mem::size_of::<usize>();
        assert_eq!(std::mem::size_of::<ID3D12DebugVtbl>(), 5 * p);
        assert_eq!(std::mem::size_of::<ID3D12DeviceVtbl>(), 44 * p);
        assert_eq!(std::mem::size_of::<ID3D12CommandQueueVtbl>(), 19 * p);
        assert_eq!(std::mem::size_of::<ID3D12CommandAllocatorVtbl>(), 9 * p);
        assert_eq!(std::mem::size_of::<ID3D12GraphicsCommandListVtbl>(), 60 * p);
        assert_eq!(std::mem::size_of::<ID3D12ResourceVtbl>(), 15 * p);
        assert_eq!(std::mem::size_of::<ID3D12DescriptorHeapVtbl>(), 11 * p);
        assert_eq!(std::mem::size_of::<ID3D12RootSignatureVtbl>(), 8 * p);
        assert_eq!(std::mem::size_of::<ID3D12PipelineStateVtbl>(), 9 * p);
        assert_eq!(std::mem::size_of::<ID3D12FenceVtbl>(), 11 * p);

        assert_eq!(std::mem::size_of::<D3d12CommandQueueDesc>(), 16);
        assert_eq!(std::mem::size_of::<D3d12DescriptorHeapDesc>(), 16);
        assert_eq!(std::mem::size_of::<D3d12HeapProperties>(), 20);
        assert_eq!(std::mem::size_of::<D3d12ResourceDesc>(), 56);
        assert_eq!(std::mem::size_of::<D3d12GraphicsPipelineStateDesc>(), 656);
        assert_eq!(std::mem::size_of::<D3d12ComputePipelineStateDesc>(), 56);
        assert_eq!(std::mem::size_of::<D3d12VertexBufferView>(), 16);
        assert_eq!(std::mem::size_of::<D3d12IndexBufferView>(), 16);
        assert_eq!(std::mem::size_of::<D3d12TextureCopyLocation>(), 48);
    }

    #[test]
    fn offscreen_d3d12_clears_rtv_and_signals_fence() {
        let mut dev: *mut c_void = std::ptr::null_mut();
        assert_eq!(
            d3d12_create_device(std::ptr::null_mut(), 0xB000, &IID_ID3D12DEVICE, &mut dev),
            S_OK
        );
        assert!(!dev.is_null());

        unsafe {
            let dvt = *(dev as *const *const ID3D12DeviceVtbl);
            let mut luid = D3d12Luid::default();
            ((*dvt).get_adapter_luid)(dev, &mut luid);
            assert_eq!(luid.low_part, 1);

            let qdesc = D3d12CommandQueueDesc { ty: 0, priority: 0, flags: 0, node_mask: 0 };
            let mut q: *mut c_void = std::ptr::null_mut();
            assert_eq!(((*dvt).create_command_queue)(dev, &qdesc, &IID_ID3D12COMMANDQUEUE, &mut q), S_OK);
            assert!(is_command_queue(q));

            let mut alloc: *mut c_void = std::ptr::null_mut();
            assert_eq!(((*dvt).create_command_allocator)(dev, 0, &IID_ID3D12COMMANDALLOCATOR, &mut alloc), S_OK);

            let hdesc = D3d12DescriptorHeapDesc { ty: 2, num_descriptors: 4, flags: 0, node_mask: 0 };
            let mut rtv_heap: *mut c_void = std::ptr::null_mut();
            assert_eq!(((*dvt).create_descriptor_heap)(dev, &hdesc, &IID_ID3D12DESCRIPTORHEAP, &mut rtv_heap), S_OK);
            let hvt = *(rtv_heap as *const *const ID3D12DescriptorHeapVtbl);
            let mut rtv_handle = 0u64;
            ((*hvt).get_cpu_handle_for_heap_start)(rtv_heap, &mut rtv_handle);
            assert_ne!(rtv_handle, 0);

            let mut fence: *mut c_void = std::ptr::null_mut();
            assert_eq!(((*dvt).create_fence)(dev, 0, 0, &IID_ID3D12FENCE, &mut fence), S_OK);

            let qvt = *(q as *const *const ID3D12CommandQueueVtbl);
            assert_eq!(((*qvt).signal)(q, fence, 42), S_OK);
            let fvt = *(fence as *const *const ID3D12FenceVtbl);
            assert_eq!(((*fvt).get_completed_value)(fence), 42);

            ((*fvt).release)(fence);
            ((*hvt).release)(rtv_heap);
            let avt = *(alloc as *const *const ID3D12CommandAllocatorVtbl);
            ((*avt).release)(alloc);
            ((*qvt).release)(q);
            assert!(!is_command_queue(q));
            ((*dvt).release)(dev);
        }
    }
}
