//! Vulkan 1.1 and MESA Venus protocol constants and decoded response structs.

use alloc::vec::Vec;

pub const fn make_api_version(variant: u32, major: u32, minor: u32, patch: u32) -> u32 {
    (variant << 29) | (major << 22) | (minor << 12) | patch
}

pub const VK_API_VERSION_1_0: u32 = make_api_version(0, 1, 0, 0);
pub const VK_API_VERSION_1_1: u32 = make_api_version(0, 1, 1, 0);

pub const VK_MAX_PHYSICAL_DEVICE_NAME_SIZE: usize = 256;
pub const VK_UUID_SIZE: usize = 16;
pub const VK_MAX_MEMORY_TYPES: usize = 32;
pub const VK_MAX_MEMORY_HEAPS: usize = 16;
pub const VK_QUEUE_FAMILY_IGNORED: u32 = !0u32;
pub const VK_WHOLE_SIZE: u64 = !0u64;
pub const VK_SUBPASS_EXTERNAL: u32 = !0u32;

/// `VkCommandFlagBitsEXT`
pub const VK_COMMAND_GENERATE_REPLY_BIT_EXT: u32 = 0x0000_0001;

/// `VkRingStatusFlagBitsMESA`
pub const VK_RING_STATUS_NONE_MESA: u32 = 0;
pub const VK_RING_STATUS_IDLE_BIT_MESA: u32 = 0x0000_0001;
pub const VK_RING_STATUS_FATAL_BIT_MESA: u32 = 0x0000_0002;
pub const VK_RING_STATUS_ALIVE_BIT_MESA: u32 = 0x0000_0004;

/// `VkResult` values we inspect explicitly.
pub mod result {
    pub const SUCCESS: i32 = 0;
    pub const NOT_READY: i32 = 1;
    pub const TIMEOUT: i32 = 2;
    pub const INCOMPLETE: i32 = 5;
}

/// `VkStructureType` values verified against `vulkan_core.h` and `vn_protocol_renderer_defines.h`.
pub mod stype {
    pub const APPLICATION_INFO: i32 = 0;
    pub const INSTANCE_CREATE_INFO: i32 = 1;
    pub const DEVICE_QUEUE_CREATE_INFO: i32 = 2;
    pub const DEVICE_CREATE_INFO: i32 = 3;
    pub const SUBMIT_INFO: i32 = 4;
    pub const MEMORY_ALLOCATE_INFO: i32 = 5;
    pub const FENCE_CREATE_INFO: i32 = 8;
    pub const BUFFER_CREATE_INFO: i32 = 12;
    pub const IMAGE_CREATE_INFO: i32 = 14;
    pub const IMAGE_VIEW_CREATE_INFO: i32 = 15;
    pub const SHADER_MODULE_CREATE_INFO: i32 = 16;
    pub const PIPELINE_SHADER_STAGE_CREATE_INFO: i32 = 18;
    pub const PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO: i32 = 19;
    pub const PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO: i32 = 20;
    pub const PIPELINE_VIEWPORT_STATE_CREATE_INFO: i32 = 22;
    pub const PIPELINE_RASTERIZATION_STATE_CREATE_INFO: i32 = 23;
    pub const PIPELINE_MULTISAMPLE_STATE_CREATE_INFO: i32 = 24;
    pub const PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO: i32 = 25;
    pub const PIPELINE_COLOR_BLEND_STATE_CREATE_INFO: i32 = 26;
    pub const PIPELINE_DYNAMIC_STATE_CREATE_INFO: i32 = 27;
    pub const GRAPHICS_PIPELINE_CREATE_INFO: i32 = 28;
    pub const COMPUTE_PIPELINE_CREATE_INFO: i32 = 29;
    pub const PIPELINE_LAYOUT_CREATE_INFO: i32 = 30;
    pub const SAMPLER_CREATE_INFO: i32 = 31;
    pub const DESCRIPTOR_SET_LAYOUT_CREATE_INFO: i32 = 32;
    pub const DESCRIPTOR_POOL_CREATE_INFO: i32 = 33;
    pub const DESCRIPTOR_SET_ALLOCATE_INFO: i32 = 34;
    pub const WRITE_DESCRIPTOR_SET: i32 = 35;
    pub const FRAMEBUFFER_CREATE_INFO: i32 = 37;
    pub const RENDER_PASS_CREATE_INFO: i32 = 38;
    pub const COMMAND_POOL_CREATE_INFO: i32 = 39;
    pub const COMMAND_BUFFER_ALLOCATE_INFO: i32 = 40;
    pub const COMMAND_BUFFER_BEGIN_INFO: i32 = 42;
    pub const RENDER_PASS_BEGIN_INFO: i32 = 43;
    pub const BUFFER_MEMORY_BARRIER: i32 = 44;
    pub const IMAGE_MEMORY_BARRIER: i32 = 45;
    pub const MEMORY_BARRIER: i32 = 46;
    pub const EXPORT_MEMORY_ALLOCATE_INFO: i32 = 1_000_072_002;
    pub const DEVICE_QUEUE_INFO_2: i32 = 1_000_145_003;
    pub const RING_CREATE_INFO_MESA: i32 = 1_000_384_000;
    pub const MEMORY_RESOURCE_PROPERTIES_MESA: i32 = 1_000_384_001;
    pub const DEVICE_QUEUE_TIMELINE_INFO_MESA: i32 = 1_000_384_005;
}

/// `VkCommandTypeEXT` values verified against `vn_protocol_renderer_defines.h`.
pub mod cmd {
    pub const CREATE_INSTANCE: i32 = 0;
    pub const DESTROY_INSTANCE: i32 = 1;
    pub const ENUMERATE_PHYSICAL_DEVICES: i32 = 2;
    pub const GET_PHYSICAL_DEVICE_PROPERTIES: i32 = 6;
    pub const GET_PHYSICAL_DEVICE_QUEUE_FAMILY_PROPERTIES: i32 = 7;
    pub const GET_PHYSICAL_DEVICE_MEMORY_PROPERTIES: i32 = 8;
    pub const CREATE_DEVICE: i32 = 11;
    pub const DESTROY_DEVICE: i32 = 12;
    pub const QUEUE_SUBMIT: i32 = 18;
    pub const ALLOCATE_MEMORY: i32 = 21;
    pub const FREE_MEMORY: i32 = 22;
    pub const BIND_BUFFER_MEMORY: i32 = 28;
    pub const BIND_IMAGE_MEMORY: i32 = 29;
    pub const GET_BUFFER_MEMORY_REQUIREMENTS: i32 = 30;
    pub const GET_IMAGE_MEMORY_REQUIREMENTS: i32 = 31;
    pub const CREATE_FENCE: i32 = 35;
    pub const DESTROY_FENCE: i32 = 36;
    pub const RESET_FENCES: i32 = 37;
    pub const GET_FENCE_STATUS: i32 = 38;
    pub const WAIT_FOR_FENCES: i32 = 39;
    pub const CREATE_BUFFER: i32 = 50;
    pub const DESTROY_BUFFER: i32 = 51;
    pub const CREATE_IMAGE: i32 = 54;
    pub const DESTROY_IMAGE: i32 = 55;
    pub const CREATE_IMAGE_VIEW: i32 = 57;
    pub const DESTROY_IMAGE_VIEW: i32 = 58;
    pub const CREATE_SHADER_MODULE: i32 = 59;
    pub const DESTROY_SHADER_MODULE: i32 = 60;
    pub const CREATE_GRAPHICS_PIPELINES: i32 = 65;
    pub const CREATE_COMPUTE_PIPELINES: i32 = 66;
    pub const DESTROY_PIPELINE: i32 = 67;
    pub const CREATE_PIPELINE_LAYOUT: i32 = 68;
    pub const DESTROY_PIPELINE_LAYOUT: i32 = 69;
    pub const CREATE_SAMPLER: i32 = 70;
    pub const DESTROY_SAMPLER: i32 = 71;
    pub const CREATE_DESCRIPTOR_SET_LAYOUT: i32 = 72;
    pub const DESTROY_DESCRIPTOR_SET_LAYOUT: i32 = 73;
    pub const CREATE_DESCRIPTOR_POOL: i32 = 74;
    pub const DESTROY_DESCRIPTOR_POOL: i32 = 75;
    pub const RESET_DESCRIPTOR_POOL: i32 = 76;
    pub const ALLOCATE_DESCRIPTOR_SETS: i32 = 77;
    pub const UPDATE_DESCRIPTOR_SETS: i32 = 79;
    pub const CREATE_FRAMEBUFFER: i32 = 80;
    pub const DESTROY_FRAMEBUFFER: i32 = 81;
    pub const CREATE_RENDER_PASS: i32 = 82;
    pub const DESTROY_RENDER_PASS: i32 = 83;
    pub const CREATE_COMMAND_POOL: i32 = 85;
    pub const DESTROY_COMMAND_POOL: i32 = 86;
    pub const RESET_COMMAND_POOL: i32 = 87;
    pub const ALLOCATE_COMMAND_BUFFERS: i32 = 88;
    pub const FREE_COMMAND_BUFFERS: i32 = 89;
    pub const BEGIN_COMMAND_BUFFER: i32 = 90;
    pub const END_COMMAND_BUFFER: i32 = 91;
    pub const RESET_COMMAND_BUFFER: i32 = 92;
    pub const CMD_BIND_PIPELINE: i32 = 93;
    pub const CMD_SET_VIEWPORT: i32 = 94;
    pub const CMD_SET_SCISSOR: i32 = 95;
    pub const CMD_BIND_DESCRIPTOR_SETS: i32 = 103;
    pub const CMD_BIND_INDEX_BUFFER: i32 = 104;
    pub const CMD_BIND_VERTEX_BUFFERS: i32 = 105;
    pub const CMD_DRAW: i32 = 106;
    pub const CMD_DRAW_INDEXED: i32 = 107;
    pub const CMD_DISPATCH: i32 = 110;
    pub const CMD_COPY_BUFFER: i32 = 112;
    pub const CMD_COPY_IMAGE: i32 = 113;
    pub const CMD_BLIT_IMAGE: i32 = 114;
    pub const CMD_COPY_BUFFER_TO_IMAGE: i32 = 115;
    pub const CMD_COPY_IMAGE_TO_BUFFER: i32 = 116;
    pub const CMD_CLEAR_COLOR_IMAGE: i32 = 119;
    pub const CMD_CLEAR_DEPTH_STENCIL_IMAGE: i32 = 120;
    pub const CMD_PIPELINE_BARRIER: i32 = 126;
    pub const CMD_BEGIN_RENDER_PASS: i32 = 133;
    pub const CMD_END_RENDER_PASS: i32 = 135;
    pub const GET_DEVICE_QUEUE_2: i32 = 155;
    pub const SET_REPLY_COMMAND_STREAM_MESA: i32 = 178;
    pub const SEEK_REPLY_COMMAND_STREAM_MESA: i32 = 179;
    pub const EXECUTE_COMMAND_STREAMS_MESA: i32 = 180;
    pub const CREATE_RING_MESA: i32 = 188;
    pub const DESTROY_RING_MESA: i32 = 189;
    pub const NOTIFY_RING_MESA: i32 = 190;
    pub const WRITE_RING_EXTRA_MESA: i32 = 191;
    pub const GET_MEMORY_RESOURCE_PROPERTIES_MESA: i32 = 192;
}

pub mod format {
    pub const UNDEFINED: i32 = 0;
    pub const R8G8B8A8_UNORM: i32 = 37;
    pub const B8G8R8A8_UNORM: i32 = 44;
    pub const R32_SFLOAT: i32 = 100;
    pub const R32G32_SFLOAT: i32 = 103;
    pub const R32G32B32_SFLOAT: i32 = 106;
    pub const R32G32B32A32_SFLOAT: i32 = 109;
    pub const D32_SFLOAT: i32 = 126;
}

pub mod image_layout {
    pub const UNDEFINED: i32 = 0;
    pub const GENERAL: i32 = 1;
    pub const COLOR_ATTACHMENT_OPTIMAL: i32 = 2;
    pub const DEPTH_STENCIL_ATTACHMENT_OPTIMAL: i32 = 3;
    pub const SHADER_READ_ONLY_OPTIMAL: i32 = 5;
    pub const TRANSFER_SRC_OPTIMAL: i32 = 6;
    pub const TRANSFER_DST_OPTIMAL: i32 = 7;
}

pub mod descriptor_type {
    pub const SAMPLER: i32 = 0;
    pub const COMBINED_IMAGE_SAMPLER: i32 = 1;
    pub const SAMPLED_IMAGE: i32 = 2;
    pub const STORAGE_IMAGE: i32 = 3;
    pub const UNIFORM_BUFFER: i32 = 6;
    pub const STORAGE_BUFFER: i32 = 7;
}

pub mod shader_stage {
    pub const VERTEX: u32 = 0x0000_0001;
    pub const FRAGMENT: u32 = 0x0000_0010;
    pub const COMPUTE: u32 = 0x0000_0020;
    pub const ALL_GRAPHICS: u32 = 0x0000_001F;
    pub const ALL: u32 = 0x7FFF_FFFF;
}

pub mod buffer_usage {
    pub const TRANSFER_SRC: u32 = 0x0000_0001;
    pub const TRANSFER_DST: u32 = 0x0000_0002;
    pub const UNIFORM_BUFFER: u32 = 0x0000_0010;
    pub const STORAGE_BUFFER: u32 = 0x0000_0020;
    pub const INDEX_BUFFER: u32 = 0x0000_0040;
    pub const VERTEX_BUFFER: u32 = 0x0000_0080;
}

pub mod image_usage {
    pub const TRANSFER_SRC: u32 = 0x0000_0001;
    pub const TRANSFER_DST: u32 = 0x0000_0002;
    pub const SAMPLED: u32 = 0x0000_0004;
    pub const STORAGE: u32 = 0x0000_0008;
    pub const COLOR_ATTACHMENT: u32 = 0x0000_0010;
    pub const DEPTH_STENCIL_ATTACHMENT: u32 = 0x0000_0020;
}

pub mod memory_property {
    pub const DEVICE_LOCAL: u32 = 0x0000_0001;
    pub const HOST_VISIBLE: u32 = 0x0000_0002;
    pub const HOST_COHERENT: u32 = 0x0000_0004;
    pub const HOST_CACHED: u32 = 0x0000_0008;
}

pub mod external_memory {
    pub const OPAQUE_FD: u32 = 0x0000_0001;
    pub const DMA_BUF: u32 = 0x0000_0200;
}

pub mod queue_flags {
    pub const GRAPHICS: u32 = 0x0000_0001;
    pub const COMPUTE: u32 = 0x0000_0002;
    pub const TRANSFER: u32 = 0x0000_0004;
}

pub mod pipeline_stage {
    pub const TOP_OF_PIPE: u32 = 0x0000_0001;
    pub const VERTEX_INPUT: u32 = 0x0000_0004;
    pub const VERTEX_SHADER: u32 = 0x0000_0008;
    pub const FRAGMENT_SHADER: u32 = 0x0000_0080;
    pub const EARLY_FRAGMENT_TESTS: u32 = 0x0000_0100;
    pub const LATE_FRAGMENT_TESTS: u32 = 0x0000_0200;
    pub const COLOR_ATTACHMENT_OUTPUT: u32 = 0x0000_0400;
    pub const COMPUTE_SHADER: u32 = 0x0000_0800;
    pub const TRANSFER: u32 = 0x0000_1000;
    pub const BOTTOM_OF_PIPE: u32 = 0x0000_2000;
    pub const HOST: u32 = 0x0000_4000;
    pub const ALL_COMMANDS: u32 = 0x0001_0000;
}

pub mod access {
    pub const NONE: u32 = 0;
    pub const INDEX_READ: u32 = 0x0000_0002;
    pub const VERTEX_ATTRIBUTE_READ: u32 = 0x0000_0004;
    pub const UNIFORM_READ: u32 = 0x0000_0008;
    pub const SHADER_READ: u32 = 0x0000_0020;
    pub const SHADER_WRITE: u32 = 0x0000_0040;
    pub const COLOR_ATTACHMENT_READ: u32 = 0x0000_0080;
    pub const COLOR_ATTACHMENT_WRITE: u32 = 0x0000_0100;
    pub const DEPTH_STENCIL_ATTACHMENT_READ: u32 = 0x0000_0200;
    pub const DEPTH_STENCIL_ATTACHMENT_WRITE: u32 = 0x0000_0400;
    pub const TRANSFER_READ: u32 = 0x0000_0800;
    pub const TRANSFER_WRITE: u32 = 0x0000_1000;
    pub const HOST_READ: u32 = 0x0000_2000;
    pub const HOST_WRITE: u32 = 0x0000_4000;
    pub const MEMORY_READ: u32 = 0x0000_8000;
    pub const MEMORY_WRITE: u32 = 0x0001_0000;
}

pub mod aspect {
    pub const COLOR: u32 = 0x0000_0001;
    pub const DEPTH: u32 = 0x0000_0002;
}

pub mod pool_flags {
    pub const COMMAND_POOL_RESET_COMMAND_BUFFER: u32 = 0x0000_0002;
    pub const DESCRIPTOR_POOL_FREE_DESCRIPTOR_SET: u32 = 0x0000_0001;
}

pub const VK_DYNAMIC_STATE_VIEWPORT: i32 = 0;
pub const VK_DYNAMIC_STATE_SCISSOR: i32 = 1;
pub const VK_IMAGE_TYPE_2D: i32 = 1;
pub const VK_IMAGE_VIEW_TYPE_2D: i32 = 1;
pub const VK_IMAGE_TILING_OPTIMAL: i32 = 0;
pub const VK_SHARING_MODE_EXCLUSIVE: i32 = 0;
pub const VK_COMMAND_BUFFER_LEVEL_PRIMARY: i32 = 0;
pub const VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT: u32 = 0x0000_0001;
pub const VK_PIPELINE_BIND_POINT_GRAPHICS: i32 = 0;
pub const VK_PIPELINE_BIND_POINT_COMPUTE: i32 = 1;
pub const VK_SUBPASS_CONTENTS_INLINE: i32 = 0;
pub const VK_FILTER_NEAREST: i32 = 0;
pub const VK_FILTER_LINEAR: i32 = 1;
pub const VK_SAMPLER_MIPMAP_MODE_LINEAR: i32 = 1;
pub const VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE: i32 = 2;
pub const VK_ATTACHMENT_LOAD_OP_LOAD: i32 = 0;
pub const VK_ATTACHMENT_LOAD_OP_CLEAR: i32 = 1;
pub const VK_ATTACHMENT_LOAD_OP_DONT_CARE: i32 = 2;
pub const VK_ATTACHMENT_STORE_OP_STORE: i32 = 0;
pub const VK_ATTACHMENT_STORE_OP_DONT_CARE: i32 = 1;
pub const VK_INDEX_TYPE_UINT16: i32 = 0;
pub const VK_INDEX_TYPE_UINT32: i32 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhysicalDeviceProperties {
    pub api_version: u32,
    pub driver_version: u32,
    pub vendor_id: u32,
    pub device_id: u32,
    pub device_type: i32,
    pub device_name: [u8; VK_MAX_PHYSICAL_DEVICE_NAME_SIZE],
    pub max_image_dimension_2d: u32,
}

impl PhysicalDeviceProperties {
    pub fn name_bytes(&self) -> &[u8] {
        let len = self
            .device_name
            .iter()
            .position(|b| *b == 0)
            .unwrap_or(self.device_name.len());
        &self.device_name[..len]
    }

    pub fn name_str(&self) -> &str {
        core::str::from_utf8(self.name_bytes()).unwrap_or("")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MemoryType {
    pub property_flags: u32,
    pub heap_index: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MemoryHeap {
    pub size: u64,
    pub flags: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhysicalDeviceMemoryProperties {
    pub memory_types: Vec<MemoryType>,
    pub memory_heaps: Vec<MemoryHeap>,
}

impl PhysicalDeviceMemoryProperties {
    pub fn total_device_local_bytes(&self) -> u64 {
        self.memory_heaps
            .iter()
            .filter(|h| (h.flags & 1) != 0)
            .map(|h| h.size)
            .sum()
    }

    pub fn find_memory_type(&self, type_bits: u32, required: u32) -> Option<u32> {
        self.memory_types
            .iter()
            .enumerate()
            .position(|(i, mt)| {
                (type_bits & (1u32 << i)) != 0 && (mt.property_flags & required) == required
            })
            .map(|i| i as u32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueueFamilyProperties {
    pub queue_flags: u32,
    pub queue_count: u32,
    pub timestamp_valid_bits: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryRequirements {
    pub size: u64,
    pub alignment: u64,
    pub memory_type_bits: u32,
}
