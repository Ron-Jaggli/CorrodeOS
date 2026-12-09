//! Unified pure-Rust Vulkan 1.1 GPU execution backend shared by Direct3D 9,
//! Direct3D 11, and Direct3D 12, with automatic fallback to CPU software
//! rendering when `--software` / `VERDIGRIS_GPU=0` is set or no Vulkan GPU ICD
//! is available.

use std::collections::HashMap;
use std::ffi::{c_char, c_void, CString};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::display;
use crate::gfx::raster::{AddressMode, BlendFactor, CmpFunc, CullMode, FillMode, FilterMode, SamplerDesc, Topology};
use crate::sys::SharedLib;
use crate::user;

static FORCE_SOFTWARE: AtomicBool = AtomicBool::new(false);
static NEXT_GPU_ID: AtomicU64 = AtomicU64::new(1);

pub fn set_force_software(sw: bool) {
    FORCE_SOFTWARE.store(sw, Ordering::Relaxed);
}

pub fn is_software_forced() -> bool {
    FORCE_SOFTWARE.load(Ordering::Relaxed)
        || std::env::var_os("VERDIGRIS_GPU").is_some_and(|v| v == "0")
}

// ---------------------------------------------------------------- Vulkan 1.1 C ABI Types

const VK_SUCCESS: i32 = 0;
const VK_SUBOPTIMAL_KHR: i32 = 1000001003;
const VK_ERROR_OUT_OF_DATE_KHR: i32 = -1000001004;

pub const VK_FORMAT_R8G8B8A8_UNORM: u32 = 37;
pub const VK_FORMAT_B8G8R8A8_UNORM: u32 = 44;
pub const VK_FORMAT_R32_SFLOAT: u32 = 100;
pub const VK_FORMAT_R32G32_SFLOAT: u32 = 103;
pub const VK_FORMAT_R32G32B32_SFLOAT: u32 = 106;
pub const VK_FORMAT_R32G32B32A32_SFLOAT: u32 = 109;
pub const VK_FORMAT_D32_SFLOAT: u32 = 126;

const VK_IMAGE_LAYOUT_UNDEFINED: u32 = 0;
const VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL: u32 = 2;
const VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL: u32 = 3;
const VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL: u32 = 5;
const VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL: u32 = 6;
const VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL: u32 = 7;
const VK_IMAGE_LAYOUT_PRESENT_SRC_KHR: u32 = 1000001002;

const VK_BUFFER_USAGE_TRANSFER_SRC_BIT: u32 = 0x1;
const VK_BUFFER_USAGE_TRANSFER_DST_BIT: u32 = 0x2;
const VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT: u32 = 0x10;
const VK_BUFFER_USAGE_STORAGE_BUFFER_BIT: u32 = 0x20;
const VK_BUFFER_USAGE_INDEX_BUFFER_BIT: u32 = 0x40;
const VK_BUFFER_USAGE_VERTEX_BUFFER_BIT: u32 = 0x80;

const VK_IMAGE_USAGE_TRANSFER_SRC_BIT: u32 = 0x1;
const VK_IMAGE_USAGE_TRANSFER_DST_BIT: u32 = 0x2;
const VK_IMAGE_USAGE_SAMPLED_BIT: u32 = 0x4;
const VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT: u32 = 0x10;
const VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT: u32 = 0x20;

const VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT: u32 = 0x1;
const VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT: u32 = 0x2;
const VK_MEMORY_PROPERTY_HOST_COHERENT_BIT: u32 = 0x4;

const VK_DESCRIPTOR_TYPE_SAMPLER: u32 = 0;
const VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE: u32 = 2;
const VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER: u32 = 6;
const VK_DESCRIPTOR_TYPE_STORAGE_BUFFER: u32 = 7;

const VK_SHADER_STAGE_VERTEX_BIT: u32 = 0x1;
const VK_SHADER_STAGE_FRAGMENT_BIT: u32 = 0x10;
const VK_SHADER_STAGE_COMPUTE_BIT: u32 = 0x20;
const VK_SHADER_STAGE_ALL_GRAPHICS: u32 = 0x1F;

const FRAMES_IN_FLIGHT: usize = 2;
const RING_SIZE: usize = 32 * 1024 * 1024; // 32 MiB coherent staging/UBO/dynamic VB ring
const RING_HALF_SIZE: usize = RING_SIZE / FRAMES_IN_FLIGHT;

#[repr(C)]
struct VkApplicationInfo {
    s_type: u32,
    p_next: *const c_void,
    p_app_name: *const c_char,
    app_ver: u32,
    p_eng_name: *const c_char,
    eng_ver: u32,
    api_ver: u32,
}

#[repr(C)]
struct VkInstanceCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    p_app_info: *const VkApplicationInfo,
    layer_count: u32,
    layers: *const *const c_char,
    ext_count: u32,
    exts: *const *const c_char,
}

#[repr(C)]
struct VkDeviceQueueCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    queue_family_index: u32,
    queue_count: u32,
    p_queue_priorities: *const f32,
}

#[repr(C)]
struct VkDeviceCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    queue_create_info_count: u32,
    p_queue_create_infos: *const VkDeviceQueueCreateInfo,
    layer_count: u32,
    layers: *const *const c_char,
    ext_count: u32,
    exts: *const *const c_char,
    p_enabled_features: *const u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct VkMemoryRequirements {
    size: u64,
    alignment: u64,
    memory_type_bits: u32,
}

#[repr(C)]
struct VkBufferCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    size: u64,
    usage: u32,
    sharing_mode: u32,
    qfi_count: u32,
    p_qfis: *const u32,
}

#[repr(C)]
struct VkMemoryAllocateInfo {
    s_type: u32,
    p_next: *const c_void,
    allocation_size: u64,
    memory_type_index: u32,
}

#[repr(C)]
struct VkExtent3D {
    width: u32,
    height: u32,
    depth: u32,
}

#[repr(C)]
struct VkImageCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    image_type: u32,
    format: u32,
    extent: VkExtent3D,
    mip_levels: u32,
    array_layers: u32,
    samples: u32,
    tiling: u32,
    usage: u32,
    sharing_mode: u32,
    qfi_count: u32,
    p_qfis: *const u32,
    initial_layout: u32,
}

#[repr(C)]
struct VkImageSubresourceRange {
    aspect_mask: u32,
    base_mip_level: u32,
    level_count: u32,
    base_array_layer: u32,
    layer_count: u32,
}

#[repr(C)]
struct VkImageViewCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    image: u64,
    view_type: u32,
    format: u32,
    components: [u32; 4],
    subresource_range: VkImageSubresourceRange,
}

#[repr(C)]
struct VkSamplerCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    mag_filter: u32,
    min_filter: u32,
    mipmap_mode: u32,
    address_u: u32,
    address_v: u32,
    address_w: u32,
    mip_lod_bias: f32,
    anisotropy_enable: u32,
    max_anisotropy: f32,
    compare_enable: u32,
    compare_op: u32,
    min_lod: f32,
    max_lod: f32,
    border_color: u32,
    unnormalized_coordinates: u32,
}

#[repr(C)]
struct VkShaderModuleCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    code_size: usize,
    p_code: *const u32,
}

#[repr(C)]
struct VkDescriptorSetLayoutBinding {
    binding: u32,
    descriptor_type: u32,
    descriptor_count: u32,
    stage_flags: u32,
    p_immutable_samplers: *const u64,
}

#[repr(C)]
struct VkDescriptorSetLayoutCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    binding_count: u32,
    p_bindings: *const VkDescriptorSetLayoutBinding,
}

#[repr(C)]
struct VkDescriptorPoolSize {
    ty: u32,
    descriptor_count: u32,
}

#[repr(C)]
struct VkDescriptorPoolCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    max_sets: u32,
    pool_size_count: u32,
    p_pool_sizes: *const VkDescriptorPoolSize,
}

#[repr(C)]
struct VkDescriptorSetAllocateInfo {
    s_type: u32,
    p_next: *const c_void,
    descriptor_pool: u64,
    descriptor_set_count: u32,
    p_set_layouts: *const u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkDescriptorBufferInfo {
    buffer: u64,
    offset: u64,
    range: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkDescriptorImageInfo {
    sampler: u64,
    image_view: u64,
    image_layout: u32,
}

#[repr(C)]
struct VkWriteDescriptorSet {
    s_type: u32,
    p_next: *const c_void,
    dst_set: u64,
    dst_binding: u32,
    dst_array_element: u32,
    descriptor_count: u32,
    descriptor_type: u32,
    p_image_info: *const VkDescriptorImageInfo,
    p_buffer_info: *const VkDescriptorBufferInfo,
    p_texel_buffer_view: *const u64,
}

#[repr(C)]
struct VkPipelineLayoutCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    set_layout_count: u32,
    p_set_layouts: *const u64,
    push_constant_range_count: u32,
    p_push_constant_ranges: *const c_void,
}

#[repr(C)]
struct VkAttachmentDescription {
    flags: u32,
    format: u32,
    samples: u32,
    load_op: u32,
    store_op: u32,
    stencil_load_op: u32,
    stencil_store_op: u32,
    initial_layout: u32,
    final_layout: u32,
}

#[repr(C)]
struct VkAttachmentReference {
    attachment: u32,
    layout: u32,
}

#[repr(C)]
struct VkSubpassDescription {
    flags: u32,
    pipeline_bind_point: u32,
    input_attachment_count: u32,
    p_input_attachments: *const VkAttachmentReference,
    color_attachment_count: u32,
    p_color_attachments: *const VkAttachmentReference,
    p_resolve_attachments: *const VkAttachmentReference,
    p_depth_stencil_attachment: *const VkAttachmentReference,
    preserve_attachment_count: u32,
    p_preserve_attachments: *const u32,
}

#[repr(C)]
struct VkRenderPassCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    attachment_count: u32,
    p_attachments: *const VkAttachmentDescription,
    subpass_count: u32,
    p_subpasses: *const VkSubpassDescription,
    dependency_count: u32,
    p_dependencies: *const c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkRect2D {
    offset: [i32; 2],
    extent: [u32; 2],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkViewport {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    min_depth: f32,
    max_depth: f32,
}

#[repr(C)]
struct VkRenderPassBeginInfo {
    s_type: u32,
    p_next: *const c_void,
    render_pass: u64,
    framebuffer: u64,
    render_area: VkRect2D,
    clear_value_count: u32,
    p_clear_values: *const [f32; 4],
}

#[repr(C)]
struct VkFramebufferCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    render_pass: u64,
    attachment_count: u32,
    p_attachments: *const u64,
    width: u32,
    height: u32,
    layers: u32,
}

#[repr(C)]
struct VkPipelineShaderStageCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    stage: u32,
    module: u64,
    p_name: *const c_char,
    p_specialization_info: *const c_void,
}

#[repr(C)]
struct VkVertexInputBindingDescription {
    binding: u32,
    stride: u32,
    input_rate: u32,
}

#[repr(C)]
struct VkVertexInputAttributeDescription {
    location: u32,
    binding: u32,
    format: u32,
    offset: u32,
}

#[repr(C)]
struct VkPipelineVertexInputStateCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    vertex_binding_description_count: u32,
    p_vertex_binding_descriptions: *const VkVertexInputBindingDescription,
    vertex_attribute_description_count: u32,
    p_vertex_attribute_descriptions: *const VkVertexInputAttributeDescription,
}

#[repr(C)]
struct VkPipelineInputAssemblyStateCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    topology: u32,
    primitive_restart_enable: u32,
}

#[repr(C)]
struct VkPipelineViewportStateCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    viewport_count: u32,
    p_viewports: *const VkViewport,
    scissor_count: u32,
    p_scissors: *const VkRect2D,
}

#[repr(C)]
struct VkPipelineRasterizationStateCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    depth_clamp_enable: u32,
    rasterizer_discard_enable: u32,
    polygon_mode: u32,
    cull_mode: u32,
    front_face: u32,
    depth_bias_enable: u32,
    depth_bias_constant_factor: f32,
    depth_bias_clamp: f32,
    depth_bias_slope_factor: f32,
    line_width: f32,
}

#[repr(C)]
struct VkPipelineMultisampleStateCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    rasterization_samples: u32,
    sample_shading_enable: u32,
    min_sample_shading: f32,
    p_sample_mask: *const u32,
    alpha_to_coverage_enable: u32,
    alpha_to_one_enable: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct VkStencilOpState {
    fail_op: u32,
    pass_op: u32,
    depth_fail_op: u32,
    compare_op: u32,
    compare_mask: u32,
    write_mask: u32,
    reference: u32,
}

#[repr(C)]
struct VkPipelineDepthStencilStateCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    depth_test_enable: u32,
    depth_write_enable: u32,
    depth_compare_op: u32,
    depth_bounds_test_enable: u32,
    stencil_test_enable: u32,
    front: VkStencilOpState,
    back: VkStencilOpState,
    min_depth_bounds: f32,
    max_depth_bounds: f32,
}

#[repr(C)]
struct VkPipelineColorBlendAttachmentState {
    blend_enable: u32,
    src_color_blend_factor: u32,
    dst_color_blend_factor: u32,
    color_blend_op: u32,
    src_alpha_blend_factor: u32,
    dst_alpha_blend_factor: u32,
    alpha_blend_op: u32,
    color_write_mask: u32,
}

#[repr(C)]
struct VkPipelineColorBlendStateCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    logic_op_enable: u32,
    logic_op: u32,
    attachment_count: u32,
    p_attachments: *const VkPipelineColorBlendAttachmentState,
    blend_constants: [f32; 4],
}

#[repr(C)]
struct VkPipelineDynamicStateCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    dynamic_state_count: u32,
    p_dynamic_states: *const u32,
}

#[repr(C)]
struct VkGraphicsPipelineCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    stage_count: u32,
    p_stages: *const VkPipelineShaderStageCreateInfo,
    p_vertex_input_state: *const VkPipelineVertexInputStateCreateInfo,
    p_input_assembly_state: *const VkPipelineInputAssemblyStateCreateInfo,
    p_tessellation_state: *const c_void,
    p_viewport_state: *const VkPipelineViewportStateCreateInfo,
    p_rasterization_state: *const VkPipelineRasterizationStateCreateInfo,
    p_multisample_state: *const VkPipelineMultisampleStateCreateInfo,
    p_depth_stencil_state: *const VkPipelineDepthStencilStateCreateInfo,
    p_color_blend_state: *const VkPipelineColorBlendStateCreateInfo,
    p_dynamic_state: *const VkPipelineDynamicStateCreateInfo,
    layout: u64,
    render_pass: u64,
    subpass: u32,
    base_pipeline_handle: u64,
    base_pipeline_index: i32,
}

#[repr(C)]
struct VkComputePipelineCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    stage: VkPipelineShaderStageCreateInfo,
    layout: u64,
    base_pipeline_handle: u64,
    base_pipeline_index: i32,
}

#[repr(C)]
struct VkCommandPoolCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    queue_family_index: u32,
}

#[repr(C)]
struct VkCommandBufferAllocateInfo {
    s_type: u32,
    p_next: *const c_void,
    command_pool: u64,
    level: u32,
    command_buffer_count: u32,
}

#[repr(C)]
struct VkCommandBufferBeginInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    p_inheritance_info: *const c_void,
}

#[repr(C)]
struct VkSubmitInfo {
    s_type: u32,
    p_next: *const c_void,
    wait_semaphore_count: u32,
    p_wait_semaphores: *const u64,
    p_wait_dst_stage_mask: *const u32,
    command_buffer_count: u32,
    p_command_buffers: *const *mut c_void,
    signal_semaphore_count: u32,
    p_signal_semaphores: *const u64,
}

#[repr(C)]
struct VkFenceCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
}

#[repr(C)]
struct VkSemaphoreCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
}

#[repr(C)]
struct VkImageMemoryBarrier {
    s_type: u32,
    p_next: *const c_void,
    src_access_mask: u32,
    dst_access_mask: u32,
    old_layout: u32,
    new_layout: u32,
    src_qfi: u32,
    dst_qfi: u32,
    image: u64,
    subresource_range: VkImageSubresourceRange,
}

#[repr(C)]
struct VkMemoryBarrier {
    s_type: u32,
    p_next: *const c_void,
    src_access_mask: u32,
    dst_access_mask: u32,
}

#[repr(C)]
struct VkImageSubresourceLayers {
    aspect_mask: u32,
    mip_level: u32,
    base_array_layer: u32,
    layer_count: u32,
}

#[repr(C)]
struct VkBufferImageCopy {
    buffer_offset: u64,
    buffer_row_length: u32,
    buffer_image_height: u32,
    image_subresource: VkImageSubresourceLayers,
    image_offset: [i32; 3],
    image_extent: VkExtent3D,
}

#[repr(C)]
struct VkBufferCopy {
    src_offset: u64,
    dst_offset: u64,
    size: u64,
}

#[repr(C)]
struct VkImageBlit {
    src_subresource: VkImageSubresourceLayers,
    src_offsets: [[i32; 3]; 2],
    dst_subresource: VkImageSubresourceLayers,
    dst_offsets: [[i32; 3]; 2],
}

#[repr(C)]
struct VkImageCopy {
    src_subresource: VkImageSubresourceLayers,
    src_offset: [i32; 3],
    dst_subresource: VkImageSubresourceLayers,
    dst_offset: [i32; 3],
    extent: VkExtent3D,
}

#[repr(C)]
struct VkClearAttachment {
    aspect_mask: u32,
    color_attachment: u32,
    clear_value: [f32; 4],
}

#[repr(C)]
struct VkClearRect {
    rect: VkRect2D,
    base_array_layer: u32,
    layer_count: u32,
}

#[repr(C)]
struct VkXlibSurfaceCreateInfoKHR {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    dpy: *mut c_void,
    window: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct VkSurfaceCapabilitiesKHR {
    min_image_count: u32,
    max_image_count: u32,
    current_extent: [u32; 2],
    min_image_extent: [u32; 2],
    max_image_extent: [u32; 2],
    max_image_array_layers: u32,
    supported_transforms: u32,
    current_transform: u32,
    supported_composite_alpha: u32,
    supported_usage_flags: u32,
}

#[repr(C)]
struct VkSwapchainCreateInfoKHR {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    surface: u64,
    min_image_count: u32,
    image_format: u32,
    image_color_space: u32,
    image_extent: [u32; 2],
    image_array_layers: u32,
    image_usage: u32,
    image_sharing_mode: u32,
    qfi_count: u32,
    p_qfis: *const u32,
    pre_transform: u32,
    composite_alpha: u32,
    present_mode: u32,
    clipped: u32,
    old_swapchain: u64,
}

#[repr(C)]
struct VkPresentInfoKHR {
    s_type: u32,
    p_next: *const c_void,
    wait_semaphore_count: u32,
    p_wait_semaphores: *const u64,
    swapchain_count: u32,
    p_swapchains: *const u64,
    p_image_indices: *const u32,
    p_results: *mut i32,
}

// ---------------------------------------------------------------- Vulkan Function Table

#[derive(Clone, Copy)]
struct VkFns {
    create_buffer: unsafe extern "C" fn(*mut c_void, *const VkBufferCreateInfo, *const c_void, *mut u64) -> i32,
    destroy_buffer: unsafe extern "C" fn(*mut c_void, u64, *const c_void),
    get_buf_mem_req: unsafe extern "C" fn(*mut c_void, u64, *mut VkMemoryRequirements),
    bind_buf_mem: unsafe extern "C" fn(*mut c_void, u64, u64, u64) -> i32,
    create_image: unsafe extern "C" fn(*mut c_void, *const VkImageCreateInfo, *const c_void, *mut u64) -> i32,
    destroy_image: unsafe extern "C" fn(*mut c_void, u64, *const c_void),
    get_img_mem_req: unsafe extern "C" fn(*mut c_void, u64, *mut VkMemoryRequirements),
    bind_img_mem: unsafe extern "C" fn(*mut c_void, u64, u64, u64) -> i32,
    create_image_view: unsafe extern "C" fn(*mut c_void, *const VkImageViewCreateInfo, *const c_void, *mut u64) -> i32,
    destroy_image_view: unsafe extern "C" fn(*mut c_void, u64, *const c_void),
    create_sampler: unsafe extern "C" fn(*mut c_void, *const VkSamplerCreateInfo, *const c_void, *mut u64) -> i32,
    alloc_mem: unsafe extern "C" fn(*mut c_void, *const VkMemoryAllocateInfo, *const c_void, *mut u64) -> i32,
    free_mem: unsafe extern "C" fn(*mut c_void, u64, *const c_void),
    map_mem: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u32, *mut *mut c_void) -> i32,
    create_shader_module: unsafe extern "C" fn(*mut c_void, *const VkShaderModuleCreateInfo, *const c_void, *mut u64) -> i32,
    create_desc_set_layout: unsafe extern "C" fn(*mut c_void, *const VkDescriptorSetLayoutCreateInfo, *const c_void, *mut u64) -> i32,
    create_desc_pool: unsafe extern "C" fn(*mut c_void, *const VkDescriptorPoolCreateInfo, *const c_void, *mut u64) -> i32,
    reset_desc_pool: unsafe extern "C" fn(*mut c_void, u64, u32) -> i32,
    alloc_desc_sets: unsafe extern "C" fn(*mut c_void, *const VkDescriptorSetAllocateInfo, *mut u64) -> i32,
    update_desc_sets: unsafe extern "C" fn(*mut c_void, u32, *const VkWriteDescriptorSet, u32, *const c_void),
    create_pipeline_layout: unsafe extern "C" fn(*mut c_void, *const VkPipelineLayoutCreateInfo, *const c_void, *mut u64) -> i32,
    create_pipeline_cache: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut u64) -> i32,
    create_graphics_pipelines: unsafe extern "C" fn(*mut c_void, u64, u32, *const VkGraphicsPipelineCreateInfo, *const c_void, *mut u64) -> i32,
    create_compute_pipelines: unsafe extern "C" fn(*mut c_void, u64, u32, *const VkComputePipelineCreateInfo, *const c_void, *mut u64) -> i32,
    create_render_pass: unsafe extern "C" fn(*mut c_void, *const VkRenderPassCreateInfo, *const c_void, *mut u64) -> i32,
    create_framebuffer: unsafe extern "C" fn(*mut c_void, *const VkFramebufferCreateInfo, *const c_void, *mut u64) -> i32,
    destroy_framebuffer: unsafe extern "C" fn(*mut c_void, u64, *const c_void),
    create_cmd_pool: unsafe extern "C" fn(*mut c_void, *const VkCommandPoolCreateInfo, *const c_void, *mut u64) -> i32,
    alloc_cmd_bufs: unsafe extern "C" fn(*mut c_void, *const VkCommandBufferAllocateInfo, *mut *mut c_void) -> i32,
    begin_cmd_buf: unsafe extern "C" fn(*mut c_void, *const VkCommandBufferBeginInfo) -> i32,
    end_cmd_buf: unsafe extern "C" fn(*mut c_void) -> i32,
    reset_cmd_buf: unsafe extern "C" fn(*mut c_void, u32) -> i32,
    create_fence: unsafe extern "C" fn(*mut c_void, *const VkFenceCreateInfo, *const c_void, *mut u64) -> i32,
    wait_fences: unsafe extern "C" fn(*mut c_void, u32, *const u64, u32, u64) -> i32,
    reset_fences: unsafe extern "C" fn(*mut c_void, u32, *const u64) -> i32,
    create_semaphore: unsafe extern "C" fn(*mut c_void, *const VkSemaphoreCreateInfo, *const c_void, *mut u64) -> i32,
    destroy_semaphore: unsafe extern "C" fn(*mut c_void, u64, *const c_void),
    queue_submit: unsafe extern "C" fn(*mut c_void, u32, *const VkSubmitInfo, u64) -> i32,
    device_wait_idle: unsafe extern "C" fn(*mut c_void) -> i32,
    cmd_begin_rp: unsafe extern "C" fn(*mut c_void, *const VkRenderPassBeginInfo, u32),
    cmd_end_rp: unsafe extern "C" fn(*mut c_void),
    cmd_bind_pipeline: unsafe extern "C" fn(*mut c_void, u32, u64),
    cmd_bind_desc_sets: unsafe extern "C" fn(*mut c_void, u32, u64, u32, u32, *const u64, u32, *const u32),
    cmd_bind_vbs: unsafe extern "C" fn(*mut c_void, u32, u32, *const u64, *const u64),
    cmd_bind_ib: unsafe extern "C" fn(*mut c_void, u64, u64, u32),
    cmd_set_viewport: unsafe extern "C" fn(*mut c_void, u32, u32, *const VkViewport),
    cmd_set_scissor: unsafe extern "C" fn(*mut c_void, u32, u32, *const VkRect2D),
    cmd_draw: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32),
    cmd_draw_indexed: unsafe extern "C" fn(*mut c_void, u32, u32, u32, i32, u32),
    cmd_dispatch: unsafe extern "C" fn(*mut c_void, u32, u32, u32),
    cmd_pipeline_barrier: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, *const VkMemoryBarrier, u32, *const c_void, u32, *const VkImageMemoryBarrier),
    cmd_clear_color_img: unsafe extern "C" fn(*mut c_void, u64, u32, *const [f32; 4], u32, *const VkImageSubresourceRange),
    cmd_clear_ds_img: unsafe extern "C" fn(*mut c_void, u64, u32, *const [f32; 4], u32, *const VkImageSubresourceRange),
    cmd_clear_attachments: unsafe extern "C" fn(*mut c_void, u32, *const VkClearAttachment, u32, *const VkClearRect),
    cmd_copy_buf: unsafe extern "C" fn(*mut c_void, u64, u64, u32, *const VkBufferCopy),
    cmd_copy_buf_to_img: unsafe extern "C" fn(*mut c_void, u64, u64, u32, u32, *const VkBufferImageCopy),
    cmd_copy_img_to_buf: unsafe extern "C" fn(*mut c_void, u64, u32, u64, u32, *const VkBufferImageCopy),
    cmd_copy_img: unsafe extern "C" fn(*mut c_void, u64, u32, u64, u32, u32, *const VkImageCopy),
    cmd_blit_img: unsafe extern "C" fn(*mut c_void, u64, u32, u64, u32, u32, *const VkImageBlit, u32),
    create_xlib_surface: Option<unsafe extern "C" fn(*mut c_void, *const VkXlibSurfaceCreateInfoKHR, *const c_void, *mut u64) -> i32>,
    destroy_surface: Option<unsafe extern "C" fn(*mut c_void, u64, *const c_void)>,
    get_surface_support: Option<unsafe extern "C" fn(*mut c_void, u32, u64, *mut u32) -> i32>,
    get_surface_caps: Option<unsafe extern "C" fn(*mut c_void, u64, *mut VkSurfaceCapabilitiesKHR) -> i32>,
    get_surface_formats: Option<unsafe extern "C" fn(*mut c_void, u64, *mut u32, *mut u32) -> i32>,
    get_surface_present_modes: Option<unsafe extern "C" fn(*mut c_void, u64, *mut u32, *mut u32) -> i32>,
    create_swapchain: Option<unsafe extern "C" fn(*mut c_void, *const VkSwapchainCreateInfoKHR, *const c_void, *mut u64) -> i32>,
    destroy_swapchain: Option<unsafe extern "C" fn(*mut c_void, u64, *const c_void)>,
    get_swapchain_images: Option<unsafe extern "C" fn(*mut c_void, u64, *mut u32, *mut u64) -> i32>,
    acquire_next_image: Option<unsafe extern "C" fn(*mut c_void, u64, u64, u64, u64, *mut u32) -> i32>,
    queue_present: Option<unsafe extern "C" fn(*mut c_void, *const VkPresentInfoKHR) -> i32>,
}

// ---------------------------------------------------------------- Public Draw / Compute State

#[derive(Clone, Copy)]
pub enum GpuBufferSource<'a> {
    Slice(&'a [u8]),
    Buffer(&'a GpuBuffer, usize),
}

pub struct GpuVertexBufferBind<'a> {
    pub src: GpuBufferSource<'a>,
    pub stride: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct GpuVertexAttr {
    pub location: u32,
    pub binding: u32,
    pub vk_format: u32,
    pub offset: u32,
}

#[derive(Clone, Copy)]
pub struct GpuBlendState {
    pub enable: bool,
    pub src_color: BlendFactor,
    pub dst_color: BlendFactor,
    pub src_alpha: BlendFactor,
    pub dst_alpha: BlendFactor,
    pub write_mask: u8,
}

impl Default for GpuBlendState {
    fn default() -> Self {
        Self {
            enable: false,
            src_color: BlendFactor::One,
            dst_color: BlendFactor::Zero,
            src_alpha: BlendFactor::One,
            dst_alpha: BlendFactor::Zero,
            write_mask: 0xF,
        }
    }
}

#[derive(Clone, Copy)]
pub struct GpuRasterState {
    pub fill_mode: FillMode,
    pub cull_mode: CullMode,
    pub front_ccw: bool,
}

impl Default for GpuRasterState {
    fn default() -> Self {
        Self {
            fill_mode: FillMode::Solid,
            cull_mode: CullMode::None,
            front_ccw: false,
        }
    }
}

#[derive(Clone, Copy)]
pub struct GpuDepthState {
    pub test: bool,
    pub write: bool,
    pub func: CmpFunc,
}

impl Default for GpuDepthState {
    fn default() -> Self {
        Self {
            test: false,
            write: true,
            func: CmpFunc::Less,
        }
    }
}

pub struct GpuDrawCmd<'a> {
    pub rtv: &'a GpuTexture2D,
    pub dsv: Option<&'a GpuTexture2D>,
    pub vs_spirv: &'a [u32],
    pub vs_hash: u64,
    pub ps_spirv: &'a [u32],
    pub ps_hash: u64,
    pub topology: Topology,
    pub attrs: &'a [GpuVertexAttr],
    pub vbs: &'a [Option<GpuVertexBufferBind<'a>>],
    pub ib: Option<(GpuBufferSource<'a>, bool)>, // (bytes/buf, is_u16)
    pub vs_cbs: &'a [&'a [u8]],
    pub ps_cbs: &'a [&'a [u8]],
    pub textures: &'a [Option<&'a GpuTexture2D>],
    pub samplers: &'a [SamplerDesc],
    pub viewport: (f32, f32, f32, f32, f32, f32),
    pub scissor: Option<[i32; 4]>,
    pub raster: GpuRasterState,
    pub depth: GpuDepthState,
    pub blend: GpuBlendState,
    pub count: u32,
    pub first_vertex: u32,
    pub vertex_offset: i32,
    pub first_index: u32,
    pub instance_count: u32,
    pub first_instance: u32,
}

pub struct GpuComputeCmd<'a> {
    pub cs_spirv: &'a [u32],
    pub cs_hash: u64,
    pub cbs: &'a [&'a [u8]],
    pub uavs: &'a [Option<&'a GpuBuffer>],
    pub textures: &'a [Option<&'a GpuTexture2D>],
    pub samplers: &'a [SamplerDesc],
    pub groups: [u32; 3],
}

// ---------------------------------------------------------------- Pipeline Cache Key

#[derive(Clone, PartialEq, Eq, Hash)]
struct GraphicsPipelineKey {
    vs_hash: u64,
    ps_hash: u64,
    binding_count: u8,
    bindings: [(u32, u32); 16],
    attr_count: u8,
    attrs: [GpuVertexAttr; 16],
    topology: u32,
    polygon_mode: u32,
    cull_mode: u32,
    front_face: u32,
    depth_test: bool,
    depth_write: bool,
    depth_op: u32,
    blend_enable: bool,
    src_col: u32,
    dst_col: u32,
    src_alpha: u32,
    dst_alpha: u32,
    write_mask: u32,
    color_fmt: u32,
    depth_fmt: u32,
}

struct RecorderState {
    cmd_bufs: [*mut c_void; FRAMES_IN_FLIGHT],
    fences: [u64; FRAMES_IN_FLIGHT],
    desc_pools: [u64; FRAMES_IN_FLIGHT],
    in_flight: [bool; FRAMES_IN_FLIGHT],
    slot: usize,
    cmd_buf: *mut c_void,
    recording: bool,
    fence: u64,
    desc_pool: u64,
    ring_buf: u64,
    ring_ptr: *mut u8,
    ring_base: usize,
    ring_offset: usize,
    active_pass: Option<(u64, Option<u64>, u32, u32, u64)>, // (color_id, depth_id, w, h, rp)
    draw_count: usize,
    bound_pipeline: u64,
    shader_modules: HashMap<u64, u64>,
    render_passes: HashMap<(u32, u32), u64>,
    framebuffers: HashMap<(u64, u64, u64), u64>,
    pipelines: HashMap<GraphicsPipelineKey, u64>,
    compute_pipelines: HashMap<u64, u64>,
    samplers: HashMap<(u8, u8, u8), u64>,
}

// SAFETY: only accessed while holding `RecorderState` Mutex inside `GpuContext`.
unsafe impl Send for RecorderState {}

pub struct GpuContext {
    _lib: SharedLib,
    instance: *mut c_void,
    phys: *mut c_void,
    device: *mut c_void,
    queue: *mut c_void,
    qfi: u32,
    mem_types: [(u32, u32); 32],
    mem_type_count: u32,
    fill_non_solid: bool,
    surface_ext: bool,
    fns: VkFns,
    desc_layout: u64,
    pipe_layout: u64,
    pipe_cache: u64,
    default_buf: u64,
    default_img_view: u64,
    default_img_layout: AtomicU32,
    default_samp: u64,
    rec: Mutex<RecorderState>,
}

// SAFETY: internal synchronization via `rec` Mutex and thread-safe Vulkan handles.
unsafe impl Send for GpuContext {}
unsafe impl Sync for GpuContext {}

pub struct GpuBuffer {
    ctx: Arc<GpuContext>,
    pub buffer: u64,
    memory: u64,
    mapped: *mut u8,
    pub size: usize,
}

// SAFETY: persistently mapped host-coherent memory; Vulkan reads/writes synchronized via queue/flush.
unsafe impl Send for GpuBuffer {}
unsafe impl Sync for GpuBuffer {}

impl Drop for GpuBuffer {
    fn drop(&mut self) {
        self.ctx.flush();
        unsafe {
            (self.ctx.fns.destroy_buffer)(self.ctx.device, self.buffer, std::ptr::null());
            (self.ctx.fns.free_mem)(self.ctx.device, self.memory, std::ptr::null());
        }
    }
}

impl GpuBuffer {
    pub fn write(&self, offset: usize, data: &[u8]) {
        if self.mapped.is_null() || offset >= self.size || data.is_empty() {
            return;
        }
        let n = data.len().min(self.size - offset);
        // SAFETY: `mapped` points to `self.size` host-coherent bytes.
        unsafe {
            std::ptr::copy_nonoverlapping(data.as_ptr(), self.mapped.add(offset), n);
        }
    }

    pub fn read(&self, offset: usize, out: &mut [u8]) {
        self.ctx.flush();
        if self.mapped.is_null() || offset >= self.size || out.is_empty() {
            return;
        }
        let n = out.len().min(self.size - offset);
        // SAFETY: `mapped` points to `self.size` host-coherent bytes after queue flush.
        unsafe {
            std::ptr::copy_nonoverlapping(self.mapped.add(offset), out.as_mut_ptr(), n);
        }
    }
}

pub struct GpuTexture2D {
    ctx: Arc<GpuContext>,
    pub id: u64,
    pub image: u64,
    memory: u64,
    pub view: u64,
    pub width: u32,
    pub height: u32,
    pub vk_format: u32,
    pub is_depth: bool,
    pub layout: AtomicU32,
}

impl Drop for GpuTexture2D {
    fn drop(&mut self) {
        self.ctx.flush();
        let mut st = self.ctx.rec.lock().unwrap();
        let views = [self.view];
        let fbs: Vec<_> = st
            .framebuffers
            .iter()
            .filter(|&(&(c, d, _), _)| c == views[0] || d == views[0])
            .map(|(&k, &fb)| (k, fb))
            .collect();
        for (k, fb) in fbs {
            st.framebuffers.remove(&k);
            unsafe { (self.ctx.fns.destroy_framebuffer)(self.ctx.device, fb, std::ptr::null()) };
        }
        drop(st);
        unsafe {
            (self.ctx.fns.destroy_image_view)(self.ctx.device, self.view, std::ptr::null());
            (self.ctx.fns.destroy_image)(self.ctx.device, self.image, std::ptr::null());
            (self.ctx.fns.free_mem)(self.ctx.device, self.memory, std::ptr::null());
        }
    }
}

pub struct GpuSwapchain {
    ctx: Arc<GpuContext>,
    hwnd: usize,
    surface: u64,
    swapchain: u64,
    sc_format: u32,
    sc_width: u32,
    sc_height: u32,
    last_win_sz: (u32, u32),
    vsync: bool,
    sc_images: Vec<u64>,
    sc_layouts: Vec<u32>,
    img_avail_sems: [u64; FRAMES_IN_FLIGHT],
    render_done_sems: Vec<u64>,
    needs_resize: bool,
}

impl Drop for GpuSwapchain {
    fn drop(&mut self) {
        self.ctx.flush();
        unsafe {
            (self.ctx.fns.device_wait_idle)(self.ctx.device);
            for sem in self.render_done_sems.drain(..) {
                if sem != 0 {
                    (self.ctx.fns.destroy_semaphore)(self.ctx.device, sem, std::ptr::null());
                }
            }
            for &sem in &self.img_avail_sems {
                if sem != 0 {
                    (self.ctx.fns.destroy_semaphore)(self.ctx.device, sem, std::ptr::null());
                }
            }
            if self.swapchain != 0 {
                if let Some(f) = self.ctx.fns.destroy_swapchain {
                    f(self.ctx.device, self.swapchain, std::ptr::null());
                }
            }
            if self.surface != 0 {
                if let Some(f) = self.ctx.fns.destroy_surface {
                    f(self.ctx.instance, self.surface, std::ptr::null());
                }
            }
        }
    }
}

// ---------------------------------------------------------------- GpuContext Init

fn vk_sym<T: Copy>(
    get_ip: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    get_dp: Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void>,
    inst: *mut c_void,
    dev: *mut c_void,
    name: &str,
) -> Option<T> {
    let cs = CString::new(name).ok()?;
    let p = unsafe {
        if let (Some(dp), true) = (get_dp, !dev.is_null()) {
            let p = dp(dev, cs.as_ptr());
            if p.is_null() { get_ip(inst, cs.as_ptr()) } else { p }
        } else {
            get_ip(inst, cs.as_ptr())
        }
    };
    if p.is_null() {
        None
    } else {
        Some(unsafe { std::mem::transmute_copy(&p) })
    }
}

impl GpuContext {
    pub fn get() -> Option<Arc<GpuContext>> {
        if is_software_forced() {
            return None;
        }
        static CTX: OnceLock<Option<Arc<GpuContext>>> = OnceLock::new();
        CTX.get_or_init(Self::try_init).clone()
    }

    fn try_init() -> Option<Arc<GpuContext>> {
        let lib = SharedLib::open_any(&["libvulkan.so.1", "libvulkan.so"]).ok()?;
        unsafe {
            let get_ip: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void =
                lib.sym("vkGetInstanceProcAddr")?;
            let get_dp: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void =
                lib.sym("vkGetDeviceProcAddr")?;
            let create_inst: unsafe extern "C" fn(*const VkInstanceCreateInfo, *const c_void, *mut *mut c_void) -> i32 =
                vk_sym(get_ip, None, std::ptr::null_mut(), std::ptr::null_mut(), "vkCreateInstance")?;

            let want_surface = !display::is_headless() && std::env::var_os("DISPLAY").is_some_and(|d| !d.is_empty());
            let app_name = c"VerdigrisGPU".as_ptr();
            let app = VkApplicationInfo {
                s_type: 0,
                p_next: std::ptr::null(),
                p_app_name: app_name,
                app_ver: 1,
                p_eng_name: app_name,
                eng_ver: 1,
                api_ver: (1 << 22) | (1 << 12), // Vulkan 1.1
            };

            let mut inst_exts: Vec<*const c_char> = Vec::new();
            if want_surface {
                inst_exts.push(c"VK_KHR_surface".as_ptr());
                inst_exts.push(c"VK_KHR_xlib_surface".as_ptr());
            }
            let ici = VkInstanceCreateInfo {
                s_type: 1,
                p_next: std::ptr::null(),
                flags: 0,
                p_app_info: &app,
                layer_count: 0,
                layers: std::ptr::null(),
                ext_count: inst_exts.len() as u32,
                exts: if inst_exts.is_empty() { std::ptr::null() } else { inst_exts.as_ptr() },
            };
            let mut instance = std::ptr::null_mut();
            let mut surface_ext = want_surface;
            if create_inst(&ici, std::ptr::null(), &mut instance) != VK_SUCCESS {
                // Retry without surface extensions if headless/X11 unavailable.
                surface_ext = false;
                let ici_plain = VkInstanceCreateInfo {
                    ext_count: 0,
                    exts: std::ptr::null(),
                    ..ici
                };
                if create_inst(&ici_plain, std::ptr::null(), &mut instance) != VK_SUCCESS {
                    return None;
                }
            }

            let destroy_inst: unsafe extern "C" fn(*mut c_void, *const c_void) =
                vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkDestroyInstance")?;
            let enum_phys: unsafe extern "C" fn(*mut c_void, *mut u32, *mut *mut c_void) -> i32 =
                vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkEnumeratePhysicalDevices")?;
            let get_props: unsafe extern "C" fn(*mut c_void, *mut u8) =
                vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkGetPhysicalDeviceProperties")?;
            let get_feats: unsafe extern "C" fn(*mut c_void, *mut u32) =
                vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkGetPhysicalDeviceFeatures")?;
            let get_qfp: unsafe extern "C" fn(*mut c_void, *mut u32, *mut u32) =
                vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkGetPhysicalDeviceQueueFamilyProperties")?;
            let get_mem_props: unsafe extern "C" fn(*mut c_void, *mut u8) =
                vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkGetPhysicalDeviceMemoryProperties")?;
            let create_dev: unsafe extern "C" fn(*mut c_void, *const VkDeviceCreateInfo, *const c_void, *mut *mut c_void) -> i32 =
                vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkCreateDevice")?;

            let mut pcount = 0u32;
            if enum_phys(instance, &mut pcount, std::ptr::null_mut()) != VK_SUCCESS || pcount == 0 {
                destroy_inst(instance, std::ptr::null());
                return None;
            }
            let mut phys_list = vec![std::ptr::null_mut(); pcount as usize];
            if enum_phys(instance, &mut pcount, phys_list.as_mut_ptr()) != VK_SUCCESS {
                destroy_inst(instance, std::ptr::null());
                return None;
            }

            let mut best_phys = std::ptr::null_mut();
            let mut best_qfi = 0u32;
            let mut best_score = -1i32;
            for p in phys_list {
                let mut props = [0u8; 824];
                get_props(p, props.as_mut_ptr());
                let dev_type = u32::from_le_bytes([props[16], props[17], props[18], props[19]]);
                let mut qcount = 0u32;
                get_qfp(p, &mut qcount, std::ptr::null_mut());
                let mut qprops = vec![0u32; (qcount as usize) * 6];
                get_qfp(p, &mut qcount, qprops.as_mut_ptr());
                for qi in 0..qcount as usize {
                    let flags = qprops[qi * 6];
                    if (flags & 0x3) == 0x3 {
                        let score = match dev_type {
                            2 => 100, // DISCRETE_GPU
                            1 => 50,  // INTEGRATED_GPU
                            _ => 10,
                        };
                        if score > best_score {
                            best_score = score;
                            best_phys = p;
                            best_qfi = qi as u32;
                        }
                        break;
                    }
                }
            }
            if best_phys.is_null() {
                destroy_inst(instance, std::ptr::null());
                return None;
            }

            let mut avail_feats = [0u32; 55];
            get_feats(best_phys, avail_feats.as_mut_ptr());
            let mut enabled_feats = [0u32; 55];
            // fillModeNonSolid is at index 8 in VkPhysicalDeviceFeatures
            let fill_non_solid = avail_feats[8] != 0;
            if fill_non_solid {
                enabled_feats[8] = 1;
            }

            let mut mem_raw = [0u8; 520];
            get_mem_props(best_phys, mem_raw.as_mut_ptr());
            let mem_type_count = u32::from_le_bytes([mem_raw[0], mem_raw[1], mem_raw[2], mem_raw[3]]).min(32);
            let mut mem_types = [(0u32, 0u32); 32];
            for (i, slot) in mem_types.iter_mut().enumerate().take(mem_type_count as usize) {
                let off = 4 + i * 8;
                let flags = u32::from_le_bytes([mem_raw[off], mem_raw[off + 1], mem_raw[off + 2], mem_raw[off + 3]]);
                let heap = u32::from_le_bytes([mem_raw[off + 4], mem_raw[off + 5], mem_raw[off + 6], mem_raw[off + 7]]);
                *slot = (flags, heap);
            }

            let prio = 1.0f32;
            let qci = VkDeviceQueueCreateInfo {
                s_type: 2,
                p_next: std::ptr::null(),
                flags: 0,
                queue_family_index: best_qfi,
                queue_count: 1,
                p_queue_priorities: &prio,
            };
            let sc_ext = c"VK_KHR_swapchain".as_ptr();
            let dci = VkDeviceCreateInfo {
                s_type: 3,
                p_next: std::ptr::null(),
                flags: 0,
                queue_create_info_count: 1,
                p_queue_create_infos: &qci,
                layer_count: 0,
                layers: std::ptr::null(),
                ext_count: if surface_ext { 1 } else { 0 },
                exts: if surface_ext { &sc_ext } else { std::ptr::null() },
                p_enabled_features: enabled_feats.as_ptr(),
            };
            let mut device = std::ptr::null_mut();
            if create_dev(best_phys, &dci, std::ptr::null(), &mut device) != VK_SUCCESS {
                destroy_inst(instance, std::ptr::null());
                return None;
            }

            let get_dev_q: unsafe extern "C" fn(*mut c_void, u32, u32, *mut *mut c_void) =
                vk_sym(get_ip, Some(get_dp), instance, device, "vkGetDeviceQueue")?;
            let mut queue = std::ptr::null_mut();
            get_dev_q(device, best_qfi, 0, &mut queue);

            let fns = VkFns {
                create_buffer: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateBuffer")?,
                destroy_buffer: vk_sym(get_ip, Some(get_dp), instance, device, "vkDestroyBuffer")?,
                get_buf_mem_req: vk_sym(get_ip, Some(get_dp), instance, device, "vkGetBufferMemoryRequirements")?,
                bind_buf_mem: vk_sym(get_ip, Some(get_dp), instance, device, "vkBindBufferMemory")?,
                create_image: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateImage")?,
                destroy_image: vk_sym(get_ip, Some(get_dp), instance, device, "vkDestroyImage")?,
                get_img_mem_req: vk_sym(get_ip, Some(get_dp), instance, device, "vkGetImageMemoryRequirements")?,
                bind_img_mem: vk_sym(get_ip, Some(get_dp), instance, device, "vkBindImageMemory")?,
                create_image_view: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateImageView")?,
                destroy_image_view: vk_sym(get_ip, Some(get_dp), instance, device, "vkDestroyImageView")?,
                create_sampler: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateSampler")?,
                alloc_mem: vk_sym(get_ip, Some(get_dp), instance, device, "vkAllocateMemory")?,
                free_mem: vk_sym(get_ip, Some(get_dp), instance, device, "vkFreeMemory")?,
                map_mem: vk_sym(get_ip, Some(get_dp), instance, device, "vkMapMemory")?,
                create_shader_module: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateShaderModule")?,
                create_desc_set_layout: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateDescriptorSetLayout")?,
                create_desc_pool: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateDescriptorPool")?,
                reset_desc_pool: vk_sym(get_ip, Some(get_dp), instance, device, "vkResetDescriptorPool")?,
                alloc_desc_sets: vk_sym(get_ip, Some(get_dp), instance, device, "vkAllocateDescriptorSets")?,
                update_desc_sets: vk_sym(get_ip, Some(get_dp), instance, device, "vkUpdateDescriptorSets")?,
                create_pipeline_layout: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreatePipelineLayout")?,
                create_pipeline_cache: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreatePipelineCache")?,
                create_graphics_pipelines: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateGraphicsPipelines")?,
                create_compute_pipelines: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateComputePipelines")?,
                create_render_pass: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateRenderPass")?,
                create_framebuffer: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateFramebuffer")?,
                destroy_framebuffer: vk_sym(get_ip, Some(get_dp), instance, device, "vkDestroyFramebuffer")?,
                create_cmd_pool: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateCommandPool")?,
                alloc_cmd_bufs: vk_sym(get_ip, Some(get_dp), instance, device, "vkAllocateCommandBuffers")?,
                begin_cmd_buf: vk_sym(get_ip, Some(get_dp), instance, device, "vkBeginCommandBuffer")?,
                end_cmd_buf: vk_sym(get_ip, Some(get_dp), instance, device, "vkEndCommandBuffer")?,
                reset_cmd_buf: vk_sym(get_ip, Some(get_dp), instance, device, "vkResetCommandBuffer")?,
                create_fence: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateFence")?,
                wait_fences: vk_sym(get_ip, Some(get_dp), instance, device, "vkWaitForFences")?,
                reset_fences: vk_sym(get_ip, Some(get_dp), instance, device, "vkResetFences")?,
                create_semaphore: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateSemaphore")?,
                destroy_semaphore: vk_sym(get_ip, Some(get_dp), instance, device, "vkDestroySemaphore")?,
                queue_submit: vk_sym(get_ip, Some(get_dp), instance, device, "vkQueueSubmit")?,
                device_wait_idle: vk_sym(get_ip, Some(get_dp), instance, device, "vkDeviceWaitIdle")?,
                cmd_begin_rp: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdBeginRenderPass")?,
                cmd_end_rp: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdEndRenderPass")?,
                cmd_bind_pipeline: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdBindPipeline")?,
                cmd_bind_desc_sets: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdBindDescriptorSets")?,
                cmd_bind_vbs: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdBindVertexBuffers")?,
                cmd_bind_ib: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdBindIndexBuffer")?,
                cmd_set_viewport: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdSetViewport")?,
                cmd_set_scissor: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdSetScissor")?,
                cmd_draw: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdDraw")?,
                cmd_draw_indexed: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdDrawIndexed")?,
                cmd_dispatch: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdDispatch")?,
                cmd_pipeline_barrier: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdPipelineBarrier")?,
                cmd_clear_color_img: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdClearColorImage")?,
                cmd_clear_ds_img: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdClearDepthStencilImage")?,
                cmd_clear_attachments: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdClearAttachments")?,
                cmd_copy_buf: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdCopyBuffer")?,
                cmd_copy_buf_to_img: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdCopyBufferToImage")?,
                cmd_copy_img_to_buf: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdCopyImageToBuffer")?,
                cmd_copy_img: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdCopyImage")?,
                cmd_blit_img: vk_sym(get_ip, Some(get_dp), instance, device, "vkCmdBlitImage")?,
                create_xlib_surface: vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkCreateXlibSurfaceKHR"),
                destroy_surface: vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkDestroySurfaceKHR"),
                get_surface_support: vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkGetPhysicalDeviceSurfaceSupportKHR"),
                get_surface_caps: vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkGetPhysicalDeviceSurfaceCapabilitiesKHR"),
                get_surface_formats: vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkGetPhysicalDeviceSurfaceFormatsKHR"),
                get_surface_present_modes: vk_sym(get_ip, None, instance, std::ptr::null_mut(), "vkGetPhysicalDeviceSurfacePresentModesKHR"),
                create_swapchain: vk_sym(get_ip, Some(get_dp), instance, device, "vkCreateSwapchainKHR"),
                destroy_swapchain: vk_sym(get_ip, Some(get_dp), instance, device, "vkDestroySwapchainKHR"),
                get_swapchain_images: vk_sym(get_ip, Some(get_dp), instance, device, "vkGetSwapchainImagesKHR"),
                acquire_next_image: vk_sym(get_ip, Some(get_dp), instance, device, "vkAcquireNextImageKHR"),
                queue_present: vk_sym(get_ip, Some(get_dp), instance, device, "vkQueuePresentKHR"),
            };

            let find_mem = |bits: u32, req_flags: u32| -> Option<u32> {
                for (i, &(flags, _)) in mem_types.iter().enumerate().take(mem_type_count as usize) {
                    if (bits & (1 << i)) != 0 && (flags & req_flags) == req_flags {
                        return Some(i as u32);
                    }
                }
                None
            };

            // Descriptor Set 0 Layout (bindings 0..56)
            let mut bindings = Vec::with_capacity(56);
            for b in 0..8 {
                bindings.push(VkDescriptorSetLayoutBinding {
                    binding: b,
                    descriptor_type: VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER,
                    descriptor_count: 1,
                    stage_flags: VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_COMPUTE_BIT,
                    p_immutable_samplers: std::ptr::null(),
                });
            }
            for b in 8..16 {
                bindings.push(VkDescriptorSetLayoutBinding {
                    binding: b,
                    descriptor_type: VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER,
                    descriptor_count: 1,
                    stage_flags: VK_SHADER_STAGE_FRAGMENT_BIT,
                    p_immutable_samplers: std::ptr::null(),
                });
            }
            for b in 16..32 {
                bindings.push(VkDescriptorSetLayoutBinding {
                    binding: b,
                    descriptor_type: VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE,
                    descriptor_count: 1,
                    stage_flags: VK_SHADER_STAGE_ALL_GRAPHICS | VK_SHADER_STAGE_COMPUTE_BIT,
                    p_immutable_samplers: std::ptr::null(),
                });
            }
            for b in 32..48 {
                bindings.push(VkDescriptorSetLayoutBinding {
                    binding: b,
                    descriptor_type: VK_DESCRIPTOR_TYPE_SAMPLER,
                    descriptor_count: 1,
                    stage_flags: VK_SHADER_STAGE_ALL_GRAPHICS | VK_SHADER_STAGE_COMPUTE_BIT,
                    p_immutable_samplers: std::ptr::null(),
                });
            }
            for b in 48..56 {
                bindings.push(VkDescriptorSetLayoutBinding {
                    binding: b,
                    descriptor_type: VK_DESCRIPTOR_TYPE_STORAGE_BUFFER,
                    descriptor_count: 1,
                    stage_flags: VK_SHADER_STAGE_COMPUTE_BIT | VK_SHADER_STAGE_FRAGMENT_BIT,
                    p_immutable_samplers: std::ptr::null(),
                });
            }
            let dsl_ci = VkDescriptorSetLayoutCreateInfo {
                s_type: 32,
                p_next: std::ptr::null(),
                flags: 0,
                binding_count: bindings.len() as u32,
                p_bindings: bindings.as_ptr(),
            };
            let mut desc_layout = 0u64;
            if (fns.create_desc_set_layout)(device, &dsl_ci, std::ptr::null(), &mut desc_layout) != VK_SUCCESS {
                return None;
            }
            let pl_ci = VkPipelineLayoutCreateInfo {
                s_type: 30,
                p_next: std::ptr::null(),
                flags: 0,
                set_layout_count: 1,
                p_set_layouts: &desc_layout,
                push_constant_range_count: 0,
                p_push_constant_ranges: std::ptr::null(),
            };
            let mut pipe_layout = 0u64;
            if (fns.create_pipeline_layout)(device, &pl_ci, std::ptr::null(), &mut pipe_layout) != VK_SUCCESS {
                return None;
            }
            #[repr(C)]
            struct CacheCi { s_type: u32, p_next: *const c_void, flags: u32, init_size: usize, p_init: *const c_void }
            let cache_ci = CacheCi { s_type: 17, p_next: std::ptr::null(), flags: 0, init_size: 0, p_init: std::ptr::null() };
            let mut pipe_cache = 0u64;
            let _ = (fns.create_pipeline_cache)(device, (&cache_ci as *const CacheCi).cast(), std::ptr::null(), &mut pipe_cache);

            // Command pool & command buffer & fence
            let cp_ci = VkCommandPoolCreateInfo {
                s_type: 39,
                p_next: std::ptr::null(),
                flags: 0x2, // RESET_COMMAND_BUFFER_BIT
                queue_family_index: best_qfi,
            };
            let mut cmd_pool = 0u64;
            if (fns.create_cmd_pool)(device, &cp_ci, std::ptr::null(), &mut cmd_pool) != VK_SUCCESS {
                return None;
            }
            let cb_ai = VkCommandBufferAllocateInfo {
                s_type: 40,
                p_next: std::ptr::null(),
                command_pool: cmd_pool,
                level: 0,
                command_buffer_count: FRAMES_IN_FLIGHT as u32,
            };
            let mut cmd_bufs = [std::ptr::null_mut(); FRAMES_IN_FLIGHT];
            if (fns.alloc_cmd_bufs)(device, &cb_ai, cmd_bufs.as_mut_ptr()) != VK_SUCCESS {
                return None;
            }
            let fci = VkFenceCreateInfo { s_type: 8, p_next: std::ptr::null(), flags: 0 };
            let mut fences = [0u64; FRAMES_IN_FLIGHT];
            for slot in &mut fences {
                if (fns.create_fence)(device, &fci, std::ptr::null(), slot) != VK_SUCCESS {
                    return None;
                }
            }

            // Descriptor pools (2 slots for double-buffered async GPU/CPU overlap)
            let pool_sizes = [
                VkDescriptorPoolSize { ty: VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER, descriptor_count: 8192 * 16 },
                VkDescriptorPoolSize { ty: VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE, descriptor_count: 8192 * 16 },
                VkDescriptorPoolSize { ty: VK_DESCRIPTOR_TYPE_SAMPLER, descriptor_count: 8192 * 16 },
                VkDescriptorPoolSize { ty: VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, descriptor_count: 8192 * 8 },
            ];
            let dp_ci = VkDescriptorPoolCreateInfo {
                s_type: 33,
                p_next: std::ptr::null(),
                flags: 0,
                max_sets: 8192,
                pool_size_count: pool_sizes.len() as u32,
                p_pool_sizes: pool_sizes.as_ptr(),
            };
            let mut desc_pools = [0u64; FRAMES_IN_FLIGHT];
            for slot in &mut desc_pools {
                if (fns.create_desc_pool)(device, &dp_ci, std::ptr::null(), slot) != VK_SUCCESS {
                    return None;
                }
            }

            // 32 MiB persistently mapped ring buffer
            let r_ci = VkBufferCreateInfo {
                s_type: 12,
                p_next: std::ptr::null(),
                flags: 0,
                size: RING_SIZE as u64,
                usage: VK_BUFFER_USAGE_TRANSFER_SRC_BIT
                    | VK_BUFFER_USAGE_TRANSFER_DST_BIT
                    | VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT
                    | VK_BUFFER_USAGE_STORAGE_BUFFER_BIT
                    | VK_BUFFER_USAGE_INDEX_BUFFER_BIT
                    | VK_BUFFER_USAGE_VERTEX_BUFFER_BIT,
                sharing_mode: 0,
                qfi_count: 0,
                p_qfis: std::ptr::null(),
            };
            let mut ring_buf = 0u64;
            if (fns.create_buffer)(device, &r_ci, std::ptr::null(), &mut ring_buf) != VK_SUCCESS {
                return None;
            }
            let mut req = VkMemoryRequirements::default();
            (fns.get_buf_mem_req)(device, ring_buf, &mut req);
            let mtype = find_mem(
                req.memory_type_bits,
                VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT,
            )?;
            let mai = VkMemoryAllocateInfo {
                s_type: 5,
                p_next: std::ptr::null(),
                allocation_size: req.size,
                memory_type_index: mtype,
            };
            let mut ring_mem = 0u64;
            if (fns.alloc_mem)(device, &mai, std::ptr::null(), &mut ring_mem) != VK_SUCCESS {
                return None;
            }
            (fns.bind_buf_mem)(device, ring_buf, ring_mem, 0);
            let mut ring_raw = std::ptr::null_mut();
            if (fns.map_mem)(device, ring_mem, 0, RING_SIZE as u64, 0, &mut ring_raw) != VK_SUCCESS {
                return None;
            }

            // Default static buffer: bytes 0..48 = D3D9 FFP default attrs (normal, white color, uv0), bytes 48..304 = zero UBO
            let d_ci = VkBufferCreateInfo { size: 512, ..r_ci };
            let mut default_buf = 0u64;
            if (fns.create_buffer)(device, &d_ci, std::ptr::null(), &mut default_buf) != VK_SUCCESS {
                return None;
            }
            let mut dreq = VkMemoryRequirements::default();
            (fns.get_buf_mem_req)(device, default_buf, &mut dreq);
            let dmtype = find_mem(
                dreq.memory_type_bits,
                VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT,
            )?;
            let dmai = VkMemoryAllocateInfo {
                s_type: 5,
                p_next: std::ptr::null(),
                allocation_size: dreq.size,
                memory_type_index: dmtype,
            };
            let mut default_buf_mem = 0u64;
            (fns.alloc_mem)(device, &dmai, std::ptr::null(), &mut default_buf_mem);
            (fns.bind_buf_mem)(device, default_buf, default_buf_mem, 0);
            let mut dptr = std::ptr::null_mut();
            (fns.map_mem)(device, default_buf_mem, 0, 512, 0, &mut dptr);
            std::ptr::write_bytes(dptr as *mut u8, 0, 512);
            let defaults: [f32; 12] = [
                0.0, 0.0, -1.0, 0.0, // default normal (off 0)
                1.0, 1.0, 1.0, 1.0,  // default white color (off 16)
                0.0, 0.0, 0.0, 0.0,  // default uv (off 32)
            ];
            std::ptr::copy_nonoverlapping(defaults.as_ptr() as *const u8, dptr as *mut u8, 48);

            // Default 1x1 white texture
            let img_ci = VkImageCreateInfo {
                s_type: 14,
                p_next: std::ptr::null(),
                flags: 0,
                image_type: 1,
                format: VK_FORMAT_R8G8B8A8_UNORM,
                extent: VkExtent3D { width: 1, height: 1, depth: 1 },
                mip_levels: 1,
                array_layers: 1,
                samples: 1,
                tiling: 0,
                usage: VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT,
                sharing_mode: 0,
                qfi_count: 0,
                p_qfis: std::ptr::null(),
                initial_layout: VK_IMAGE_LAYOUT_UNDEFINED,
            };
            let mut default_img = 0u64;
            (fns.create_image)(device, &img_ci, std::ptr::null(), &mut default_img);
            let mut ireq = VkMemoryRequirements::default();
            (fns.get_img_mem_req)(device, default_img, &mut ireq);
            let imtype = find_mem(ireq.memory_type_bits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)
                .or_else(|| find_mem(ireq.memory_type_bits, 0))?;
            let imai = VkMemoryAllocateInfo {
                s_type: 5,
                p_next: std::ptr::null(),
                allocation_size: ireq.size,
                memory_type_index: imtype,
            };
            let mut default_img_mem = 0u64;
            (fns.alloc_mem)(device, &imai, std::ptr::null(), &mut default_img_mem);
            (fns.bind_img_mem)(device, default_img, default_img_mem, 0);
            let iv_ci = VkImageViewCreateInfo {
                s_type: 15,
                p_next: std::ptr::null(),
                flags: 0,
                image: default_img,
                view_type: 1,
                format: VK_FORMAT_R8G8B8A8_UNORM,
                components: [0; 4],
                subresource_range: VkImageSubresourceRange {
                    aspect_mask: 1,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
            };
            let mut default_img_view = 0u64;
            (fns.create_image_view)(device, &iv_ci, std::ptr::null(), &mut default_img_view);

            let sci = VkSamplerCreateInfo {
                s_type: 31,
                p_next: std::ptr::null(),
                flags: 0,
                mag_filter: 1,
                min_filter: 1,
                mipmap_mode: 1,
                address_u: 0,
                address_v: 0,
                address_w: 0,
                mip_lod_bias: 0.0,
                anisotropy_enable: 0,
                max_anisotropy: 1.0,
                compare_enable: 0,
                compare_op: 0,
                min_lod: 0.0,
                max_lod: 0.0,
                border_color: 0,
                unnormalized_coordinates: 0,
            };
            let mut default_samp = 0u64;
            (fns.create_sampler)(device, &sci, std::ptr::null(), &mut default_samp);

            let ctx = Arc::new(Self {
                _lib: lib,
                instance,
                phys: best_phys,
                device,
                queue,
                qfi: best_qfi,
                mem_types,
                mem_type_count,
                fill_non_solid,
                surface_ext,
                fns,
                desc_layout,
                pipe_layout,
                pipe_cache,
                default_buf,
                default_img_view,
                default_img_layout: AtomicU32::new(VK_IMAGE_LAYOUT_UNDEFINED),
                default_samp,
                rec: Mutex::new(RecorderState {
                    cmd_bufs,
                    fences,
                    desc_pools,
                    in_flight: [false; FRAMES_IN_FLIGHT],
                    slot: 0,
                    cmd_buf: cmd_bufs[0],
                    recording: false,
                    fence: fences[0],
                    desc_pool: desc_pools[0],
                    ring_buf,
                    ring_ptr: ring_raw as *mut u8,
                    ring_base: 0,
                    ring_offset: 0,
                    active_pass: None,
                    draw_count: 0,
                    bound_pipeline: 0,
                    shader_modules: HashMap::new(),
                    render_passes: HashMap::new(),
                    framebuffers: HashMap::new(),
                    pipelines: HashMap::new(),
                    compute_pipelines: HashMap::new(),
                    samplers: HashMap::new(),
                }),
            });
            // Initialize default 1x1 white texture contents + layout
            let mut st = ctx.rec.lock().unwrap();
            ctx.ensure_recording(&mut st);
            ctx.transition_image_raw(&mut st, default_img, VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 1);
            let white = [1.0f32, 1.0, 1.0, 1.0];
            let sub = VkImageSubresourceRange { aspect_mask: 1, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 };
            (ctx.fns.cmd_clear_color_img)(st.cmd_buf, default_img, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, &white, 1, &sub);
            ctx.transition_image_raw(&mut st, default_img, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, 1);
            ctx.default_img_layout.store(VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, Ordering::Relaxed);
            ctx.flush_locked(&mut st);
            drop(st);
            Some(ctx)
        }
    }

    fn find_memory_type(&self, type_bits: u32, req_flags: u32) -> Option<u32> {
        for i in 0..self.mem_type_count as usize {
            if (type_bits & (1 << i)) != 0 && (self.mem_types[i].0 & req_flags) == req_flags {
                return Some(i as u32);
            }
        }
        None
    }

    pub fn create_buffer(self: &Arc<Self>, size: usize, initial: Option<&[u8]>) -> Option<Arc<GpuBuffer>> {
        let sz = size.max(16);
        let bci = VkBufferCreateInfo {
            s_type: 12,
            p_next: std::ptr::null(),
            flags: 0,
            size: sz as u64,
            usage: VK_BUFFER_USAGE_TRANSFER_SRC_BIT
                | VK_BUFFER_USAGE_TRANSFER_DST_BIT
                | VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT
                | VK_BUFFER_USAGE_STORAGE_BUFFER_BIT
                | VK_BUFFER_USAGE_INDEX_BUFFER_BIT
                | VK_BUFFER_USAGE_VERTEX_BUFFER_BIT,
            sharing_mode: 0,
            qfi_count: 0,
            p_qfis: std::ptr::null(),
        };
        let mut buffer = 0u64;
        unsafe {
            if (self.fns.create_buffer)(self.device, &bci, std::ptr::null(), &mut buffer) != VK_SUCCESS {
                return None;
            }
            let mut req = VkMemoryRequirements::default();
            (self.fns.get_buf_mem_req)(self.device, buffer, &mut req);
            let mtype = self.find_memory_type(
                req.memory_type_bits,
                VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT,
            )?;
            let mai = VkMemoryAllocateInfo {
                s_type: 5,
                p_next: std::ptr::null(),
                allocation_size: req.size,
                memory_type_index: mtype,
            };
            let mut memory = 0u64;
            if (self.fns.alloc_mem)(self.device, &mai, std::ptr::null(), &mut memory) != VK_SUCCESS {
                (self.fns.destroy_buffer)(self.device, buffer, std::ptr::null());
                return None;
            }
            (self.fns.bind_buf_mem)(self.device, buffer, memory, 0);
            let mut mapped_raw = std::ptr::null_mut();
            if (self.fns.map_mem)(self.device, memory, 0, sz as u64, 0, &mut mapped_raw) != VK_SUCCESS {
                (self.fns.destroy_buffer)(self.device, buffer, std::ptr::null());
                (self.fns.free_mem)(self.device, memory, std::ptr::null());
                return None;
            }
            let mapped = mapped_raw as *mut u8;
            if let Some(bytes) = initial {
                let n = bytes.len().min(sz);
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), mapped, n);
                if n < sz {
                    std::ptr::write_bytes(mapped.add(n), 0, sz - n);
                }
            } else {
                std::ptr::write_bytes(mapped, 0, sz);
            }
            Some(Arc::new(GpuBuffer {
                ctx: Arc::clone(self),
                buffer,
                memory,
                mapped,
                size: sz,
            }))
        }
    }

    pub fn create_texture_2d(
        self: &Arc<Self>,
        width: u32,
        height: u32,
        vk_format: u32,
        is_depth: bool,
    ) -> Option<Arc<GpuTexture2D>> {
        let w = width.clamp(1, 8192);
        let h = height.clamp(1, 8192);
        let usage = if is_depth {
            VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT | VK_IMAGE_USAGE_SAMPLED_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT
        } else {
            VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT
                | VK_IMAGE_USAGE_SAMPLED_BIT
                | VK_IMAGE_USAGE_TRANSFER_SRC_BIT
                | VK_IMAGE_USAGE_TRANSFER_DST_BIT
        };
        let ici = VkImageCreateInfo {
            s_type: 14,
            p_next: std::ptr::null(),
            flags: 0,
            image_type: 1,
            format: vk_format,
            extent: VkExtent3D { width: w, height: h, depth: 1 },
            mip_levels: 1,
            array_layers: 1,
            samples: 1,
            tiling: 0,
            usage,
            sharing_mode: 0,
            qfi_count: 0,
            p_qfis: std::ptr::null(),
            initial_layout: VK_IMAGE_LAYOUT_UNDEFINED,
        };
        let mut image = 0u64;
        unsafe {
            if (self.fns.create_image)(self.device, &ici, std::ptr::null(), &mut image) != VK_SUCCESS {
                return None;
            }
            let mut req = VkMemoryRequirements::default();
            (self.fns.get_img_mem_req)(self.device, image, &mut req);
            let mtype = self
                .find_memory_type(req.memory_type_bits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)
                .or_else(|| self.find_memory_type(req.memory_type_bits, 0))?;
            let mai = VkMemoryAllocateInfo {
                s_type: 5,
                p_next: std::ptr::null(),
                allocation_size: req.size,
                memory_type_index: mtype,
            };
            let mut memory = 0u64;
            if (self.fns.alloc_mem)(self.device, &mai, std::ptr::null(), &mut memory) != VK_SUCCESS {
                (self.fns.destroy_image)(self.device, image, std::ptr::null());
                return None;
            }
            (self.fns.bind_img_mem)(self.device, image, memory, 0);
            let aspect = if is_depth { 2 } else { 1 };
            let ivci = VkImageViewCreateInfo {
                s_type: 15,
                p_next: std::ptr::null(),
                flags: 0,
                image,
                view_type: 1,
                format: vk_format,
                components: [0; 4],
                subresource_range: VkImageSubresourceRange {
                    aspect_mask: aspect,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
            };
            let mut view = 0u64;
            if (self.fns.create_image_view)(self.device, &ivci, std::ptr::null(), &mut view) != VK_SUCCESS {
                (self.fns.destroy_image)(self.device, image, std::ptr::null());
                (self.fns.free_mem)(self.device, memory, std::ptr::null());
                return None;
            }
            Some(Arc::new(GpuTexture2D {
                ctx: Arc::clone(self),
                id: NEXT_GPU_ID.fetch_add(1, Ordering::Relaxed),
                image,
                memory,
                view,
                width: w,
                height: h,
                vk_format,
                is_depth,
                layout: AtomicU32::new(VK_IMAGE_LAYOUT_UNDEFINED),
            }))
        }
    }

    pub fn upload_rgba(&self, tex: &GpuTexture2D, rgba: &[u8]) {
        let expected = (tex.width as usize) * (tex.height as usize) * 4;
        if rgba.len() < expected || expected == 0 {
            return;
        }
        let mut st = self.rec.lock().unwrap();
        self.end_active_pass(&mut st);
        self.ensure_recording(&mut st);
        let (buf, off) = if let Some((b, o)) = self.alloc_ring_locked(&mut st, &rgba[..expected]) {
            (b, o)
        } else {
            return;
        };
        let old = tex.layout.load(Ordering::Relaxed);
        self.transition_image_raw(&mut st, tex.image, old, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 1);
        let region = VkBufferImageCopy {
            buffer_offset: off,
            buffer_row_length: 0,
            buffer_image_height: 0,
            image_subresource: VkImageSubresourceLayers {
                aspect_mask: 1,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            },
            image_offset: [0, 0, 0],
            image_extent: VkExtent3D {
                width: tex.width,
                height: tex.height,
                depth: 1,
            },
        };
        unsafe {
            (self.fns.cmd_copy_buf_to_img)(
                st.cmd_buf,
                buf,
                tex.image,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                1,
                &region,
            );
        }
        self.transition_image_raw(
            &mut st,
            tex.image,
            VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
            VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
            1,
        );
        tex.layout.store(VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, Ordering::Relaxed);
    }

    pub fn readback_rgba(&self, tex: &GpuTexture2D) -> Vec<u8> {
        let bytes_len = (tex.width as usize) * (tex.height as usize) * 4;
        if bytes_len == 0 || tex.is_depth {
            return vec![0; bytes_len];
        }
        let mut st = self.rec.lock().unwrap();
        self.end_active_pass(&mut st);
        self.ensure_recording(&mut st);
        let old = tex.layout.load(Ordering::Relaxed);
        if old == VK_IMAGE_LAYOUT_UNDEFINED {
            return vec![0; bytes_len];
        }
        if bytes_len <= RING_HALF_SIZE {
            let (buf, off) = self.alloc_ring_zeros(&mut st, bytes_len).unwrap();
            self.transition_image_raw(&mut st, tex.image, old, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, 1);
            let region = VkBufferImageCopy {
                buffer_offset: off,
                buffer_row_length: 0,
                buffer_image_height: 0,
                image_subresource: VkImageSubresourceLayers {
                    aspect_mask: 1,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                image_offset: [0, 0, 0],
                image_extent: VkExtent3D {
                    width: tex.width,
                    height: tex.height,
                    depth: 1,
                },
            };
            unsafe {
                (self.fns.cmd_copy_img_to_buf)(
                    st.cmd_buf,
                    tex.image,
                    VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
                    buf,
                    1,
                    &region,
                );
            }
            tex.layout.store(VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, Ordering::Relaxed);
            self.flush_locked(&mut st);
            let mut out = vec![0u8; bytes_len];
            // SAFETY: ring_ptr is coherent and `off + bytes_len <= RING_SIZE`, gpu finished via fence.
            unsafe {
                std::ptr::copy_nonoverlapping(st.ring_ptr.add(off as usize), out.as_mut_ptr(), bytes_len);
            }
            out
        } else {
            vec![0; bytes_len]
        }
    }

    pub fn copy_texture(&self, dst: &GpuTexture2D, src: &GpuTexture2D) {
        if dst.width != src.width || dst.height != src.height || dst.is_depth != src.is_depth {
            return;
        }
        let aspect = if src.is_depth { 2 } else { 1 };
        let mut st = self.rec.lock().unwrap();
        self.end_active_pass(&mut st);
        self.ensure_recording(&mut st);
        let src_old = src.layout.load(Ordering::Relaxed);
        let dst_old = dst.layout.load(Ordering::Relaxed);
        self.transition_image_raw(&mut st, src.image, src_old, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, aspect);
        self.transition_image_raw(&mut st, dst.image, dst_old, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, aspect);
        let region = VkImageCopy {
            src_subresource: VkImageSubresourceLayers {
                aspect_mask: aspect,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            },
            src_offset: [0, 0, 0],
            dst_subresource: VkImageSubresourceLayers {
                aspect_mask: aspect,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            },
            dst_offset: [0, 0, 0],
            extent: VkExtent3D {
                width: src.width,
                height: src.height,
                depth: 1,
            },
        };
        unsafe {
            (self.fns.cmd_copy_img)(
                st.cmd_buf,
                src.image,
                VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
                dst.image,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                1,
                &region,
            );
        }
        src.layout.store(VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, Ordering::Relaxed);
        dst.layout.store(VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, Ordering::Relaxed);
    }

    pub fn copy_buffer(&self, dst: &GpuBuffer, dst_off: u64, src: &GpuBuffer, src_off: u64, size: u64) {
        if size == 0 {
            return;
        }
        let mut st = self.rec.lock().unwrap();
        self.end_active_pass(&mut st);
        self.ensure_recording(&mut st);
        let region = VkBufferCopy {
            src_offset: src_off,
            dst_offset: dst_off,
            size,
        };
        unsafe {
            (self.fns.cmd_copy_buf)(st.cmd_buf, src.buffer, dst.buffer, 1, &region);
        }
    }

    pub fn clear_color(&self, tex: &GpuTexture2D, color: [f32; 4]) {
        if tex.is_depth {
            return;
        }
        let mut st = self.rec.lock().unwrap();
        self.ensure_recording(&mut st);
        if let Some((cid, _, w, h, _)) = st.active_pass {
            if cid == tex.id {
                let att = VkClearAttachment {
                    aspect_mask: 1,
                    color_attachment: 0,
                    clear_value: color,
                };
                let rect = VkClearRect {
                    rect: VkRect2D {
                        offset: [0, 0],
                        extent: [w, h],
                    },
                    base_array_layer: 0,
                    layer_count: 1,
                };
                unsafe { (self.fns.cmd_clear_attachments)(st.cmd_buf, 1, &att, 1, &rect) };
                return;
            }
            self.end_active_pass(&mut st);
        }
        let old = tex.layout.load(Ordering::Relaxed);
        self.transition_image_raw(&mut st, tex.image, old, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 1);
        let range = VkImageSubresourceRange {
            aspect_mask: 1,
            base_mip_level: 0,
            level_count: 1,
            base_array_layer: 0,
            layer_count: 1,
        };
        unsafe {
            (self.fns.cmd_clear_color_img)(
                st.cmd_buf,
                tex.image,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                &color,
                1,
                &range,
            );
        }
        tex.layout.store(VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, Ordering::Relaxed);
    }

    pub fn clear_depth(&self, tex: &GpuTexture2D, depth: f32) {
        if !tex.is_depth {
            return;
        }
        let mut st = self.rec.lock().unwrap();
        self.ensure_recording(&mut st);
        if let Some((_, Some(did), w, h, _)) = st.active_pass {
            if did == tex.id {
                let att = VkClearAttachment {
                    aspect_mask: 2,
                    color_attachment: 0,
                    clear_value: [depth, 0.0, 0.0, 0.0],
                };
                let rect = VkClearRect {
                    rect: VkRect2D {
                        offset: [0, 0],
                        extent: [w, h],
                    },
                    base_array_layer: 0,
                    layer_count: 1,
                };
                unsafe { (self.fns.cmd_clear_attachments)(st.cmd_buf, 1, &att, 1, &rect) };
                return;
            }
            self.end_active_pass(&mut st);
        }
        let old = tex.layout.load(Ordering::Relaxed);
        self.transition_image_raw(&mut st, tex.image, old, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 2);
        let range = VkImageSubresourceRange {
            aspect_mask: 2,
            base_mip_level: 0,
            level_count: 1,
            base_array_layer: 0,
            layer_count: 1,
        };
        let cv = [depth, 0.0, 0.0, 0.0];
        unsafe {
            (self.fns.cmd_clear_ds_img)(
                st.cmd_buf,
                tex.image,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                &cv,
                1,
                &range,
            );
        }
        tex.layout.store(VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, Ordering::Relaxed);
    }

    pub fn draw(&self, cmd: &GpuDrawCmd<'_>) {
        if cmd.count == 0 {
            return;
        }
        let mut st = self.rec.lock().unwrap();
        if st.draw_count >= 4096 {
            self.flush_locked(&mut st);
        }
        let ring_need: usize = cmd
            .vbs
            .iter()
            .filter_map(|vb| match vb.as_ref().map(|v| v.src) {
                Some(GpuBufferSource::Slice(b)) => Some((b.len().max(16) + 255) & !255),
                _ => None,
            })
            .sum::<usize>()
            + match cmd.ib {
                Some((GpuBufferSource::Slice(b), _)) => (b.len().max(16) + 255) & !255,
                _ => 0,
            }
            + cmd
                .vs_cbs
                .iter()
                .take(8)
                .chain(cmd.ps_cbs.iter().take(8))
                .filter(|b| !b.is_empty())
                .map(|b| (b.len().max(16) + 255) & !255)
                .sum::<usize>();
        if st.ring_offset + ring_need > st.ring_base + RING_HALF_SIZE {
            self.flush_locked(&mut st);
        }
        self.ensure_recording(&mut st);
        let Some(dset) = self.alloc_desc_set(&mut st) else {
            return;
        };

        // If any bound SRV is currently an active render target or not SHADER_READ_ONLY, end pass & transition first.
        let rtv_id = cmd.rtv.id;
        let dsv_id = cmd.dsv.map(|d| d.id);
        let mut srv_needs_barrier = false;
        for tex in cmd.textures.iter().flatten() {
            if let Some((cid, did, _, _, _)) = st.active_pass {
                if cid == tex.id || did == Some(tex.id) {
                    self.end_active_pass(&mut st);
                }
            }
            if tex.layout.load(Ordering::Relaxed) != VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL {
                srv_needs_barrier = true;
            }
        }
        if srv_needs_barrier {
            self.end_active_pass(&mut st);
            for tex in cmd.textures.iter().flatten() {
                let old = tex.layout.load(Ordering::Relaxed);
                if old != VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL {
                    let aspect = if tex.is_depth { 2 } else { 1 };
                    self.transition_image_raw(&mut st, tex.image, old, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, aspect);
                    tex.layout.store(VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, Ordering::Relaxed);
                }
            }
        }

        // Zero-allocation stack descriptor & vertex binding setup per draw call
        let mut vb_handles = [0u64; 16];
        let mut vb_offsets = [0u64; 16];
        let mut binding_descs = [(0u32, 0u32); 16];
        let mut vb_count = 0usize;
        for (slot_idx, vb_opt) in cmd.vbs.iter().enumerate() {
            if let Some(vb) = vb_opt {
                if vb_count >= 16 {
                    break;
                }
                match vb.src {
                    GpuBufferSource::Buffer(buf, off) => {
                        vb_handles[vb_count] = buf.buffer;
                        vb_offsets[vb_count] = off as u64;
                    }
                    GpuBufferSource::Slice(bytes) => {
                        let Some((buf, off)) = self.alloc_ring_locked(&mut st, bytes) else {
                            return;
                        };
                        vb_handles[vb_count] = buf;
                        vb_offsets[vb_count] = off;
                    }
                }
                binding_descs[vb_count] = (slot_idx as u32, vb.stride);
                vb_count += 1;
            }
        }
        // Always include static default binding at slot 15 if referenced by attributes (e.g. D3D9 FFP defaults)
        if vb_count < 16 && cmd.attrs.iter().any(|a| a.binding == 15) {
            vb_handles[vb_count] = self.default_buf;
            vb_offsets[vb_count] = 0;
            binding_descs[vb_count] = (15, 0);
            vb_count += 1;
        }

        let ib_info = if let Some((ref src, is_u16)) = cmd.ib {
            let (buf, off) = match *src {
                GpuBufferSource::Buffer(b, o) => (b.buffer, o as u64),
                GpuBufferSource::Slice(bytes) => {
                    let Some((b, o)) = self.alloc_ring_locked(&mut st, bytes) else {
                        return;
                    };
                    (b, o)
                }
            };
            Some((buf, off, if is_u16 { 0u32 } else { 1u32 }))
        } else {
            None
        };

        let default_cb = VkDescriptorBufferInfo {
            buffer: self.default_buf,
            offset: 48,
            range: 256,
        };
        let mut vs_cb_infos = [default_cb; 8];
        for (b, info) in vs_cb_infos.iter_mut().enumerate() {
            if let Some(bytes) = cmd.vs_cbs.get(b) {
                if !bytes.is_empty() {
                    let aligned_len = bytes.len().max(16);
                    let Some((buf, off)) = self.alloc_ring_locked_pad(&mut st, bytes, aligned_len) else {
                        return;
                    };
                    *info = VkDescriptorBufferInfo {
                        buffer: buf,
                        offset: off,
                        range: aligned_len as u64,
                    };
                }
            }
        }
        let mut ps_cb_infos = [default_cb; 8];
        for (b, info) in ps_cb_infos.iter_mut().enumerate() {
            if let Some(bytes) = cmd.ps_cbs.get(b) {
                if !bytes.is_empty() {
                    let aligned_len = bytes.len().max(16);
                    let Some((buf, off)) = self.alloc_ring_locked_pad(&mut st, bytes, aligned_len) else {
                        return;
                    };
                    *info = VkDescriptorBufferInfo {
                        buffer: buf,
                        offset: off,
                        range: aligned_len as u64,
                    };
                }
            }
        }

        // Ensure active render pass matches (rtv, dsv)
        let need_new_pass = match st.active_pass {
            Some((cid, did, _, _, _)) => cid != rtv_id || did != dsv_id,
            None => true,
        };
        let depth_fmt = cmd.dsv.map(|d| d.vk_format).unwrap_or(0);
        let rp = self.get_or_create_render_pass(&mut st, cmd.rtv.vk_format, depth_fmt);
        if need_new_pass {
            self.end_active_pass(&mut st);
            let old_c = cmd.rtv.layout.load(Ordering::Relaxed);
            if old_c != VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL {
                self.transition_image_raw(&mut st, cmd.rtv.image, old_c, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL, 1);
                cmd.rtv.layout.store(VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL, Ordering::Relaxed);
            }
            if let Some(dsv) = cmd.dsv {
                let old_d = dsv.layout.load(Ordering::Relaxed);
                if old_d != VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL {
                    self.transition_image_raw(&mut st, dsv.image, old_d, VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL, 2);
                    dsv.layout.store(VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL, Ordering::Relaxed);
                }
            }
            let dview = cmd.dsv.map(|d| d.view).unwrap_or(0);
            let fb = self.get_or_create_framebuffer(&mut st, cmd.rtv.view, dview, rp, cmd.rtv.width, cmd.rtv.height);
            let rpbi = VkRenderPassBeginInfo {
                s_type: 43,
                p_next: std::ptr::null(),
                render_pass: rp,
                framebuffer: fb,
                render_area: VkRect2D {
                    offset: [0, 0],
                    extent: [cmd.rtv.width, cmd.rtv.height],
                },
                clear_value_count: 0,
                p_clear_values: std::ptr::null(),
            };
            unsafe { (self.fns.cmd_begin_rp)(st.cmd_buf, &rpbi, 0) };
            st.active_pass = Some((rtv_id, dsv_id, cmd.rtv.width, cmd.rtv.height, rp));
        }

        let mut key_attrs = [GpuVertexAttr {
            location: 0,
            binding: 0,
            vk_format: 0,
            offset: 0,
        }; 16];
        let attr_count = cmd.attrs.len().min(16);
        key_attrs[..attr_count].copy_from_slice(&cmd.attrs[..attr_count]);
        let key = GraphicsPipelineKey {
            vs_hash: cmd.vs_hash,
            ps_hash: cmd.ps_hash,
            binding_count: vb_count as u8,
            bindings: binding_descs,
            attr_count: attr_count as u8,
            attrs: key_attrs,
            topology: map_topology(cmd.topology),
            polygon_mode: if self.fill_non_solid && cmd.raster.fill_mode == FillMode::Wireframe { 1 } else { 0 },
            cull_mode: match cmd.raster.cull_mode {
                CullMode::None => 0,
                CullMode::Front => 1,
                CullMode::Back => 2,
            },
            front_face: if cmd.raster.front_ccw { 0 } else { 1 }, // VK_FRONT_FACE_COUNTER_CLOCKWISE=0, CLOCKWISE=1
            depth_test: cmd.depth.test && cmd.dsv.is_some(),
            depth_write: cmd.depth.write && cmd.dsv.is_some(),
            depth_op: map_cmp_op(cmd.depth.func),
            blend_enable: cmd.blend.enable,
            src_col: map_blend_factor(cmd.blend.src_color),
            dst_col: map_blend_factor(cmd.blend.dst_color),
            src_alpha: map_blend_factor(cmd.blend.src_alpha),
            dst_alpha: map_blend_factor(cmd.blend.dst_alpha),
            write_mask: u32::from(cmd.blend.write_mask & 0xF),
            color_fmt: cmd.rtv.vk_format,
            depth_fmt,
        };
        let pipeline = self.get_or_create_graphics_pipeline(&mut st, key, cmd.vs_spirv, cmd.ps_spirv, rp);
        if pipeline == 0 {
            return;
        }

        let mut tex_infos = [VkDescriptorImageInfo {
            sampler: 0,
            image_view: self.default_img_view,
            image_layout: VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
        }; 16];
        let mut samp_infos = [VkDescriptorImageInfo {
            sampler: self.default_samp,
            image_view: 0,
            image_layout: VK_IMAGE_LAYOUT_UNDEFINED,
        }; 16];
        for t in 0..16 {
            if let Some(view) = cmd.textures.get(t).and_then(|o| *o).map(|tex| tex.view) {
                tex_infos[t].image_view = view;
            }
            if let Some(sd) = cmd.samplers.get(t) {
                samp_infos[t].sampler = self.get_or_create_sampler(&mut st, sd);
            }
        }
        let writes = [
            VkWriteDescriptorSet {
                s_type: 35,
                p_next: std::ptr::null(),
                dst_set: dset,
                dst_binding: 0,
                dst_array_element: 0,
                descriptor_count: 8,
                descriptor_type: VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER,
                p_image_info: std::ptr::null(),
                p_buffer_info: vs_cb_infos.as_ptr(),
                p_texel_buffer_view: std::ptr::null(),
            },
            VkWriteDescriptorSet {
                s_type: 35,
                p_next: std::ptr::null(),
                dst_set: dset,
                dst_binding: 8,
                dst_array_element: 0,
                descriptor_count: 8,
                descriptor_type: VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER,
                p_image_info: std::ptr::null(),
                p_buffer_info: ps_cb_infos.as_ptr(),
                p_texel_buffer_view: std::ptr::null(),
            },
            VkWriteDescriptorSet {
                s_type: 35,
                p_next: std::ptr::null(),
                dst_set: dset,
                dst_binding: 16,
                dst_array_element: 0,
                descriptor_count: 16,
                descriptor_type: VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE,
                p_image_info: tex_infos.as_ptr(),
                p_buffer_info: std::ptr::null(),
                p_texel_buffer_view: std::ptr::null(),
            },
            VkWriteDescriptorSet {
                s_type: 35,
                p_next: std::ptr::null(),
                dst_set: dset,
                dst_binding: 32,
                dst_array_element: 0,
                descriptor_count: 16,
                descriptor_type: VK_DESCRIPTOR_TYPE_SAMPLER,
                p_image_info: samp_infos.as_ptr(),
                p_buffer_info: std::ptr::null(),
                p_texel_buffer_view: std::ptr::null(),
            },
        ];

        unsafe {
            (self.fns.update_desc_sets)(self.device, writes.len() as u32, writes.as_ptr(), 0, std::ptr::null());
            if st.bound_pipeline != pipeline {
                (self.fns.cmd_bind_pipeline)(st.cmd_buf, 0, pipeline);
                st.bound_pipeline = pipeline;
            }
            (self.fns.cmd_bind_desc_sets)(st.cmd_buf, 0, self.pipe_layout, 0, 1, &dset, 0, std::ptr::null());
            for (k, &(slot, _)) in binding_descs[..vb_count].iter().enumerate() {
                (self.fns.cmd_bind_vbs)(st.cmd_buf, slot, 1, &vb_handles[k], &vb_offsets[k]);
            }
            // Vulkan 1.1 negative viewport height flips NDC Y cleanly to match Direct3D top-down clip space
            let (vx, vy, vw, vh, vzmin, vzmax) = cmd.viewport;
            let vp = VkViewport {
                x: vx,
                y: vy + vh,
                width: vw.max(1.0),
                height: -vh.max(1.0),
                min_depth: vzmin,
                max_depth: vzmax,
            };
            (self.fns.cmd_set_viewport)(st.cmd_buf, 0, 1, &vp);
            let sc = if let Some(r) = cmd.scissor {
                VkRect2D {
                    offset: [r[0].max(0), r[1].max(0)],
                    extent: [(r[2] - r[0]).max(0) as u32, (r[3] - r[1]).max(0) as u32],
                }
            } else {
                VkRect2D {
                    offset: [0, 0],
                    extent: [cmd.rtv.width, cmd.rtv.height],
                }
            };
            (self.fns.cmd_set_scissor)(st.cmd_buf, 0, 1, &sc);

            if let Some((ib_buf, ib_off, idx_ty)) = ib_info {
                (self.fns.cmd_bind_ib)(st.cmd_buf, ib_buf, ib_off, idx_ty);
                (self.fns.cmd_draw_indexed)(
                    st.cmd_buf,
                    cmd.count,
                    cmd.instance_count.max(1),
                    cmd.first_index,
                    cmd.vertex_offset,
                    cmd.first_instance,
                );
            } else {
                (self.fns.cmd_draw)(
                    st.cmd_buf,
                    cmd.count,
                    cmd.instance_count.max(1),
                    cmd.first_vertex,
                    cmd.first_instance,
                );
            }
        }
        st.draw_count += 1;
    }

    pub fn dispatch_compute(&self, cmd: &GpuComputeCmd<'_>) {
        if cmd.groups[0] == 0 || cmd.groups[1] == 0 || cmd.groups[2] == 0 {
            return;
        }
        let mut st = self.rec.lock().unwrap();
        self.end_active_pass(&mut st);
        self.ensure_recording(&mut st);
        for tex in cmd.textures.iter().flatten() {
            let old = tex.layout.load(Ordering::Relaxed);
            if old != VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL {
                self.transition_image_raw(&mut st, tex.image, old, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, 1);
                tex.layout.store(VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, Ordering::Relaxed);
            }
        }
        let pipe = self.get_or_create_compute_pipeline(&mut st, cmd.cs_hash, cmd.cs_spirv);
        if pipe == 0 {
            return;
        }
        let Some(dset) = self.alloc_desc_set(&mut st) else {
            return;
        };
        let mut cb_infos = Vec::with_capacity(8);
        for b in 0..8 {
            if let Some(bytes) = cmd.cbs.get(b) {
                if !bytes.is_empty() {
                    let aligned_len = bytes.len().max(16);
                    let Some((buf, off)) = self.alloc_ring_locked_pad(&mut st, bytes, aligned_len) else {
                        return;
                    };
                    cb_infos.push(VkDescriptorBufferInfo {
                        buffer: buf,
                        offset: off,
                        range: aligned_len as u64,
                    });
                    continue;
                }
            }
            cb_infos.push(VkDescriptorBufferInfo {
                buffer: self.default_buf,
                offset: 48,
                range: 256,
            });
        }
        let mut uav_infos = Vec::with_capacity(8);
        for u in 0..8 {
            if let Some(Some(buf)) = cmd.uavs.get(u) {
                uav_infos.push(VkDescriptorBufferInfo {
                    buffer: buf.buffer,
                    offset: 0,
                    range: buf.size as u64,
                });
            } else {
                uav_infos.push(VkDescriptorBufferInfo {
                    buffer: self.default_buf,
                    offset: 48,
                    range: 256,
                });
            }
        }
        let mut tex_infos = Vec::with_capacity(16);
        let mut samp_infos = Vec::with_capacity(16);
        for t in 0..16 {
            let view = cmd
                .textures
                .get(t)
                .and_then(|o| *o)
                .map(|tex| tex.view)
                .unwrap_or(self.default_img_view);
            tex_infos.push(VkDescriptorImageInfo {
                sampler: 0,
                image_view: view,
                image_layout: VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
            });
            let s = cmd
                .samplers
                .get(t)
                .map(|sd| self.get_or_create_sampler(&mut st, sd))
                .unwrap_or(self.default_samp);
            samp_infos.push(VkDescriptorImageInfo {
                sampler: s,
                image_view: 0,
                image_layout: VK_IMAGE_LAYOUT_UNDEFINED,
            });
        }
        let writes = [
            VkWriteDescriptorSet {
                s_type: 35,
                p_next: std::ptr::null(),
                dst_set: dset,
                dst_binding: 0,
                dst_array_element: 0,
                descriptor_count: 8,
                descriptor_type: VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER,
                p_image_info: std::ptr::null(),
                p_buffer_info: cb_infos.as_ptr(),
                p_texel_buffer_view: std::ptr::null(),
            },
            VkWriteDescriptorSet {
                s_type: 35,
                p_next: std::ptr::null(),
                dst_set: dset,
                dst_binding: 16,
                dst_array_element: 0,
                descriptor_count: 16,
                descriptor_type: VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE,
                p_image_info: tex_infos.as_ptr(),
                p_buffer_info: std::ptr::null(),
                p_texel_buffer_view: std::ptr::null(),
            },
            VkWriteDescriptorSet {
                s_type: 35,
                p_next: std::ptr::null(),
                dst_set: dset,
                dst_binding: 32,
                dst_array_element: 0,
                descriptor_count: 16,
                descriptor_type: VK_DESCRIPTOR_TYPE_SAMPLER,
                p_image_info: samp_infos.as_ptr(),
                p_buffer_info: std::ptr::null(),
                p_texel_buffer_view: std::ptr::null(),
            },
            VkWriteDescriptorSet {
                s_type: 35,
                p_next: std::ptr::null(),
                dst_set: dset,
                dst_binding: 48,
                dst_array_element: 0,
                descriptor_count: 8,
                descriptor_type: VK_DESCRIPTOR_TYPE_STORAGE_BUFFER,
                p_image_info: std::ptr::null(),
                p_buffer_info: uav_infos.as_ptr(),
                p_texel_buffer_view: std::ptr::null(),
            },
        ];
        unsafe {
            (self.fns.update_desc_sets)(self.device, writes.len() as u32, writes.as_ptr(), 0, std::ptr::null());
            (self.fns.cmd_bind_pipeline)(st.cmd_buf, 1, pipe); // COMPUTE=1
            (self.fns.cmd_bind_desc_sets)(st.cmd_buf, 1, self.pipe_layout, 0, 1, &dset, 0, std::ptr::null());
            (self.fns.cmd_dispatch)(st.cmd_buf, cmd.groups[0], cmd.groups[1], cmd.groups[2]);
            let mb = VkMemoryBarrier {
                s_type: 46,
                p_next: std::ptr::null(),
                src_access_mask: 0x0020, // SHADER_WRITE_BIT
                dst_access_mask: 0x4000 | 0x0800 | 0x0010, // HOST_READ | TRANSFER_READ | SHADER_READ
            };
            (self.fns.cmd_pipeline_barrier)(st.cmd_buf, 0x0800, 0x5800, 0, 1, &mb, 0, std::ptr::null(), 0, std::ptr::null());
        }
    }

    pub fn flush(&self) {
        let mut st = self.rec.lock().unwrap();
        self.flush_locked(&mut st);
    }

    // ---------------------------------------------------------------- Internal Recorder Helpers

    fn ensure_recording(&self, st: &mut RecorderState) {
        if !st.recording {
            let bi = VkCommandBufferBeginInfo {
                s_type: 42,
                p_next: std::ptr::null(),
                flags: 0x1, // ONE_TIME_SUBMIT_BIT
                p_inheritance_info: std::ptr::null(),
            };
            unsafe { (self.fns.begin_cmd_buf)(st.cmd_buf, &bi) };
            st.recording = true;
            st.bound_pipeline = 0;
        }
    }

    fn end_active_pass(&self, st: &mut RecorderState) {
        if st.active_pass.take().is_some() {
            unsafe { (self.fns.cmd_end_rp)(st.cmd_buf) };
        }
    }

    fn prepare_slot(&self, st: &mut RecorderState, next_slot: usize) {
        let s = next_slot & 1;
        if st.in_flight[s] {
            unsafe {
                (self.fns.wait_fences)(self.device, 1, &st.fences[s], 1, u64::MAX);
                (self.fns.reset_fences)(self.device, 1, &st.fences[s]);
                (self.fns.reset_cmd_buf)(st.cmd_bufs[s], 0);
                (self.fns.reset_desc_pool)(self.device, st.desc_pools[s], 0);
            }
            st.in_flight[s] = false;
        }
        st.slot = s;
        st.cmd_buf = st.cmd_bufs[s];
        st.fence = st.fences[s];
        st.desc_pool = st.desc_pools[s];
        st.ring_base = s * RING_HALF_SIZE;
        st.ring_offset = st.ring_base;
        st.draw_count = 0;
        st.bound_pipeline = 0;
    }

    fn flush_locked(&self, st: &mut RecorderState) {
        if st.recording {
            self.end_active_pass(st);
            let cur = st.slot;
            unsafe {
                (self.fns.end_cmd_buf)(st.cmd_buf);
                let si = VkSubmitInfo {
                    s_type: 4,
                    p_next: std::ptr::null(),
                    wait_semaphore_count: 0,
                    p_wait_semaphores: std::ptr::null(),
                    p_wait_dst_stage_mask: std::ptr::null(),
                    command_buffer_count: 1,
                    p_command_buffers: &st.cmd_buf,
                    signal_semaphore_count: 0,
                    p_signal_semaphores: std::ptr::null(),
                };
                (self.fns.queue_submit)(self.queue, 1, &si, st.fence);
            }
            st.in_flight[cur] = true;
            st.recording = false;
        }
        for s in 0..FRAMES_IN_FLIGHT {
            if st.in_flight[s] {
                unsafe {
                    (self.fns.wait_fences)(self.device, 1, &st.fences[s], 1, u64::MAX);
                    (self.fns.reset_fences)(self.device, 1, &st.fences[s]);
                    (self.fns.reset_cmd_buf)(st.cmd_bufs[s], 0);
                    (self.fns.reset_desc_pool)(self.device, st.desc_pools[s], 0);
                }
                st.in_flight[s] = false;
            }
        }
        st.ring_offset = st.ring_base;
        st.draw_count = 0;
        st.bound_pipeline = 0;
    }

    fn alloc_ring_locked(&self, st: &mut RecorderState, data: &[u8]) -> Option<(u64, u64)> {
        self.alloc_ring_locked_pad(st, data, data.len().max(16))
    }

    fn alloc_ring_zeros(&self, st: &mut RecorderState, size: usize) -> Option<(u64, u64)> {
        let aligned = (size + 255) & !255;
        if st.ring_offset + aligned > st.ring_base + RING_HALF_SIZE {
            self.flush_locked(st);
            self.ensure_recording(st);
            if aligned > RING_HALF_SIZE {
                return None;
            }
        }
        let off = st.ring_offset;
        st.ring_offset += aligned;
        Some((st.ring_buf, off as u64))
    }

    fn alloc_ring_locked_pad(&self, st: &mut RecorderState, data: &[u8], total: usize) -> Option<(u64, u64)> {
        let aligned = (total.max(data.len()) + 255) & !255;
        if st.ring_offset + aligned > st.ring_base + RING_HALF_SIZE {
            self.flush_locked(st);
            self.ensure_recording(st);
            if aligned > RING_HALF_SIZE {
                return None;
            }
        }
        let off = st.ring_offset;
        st.ring_offset += aligned;
        unsafe {
            if !data.is_empty() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), st.ring_ptr.add(off), data.len());
            }
            if total > data.len() {
                std::ptr::write_bytes(st.ring_ptr.add(off + data.len()), 0, total - data.len());
            }
        }
        Some((st.ring_buf, off as u64))
    }

    fn alloc_desc_set(&self, st: &mut RecorderState) -> Option<u64> {
        let ai = VkDescriptorSetAllocateInfo {
            s_type: 34,
            p_next: std::ptr::null(),
            descriptor_pool: st.desc_pool,
            descriptor_set_count: 1,
            p_set_layouts: &self.desc_layout,
        };
        let mut set = 0u64;
        let res = unsafe { (self.fns.alloc_desc_sets)(self.device, &ai, &mut set) };
        if res == VK_SUCCESS {
            return Some(set);
        }
        // Pool full: flush batch cleanly and retry once.
        self.flush_locked(st);
        self.ensure_recording(st);
        let res2 = unsafe { (self.fns.alloc_desc_sets)(self.device, &ai, &mut set) };
        if res2 == VK_SUCCESS { Some(set) } else { None }
    }

    fn transition_image_raw(&self, st: &mut RecorderState, image: u64, old: u32, new: u32, aspect: u32) {
        if old == new {
            return;
        }
        let src_access = match old {
            VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL => 0x0100 | 0x0080,
            VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL => 0x0400 | 0x0200,
            VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL => 0x1000,
            VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL => 0x0800,
            VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL => 0x0020,
            _ => 0,
        };
        let dst_access = match new {
            VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL => 0x0100 | 0x0080,
            VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL => 0x0400 | 0x0200,
            VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL => 0x1000,
            VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL => 0x0800,
            VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL => 0x0020,
            _ => 0,
        };
        let barrier = VkImageMemoryBarrier {
            s_type: 45,
            p_next: std::ptr::null(),
            src_access_mask: src_access,
            dst_access_mask: dst_access,
            old_layout: old,
            new_layout: new,
            src_qfi: u32::MAX,
            dst_qfi: u32::MAX,
            image,
            subresource_range: VkImageSubresourceRange {
                aspect_mask: aspect,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            },
        };
        unsafe {
            (self.fns.cmd_pipeline_barrier)(
                st.cmd_buf,
                0x2000 | 0x0400 | 0x0100 | 0x1000 | 0x0080, // ALL_COMMANDS conservative src
                0x2000 | 0x0400 | 0x0100 | 0x1000 | 0x0080,
                0,
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                1,
                &barrier,
            );
        }
    }

    fn get_or_create_render_pass(&self, st: &mut RecorderState, color_fmt: u32, depth_fmt: u32) -> u64 {
        if let Some(&rp) = st.render_passes.get(&(color_fmt, depth_fmt)) {
            return rp;
        }
        let mut atts = vec![VkAttachmentDescription {
            flags: 0,
            format: color_fmt,
            samples: 1,
            load_op: 0,  // LOAD
            store_op: 0, // STORE
            stencil_load_op: 2,
            stencil_store_op: 1,
            initial_layout: VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
            final_layout: VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        }];
        if depth_fmt != 0 {
            atts.push(VkAttachmentDescription {
                flags: 0,
                format: depth_fmt,
                samples: 1,
                load_op: 0,
                store_op: 0,
                stencil_load_op: 2,
                stencil_store_op: 1,
                initial_layout: VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                final_layout: VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
            });
        }
        let col_ref = VkAttachmentReference {
            attachment: 0,
            layout: VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        };
        let ds_ref = VkAttachmentReference {
            attachment: 1,
            layout: VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
        };
        let subpass = VkSubpassDescription {
            flags: 0,
            pipeline_bind_point: 0,
            input_attachment_count: 0,
            p_input_attachments: std::ptr::null(),
            color_attachment_count: 1,
            p_color_attachments: &col_ref,
            p_resolve_attachments: std::ptr::null(),
            p_depth_stencil_attachment: if depth_fmt != 0 { &ds_ref } else { std::ptr::null() },
            preserve_attachment_count: 0,
            p_preserve_attachments: std::ptr::null(),
        };
        let rpci = VkRenderPassCreateInfo {
            s_type: 38,
            p_next: std::ptr::null(),
            flags: 0,
            attachment_count: atts.len() as u32,
            p_attachments: atts.as_ptr(),
            subpass_count: 1,
            p_subpasses: &subpass,
            dependency_count: 0,
            p_dependencies: std::ptr::null(),
        };
        let mut rp = 0u64;
        unsafe { (self.fns.create_render_pass)(self.device, &rpci, std::ptr::null(), &mut rp) };
        st.render_passes.insert((color_fmt, depth_fmt), rp);
        rp
    }

    fn get_or_create_framebuffer(
        &self,
        st: &mut RecorderState,
        cview: u64,
        dview: u64,
        rp: u64,
        w: u32,
        h: u32,
    ) -> u64 {
        if let Some(&fb) = st.framebuffers.get(&(cview, dview, rp)) {
            return fb;
        }
        let views = if dview != 0 { vec![cview, dview] } else { vec![cview] };
        let fbci = VkFramebufferCreateInfo {
            s_type: 37,
            p_next: std::ptr::null(),
            flags: 0,
            render_pass: rp,
            attachment_count: views.len() as u32,
            p_attachments: views.as_ptr(),
            width: w,
            height: h,
            layers: 1,
        };
        let mut fb = 0u64;
        unsafe { (self.fns.create_framebuffer)(self.device, &fbci, std::ptr::null(), &mut fb) };
        st.framebuffers.insert((cview, dview, rp), fb);
        fb
    }

    fn get_or_create_shader(&self, st: &mut RecorderState, hash: u64, spirv: &[u32]) -> u64 {
        if let Some(&m) = st.shader_modules.get(&hash) {
            return m;
        }
        let ci = VkShaderModuleCreateInfo {
            s_type: 16,
            p_next: std::ptr::null(),
            flags: 0,
            code_size: std::mem::size_of_val(spirv),
            p_code: spirv.as_ptr(),
        };
        let mut m = 0u64;
        unsafe { (self.fns.create_shader_module)(self.device, &ci, std::ptr::null(), &mut m) };
        st.shader_modules.insert(hash, m);
        m
    }

    fn get_or_create_sampler(&self, st: &mut RecorderState, sd: &SamplerDesc) -> u64 {
        let f = u8::from(sd.filter == FilterMode::Linear);
        let u = match sd.address_u {
            AddressMode::Wrap => 0,
            AddressMode::Clamp => 2,
            AddressMode::Mirror => 1,
        };
        let v = match sd.address_v {
            AddressMode::Wrap => 0,
            AddressMode::Clamp => 2,
            AddressMode::Mirror => 1,
        };
        if let Some(&s) = st.samplers.get(&(f, u, v)) {
            return s;
        }
        let sci = VkSamplerCreateInfo {
            s_type: 31,
            p_next: std::ptr::null(),
            flags: 0,
            mag_filter: u32::from(f),
            min_filter: u32::from(f),
            mipmap_mode: u32::from(f),
            address_u: u32::from(u),
            address_v: u32::from(v),
            address_w: u32::from(u),
            mip_lod_bias: 0.0,
            anisotropy_enable: 0,
            max_anisotropy: 1.0,
            compare_enable: 0,
            compare_op: 0,
            min_lod: 0.0,
            max_lod: 1000.0,
            border_color: 0,
            unnormalized_coordinates: 0,
        };
        let mut s = 0u64;
        unsafe { (self.fns.create_sampler)(self.device, &sci, std::ptr::null(), &mut s) };
        st.samplers.insert((f, u, v), s);
        s
    }

    fn get_or_create_graphics_pipeline(
        &self,
        st: &mut RecorderState,
        key: GraphicsPipelineKey,
        vs_spirv: &[u32],
        ps_spirv: &[u32],
        rp: u64,
    ) -> u64 {
        if let Some(&p) = st.pipelines.get(&key) {
            return p;
        }
        let vs_mod = self.get_or_create_shader(st, key.vs_hash, vs_spirv);
        let ps_mod = self.get_or_create_shader(st, key.ps_hash, ps_spirv);
        if vs_mod == 0 || ps_mod == 0 {
            return 0;
        }
        let main_name = c"main".as_ptr();
        let stages = [
            VkPipelineShaderStageCreateInfo {
                s_type: 18,
                p_next: std::ptr::null(),
                flags: 0,
                stage: VK_SHADER_STAGE_VERTEX_BIT,
                module: vs_mod,
                p_name: main_name,
                p_specialization_info: std::ptr::null(),
            },
            VkPipelineShaderStageCreateInfo {
                s_type: 18,
                p_next: std::ptr::null(),
                flags: 0,
                stage: VK_SHADER_STAGE_FRAGMENT_BIT,
                module: ps_mod,
                p_name: main_name,
                p_specialization_info: std::ptr::null(),
            },
        ];
        let v_bindings: Vec<VkVertexInputBindingDescription> = key.bindings[..key.binding_count as usize]
            .iter()
            .map(|&(b, s)| VkVertexInputBindingDescription {
                binding: b,
                stride: s,
                input_rate: 0,
            })
            .collect();
        let v_attrs: Vec<VkVertexInputAttributeDescription> = key.attrs[..key.attr_count as usize]
            .iter()
            .map(|a| VkVertexInputAttributeDescription {
                location: a.location,
                binding: a.binding,
                format: a.vk_format,
                offset: a.offset,
            })
            .collect();
        let vi = VkPipelineVertexInputStateCreateInfo {
            s_type: 19,
            p_next: std::ptr::null(),
            flags: 0,
            vertex_binding_description_count: v_bindings.len() as u32,
            p_vertex_binding_descriptions: v_bindings.as_ptr(),
            vertex_attribute_description_count: v_attrs.len() as u32,
            p_vertex_attribute_descriptions: v_attrs.as_ptr(),
        };
        let ia = VkPipelineInputAssemblyStateCreateInfo {
            s_type: 20,
            p_next: std::ptr::null(),
            flags: 0,
            topology: key.topology,
            primitive_restart_enable: 0,
        };
        let vp_state = VkPipelineViewportStateCreateInfo {
            s_type: 22,
            p_next: std::ptr::null(),
            flags: 0,
            viewport_count: 1,
            p_viewports: std::ptr::null(),
            scissor_count: 1,
            p_scissors: std::ptr::null(),
        };
        let rast = VkPipelineRasterizationStateCreateInfo {
            s_type: 23,
            p_next: std::ptr::null(),
            flags: 0,
            depth_clamp_enable: 0,
            rasterizer_discard_enable: 0,
            polygon_mode: key.polygon_mode,
            cull_mode: key.cull_mode,
            front_face: key.front_face,
            depth_bias_enable: 0,
            depth_bias_constant_factor: 0.0,
            depth_bias_clamp: 0.0,
            depth_bias_slope_factor: 0.0,
            line_width: 1.0,
        };
        let msaa = VkPipelineMultisampleStateCreateInfo {
            s_type: 24,
            p_next: std::ptr::null(),
            flags: 0,
            rasterization_samples: 1,
            sample_shading_enable: 0,
            min_sample_shading: 0.0,
            p_sample_mask: std::ptr::null(),
            alpha_to_coverage_enable: 0,
            alpha_to_one_enable: 0,
        };
        let ds = VkPipelineDepthStencilStateCreateInfo {
            s_type: 25,
            p_next: std::ptr::null(),
            flags: 0,
            depth_test_enable: u32::from(key.depth_test),
            depth_write_enable: u32::from(key.depth_write),
            depth_compare_op: key.depth_op,
            depth_bounds_test_enable: 0,
            stencil_test_enable: 0,
            front: VkStencilOpState::default(),
            back: VkStencilOpState::default(),
            min_depth_bounds: 0.0,
            max_depth_bounds: 1.0,
        };
        let cb_att = VkPipelineColorBlendAttachmentState {
            blend_enable: u32::from(key.blend_enable),
            src_color_blend_factor: key.src_col,
            dst_color_blend_factor: key.dst_col,
            color_blend_op: 0, // ADD
            src_alpha_blend_factor: key.src_alpha,
            dst_alpha_blend_factor: key.dst_alpha,
            alpha_blend_op: 0,
            color_write_mask: key.write_mask,
        };
        let cb = VkPipelineColorBlendStateCreateInfo {
            s_type: 26,
            p_next: std::ptr::null(),
            flags: 0,
            logic_op_enable: 0,
            logic_op: 0,
            attachment_count: 1,
            p_attachments: &cb_att,
            blend_constants: [0.0; 4],
        };
        let dyn_states = [0u32, 1u32]; // VIEWPORT, SCISSOR
        let dyn_ci = VkPipelineDynamicStateCreateInfo {
            s_type: 27,
            p_next: std::ptr::null(),
            flags: 0,
            dynamic_state_count: 2,
            p_dynamic_states: dyn_states.as_ptr(),
        };
        let gpci = VkGraphicsPipelineCreateInfo {
            s_type: 28,
            p_next: std::ptr::null(),
            flags: 0,
            stage_count: 2,
            p_stages: stages.as_ptr(),
            p_vertex_input_state: &vi,
            p_input_assembly_state: &ia,
            p_tessellation_state: std::ptr::null(),
            p_viewport_state: &vp_state,
            p_rasterization_state: &rast,
            p_multisample_state: &msaa,
            p_depth_stencil_state: &ds,
            p_color_blend_state: &cb,
            p_dynamic_state: &dyn_ci,
            layout: self.pipe_layout,
            render_pass: rp,
            subpass: 0,
            base_pipeline_handle: 0,
            base_pipeline_index: -1,
        };
        let mut pipe = 0u64;
        let res = unsafe { (self.fns.create_graphics_pipelines)(self.device, self.pipe_cache, 1, &gpci, std::ptr::null(), &mut pipe) };
        if res == VK_SUCCESS {
            st.pipelines.insert(key, pipe);
            pipe
        } else {
            0
        }
    }

    fn get_or_create_compute_pipeline(&self, st: &mut RecorderState, hash: u64, cs_spirv: &[u32]) -> u64 {
        if let Some(&p) = st.compute_pipelines.get(&hash) {
            return p;
        }
        let cs_mod = self.get_or_create_shader(st, hash, cs_spirv);
        if cs_mod == 0 {
            return 0;
        }
        let cpci = VkComputePipelineCreateInfo {
            s_type: 29,
            p_next: std::ptr::null(),
            flags: 0,
            stage: VkPipelineShaderStageCreateInfo {
                s_type: 18,
                p_next: std::ptr::null(),
                flags: 0,
                stage: VK_SHADER_STAGE_COMPUTE_BIT,
                module: cs_mod,
                p_name: c"main".as_ptr(),
                p_specialization_info: std::ptr::null(),
            },
            layout: self.pipe_layout,
            base_pipeline_handle: 0,
            base_pipeline_index: -1,
        };
        let mut pipe = 0u64;
        let res = unsafe { (self.fns.create_compute_pipelines)(self.device, self.pipe_cache, 1, &cpci, std::ptr::null(), &mut pipe) };
        if res == VK_SUCCESS {
            st.compute_pipelines.insert(hash, pipe);
            pipe
        } else {
            0
        }
    }
}

// ---------------------------------------------------------------- GpuSwapchain

impl GpuSwapchain {
    pub fn new(ctx: &Arc<GpuContext>, hwnd: usize, width: u32, height: u32, vsync: bool) -> Option<Self> {
        if hwnd == 0 || !ctx.surface_ext || display::is_headless() {
            return None;
        }
        let (dpy, xwin) = user::native_x11_window(hwnd)?;
        let create_xlib = ctx.fns.create_xlib_surface?;
        let get_sup = ctx.fns.get_surface_support?;
        let xci = VkXlibSurfaceCreateInfoKHR {
            s_type: 1000004000,
            p_next: std::ptr::null(),
            flags: 0,
            dpy,
            window: xwin,
        };
        let mut surface = 0u64;
        if unsafe { create_xlib(ctx.instance, &xci, std::ptr::null(), &mut surface) } != VK_SUCCESS {
            return None;
        }
        let mut supported = 0u32;
        if unsafe { get_sup(ctx.phys, ctx.qfi, surface, &mut supported) } != VK_SUCCESS || supported == 0 {
            if let Some(ds) = ctx.fns.destroy_surface {
                unsafe { ds(ctx.instance, surface, std::ptr::null()) };
            }
            return None;
        }
        let sci = VkSemaphoreCreateInfo { s_type: 9, p_next: std::ptr::null(), flags: 0 };
        let mut img_avail_sems = [0u64; FRAMES_IN_FLIGHT];
        for sem in &mut img_avail_sems {
            unsafe { (ctx.fns.create_semaphore)(ctx.device, &sci, std::ptr::null(), sem) };
        }
        let mut sc = Self {
            ctx: Arc::clone(ctx),
            hwnd,
            surface,
            swapchain: 0,
            sc_format: VK_FORMAT_B8G8R8A8_UNORM,
            sc_width: width.max(1),
            sc_height: height.max(1),
            last_win_sz: (width.max(1), height.max(1)),
            vsync,
            sc_images: Vec::new(),
            sc_layouts: Vec::new(),
            img_avail_sems,
            render_done_sems: Vec::new(),
            needs_resize: true,
        };
        sc.recreate(width.max(1), height.max(1), vsync);
        if sc.swapchain == 0 { None } else { Some(sc) }
    }

    pub fn mark_resized(&mut self, width: u32, height: u32) {
        self.sc_width = width.max(1);
        self.sc_height = height.max(1);
        self.needs_resize = true;
    }

    fn recreate(&mut self, width: u32, height: u32, vsync: bool) {
        self.ctx.flush();
        unsafe { (self.ctx.fns.device_wait_idle)(self.ctx.device) };
        for sem in self.render_done_sems.drain(..) {
            if sem != 0 {
                unsafe { (self.ctx.fns.destroy_semaphore)(self.ctx.device, sem, std::ptr::null()) };
            }
        }
        let (Some(get_caps), Some(get_fmts), Some(get_pmodes), Some(create_sc), Some(get_imgs)) = (
            self.ctx.fns.get_surface_caps,
            self.ctx.fns.get_surface_formats,
            self.ctx.fns.get_surface_present_modes,
            self.ctx.fns.create_swapchain,
            self.ctx.fns.get_swapchain_images,
        ) else {
            return;
        };
        let mut caps = VkSurfaceCapabilitiesKHR::default();
        if unsafe { get_caps(self.ctx.phys, self.surface, &mut caps) } != VK_SUCCESS {
            return;
        }
        let mut fcnt = 0u32;
        unsafe { get_fmts(self.ctx.phys, self.surface, &mut fcnt, std::ptr::null_mut()) };
        let mut fmts = vec![0u32; (fcnt as usize) * 2];
        if fcnt > 0 {
            unsafe { get_fmts(self.ctx.phys, self.surface, &mut fcnt, fmts.as_mut_ptr()) };
        }
        let mut chosen_fmt = fmts.first().copied().unwrap_or(VK_FORMAT_B8G8R8A8_UNORM);
        let mut chosen_cs = fmts.get(1).copied().unwrap_or(0);
        for pair in fmts.as_chunks::<2>().0 {
            if pair[0] == VK_FORMAT_B8G8R8A8_UNORM || pair[0] == VK_FORMAT_R8G8B8A8_UNORM {
                chosen_fmt = pair[0];
                chosen_cs = pair[1];
                break;
            }
        }
        let mut mcnt = 0u32;
        unsafe { get_pmodes(self.ctx.phys, self.surface, &mut mcnt, std::ptr::null_mut()) };
        let mut modes = vec![2u32; mcnt.max(1) as usize];
        if mcnt > 0 {
            unsafe { get_pmodes(self.ctx.phys, self.surface, &mut mcnt, modes.as_mut_ptr()) };
        }
        let chosen_mode = if !vsync && modes.contains(&0) {
            0 // IMMEDIATE
        } else if !vsync && modes.contains(&1) {
            1 // MAILBOX
        } else {
            2 // FIFO
        };
        let ext = if caps.current_extent[0] != u32::MAX && caps.current_extent[0] > 0 {
            caps.current_extent
        } else {
            [
                width.clamp(caps.min_image_extent[0].max(1), caps.max_image_extent[0].max(1)),
                height.clamp(caps.min_image_extent[1].max(1), caps.max_image_extent[1].max(1)),
            ]
        };
        let min_imgs = (caps.min_image_count + 1)
            .min(if caps.max_image_count > 0 { caps.max_image_count } else { 4 })
            .max(caps.min_image_count);
        let old_sc = self.swapchain;
        let ci = VkSwapchainCreateInfoKHR {
            s_type: 1000001000,
            p_next: std::ptr::null(),
            flags: 0,
            surface: self.surface,
            min_image_count: min_imgs,
            image_format: chosen_fmt,
            image_color_space: chosen_cs,
            image_extent: ext,
            image_array_layers: 1,
            image_usage: VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT,
            image_sharing_mode: 0,
            qfi_count: 0,
            p_qfis: std::ptr::null(),
            pre_transform: caps.current_transform,
            composite_alpha: 1, // OPAQUE_BIT_KHR
            present_mode: chosen_mode,
            clipped: 1,
            old_swapchain: old_sc,
        };
        let mut new_sc = 0u64;
        if unsafe { create_sc(self.ctx.device, &ci, std::ptr::null(), &mut new_sc) } != VK_SUCCESS {
            return;
        }
        if old_sc != 0 {
            if let Some(ds) = self.ctx.fns.destroy_swapchain {
                unsafe { ds(self.ctx.device, old_sc, std::ptr::null()) };
            }
        }
        let mut icnt = 0u32;
        unsafe { get_imgs(self.ctx.device, new_sc, &mut icnt, std::ptr::null_mut()) };
        let mut imgs = vec![0u64; icnt as usize];
        unsafe { get_imgs(self.ctx.device, new_sc, &mut icnt, imgs.as_mut_ptr()) };
        let sci = VkSemaphoreCreateInfo { s_type: 9, p_next: std::ptr::null(), flags: 0 };
        for _ in 0..imgs.len() {
            let mut sem = 0u64;
            unsafe { (self.ctx.fns.create_semaphore)(self.ctx.device, &sci, std::ptr::null(), &mut sem) };
            self.render_done_sems.push(sem);
        }
        self.swapchain = new_sc;
        self.sc_format = chosen_fmt;
        self.sc_width = ext[0];
        self.sc_height = ext[1];
        self.last_win_sz = (width.max(1), height.max(1));
        self.vsync = vsync;
        self.sc_layouts = vec![VK_IMAGE_LAYOUT_UNDEFINED; imgs.len()];
        self.sc_images = imgs;
        self.needs_resize = false;
    }

    pub fn present(&mut self, color_tex: &GpuTexture2D, sync_interval: u32) {
        let vsync = sync_interval > 0;
        let win_raw = user::window_size(self.hwnd).unwrap_or(self.last_win_sz);
        let win_sz = (win_raw.0.max(1), win_raw.1.max(1));
        if self.needs_resize || vsync != self.vsync || win_sz != self.last_win_sz {
            self.recreate(win_sz.0, win_sz.1, vsync);
        }
        let (Some(acq), Some(pres)) = (self.ctx.fns.acquire_next_image, self.ctx.fns.queue_present) else {
            return;
        };
        let cur_slot = {
            let mut st = self.ctx.rec.lock().unwrap();
            let s = st.slot;
            if st.in_flight[s] {
                self.ctx.prepare_slot(&mut st, s);
            }
            s
        };
        let acq_sem = self.img_avail_sems[cur_slot];
        let mut idx = 0u32;
        let res = unsafe { acq(self.ctx.device, self.swapchain, u64::MAX, acq_sem, 0, &mut idx) };
        if res == VK_ERROR_OUT_OF_DATE_KHR {
            self.recreate(win_sz.0, win_sz.1, vsync);
            if unsafe { acq(self.ctx.device, self.swapchain, u64::MAX, acq_sem, 0, &mut idx) } < 0 {
                return;
            }
        } else if res < 0 && res != VK_SUBOPTIMAL_KHR {
            return;
        }

        let sc_img = self.sc_images[idx as usize];
        let done_sem = self.render_done_sems[idx as usize];
        let mut st = self.ctx.rec.lock().unwrap();
        self.ctx.end_active_pass(&mut st);
        self.ctx.ensure_recording(&mut st);
        let src_old = color_tex.layout.load(Ordering::Relaxed);
        self.ctx.transition_image_raw(&mut st, color_tex.image, src_old, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, 1);
        color_tex.layout.store(VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, Ordering::Relaxed);
        self.ctx.transition_image_raw(&mut st, sc_img, self.sc_layouts[idx as usize], VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 1);
        let blit = VkImageBlit {
            src_subresource: VkImageSubresourceLayers { aspect_mask: 1, mip_level: 0, base_array_layer: 0, layer_count: 1 },
            src_offsets: [[0, 0, 0], [color_tex.width as i32, color_tex.height as i32, 1]],
            dst_subresource: VkImageSubresourceLayers { aspect_mask: 1, mip_level: 0, base_array_layer: 0, layer_count: 1 },
            dst_offsets: [[0, 0, 0], [self.sc_width as i32, self.sc_height as i32, 1]],
        };
        unsafe {
            (self.ctx.fns.cmd_blit_img)(
                st.cmd_buf,
                color_tex.image,
                VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
                sc_img,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                1,
                &blit,
                1, // LINEAR filter if resized
            );
        }
        self.ctx.transition_image_raw(
            &mut st,
            sc_img,
            VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
            VK_IMAGE_LAYOUT_PRESENT_SRC_KHR,
            1,
        );
        self.sc_layouts[idx as usize] = VK_IMAGE_LAYOUT_PRESENT_SRC_KHR;
        let submit_slot = st.slot;
        unsafe {
            (self.ctx.fns.end_cmd_buf)(st.cmd_buf);
            let wait_stage = 0x0000_1000u32; // TRANSFER_BIT
            let si = VkSubmitInfo {
                s_type: 4,
                p_next: std::ptr::null(),
                wait_semaphore_count: 1,
                p_wait_semaphores: &acq_sem,
                p_wait_dst_stage_mask: &wait_stage,
                command_buffer_count: 1,
                p_command_buffers: &st.cmd_buf,
                signal_semaphore_count: 1,
                p_signal_semaphores: &done_sem,
            };
            (self.ctx.fns.queue_submit)(self.ctx.queue, 1, &si, st.fence);
            let pi = VkPresentInfoKHR {
                s_type: 1000001001,
                p_next: std::ptr::null(),
                wait_semaphore_count: 1,
                p_wait_semaphores: &done_sem,
                swapchain_count: 1,
                p_swapchains: &self.swapchain,
                p_image_indices: &idx,
                p_results: std::ptr::null_mut(),
            };
            let pres_res = pres(self.ctx.queue, &pi);
            if pres_res == VK_ERROR_OUT_OF_DATE_KHR || pres_res == VK_SUBOPTIMAL_KHR {
                self.needs_resize = true;
            }
        }
        st.in_flight[submit_slot] = true;
        st.recording = false;
        self.ctx.prepare_slot(&mut st, (submit_slot + 1) & 1);
        drop(st);

        if display::should_capture_screenshot_now() {
            let rgba = self.ctx.readback_rgba(color_tex);
            display::record_rgba_frame(color_tex.width, color_tex.height, &rgba);
        }
        display::notify_frame_presented();
    }
}

// ---------------------------------------------------------------- Conversion Helpers

pub fn dxgi_vertex_to_vk_format(dxgi_fmt: u32) -> u32 {
    match dxgi_fmt {
        2 => VK_FORMAT_R32G32B32A32_SFLOAT,
        6 => VK_FORMAT_R32G32B32_SFLOAT,
        16 => VK_FORMAT_R32G32_SFLOAT,
        41 => VK_FORMAT_R32_SFLOAT,
        28 => VK_FORMAT_R8G8B8A8_UNORM,
        87 => VK_FORMAT_B8G8R8A8_UNORM,
        _ => VK_FORMAT_R32G32B32A32_SFLOAT,
    }
}

fn map_topology(t: Topology) -> u32 {
    match t {
        Topology::PointList => 0,
        Topology::LineList => 1,
        Topology::LineStrip => 2,
        Topology::TriangleList => 3,
        Topology::TriangleStrip => 4,
    }
}

fn map_cmp_op(c: CmpFunc) -> u32 {
    match c {
        CmpFunc::Never => 0,
        CmpFunc::Less => 1,
        CmpFunc::Equal => 2,
        CmpFunc::LessEqual => 3,
        CmpFunc::Greater => 4,
        CmpFunc::NotEqual => 5,
        CmpFunc::GreaterEqual => 6,
        CmpFunc::Always => 7,
    }
}

fn map_blend_factor(f: BlendFactor) -> u32 {
    match f {
        BlendFactor::Zero => 0,
        BlendFactor::One => 1,
        BlendFactor::SrcColor => 2,
        BlendFactor::InvSrcColor => 3,
        BlendFactor::DestColor => 4,
        BlendFactor::InvDestColor => 5,
        BlendFactor::SrcAlpha => 6,
        BlendFactor::InvSrcAlpha => 7,
        BlendFactor::DestAlpha => 8,
        BlendFactor::InvDestAlpha => 9,
    }
}

pub fn hash_words(words: &[u32]) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for &w in words {
        h ^= u64::from(w);
        h = h.wrapping_mul(0x0100_0000_01B3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::{dxbc, spirv};

    #[test]
    fn vulkan_struct_sizes_match_c_abi() {
        assert_eq!(std::mem::size_of::<VkApplicationInfo>(), 48);
        assert_eq!(std::mem::size_of::<VkInstanceCreateInfo>(), 64);
        assert_eq!(std::mem::size_of::<VkDeviceCreateInfo>(), 72);
        assert_eq!(std::mem::size_of::<VkBufferCreateInfo>(), 56);
        assert_eq!(std::mem::size_of::<VkImageCreateInfo>(), 88);
        assert_eq!(std::mem::size_of::<VkImageViewCreateInfo>(), 80);
        assert_eq!(std::mem::size_of::<VkSamplerCreateInfo>(), 80);
        assert_eq!(std::mem::size_of::<VkWriteDescriptorSet>(), 64);
        assert_eq!(std::mem::size_of::<VkGraphicsPipelineCreateInfo>(), 144);
        assert_eq!(std::mem::size_of::<VkComputePipelineCreateInfo>(), 96);
        assert_eq!(std::mem::size_of::<VkImageMemoryBarrier>(), 72);
        assert_eq!(std::mem::size_of::<VkImageBlit>(), 80);
        assert_eq!(std::mem::size_of::<VkClearAttachment>(), 24);
        assert_eq!(std::mem::size_of::<VkSwapchainCreateInfoKHR>(), 104);
        assert_eq!(std::mem::size_of::<VkPresentInfoKHR>(), 64);
    }

    #[test]
    fn gpu_draws_green_triangle_and_runs_compute_uav() {
        let Some(ctx) = GpuContext::get() else {
            eprintln!("SKIPPING gpu_draws_green_triangle_and_runs_compute_uav: no Vulkan GPU");
            return;
        };
        let rt = ctx.create_texture_2d(64, 64, VK_FORMAT_R8G8B8A8_UNORM, false).unwrap();
        ctx.clear_color(&rt, [0.0, 0.0, 0.5, 1.0]);

        let vs_src = "struct I{float3 p:POSITION;float4 c:COLOR;};struct O{float4 p:SV_POSITION;float4 c:COLOR;};O VSMain(I i){O o;o.p=float4(i.p,1.0);o.c=i.c;return o;}";
        let ps_src = "struct I{float4 p:SV_POSITION;float4 c:COLOR;};float4 PSMain(I i):SV_TARGET{return i.c;}";
        let vs_prog = dxbc::parse(&dxbc::compile_hlsl(vs_src, "VSMain", "vs_4_0").unwrap()).unwrap();
        let ps_prog = dxbc::parse(&dxbc::compile_hlsl(ps_src, "PSMain", "ps_4_0").unwrap()).unwrap();
        let vs_spv = spirv::compile_dxbc_to_spirv(&vs_prog, None).unwrap();
        let ps_spv = spirv::compile_dxbc_to_spirv(&ps_prog, Some(&[(1, 0)])).unwrap();

        let verts: [f32; 21] = [
            0.0, 0.8, 0.5, 0.0, 1.0, 0.0, 1.0,
            0.8, -0.8, 0.5, 0.0, 1.0, 0.0, 1.0,
            -0.8, -0.8, 0.5, 0.0, 1.0, 0.0, 1.0,
        ];
        let vbytes: Vec<u8> = verts.iter().flat_map(|f| f.to_le_bytes()).collect();
        let attrs = [
            GpuVertexAttr { location: 0, binding: 0, vk_format: VK_FORMAT_R32G32B32_SFLOAT, offset: 0 },
            GpuVertexAttr { location: 1, binding: 0, vk_format: VK_FORMAT_R32G32B32A32_SFLOAT, offset: 12 },
        ];
        ctx.draw(&GpuDrawCmd {
            rtv: &rt,
            dsv: None,
            vs_spirv: &vs_spv,
            vs_hash: hash_words(&vs_spv),
            ps_spirv: &ps_spv,
            ps_hash: hash_words(&ps_spv),
            topology: Topology::TriangleList,
            attrs: &attrs,
            vbs: &[Some(GpuVertexBufferBind { src: GpuBufferSource::Slice(&vbytes), stride: 28 })],
            ib: None,
            vs_cbs: &[],
            ps_cbs: &[],
            textures: &[],
            samplers: &[],
            viewport: (0.0, 0.0, 64.0, 64.0, 0.0, 1.0),
            scissor: None,
            raster: GpuRasterState::default(),
            depth: GpuDepthState::default(),
            blend: GpuBlendState::default(),
            count: 3,
            first_vertex: 0,
            vertex_offset: 0,
            first_index: 0,
            instance_count: 1,
            first_instance: 0,
        });
        let pixels = ctx.readback_rgba(&rt);
        let center = (32 * 64 + 32) * 4;
        let corner = (2 * 64 + 2) * 4;
        assert!(pixels[center + 1] > 200 && pixels[center] < 20, "center green: {:?}", &pixels[center..center + 4]);
        assert!(pixels[corner + 2] > 100 && pixels[corner + 1] < 20, "corner blue: {:?}", &pixels[corner..corner + 4]);

        // Compute UAV dispatch check
        let cs = dxbc::Program {
            stage: dxbc::ShaderStage::Compute,
            major: 5,
            minor: 0,
            temp_count: 2,
            thread_group_size: [4, 1, 1],
            inputs: Vec::new(),
            outputs: Vec::new(),
            instructions: vec![
                dxbc::Instruction {
                    opcode: dxbc::Opcode::IShl,
                    saturate: false,
                    nz_test: false,
                    operands: vec![
                        dxbc::Operand { file: dxbc::RegFile::Temp, index: [0, 0], write_mask: 1, ..Default::default() },
                        dxbc::Operand { file: dxbc::RegFile::ThreadId, swizzle: [0, 0, 0, 0], ..Default::default() },
                        dxbc::Operand { file: dxbc::RegFile::Imm, imm: [2; 4], ..Default::default() },
                    ],
                },
                dxbc::Instruction {
                    opcode: dxbc::Opcode::IAdd,
                    saturate: false,
                    nz_test: false,
                    operands: vec![
                        dxbc::Operand { file: dxbc::RegFile::Temp, index: [1, 0], write_mask: 1, ..Default::default() },
                        dxbc::Operand { file: dxbc::RegFile::ThreadId, swizzle: [0, 0, 0, 0], ..Default::default() },
                        dxbc::Operand { file: dxbc::RegFile::Imm, imm: [100; 4], ..Default::default() },
                    ],
                },
                dxbc::Instruction {
                    opcode: dxbc::Opcode::StoreRaw,
                    saturate: false,
                    nz_test: false,
                    operands: vec![
                        dxbc::Operand { file: dxbc::RegFile::Uav, index: [0, 0], write_mask: 1, ..Default::default() },
                        dxbc::Operand { file: dxbc::RegFile::Temp, index: [0, 0], swizzle: [0, 0, 0, 0], ..Default::default() },
                        dxbc::Operand { file: dxbc::RegFile::Temp, index: [1, 0], swizzle: [0, 0, 0, 0], ..Default::default() },
                    ],
                },
                dxbc::Instruction {
                    opcode: dxbc::Opcode::Ret,
                    saturate: false,
                    nz_test: false,
                    operands: vec![],
                },
            ],
        };
        let cs_spv = spirv::compile_dxbc_to_spirv(&cs, None).unwrap();
        let uav = ctx.create_buffer(16, None).unwrap();
        ctx.dispatch_compute(&GpuComputeCmd {
            cs_spirv: &cs_spv,
            cs_hash: hash_words(&cs_spv),
            cbs: &[],
            uavs: &[Some(&uav)],
            textures: &[],
            samplers: &[],
            groups: [1, 1, 1],
        });
        let mut out_bytes = [0u8; 16];
        uav.read(0, &mut out_bytes);
        let vals = [
            u32::from_le_bytes(out_bytes[0..4].try_into().unwrap()),
            u32::from_le_bytes(out_bytes[4..8].try_into().unwrap()),
            u32::from_le_bytes(out_bytes[8..12].try_into().unwrap()),
            u32::from_le_bytes(out_bytes[12..16].try_into().unwrap()),
        ];
        assert_eq!(vals, [100, 101, 102, 103]);
    }
}
