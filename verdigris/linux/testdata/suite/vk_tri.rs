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
#[derive(Clone, Copy)]
struct VkExtensionProperties {
    extension_name: [u8; 256],
    spec_version: u32,
}

static mut EXTS_BUF: [VkExtensionProperties; 128] = [VkExtensionProperties {
    extension_name: [0; 256],
    spec_version: 0,
}; 128];

#[repr(C)]
struct VkApplicationInfo {
    s_type: u32,
    p_next: *const c_void,
    p_application_name: *const u8,
    application_version: u32,
    p_engine_name: *const u8,
    engine_version: u32,
    api_version: u32,
}

#[repr(C)]
struct VkInstanceCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    p_application_info: *const VkApplicationInfo,
    enabled_layer_count: u32,
    pp_enabled_layer_names: *const *const u8,
    enabled_extension_count: u32,
    pp_enabled_extension_names: *const *const u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkQueueFamilyProperties {
    queue_flags: u32,
    queue_count: u32,
    timestamp_valid_bits: u32,
    min_image_transfer_granularity: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkMemoryType {
    property_flags: u32,
    heap_index: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkMemoryHeap {
    size: u64,
    flags: u32,
}

#[repr(C)]
struct VkPhysicalDeviceMemoryProperties {
    memory_type_count: u32,
    memory_types: [VkMemoryType; 32],
    memory_heap_count: u32,
    memory_heaps: [VkMemoryHeap; 16],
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
    enabled_layer_count: u32,
    pp_enabled_layer_names: *const *const u8,
    enabled_extension_count: u32,
    pp_enabled_extension_names: *const *const u8,
    p_enabled_features: *const c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkExtent2D {
    width: u32,
    height: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkOffset2D {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkRect2D {
    offset: VkOffset2D,
    extent: VkExtent2D,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkExtent3D {
    width: u32,
    height: u32,
    depth: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkOffset3D {
    x: i32,
    y: i32,
    z: i32,
}

#[repr(C)]
struct VkViewport {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    min_depth: f32,
    max_depth: f32,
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
    queue_family_index_count: u32,
    p_queue_family_indices: *const u32,
    initial_layout: u32,
}

#[repr(C)]
struct VkBufferCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    size: u64,
    usage: u32,
    sharing_mode: u32,
    queue_family_index_count: u32,
    p_queue_family_indices: *const u32,
}

#[repr(C)]
struct VkMemoryRequirements {
    size: u64,
    alignment: u64,
    memory_type_bits: u32,
}

#[repr(C)]
struct VkMemoryAllocateInfo {
    s_type: u32,
    p_next: *const c_void,
    allocation_size: u64,
    memory_type_index: u32,
}

#[repr(C)]
struct VkComponentMapping {
    r: u32,
    g: u32,
    b: u32,
    a: u32,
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
    components: VkComponentMapping,
    subresource_range: VkImageSubresourceRange,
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
struct VkSubpassDependency {
    src_subpass: u32,
    dst_subpass: u32,
    src_stage_mask: u32,
    dst_stage_mask: u32,
    src_access_mask: u32,
    dst_access_mask: u32,
    dependency_flags: u32,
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
    p_dependencies: *const VkSubpassDependency,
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
struct VkShaderModuleCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    code_size: usize,
    p_code: *const u32,
}

#[repr(C)]
struct VkPipelineShaderStageCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    stage: u32,
    module: u64,
    p_name: *const u8,
    p_specialization_info: *const c_void,
}

#[repr(C)]
struct VkPipelineVertexInputStateCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    vertex_binding_description_count: u32,
    p_vertex_binding_descriptions: *const c_void,
    vertex_attribute_description_count: u32,
    p_vertex_attribute_descriptions: *const c_void,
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
    p_depth_stencil_state: *const c_void,
    p_color_blend_state: *const VkPipelineColorBlendStateCreateInfo,
    p_dynamic_state: *const c_void,
    layout: u64,
    render_pass: u64,
    subpass: u32,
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
    image_offset: VkOffset3D,
    image_extent: VkExtent3D,
}

#[repr(C)]
struct VkSubmitInfo {
    s_type: u32,
    p_next: *const c_void,
    wait_semaphore_count: u32,
    p_wait_semaphores: *const u64,
    p_wait_dst_stage_mask: *const u32,
    command_buffer_count: u32,
    p_command_buffers: *const usize,
    signal_semaphore_count: u32,
    p_signal_semaphores: *const u64,
}

#[repr(C)]
struct VkFenceCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
}

#[link(name = "vulkan-1", kind = "raw-dylib")]
extern "system" {
    fn vkEnumerateInstanceExtensionProperties(
        p_layer_name: *const u8,
        p_property_count: *mut u32,
        p_properties: *mut VkExtensionProperties,
    ) -> i32;
    fn vkCreateInstance(
        p_create_info: *const VkInstanceCreateInfo,
        p_allocator: *const c_void,
        p_instance: *mut usize,
    ) -> i32;
    fn vkEnumeratePhysicalDevices(
        instance: usize,
        p_physical_device_count: *mut u32,
        p_physical_devices: *mut usize,
    ) -> i32;
    fn vkGetPhysicalDeviceQueueFamilyProperties(
        physical_device: usize,
        p_queue_family_property_count: *mut u32,
        p_queue_family_properties: *mut VkQueueFamilyProperties,
    );
    fn vkGetPhysicalDeviceWin32PresentationSupportKHR(
        physical_device: usize,
        queue_family_index: u32,
    ) -> u32;
    fn vkGetPhysicalDeviceMemoryProperties(
        physical_device: usize,
        p_memory_properties: *mut VkPhysicalDeviceMemoryProperties,
    );
    fn vkCreateDevice(
        physical_device: usize,
        p_create_info: *const VkDeviceCreateInfo,
        p_allocator: *const c_void,
        p_device: *mut usize,
    ) -> i32;
    fn vkGetDeviceQueue(
        device: usize,
        queue_family_index: u32,
        queue_index: u32,
        p_queue: *mut usize,
    );
    fn vkCreateImage(
        device: usize,
        p_create_info: *const VkImageCreateInfo,
        p_allocator: *const c_void,
        p_image: *mut u64,
    ) -> i32;
    fn vkGetImageMemoryRequirements(
        device: usize,
        image: u64,
        p_memory_requirements: *mut VkMemoryRequirements,
    );
    fn vkAllocateMemory(
        device: usize,
        p_allocate_info: *const VkMemoryAllocateInfo,
        p_allocator: *const c_void,
        p_memory: *mut u64,
    ) -> i32;
    fn vkBindImageMemory(
        device: usize,
        image: u64,
        memory: u64,
        memory_offset: u64,
    ) -> i32;
    fn vkCreateBuffer(
        device: usize,
        p_create_info: *const VkBufferCreateInfo,
        p_allocator: *const c_void,
        p_buffer: *mut u64,
    ) -> i32;
    fn vkGetBufferMemoryRequirements(
        device: usize,
        buffer: u64,
        p_memory_requirements: *mut VkMemoryRequirements,
    );
    fn vkBindBufferMemory(
        device: usize,
        buffer: u64,
        memory: u64,
        memory_offset: u64,
    ) -> i32;
    fn vkMapMemory(
        device: usize,
        memory: u64,
        offset: u64,
        size: u64,
        flags: u32,
        pp_data: *mut *mut c_void,
    ) -> i32;
    fn vkUnmapMemory(device: usize, memory: u64);
    fn vkCreateImageView(
        device: usize,
        p_create_info: *const VkImageViewCreateInfo,
        p_allocator: *const c_void,
        p_view: *mut u64,
    ) -> i32;
    fn vkCreateRenderPass(
        device: usize,
        p_create_info: *const VkRenderPassCreateInfo,
        p_allocator: *const c_void,
        p_render_pass: *mut u64,
    ) -> i32;
    fn vkCreateFramebuffer(
        device: usize,
        p_create_info: *const VkFramebufferCreateInfo,
        p_allocator: *const c_void,
        p_framebuffer: *mut u64,
    ) -> i32;
    fn vkCreateShaderModule(
        device: usize,
        p_create_info: *const VkShaderModuleCreateInfo,
        p_allocator: *const c_void,
        p_shader_module: *mut u64,
    ) -> i32;
    fn vkCreatePipelineLayout(
        device: usize,
        p_create_info: *const VkPipelineLayoutCreateInfo,
        p_allocator: *const c_void,
        p_pipeline_layout: *mut u64,
    ) -> i32;
    fn vkCreateGraphicsPipelines(
        device: usize,
        pipeline_cache: u64,
        create_info_count: u32,
        p_create_infos: *const VkGraphicsPipelineCreateInfo,
        p_allocator: *const c_void,
        p_pipelines: *mut u64,
    ) -> i32;
    fn vkCreateCommandPool(
        device: usize,
        p_create_info: *const VkCommandPoolCreateInfo,
        p_allocator: *const c_void,
        p_command_pool: *mut u64,
    ) -> i32;
    fn vkAllocateCommandBuffers(
        device: usize,
        p_allocate_info: *const VkCommandBufferAllocateInfo,
        p_command_buffers: *mut usize,
    ) -> i32;
    fn vkBeginCommandBuffer(
        command_buffer: usize,
        p_begin_info: *const VkCommandBufferBeginInfo,
    ) -> i32;
    fn vkEndCommandBuffer(command_buffer: usize) -> i32;
    fn vkCmdBeginRenderPass(
        command_buffer: usize,
        p_render_pass_begin: *const VkRenderPassBeginInfo,
        contents: u32,
    );
    fn vkCmdEndRenderPass(command_buffer: usize);
    fn vkCmdBindPipeline(command_buffer: usize, pipeline_bind_point: u32, pipeline: u64);
    fn vkCmdDraw(
        command_buffer: usize,
        vertex_count: u32,
        instance_count: u32,
        first_vertex: u32,
        first_instance: u32,
    );
    fn vkCmdCopyImageToBuffer(
        command_buffer: usize,
        src_image: u64,
        src_image_layout: u32,
        dst_buffer: u64,
        region_count: u32,
        p_regions: *const VkBufferImageCopy,
    );
    fn vkCreateFence(
        device: usize,
        p_create_info: *const VkFenceCreateInfo,
        p_allocator: *const c_void,
        p_fence: *mut u64,
    ) -> i32;
    fn vkWaitForFences(
        device: usize,
        fence_count: u32,
        p_fences: *const u64,
        wait_all: u32,
        timeout: u64,
    ) -> i32;
    fn vkQueueSubmit(
        queue: usize,
        submit_count: u32,
        p_submits: *const VkSubmitInfo,
        fence: u64,
    ) -> i32;
}

static VS_SPIRV: [u32; 174] = [
    0x07230203, 0x00010000, 0x00080001, 0x00000028, 0x00000000, 0x00020011, 0x00000001,
    0x0003000e, 0x00000000, 0x00000001, 0x0007000f, 0x00000000, 0x00000004, 0x6e69616d,
    0x00000000, 0x00000019, 0x0000001c, 0x00040047, 0x00000019, 0x0000000b, 0x0000002a,
    0x00030047, 0x0000001a, 0x00000002, 0x00050048, 0x0000001a, 0x00000000, 0x0000000b,
    0x00000000, 0x00020013, 0x00000002, 0x00030021, 0x00000003, 0x00000002, 0x00030016,
    0x00000005, 0x00000020, 0x00040017, 0x00000006, 0x00000005, 0x00000004, 0x00040015,
    0x00000007, 0x00000020, 0x00000000, 0x00040015, 0x0000000a, 0x00000020, 0x00000001,
    0x0004002b, 0x0000000a, 0x0000000b, 0x00000000, 0x0004002b, 0x00000007, 0x00000009,
    0x00000003, 0x0004001c, 0x00000008, 0x00000006, 0x00000009, 0x0004002b, 0x00000005,
    0x0000000c, 0x00000000, 0x0004002b, 0x00000005, 0x0000000d, 0xbf400000, 0x0004002b,
    0x00000005, 0x0000000e, 0x3f000000, 0x0004002b, 0x00000005, 0x0000000f, 0x3f800000,
    0x0004002b, 0x00000005, 0x00000010, 0x3f400000, 0x0007002c, 0x00000006, 0x00000011,
    0x0000000c, 0x0000000d, 0x0000000e, 0x0000000f, 0x0007002c, 0x00000006, 0x00000012,
    0x00000010, 0x00000010, 0x0000000e, 0x0000000f, 0x0007002c, 0x00000006, 0x00000013,
    0x0000000d, 0x00000010, 0x0000000e, 0x0000000f, 0x0006002c, 0x00000008, 0x00000015,
    0x00000011, 0x00000012, 0x00000013, 0x00040020, 0x00000018, 0x00000001, 0x00000007,
    0x0004003b, 0x00000018, 0x00000019, 0x00000001, 0x0003001e, 0x0000001a, 0x00000006,
    0x00040020, 0x0000001b, 0x00000003, 0x0000001a, 0x0004003b, 0x0000001b, 0x0000001c,
    0x00000003, 0x00040020, 0x0000001d, 0x00000003, 0x00000006, 0x00040020, 0x00000016,
    0x00000007, 0x00000008, 0x00040020, 0x00000017, 0x00000007, 0x00000006, 0x00050036,
    0x00000002, 0x00000004, 0x00000000, 0x00000003, 0x000200f8, 0x0000001e, 0x0005003b,
    0x00000016, 0x0000001f, 0x00000007, 0x00000015, 0x0004003d, 0x00000007, 0x00000020,
    0x00000019, 0x00050041, 0x00000017, 0x00000021, 0x0000001f, 0x00000020, 0x0004003d,
    0x00000006, 0x00000022, 0x00000021, 0x00050041, 0x0000001d, 0x00000023, 0x0000001c,
    0x0000000b, 0x0003003e, 0x00000023, 0x00000022, 0x000100fd, 0x00010038,
];

static PS_SPIRV: [u32; 70] = [
    0x07230203, 0x00010000, 0x00080001, 0x0000000f, 0x00000000, 0x00020011, 0x00000001,
    0x0003000e, 0x00000000, 0x00000001, 0x0006000f, 0x00000004, 0x00000004, 0x6e69616d,
    0x00000000, 0x0000000b, 0x00030010, 0x00000004, 0x00000007, 0x00040047, 0x0000000b,
    0x0000001e, 0x00000000, 0x00020013, 0x00000002, 0x00030021, 0x00000003, 0x00000002,
    0x00030016, 0x00000005, 0x00000020, 0x00040017, 0x00000006, 0x00000005, 0x00000004,
    0x0004002b, 0x00000005, 0x00000007, 0x00000000, 0x0004002b, 0x00000005, 0x00000008,
    0x3f800000, 0x0007002c, 0x00000006, 0x00000009, 0x00000007, 0x00000008, 0x00000007,
    0x00000008, 0x00040020, 0x0000000a, 0x00000003, 0x00000006, 0x0004003b, 0x0000000a,
    0x0000000b, 0x00000003, 0x00050036, 0x00000002, 0x00000004, 0x00000000, 0x00000003,
    0x000200f8, 0x0000000c, 0x0003003e, 0x0000000b, 0x00000009, 0x000100fd, 0x00010038,
];

fn find_mem_type(props: &VkPhysicalDeviceMemoryProperties, bits: u32, required: u32) -> Option<u32> {
    let n = (props.memory_type_count as usize).min(32);
    for i in 0..n {
        if (bits & (1u32 << i)) != 0 && (props.memory_types[i].property_flags & required) == required {
            return Some(i as u32);
        }
    }
    None
}

fn cstr_eq(buf: &[u8], target: &[u8]) -> bool {
    if buf.len() < target.len() + 1 {
        return false;
    }
    buf[..target.len()] == *target && buf[target.len()] == 0
}

#[no_mangle]
pub extern "C" fn start() -> ! {
    unsafe {
        let mut freq = 1i64;
        QueryPerformanceFrequency(&mut freq);
        let t_start = qpc_now();
        let bench = has_cmd_flag(b"--bench");
        let passes: u32 = if bench { 600 } else { 1 };

        // 1. Verify VK_KHR_win32_surface extension exposure.
        let mut ext_count = 0u32;
        if vkEnumerateInstanceExtensionProperties(null(), &mut ext_count, null_mut()) != 0 || ext_count == 0 {
            fail(b"vk_fail_ext_count\n", 1);
        }
        let exts = &mut *core::ptr::addr_of_mut!(EXTS_BUF);
        let mut cap = ext_count.min(128);
        if vkEnumerateInstanceExtensionProperties(null(), &mut cap, exts.as_mut_ptr()) < 0 {
            fail(b"vk_fail_ext_enum\n", 2);
        }
        let mut has_win32_surf = false;
        for ext in &exts[..cap as usize] {
            if cstr_eq(&ext.extension_name, b"VK_KHR_win32_surface") {
                has_win32_surf = true;
                break;
            }
        }
        if !has_win32_surf {
            fail(b"vk_fail_missing_win32_surface\n", 3);
        }

        // 2. Create VkInstance with Win32 WSI extensions.
        let app_info = VkApplicationInfo {
            s_type: 0,
            p_next: null(),
            p_application_name: b"vk_tri\0".as_ptr(),
            application_version: 1,
            p_engine_name: b"verdigris\0".as_ptr(),
            engine_version: 1,
            api_version: 1 << 22,
        };
        let inst_exts = [
            b"VK_KHR_surface\0".as_ptr(),
            b"VK_KHR_win32_surface\0".as_ptr(),
        ];
        let inst_ci = VkInstanceCreateInfo {
            s_type: 1,
            p_next: null(),
            flags: 0,
            p_application_info: &app_info,
            enabled_layer_count: 0,
            pp_enabled_layer_names: null(),
            enabled_extension_count: inst_exts.len() as u32,
            pp_enabled_extension_names: inst_exts.as_ptr(),
        };
        let mut inst = 0usize;
        if vkCreateInstance(&inst_ci, null(), &mut inst) != 0 || inst == 0 {
            fail(b"vk_fail_create_instance\n", 4);
        }

        // 3. Pick physical device + graphics queue family + check Win32 presentation support.
        let mut phys_count = 0u32;
        if vkEnumeratePhysicalDevices(inst, &mut phys_count, null_mut()) != 0 || phys_count == 0 {
            fail(b"vk_fail_phys_count\n", 5);
        }
        let mut phys_devs = [0usize; 8];
        let mut p_cap = phys_count.min(8);
        if vkEnumeratePhysicalDevices(inst, &mut p_cap, phys_devs.as_mut_ptr()) < 0 {
            fail(b"vk_fail_phys_enum\n", 6);
        }
        let phys = phys_devs[0];

        let mut qf_count = 0u32;
        vkGetPhysicalDeviceQueueFamilyProperties(phys, &mut qf_count, null_mut());
        let mut qfs = [VkQueueFamilyProperties {
            queue_flags: 0,
            queue_count: 0,
            timestamp_valid_bits: 0,
            min_image_transfer_granularity: [0; 3],
        }; 16];
        let mut qf_cap = qf_count.min(16);
        vkGetPhysicalDeviceQueueFamilyProperties(phys, &mut qf_cap, qfs.as_mut_ptr());
        let mut gfx_qf = None;
        for i in 0..qf_cap as usize {
            if (qfs[i].queue_flags & 1) != 0 && qfs[i].queue_count > 0 {
                gfx_qf = Some(i as u32);
                break;
            }
        }
        let Some(qf) = gfx_qf else {
            fail(b"vk_fail_no_gfx_queue\n", 7);
        };
        if vkGetPhysicalDeviceWin32PresentationSupportKHR(phys, qf) == 0 {
            fail(b"vk_fail_win32_present_support\n", 8);
        }

        let mut mem_props: VkPhysicalDeviceMemoryProperties = core::mem::zeroed();
        vkGetPhysicalDeviceMemoryProperties(phys, &mut mem_props);

        // 4. Create logical VkDevice and retrieve queue.
        let prio = 1.0f32;
        let q_ci = VkDeviceQueueCreateInfo {
            s_type: 2,
            p_next: null(),
            flags: 0,
            queue_family_index: qf,
            queue_count: 1,
            p_queue_priorities: &prio,
        };
        let dev_ci = VkDeviceCreateInfo {
            s_type: 3,
            p_next: null(),
            flags: 0,
            queue_create_info_count: 1,
            p_queue_create_infos: &q_ci,
            enabled_layer_count: 0,
            pp_enabled_layer_names: null(),
            enabled_extension_count: 0,
            pp_enabled_extension_names: null(),
            p_enabled_features: null(),
        };
        let mut dev = 0usize;
        if vkCreateDevice(phys, &dev_ci, null(), &mut dev) != 0 || dev == 0 {
            fail(b"vk_fail_create_device\n", 9);
        }
        let mut queue = 0usize;
        vkGetDeviceQueue(dev, qf, 0, &mut queue);
        if queue == 0 {
            fail(b"vk_fail_get_queue\n", 10);
        }

        // 5. Create 64x64 RGBA8 render target image + view + staging readback buffer.
        const W: u32 = 64;
        const H: u32 = 64;
        const FMT: u32 = 37; // VK_FORMAT_R8G8B8A8_UNORM
        let img_ci = VkImageCreateInfo {
            s_type: 14,
            p_next: null(),
            flags: 0,
            image_type: 1,
            format: FMT,
            extent: VkExtent3D { width: W, height: H, depth: 1 },
            mip_levels: 1,
            array_layers: 1,
            samples: 1,
            tiling: 0,
            usage: 0x11, // COLOR_ATTACHMENT | TRANSFER_SRC
            sharing_mode: 0,
            queue_family_index_count: 0,
            p_queue_family_indices: null(),
            initial_layout: 0,
        };
        let mut img = 0u64;
        if vkCreateImage(dev, &img_ci, null(), &mut img) != 0 {
            fail(b"vk_fail_create_image\n", 11);
        }
        let mut img_req = VkMemoryRequirements { size: 0, alignment: 0, memory_type_bits: 0 };
        vkGetImageMemoryRequirements(dev, img, &mut img_req);
        let img_mt = find_mem_type(&mem_props, img_req.memory_type_bits, 1)
            .or_else(|| find_mem_type(&mem_props, img_req.memory_type_bits, 0))
            .unwrap_or_else(|| fail(b"vk_fail_img_mem_type\n", 12));
        let mut img_mem = 0u64;
        let img_alloc = VkMemoryAllocateInfo {
            s_type: 5,
            p_next: null(),
            allocation_size: img_req.size,
            memory_type_index: img_mt,
        };
        if vkAllocateMemory(dev, &img_alloc, null(), &mut img_mem) != 0 {
            fail(b"vk_fail_alloc_img\n", 13);
        }
        if vkBindImageMemory(dev, img, img_mem, 0) != 0 {
            fail(b"vk_fail_bind_img\n", 14);
        }

        let iv_ci = VkImageViewCreateInfo {
            s_type: 15,
            p_next: null(),
            flags: 0,
            image: img,
            view_type: 1,
            format: FMT,
            components: VkComponentMapping { r: 0, g: 0, b: 0, a: 0 },
            subresource_range: VkImageSubresourceRange {
                aspect_mask: 1,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            },
        };
        let mut img_view = 0u64;
        if vkCreateImageView(dev, &iv_ci, null(), &mut img_view) != 0 {
            fail(b"vk_fail_create_view\n", 15);
        }

        let buf_bytes = (W * H * 4) as u64;
        let buf_ci = VkBufferCreateInfo {
            s_type: 12,
            p_next: null(),
            flags: 0,
            size: buf_bytes,
            usage: 0x02, // TRANSFER_DST
            sharing_mode: 0,
            queue_family_index_count: 0,
            p_queue_family_indices: null(),
        };
        let mut buf = 0u64;
        if vkCreateBuffer(dev, &buf_ci, null(), &mut buf) != 0 {
            fail(b"vk_fail_create_buf\n", 16);
        }
        let mut buf_req = VkMemoryRequirements { size: 0, alignment: 0, memory_type_bits: 0 };
        vkGetBufferMemoryRequirements(dev, buf, &mut buf_req);
        let buf_mt = find_mem_type(&mem_props, buf_req.memory_type_bits, 0x06)
            .or_else(|| find_mem_type(&mem_props, buf_req.memory_type_bits, 0x02))
            .unwrap_or_else(|| fail(b"vk_fail_buf_mem_type\n", 17));
        let mut buf_mem = 0u64;
        let buf_alloc = VkMemoryAllocateInfo {
            s_type: 5,
            p_next: null(),
            allocation_size: buf_req.size,
            memory_type_index: buf_mt,
        };
        if vkAllocateMemory(dev, &buf_alloc, null(), &mut buf_mem) != 0 {
            fail(b"vk_fail_alloc_buf\n", 18);
        }
        if vkBindBufferMemory(dev, buf, buf_mem, 0) != 0 {
            fail(b"vk_fail_bind_buf\n", 19);
        }

        // 6. Render pass (finalLayout = TRANSFER_SRC_OPTIMAL = 6) + framebuffer.
        let att = VkAttachmentDescription {
            flags: 0,
            format: FMT,
            samples: 1,
            load_op: 1,        // CLEAR
            store_op: 0,       // STORE
            stencil_load_op: 2,
            stencil_store_op: 2,
            initial_layout: 0, // UNDEFINED
            final_layout: 6,   // TRANSFER_SRC_OPTIMAL
        };
        let color_ref = VkAttachmentReference { attachment: 0, layout: 2 }; // COLOR_ATTACHMENT_OPTIMAL
        let subpass = VkSubpassDescription {
            flags: 0,
            pipeline_bind_point: 0,
            input_attachment_count: 0,
            p_input_attachments: null(),
            color_attachment_count: 1,
            p_color_attachments: &color_ref,
            p_resolve_attachments: null(),
            p_depth_stencil_attachment: null(),
            preserve_attachment_count: 0,
            p_preserve_attachments: null(),
        };
        let deps = [
            VkSubpassDependency {
                src_subpass: !0u32,
                dst_subpass: 0,
                src_stage_mask: 0x0400,
                dst_stage_mask: 0x0400,
                src_access_mask: 0,
                dst_access_mask: 0x0100,
                dependency_flags: 0,
            },
            VkSubpassDependency {
                src_subpass: 0,
                dst_subpass: !0u32,
                src_stage_mask: 0x0400,
                dst_stage_mask: 0x1000, // TRANSFER
                src_access_mask: 0x0100, // COLOR_ATTACHMENT_WRITE
                dst_access_mask: 0x0800, // TRANSFER_READ
                dependency_flags: 0,
            },
        ];
        let rp_ci = VkRenderPassCreateInfo {
            s_type: 38,
            p_next: null(),
            flags: 0,
            attachment_count: 1,
            p_attachments: &att,
            subpass_count: 1,
            p_subpasses: &subpass,
            dependency_count: deps.len() as u32,
            p_dependencies: deps.as_ptr(),
        };
        let mut rp = 0u64;
        if vkCreateRenderPass(dev, &rp_ci, null(), &mut rp) != 0 {
            fail(b"vk_fail_create_rp\n", 20);
        }

        let fb_ci = VkFramebufferCreateInfo {
            s_type: 37,
            p_next: null(),
            flags: 0,
            render_pass: rp,
            attachment_count: 1,
            p_attachments: &img_view,
            width: W,
            height: H,
            layers: 1,
        };
        let mut fb = 0u64;
        if vkCreateFramebuffer(dev, &fb_ci, null(), &mut fb) != 0 {
            fail(b"vk_fail_create_fb\n", 21);
        }

        // 7. Shader modules + graphics pipeline.
        let vs_ci = VkShaderModuleCreateInfo {
            s_type: 16,
            p_next: null(),
            flags: 0,
            code_size: VS_SPIRV.len() * 4,
            p_code: VS_SPIRV.as_ptr(),
        };
        let ps_ci = VkShaderModuleCreateInfo {
            s_type: 16,
            p_next: null(),
            flags: 0,
            code_size: PS_SPIRV.len() * 4,
            p_code: PS_SPIRV.as_ptr(),
        };
        let mut vs_mod = 0u64;
        let mut ps_mod = 0u64;
        if vkCreateShaderModule(dev, &vs_ci, null(), &mut vs_mod) != 0 {
            fail(b"vk_fail_vs_mod\n", 22);
        }
        if vkCreateShaderModule(dev, &ps_ci, null(), &mut ps_mod) != 0 {
            fail(b"vk_fail_ps_mod\n", 23);
        }

        let pl_ci = VkPipelineLayoutCreateInfo {
            s_type: 30,
            p_next: null(),
            flags: 0,
            set_layout_count: 0,
            p_set_layouts: null(),
            push_constant_range_count: 0,
            p_push_constant_ranges: null(),
        };
        let mut layout = 0u64;
        if vkCreatePipelineLayout(dev, &pl_ci, null(), &mut layout) != 0 {
            fail(b"vk_fail_pipeline_layout\n", 24);
        }

        let entry = b"main\0";
        let stages = [
            VkPipelineShaderStageCreateInfo {
                s_type: 18,
                p_next: null(),
                flags: 0,
                stage: 1,
                module: vs_mod,
                p_name: entry.as_ptr(),
                p_specialization_info: null(),
            },
            VkPipelineShaderStageCreateInfo {
                s_type: 18,
                p_next: null(),
                flags: 0,
                stage: 0x10,
                module: ps_mod,
                p_name: entry.as_ptr(),
                p_specialization_info: null(),
            },
        ];
        let vi = VkPipelineVertexInputStateCreateInfo {
            s_type: 19,
            p_next: null(),
            flags: 0,
            vertex_binding_description_count: 0,
            p_vertex_binding_descriptions: null(),
            vertex_attribute_description_count: 0,
            p_vertex_attribute_descriptions: null(),
        };
        let ia = VkPipelineInputAssemblyStateCreateInfo {
            s_type: 20,
            p_next: null(),
            flags: 0,
            topology: 3, // TRIANGLE_LIST
            primitive_restart_enable: 0,
        };
        let viewport = VkViewport { x: 0.0, y: 0.0, width: W as f32, height: H as f32, min_depth: 0.0, max_depth: 1.0 };
        let scissor = VkRect2D { offset: VkOffset2D { x: 0, y: 0 }, extent: VkExtent2D { width: W, height: H } };
        let vp_state = VkPipelineViewportStateCreateInfo {
            s_type: 22,
            p_next: null(),
            flags: 0,
            viewport_count: 1,
            p_viewports: &viewport,
            scissor_count: 1,
            p_scissors: &scissor,
        };
        let rast = VkPipelineRasterizationStateCreateInfo {
            s_type: 23,
            p_next: null(),
            flags: 0,
            depth_clamp_enable: 0,
            rasterizer_discard_enable: 0,
            polygon_mode: 0,
            cull_mode: 0,
            front_face: 1,
            depth_bias_enable: 0,
            depth_bias_constant_factor: 0.0,
            depth_bias_clamp: 0.0,
            depth_bias_slope_factor: 0.0,
            line_width: 1.0,
        };
        let ms = VkPipelineMultisampleStateCreateInfo {
            s_type: 24,
            p_next: null(),
            flags: 0,
            rasterization_samples: 1,
            sample_shading_enable: 0,
            min_sample_shading: 1.0,
            p_sample_mask: null(),
            alpha_to_coverage_enable: 0,
            alpha_to_one_enable: 0,
        };
        let cb_att = VkPipelineColorBlendAttachmentState {
            blend_enable: 0,
            src_color_blend_factor: 1,
            dst_color_blend_factor: 0,
            color_blend_op: 0,
            src_alpha_blend_factor: 1,
            dst_alpha_blend_factor: 0,
            alpha_blend_op: 0,
            color_write_mask: 0x0f,
        };
        let cb = VkPipelineColorBlendStateCreateInfo {
            s_type: 26,
            p_next: null(),
            flags: 0,
            logic_op_enable: 0,
            logic_op: 0,
            attachment_count: 1,
            p_attachments: &cb_att,
            blend_constants: [0.0; 4],
        };
        let gp_ci = VkGraphicsPipelineCreateInfo {
            s_type: 28,
            p_next: null(),
            flags: 0,
            stage_count: 2,
            p_stages: stages.as_ptr(),
            p_vertex_input_state: &vi,
            p_input_assembly_state: &ia,
            p_tessellation_state: null(),
            p_viewport_state: &vp_state,
            p_rasterization_state: &rast,
            p_multisample_state: &ms,
            p_depth_stencil_state: null(),
            p_color_blend_state: &cb,
            p_dynamic_state: null(),
            layout,
            render_pass: rp,
            subpass: 0,
            base_pipeline_handle: 0,
            base_pipeline_index: -1,
        };
        let mut pipeline = 0u64;
        if vkCreateGraphicsPipelines(dev, 0, 1, &gp_ci, null(), &mut pipeline) != 0 {
            fail(b"vk_fail_create_pipeline\n", 25);
        }

        // 8. Record passes, copy image to host buffer, submit and wait.
        let cp_ci = VkCommandPoolCreateInfo {
            s_type: 39,
            p_next: null(),
            flags: 0,
            queue_family_index: qf,
        };
        let mut pool = 0u64;
        if vkCreateCommandPool(dev, &cp_ci, null(), &mut pool) != 0 {
            fail(b"vk_fail_cmd_pool\n", 26);
        }
        let cb_ai = VkCommandBufferAllocateInfo {
            s_type: 40,
            p_next: null(),
            command_pool: pool,
            level: 0,
            command_buffer_count: 1,
        };
        let mut cmd = 0usize;
        if vkAllocateCommandBuffers(dev, &cb_ai, &mut cmd) != 0 || cmd == 0 {
            fail(b"vk_fail_alloc_cb\n", 27);
        }

        let begin_ci = VkCommandBufferBeginInfo {
            s_type: 42,
            p_next: null(),
            flags: 1, // ONE_TIME_SUBMIT
            p_inheritance_info: null(),
        };
        if vkBeginCommandBuffer(cmd, &begin_ci) != 0 {
            fail(b"vk_fail_begin_cb\n", 28);
        }
        let clear_blue = [0.0f32, 0.0, 1.0, 1.0];
        let rp_bi = VkRenderPassBeginInfo {
            s_type: 43,
            p_next: null(),
            render_pass: rp,
            framebuffer: fb,
            render_area: scissor,
            clear_value_count: 1,
            p_clear_values: &clear_blue,
        };
        for _ in 0..passes {
            vkCmdBeginRenderPass(cmd, &rp_bi, 0);
            vkCmdBindPipeline(cmd, 0, pipeline);
            vkCmdDraw(cmd, 3, 1, 0, 0);
            vkCmdEndRenderPass(cmd);
        }
        let region = VkBufferImageCopy {
            buffer_offset: 0,
            buffer_row_length: 0,
            buffer_image_height: 0,
            image_subresource: VkImageSubresourceLayers {
                aspect_mask: 1,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            },
            image_offset: VkOffset3D { x: 0, y: 0, z: 0 },
            image_extent: VkExtent3D { width: W, height: H, depth: 1 },
        };
        vkCmdCopyImageToBuffer(cmd, img, 6, buf, 1, &region);
        if vkEndCommandBuffer(cmd) != 0 {
            fail(b"vk_fail_end_cb\n", 29);
        }

        let fence_ci = VkFenceCreateInfo { s_type: 8, p_next: null(), flags: 0 };
        let mut fence = 0u64;
        if vkCreateFence(dev, &fence_ci, null(), &mut fence) != 0 {
            fail(b"vk_fail_fence\n", 30);
        }
        let submit = VkSubmitInfo {
            s_type: 4,
            p_next: null(),
            wait_semaphore_count: 0,
            p_wait_semaphores: null(),
            p_wait_dst_stage_mask: null(),
            command_buffer_count: 1,
            p_command_buffers: &cmd,
            signal_semaphore_count: 0,
            p_signal_semaphores: null(),
        };
        if vkQueueSubmit(queue, 1, &submit, fence) != 0 {
            fail(b"vk_fail_submit\n", 31);
        }
        if vkWaitForFences(dev, 1, &fence, 1, u64::MAX) != 0 {
            fail(b"vk_fail_wait\n", 32);
        }
        let t_rendered = qpc_now();

        // 9. Verify green triangle center (32, 32) and blue corner (2, 2).
        let mut mapped: *mut c_void = null_mut();
        if vkMapMemory(dev, buf_mem, 0, buf_bytes, 0, &mut mapped) != 0 || mapped.is_null() {
            fail(b"vk_fail_map\n", 33);
        }
        let pixels = core::slice::from_raw_parts(mapped as *const u8, (W * H * 4) as usize);
        let center_off = ((32 * W + 32) * 4) as usize;
        let corner_off = ((2 * W + 2) * 4) as usize;
        let c = &pixels[center_off..center_off + 4];
        let k = &pixels[corner_off..corner_off + 4];
        if !(c[0] < 20 && c[1] > 235 && c[2] < 20 && c[3] > 235) {
            fail(b"vk_fail_center_pixel\n", 34);
        }
        if !(k[0] < 20 && k[1] < 20 && k[2] > 235 && k[3] > 235) {
            fail(b"vk_fail_corner_pixel\n", 35);
        }
        vkUnmapMemory(dev, buf_mem);
        let t_end = qpc_now();
        if bench && freq > 0 {
            let render_x100 = ((t_rendered - t_start).max(0) as u128 * 100_000 / freq as u128) as u64;
            let total_x100 = ((t_end - t_start).max(0) as u128 * 100_000 / freq as u128) as u64;
            print_x100(b"bench_render_ms=", render_x100);
            print_x100(b" bench_total_ms=", total_x100);
            print(b"\n");
        }

        print(b"vk_ok=1\n");
        ExitProcess(0)
    }
}
