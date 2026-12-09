//! Vulkan 1.1 command encoders and reply decoders for Venus (`VK_MESA_venus_protocol`).
//!
//! Verified field-for-field against `virglrenderer 1.3.0` generated protocol headers.
//! Forbidden `virglrenderer` commands (`vkGetDeviceQueue`, `vkQueueWaitIdle`,
//! `vkDeviceWaitIdle`, `vkMapMemory`, `vkUnmapMemory`) are intentionally absent.

use alloc::vec::Vec;

use crate::cs::{CsDecoder, CsEncoder, DecodeError};
use crate::vk::{
    self, cmd, stype, MemoryHeap, MemoryRequirements, MemoryType, PhysicalDeviceMemoryProperties,
    PhysicalDeviceProperties, QueueFamilyProperties, VK_COMMAND_GENERATE_REPLY_BIT_EXT,
    VK_MAX_MEMORY_HEAPS, VK_MAX_MEMORY_TYPES, VK_MAX_PHYSICAL_DEVICE_NAME_SIZE,
    VK_QUEUE_FAMILY_IGNORED, VK_SUBPASS_EXTERNAL, VK_UUID_SIZE,
};

fn reply_flag(sync: bool) -> u32 {
    if sync {
        VK_COMMAND_GENERATE_REPLY_BIT_EXT
    } else {
        0
    }
}

pub fn decode_result_reply(dec: &mut CsDecoder<'_>, expected_cmd: i32) -> Result<i32, DecodeError> {
    dec.expect_reply_cmd(expected_cmd)?;
    dec.read_vk_result()
}

pub fn decode_create_handle_reply(
    dec: &mut CsDecoder<'_>,
    expected_cmd: i32,
) -> Result<u64, DecodeError> {
    dec.expect_reply_cmd(expected_cmd)?;
    dec.read_vk_result()?;
    dec.expect_non_null_pointer()?;
    dec.read_handle()
}

// ---- Instance / PhysicalDevice / Device / Queue -------------------------

pub fn encode_create_instance(
    enc: &mut CsEncoder,
    app_name: &str,
    api_version: u32,
    instance_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_INSTANCE, reply_flag(sync));
    enc.write_simple_pointer(true); // pCreateInfo
    enc.write_i32(stype::INSTANCE_CREATE_INFO);
    enc.write_simple_pointer(false); // pNext
    enc.write_u32(0); // flags
    enc.write_simple_pointer(true); // pApplicationInfo
    enc.write_i32(stype::APPLICATION_INFO);
    enc.write_simple_pointer(false); // pNext
    enc.write_cstr_opt(Some(app_name));
    enc.write_u32(1); // applicationVersion
    enc.write_cstr_opt(Some("CorrodeOS"));
    enc.write_u32(1); // engineVersion
    enc.write_u32(api_version);
    enc.write_u32(0); // enabledLayerCount
    enc.write_array_size(0); // ppEnabledLayerNames
    enc.write_u32(0); // enabledExtensionCount
    enc.write_array_size(0); // ppEnabledExtensionNames
    enc.write_simple_pointer(false); // pAllocator
    enc.write_simple_pointer(true); // pInstance
    enc.write_handle(instance_id);
}

pub fn encode_destroy_instance(enc: &mut CsEncoder, instance: u64, sync: bool) {
    enc.begin_cmd(cmd::DESTROY_INSTANCE, reply_flag(sync));
    enc.write_handle(instance);
    enc.write_simple_pointer(false);
}

pub fn encode_enumerate_physical_devices(enc: &mut CsEncoder, instance: u64, phys_dev_ids: &[u64]) {
    enc.begin_cmd(
        cmd::ENUMERATE_PHYSICAL_DEVICES,
        VK_COMMAND_GENERATE_REPLY_BIT_EXT,
    );
    enc.write_handle(instance);
    enc.write_simple_pointer(true);
    enc.write_u32(phys_dev_ids.len() as u32);
    enc.write_array_size(phys_dev_ids.len());
    for &id in phys_dev_ids {
        enc.write_handle(id);
    }
}

pub fn decode_enumerate_physical_devices_reply(
    dec: &mut CsDecoder<'_>,
) -> Result<(u32, Vec<u64>), DecodeError> {
    dec.expect_reply_cmd(cmd::ENUMERATE_PHYSICAL_DEVICES)?;
    let _ = dec.read_vk_result()?; // SUCCESS or INCOMPLETE
    dec.expect_non_null_pointer()?;
    let count = dec.read_u32()?;
    let arr_len = dec.read_array_size()?;
    let mut out = Vec::with_capacity(arr_len.min(64) as usize);
    for _ in 0..arr_len {
        out.push(dec.read_handle()?);
    }
    Ok((count, out))
}

pub fn encode_get_physical_device_properties(enc: &mut CsEncoder, phys_dev: u64) {
    enc.begin_cmd(
        cmd::GET_PHYSICAL_DEVICE_PROPERTIES,
        VK_COMMAND_GENERATE_REPLY_BIT_EXT,
    );
    enc.write_handle(phys_dev);
    enc.write_simple_pointer(true);
}

pub fn decode_get_physical_device_properties_reply(
    dec: &mut CsDecoder<'_>,
) -> Result<PhysicalDeviceProperties, DecodeError> {
    dec.expect_reply_cmd(cmd::GET_PHYSICAL_DEVICE_PROPERTIES)?;
    dec.expect_non_null_pointer()?;
    let api_version = dec.read_u32()?;
    let driver_version = dec.read_u32()?;
    let vendor_id = dec.read_u32()?;
    let device_id = dec.read_u32()?;
    let device_type = dec.read_i32()?;

    dec.expect_array_size(VK_MAX_PHYSICAL_DEVICE_NAME_SIZE as u64)?;
    let name_slice = dec.read_blob(VK_MAX_PHYSICAL_DEVICE_NAME_SIZE)?;
    let mut device_name = [0u8; VK_MAX_PHYSICAL_DEVICE_NAME_SIZE];
    device_name.copy_from_slice(name_slice);

    dec.expect_array_size(VK_UUID_SIZE as u64)?;
    let _uuid = dec.read_blob(VK_UUID_SIZE)?;

    // VkPhysicalDeviceLimits (verified against vn_protocol_renderer_device.h lines 29-143)
    let _max_1d = dec.read_u32()?;
    let max_image_dimension_2d = dec.read_u32()?;
    dec.skip(9 * 4)?; // 3D..maxSamplerAllocationCount
    dec.skip(2 * 8)?; // bufferImageGranularity, sparseAddressSpaceSize
    dec.skip(39 * 4)?; // maxBoundDescriptorSets..maxComputeSharedMemorySize
    dec.expect_array_size(3)?;
    dec.skip(3 * 4)?;
    dec.skip(4)?; // maxComputeWorkGroupInvocations
    dec.expect_array_size(3)?;
    dec.skip(3 * 4)?;
    dec.skip(8 * 4)?; // subPixelPrecisionBits..maxViewports..maxSamplerAnisotropy..maxViewports
    dec.expect_array_size(2)?;
    dec.skip(2 * 4)?;
    dec.expect_array_size(2)?;
    dec.skip(2 * 4)?;
    dec.skip(4)?; // viewportSubPixelBits
    dec.skip(4 * 8)?; // minMemoryMapAlignment..minStorageBufferOffsetAlignment
    dec.skip(27 * 4)?; // minTexelOffset..discreteQueuePriorities
    dec.expect_array_size(2)?;
    dec.skip(2 * 4)?;
    dec.expect_array_size(2)?;
    dec.skip(2 * 4)?;
    dec.skip(4 * 4)?; // pointSizeGranularity..standardSampleLocations
    dec.skip(3 * 8)?; // optimalBufferCopyOffsetAlignment..nonCoherentAtomSize

    // VkPhysicalDeviceSparseProperties (5 x VkBool32)
    dec.skip(5 * 4)?;

    Ok(PhysicalDeviceProperties {
        api_version,
        driver_version,
        vendor_id,
        device_id,
        device_type,
        device_name,
        max_image_dimension_2d,
    })
}

pub fn encode_get_physical_device_queue_family_properties(
    enc: &mut CsEncoder,
    phys_dev: u64,
    count: u32,
) {
    enc.begin_cmd(
        cmd::GET_PHYSICAL_DEVICE_QUEUE_FAMILY_PROPERTIES,
        VK_COMMAND_GENERATE_REPLY_BIT_EXT,
    );
    enc.write_handle(phys_dev);
    enc.write_simple_pointer(true);
    enc.write_u32(count);
    enc.write_array_size(count as usize);
}

pub fn decode_get_physical_device_queue_family_properties_reply(
    dec: &mut CsDecoder<'_>,
) -> Result<(u32, Vec<QueueFamilyProperties>), DecodeError> {
    dec.expect_reply_cmd(cmd::GET_PHYSICAL_DEVICE_QUEUE_FAMILY_PROPERTIES)?;
    dec.expect_non_null_pointer()?;
    let count = dec.read_u32()?;
    let arr_len = dec.read_array_size()?;
    let mut out = Vec::with_capacity(arr_len.min(64) as usize);
    for _ in 0..arr_len {
        let queue_flags = dec.read_u32()?;
        let queue_count = dec.read_u32()?;
        let timestamp_valid_bits = dec.read_u32()?;
        dec.skip(3 * 4)?; // VkExtent3D minImageTransferGranularity
        out.push(QueueFamilyProperties {
            queue_flags,
            queue_count,
            timestamp_valid_bits,
        });
    }
    Ok((count, out))
}

pub fn encode_get_physical_device_memory_properties(enc: &mut CsEncoder, phys_dev: u64) {
    enc.begin_cmd(
        cmd::GET_PHYSICAL_DEVICE_MEMORY_PROPERTIES,
        VK_COMMAND_GENERATE_REPLY_BIT_EXT,
    );
    enc.write_handle(phys_dev);
    enc.write_simple_pointer(true);
    // Out-struct `_partial_temp` reads these two fixed array sizes:
    enc.write_array_size(VK_MAX_MEMORY_TYPES);
    enc.write_array_size(VK_MAX_MEMORY_HEAPS);
}

pub fn decode_get_physical_device_memory_properties_reply(
    dec: &mut CsDecoder<'_>,
) -> Result<PhysicalDeviceMemoryProperties, DecodeError> {
    dec.expect_reply_cmd(cmd::GET_PHYSICAL_DEVICE_MEMORY_PROPERTIES)?;
    dec.expect_non_null_pointer()?;

    let type_count = dec.read_u32()? as usize;
    dec.expect_array_size(VK_MAX_MEMORY_TYPES as u64)?;
    let mut types = Vec::with_capacity(type_count.min(VK_MAX_MEMORY_TYPES));
    for i in 0..VK_MAX_MEMORY_TYPES {
        let property_flags = dec.read_u32()?;
        let heap_index = dec.read_u32()?;
        if i < type_count {
            types.push(MemoryType {
                property_flags,
                heap_index,
            });
        }
    }

    let heap_count = dec.read_u32()? as usize;
    dec.expect_array_size(VK_MAX_MEMORY_HEAPS as u64)?;
    let mut heaps = Vec::with_capacity(heap_count.min(VK_MAX_MEMORY_HEAPS));
    for i in 0..VK_MAX_MEMORY_HEAPS {
        let size = dec.read_u64()?;
        let flags = dec.read_u32()?;
        if i < heap_count {
            heaps.push(MemoryHeap { size, flags });
        }
    }

    Ok(PhysicalDeviceMemoryProperties {
        memory_types: types,
        memory_heaps: heaps,
    })
}

pub fn encode_create_device(
    enc: &mut CsEncoder,
    phys_dev: u64,
    queue_family_index: u32,
    device_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_DEVICE, reply_flag(sync));
    enc.write_handle(phys_dev);
    enc.write_simple_pointer(true); // pCreateInfo
    enc.write_i32(stype::DEVICE_CREATE_INFO);
    enc.write_simple_pointer(false); // pNext
    enc.write_u32(0); // flags
    enc.write_u32(1); // queueCreateInfoCount
    enc.write_array_size(1);
    enc.write_i32(stype::DEVICE_QUEUE_CREATE_INFO);
    enc.write_simple_pointer(false); // pNext
    enc.write_u32(0); // flags
    enc.write_u32(queue_family_index);
    enc.write_u32(1); // queueCount
    enc.write_array_size(1);
    enc.write_f32(1.0); // pQueuePriorities[0]
    enc.write_u32(0); // enabledLayerCount
    enc.write_array_size(0);
    enc.write_u32(0); // enabledExtensionCount (`virglrenderer` adds external extensions)
    enc.write_array_size(0);
    enc.write_simple_pointer(false); // pEnabledFeatures
    enc.write_simple_pointer(false); // pAllocator
    enc.write_simple_pointer(true); // pDevice
    enc.write_handle(device_id);
}

pub fn encode_destroy_device(enc: &mut CsEncoder, device: u64, sync: bool) {
    enc.begin_cmd(cmd::DESTROY_DEVICE, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(false);
}

/// Encode `vkGetDeviceQueue2` with `VkDeviceQueueTimelineInfoMESA` chained in `pNext`.
pub fn encode_get_device_queue2(
    enc: &mut CsEncoder,
    device: u64,
    queue_family_index: u32,
    queue_index: u32,
    ring_idx: u32,
    queue_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::GET_DEVICE_QUEUE_2, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true); // pQueueInfo
    enc.write_i32(stype::DEVICE_QUEUE_INFO_2);
    enc.write_simple_pointer(true); // pNext -> VkDeviceQueueTimelineInfoMESA
    enc.write_i32(stype::DEVICE_QUEUE_TIMELINE_INFO_MESA);
    enc.write_simple_pointer(false); // pNext
    enc.write_u32(ring_idx);
    enc.write_u32(0); // flags
    enc.write_u32(queue_family_index);
    enc.write_u32(queue_index);
    enc.write_simple_pointer(true); // pQueue
    enc.write_handle(queue_id);
}

pub fn decode_get_device_queue2_reply(dec: &mut CsDecoder<'_>) -> Result<u64, DecodeError> {
    dec.expect_reply_cmd(cmd::GET_DEVICE_QUEUE_2)?;
    dec.expect_non_null_pointer()?;
    dec.read_handle()
}

// ---- Memory / Buffer / Image / View / Sampler ---------------------------

pub fn encode_allocate_memory(
    enc: &mut CsEncoder,
    device: u64,
    allocation_size: u64,
    memory_type_index: u32,
    export_handle_types: Option<u32>,
    memory_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::ALLOCATE_MEMORY, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::MEMORY_ALLOCATE_INFO);
    if let Some(handle_types) = export_handle_types {
        enc.write_simple_pointer(true);
        enc.write_i32(stype::EXPORT_MEMORY_ALLOCATE_INFO);
        enc.write_simple_pointer(false);
        enc.write_u32(handle_types);
    } else {
        enc.write_simple_pointer(false);
    }
    enc.write_u64(allocation_size);
    enc.write_u32(memory_type_index);
    enc.write_simple_pointer(false); // pAllocator
    enc.write_simple_pointer(true); // pMemory
    enc.write_handle(memory_id);
}

pub fn encode_free_memory(enc: &mut CsEncoder, device: u64, memory: u64) {
    enc.begin_cmd(cmd::FREE_MEMORY, 0);
    enc.write_handle(device);
    enc.write_handle(memory);
    enc.write_simple_pointer(false);
}

pub fn encode_create_buffer(
    enc: &mut CsEncoder,
    device: u64,
    size: u64,
    usage: u32,
    buffer_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_BUFFER, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::BUFFER_CREATE_INFO);
    enc.write_simple_pointer(false); // pNext
    enc.write_u32(0); // flags
    enc.write_u64(size);
    enc.write_u32(usage);
    enc.write_i32(vk::VK_SHARING_MODE_EXCLUSIVE);
    enc.write_u32(0); // queueFamilyIndexCount
    enc.write_array_size(0); // pQueueFamilyIndices
    enc.write_simple_pointer(false); // pAllocator
    enc.write_simple_pointer(true);
    enc.write_handle(buffer_id);
}

pub fn encode_destroy_buffer(enc: &mut CsEncoder, device: u64, buffer: u64) {
    enc.begin_cmd(cmd::DESTROY_BUFFER, 0);
    enc.write_handle(device);
    enc.write_handle(buffer);
    enc.write_simple_pointer(false);
}

pub fn encode_get_buffer_memory_requirements(enc: &mut CsEncoder, device: u64, buffer: u64) {
    enc.begin_cmd(
        cmd::GET_BUFFER_MEMORY_REQUIREMENTS,
        VK_COMMAND_GENERATE_REPLY_BIT_EXT,
    );
    enc.write_handle(device);
    enc.write_handle(buffer);
    enc.write_simple_pointer(true);
}

pub fn decode_memory_requirements_reply(
    dec: &mut CsDecoder<'_>,
    expected_cmd: i32,
) -> Result<MemoryRequirements, DecodeError> {
    dec.expect_reply_cmd(expected_cmd)?;
    dec.expect_non_null_pointer()?;
    let size = dec.read_u64()?;
    let alignment = dec.read_u64()?;
    let memory_type_bits = dec.read_u32()?;
    Ok(MemoryRequirements {
        size,
        alignment,
        memory_type_bits,
    })
}

pub fn encode_bind_buffer_memory(
    enc: &mut CsEncoder,
    device: u64,
    buffer: u64,
    memory: u64,
    offset: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::BIND_BUFFER_MEMORY, reply_flag(sync));
    enc.write_handle(device);
    enc.write_handle(buffer);
    enc.write_handle(memory);
    enc.write_u64(offset);
}

pub fn encode_create_image(
    enc: &mut CsEncoder,
    device: u64,
    width: u32,
    height: u32,
    format: i32,
    usage: u32,
    image_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_IMAGE, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::IMAGE_CREATE_INFO);
    enc.write_simple_pointer(false); // pNext
    enc.write_u32(0); // flags
    enc.write_i32(vk::VK_IMAGE_TYPE_2D);
    enc.write_i32(format);
    enc.write_u32(width);
    enc.write_u32(height);
    enc.write_u32(1); // depth
    enc.write_u32(1); // mipLevels
    enc.write_u32(1); // arrayLayers
    enc.write_u32(1); // VK_SAMPLE_COUNT_1_BIT
    enc.write_i32(vk::VK_IMAGE_TILING_OPTIMAL);
    enc.write_u32(usage);
    enc.write_i32(vk::VK_SHARING_MODE_EXCLUSIVE);
    enc.write_u32(0); // queueFamilyIndexCount
    enc.write_array_size(0);
    enc.write_i32(vk::image_layout::UNDEFINED);
    enc.write_simple_pointer(false); // pAllocator
    enc.write_simple_pointer(true);
    enc.write_handle(image_id);
}

pub fn encode_destroy_image(enc: &mut CsEncoder, device: u64, image: u64) {
    enc.begin_cmd(cmd::DESTROY_IMAGE, 0);
    enc.write_handle(device);
    enc.write_handle(image);
    enc.write_simple_pointer(false);
}

pub fn encode_get_image_memory_requirements(enc: &mut CsEncoder, device: u64, image: u64) {
    enc.begin_cmd(
        cmd::GET_IMAGE_MEMORY_REQUIREMENTS,
        VK_COMMAND_GENERATE_REPLY_BIT_EXT,
    );
    enc.write_handle(device);
    enc.write_handle(image);
    enc.write_simple_pointer(true);
}

pub fn encode_bind_image_memory(
    enc: &mut CsEncoder,
    device: u64,
    image: u64,
    memory: u64,
    offset: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::BIND_IMAGE_MEMORY, reply_flag(sync));
    enc.write_handle(device);
    enc.write_handle(image);
    enc.write_handle(memory);
    enc.write_u64(offset);
}

pub fn encode_create_image_view(
    enc: &mut CsEncoder,
    device: u64,
    image: u64,
    format: i32,
    aspect_mask: u32,
    view_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_IMAGE_VIEW, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::IMAGE_VIEW_CREATE_INFO);
    enc.write_simple_pointer(false); // pNext
    enc.write_u32(0); // flags
    enc.write_handle(image);
    enc.write_i32(vk::VK_IMAGE_VIEW_TYPE_2D);
    enc.write_i32(format);
    enc.write_i32_array(&[0, 0, 0, 0]); // VkComponentMapping IDENTITY
    enc.write_u32(aspect_mask);
    enc.write_u32(0); // baseMipLevel
    enc.write_u32(1); // levelCount
    enc.write_u32(0); // baseArrayLayer
    enc.write_u32(1); // layerCount
    enc.write_simple_pointer(false);
    enc.write_simple_pointer(true);
    enc.write_handle(view_id);
}

pub fn encode_destroy_image_view(enc: &mut CsEncoder, device: u64, view: u64) {
    enc.begin_cmd(cmd::DESTROY_IMAGE_VIEW, 0);
    enc.write_handle(device);
    enc.write_handle(view);
    enc.write_simple_pointer(false);
}

pub fn encode_create_sampler(
    enc: &mut CsEncoder,
    device: u64,
    linear: bool,
    sampler_id: u64,
    sync: bool,
) {
    let filter = if linear {
        vk::VK_FILTER_LINEAR
    } else {
        vk::VK_FILTER_NEAREST
    };
    enc.begin_cmd(cmd::CREATE_SAMPLER, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::SAMPLER_CREATE_INFO);
    enc.write_simple_pointer(false); // pNext
    enc.write_u32(0); // flags
    enc.write_i32(filter); // magFilter
    enc.write_i32(filter); // minFilter
    enc.write_i32(vk::VK_SAMPLER_MIPMAP_MODE_LINEAR);
    enc.write_i32(vk::VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE);
    enc.write_i32(vk::VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE);
    enc.write_i32(vk::VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE);
    enc.write_f32(0.0); // mipLodBias
    enc.write_bool32(false); // anisotropyEnable
    enc.write_f32(1.0); // maxAnisotropy
    enc.write_bool32(false); // compareEnable
    enc.write_i32(0); // compareOp NEVER
    enc.write_f32(0.0); // minLod
    enc.write_f32(0.0); // maxLod
    enc.write_i32(0); // FLOAT_TRANSPARENT_BLACK
    enc.write_bool32(false); // unnormalizedCoordinates
    enc.write_simple_pointer(false);
    enc.write_simple_pointer(true);
    enc.write_handle(sampler_id);
}

pub fn encode_destroy_sampler(enc: &mut CsEncoder, device: u64, sampler: u64) {
    enc.begin_cmd(cmd::DESTROY_SAMPLER, 0);
    enc.write_handle(device);
    enc.write_handle(sampler);
    enc.write_simple_pointer(false);
}

// ---- Shaders, Descriptors & Pipeline Infrastructure ---------------------

pub fn encode_create_shader_module(
    enc: &mut CsEncoder,
    device: u64,
    spirv_words: &[u32],
    module_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_SHADER_MODULE, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::SHADER_MODULE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0); // flags
    enc.write_size(spirv_words.len() * 4);
    enc.write_array_size(spirv_words.len());
    enc.write_u32_array(spirv_words);
    enc.write_simple_pointer(false);
    enc.write_simple_pointer(true);
    enc.write_handle(module_id);
}

pub fn encode_destroy_shader_module(enc: &mut CsEncoder, device: u64, module: u64) {
    enc.begin_cmd(cmd::DESTROY_SHADER_MODULE, 0);
    enc.write_handle(device);
    enc.write_handle(module);
    enc.write_simple_pointer(false);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DescriptorSetLayoutBinding {
    pub binding: u32,
    pub descriptor_type: i32,
    pub descriptor_count: u32,
    pub stage_flags: u32,
}

pub fn encode_create_descriptor_set_layout(
    enc: &mut CsEncoder,
    device: u64,
    bindings: &[DescriptorSetLayoutBinding],
    layout_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_DESCRIPTOR_SET_LAYOUT, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::DESCRIPTOR_SET_LAYOUT_CREATE_INFO);
    enc.write_simple_pointer(false); // pNext
    enc.write_u32(0); // flags
    enc.write_u32(bindings.len() as u32);
    enc.write_array_size(bindings.len());
    for b in bindings {
        enc.write_u32(b.binding);
        enc.write_i32(b.descriptor_type);
        enc.write_u32(b.descriptor_count);
        enc.write_u32(b.stage_flags);
        enc.write_array_size(0); // pImmutableSamplers
    }
    enc.write_simple_pointer(false);
    enc.write_simple_pointer(true);
    enc.write_handle(layout_id);
}

pub fn encode_destroy_descriptor_set_layout(enc: &mut CsEncoder, device: u64, layout: u64) {
    enc.begin_cmd(cmd::DESTROY_DESCRIPTOR_SET_LAYOUT, 0);
    enc.write_handle(device);
    enc.write_handle(layout);
    enc.write_simple_pointer(false);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DescriptorPoolSize {
    pub descriptor_type: i32,
    pub count: u32,
}

pub fn encode_create_descriptor_pool(
    enc: &mut CsEncoder,
    device: u64,
    flags: u32,
    max_sets: u32,
    pool_sizes: &[DescriptorPoolSize],
    pool_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_DESCRIPTOR_POOL, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::DESCRIPTOR_POOL_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(flags);
    enc.write_u32(max_sets);
    enc.write_u32(pool_sizes.len() as u32);
    enc.write_array_size(pool_sizes.len());
    for p in pool_sizes {
        enc.write_i32(p.descriptor_type);
        enc.write_u32(p.count);
    }
    enc.write_simple_pointer(false);
    enc.write_simple_pointer(true);
    enc.write_handle(pool_id);
}

pub fn encode_destroy_descriptor_pool(enc: &mut CsEncoder, device: u64, pool: u64) {
    enc.begin_cmd(cmd::DESTROY_DESCRIPTOR_POOL, 0);
    enc.write_handle(device);
    enc.write_handle(pool);
    enc.write_simple_pointer(false);
}

pub fn encode_reset_descriptor_pool(enc: &mut CsEncoder, device: u64, pool: u64) {
    enc.begin_cmd(cmd::RESET_DESCRIPTOR_POOL, 0);
    enc.write_handle(device);
    enc.write_handle(pool);
    enc.write_u32(0);
}

pub fn encode_allocate_descriptor_sets(
    enc: &mut CsEncoder,
    device: u64,
    pool: u64,
    set_layouts: &[u64],
    out_set_ids: &[u64],
    sync: bool,
) {
    enc.begin_cmd(cmd::ALLOCATE_DESCRIPTOR_SETS, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::DESCRIPTOR_SET_ALLOCATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_handle(pool);
    enc.write_u32(set_layouts.len() as u32);
    enc.write_array_size(set_layouts.len());
    for &l in set_layouts {
        enc.write_handle(l);
    }
    enc.write_array_size(out_set_ids.len());
    for &id in out_set_ids {
        enc.write_handle(id);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DescriptorWriteInfo {
    Buffer {
        buffer: u64,
        offset: u64,
        range: u64,
    },
    Image {
        sampler: u64,
        image_view: u64,
        image_layout: i32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteDescriptorSet {
    pub dst_set: u64,
    pub dst_binding: u32,
    pub descriptor_type: i32,
    pub info: DescriptorWriteInfo,
}

pub fn encode_update_descriptor_sets(
    enc: &mut CsEncoder,
    device: u64,
    writes: &[WriteDescriptorSet],
) {
    enc.begin_cmd(cmd::UPDATE_DESCRIPTOR_SETS, 0);
    enc.write_handle(device);
    enc.write_u32(writes.len() as u32);
    enc.write_array_size(writes.len());
    for w in writes {
        enc.write_i32(stype::WRITE_DESCRIPTOR_SET);
        enc.write_simple_pointer(false);
        enc.write_handle(w.dst_set);
        enc.write_u32(w.dst_binding);
        enc.write_u32(0); // dstArrayElement
        enc.write_u32(1); // descriptorCount
        enc.write_i32(w.descriptor_type);
        match w.info {
            DescriptorWriteInfo::Image {
                sampler,
                image_view,
                image_layout,
            } => {
                enc.write_array_size(1); // pImageInfo
                enc.write_handle(sampler);
                enc.write_handle(image_view);
                enc.write_i32(image_layout);
                enc.write_array_size(0); // pBufferInfo
            }
            DescriptorWriteInfo::Buffer {
                buffer,
                offset,
                range,
            } => {
                enc.write_array_size(0); // pImageInfo
                enc.write_array_size(1); // pBufferInfo
                enc.write_handle(buffer);
                enc.write_u64(offset);
                enc.write_u64(range);
            }
        }
        enc.write_array_size(0); // pTexelBufferView
    }
    enc.write_u32(0); // descriptorCopyCount
    enc.write_array_size(0); // pDescriptorCopies
}

pub fn encode_create_pipeline_layout(
    enc: &mut CsEncoder,
    device: u64,
    set_layouts: &[u64],
    layout_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_PIPELINE_LAYOUT, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::PIPELINE_LAYOUT_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0); // flags
    enc.write_u32(set_layouts.len() as u32);
    enc.write_array_size(set_layouts.len());
    for &l in set_layouts {
        enc.write_handle(l);
    }
    enc.write_u32(0); // pushConstantRangeCount
    enc.write_array_size(0);
    enc.write_simple_pointer(false);
    enc.write_simple_pointer(true);
    enc.write_handle(layout_id);
}

pub fn encode_destroy_pipeline_layout(enc: &mut CsEncoder, device: u64, layout: u64) {
    enc.begin_cmd(cmd::DESTROY_PIPELINE_LAYOUT, 0);
    enc.write_handle(device);
    enc.write_handle(layout);
    enc.write_simple_pointer(false);
}

pub fn encode_create_render_pass_single_color(
    enc: &mut CsEncoder,
    device: u64,
    color_format: i32,
    depth_format: Option<i32>,
    load_op: i32,
    render_pass_id: u64,
    sync: bool,
) {
    let has_depth = depth_format.is_some();
    let att_count = if has_depth { 2 } else { 1 };
    enc.begin_cmd(cmd::CREATE_RENDER_PASS, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::RENDER_PASS_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0); // flags
    enc.write_u32(att_count);
    enc.write_array_size(att_count as usize);

    // Attachment 0: color
    enc.write_u32(0); // flags
    enc.write_i32(color_format);
    enc.write_u32(1); // samples = 1
    enc.write_i32(load_op);
    enc.write_i32(vk::VK_ATTACHMENT_STORE_OP_STORE);
    enc.write_i32(vk::VK_ATTACHMENT_LOAD_OP_DONT_CARE);
    enc.write_i32(vk::VK_ATTACHMENT_STORE_OP_DONT_CARE);
    enc.write_i32(vk::image_layout::COLOR_ATTACHMENT_OPTIMAL);
    enc.write_i32(vk::image_layout::COLOR_ATTACHMENT_OPTIMAL);

    if let Some(df) = depth_format {
        // Attachment 1: depth
        enc.write_u32(0);
        enc.write_i32(df);
        enc.write_u32(1);
        enc.write_i32(load_op);
        enc.write_i32(vk::VK_ATTACHMENT_STORE_OP_STORE);
        enc.write_i32(vk::VK_ATTACHMENT_LOAD_OP_DONT_CARE);
        enc.write_i32(vk::VK_ATTACHMENT_STORE_OP_DONT_CARE);
        enc.write_i32(vk::image_layout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL);
        enc.write_i32(vk::image_layout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL);
    }

    // Subpass 0
    enc.write_u32(1); // subpassCount
    enc.write_array_size(1);
    enc.write_u32(0); // flags
    enc.write_i32(vk::VK_PIPELINE_BIND_POINT_GRAPHICS);
    enc.write_u32(0); // inputAttachmentCount
    enc.write_array_size(0);
    enc.write_u32(1); // colorAttachmentCount
    enc.write_array_size(1);
    enc.write_u32(0); // attachment 0
    enc.write_i32(vk::image_layout::COLOR_ATTACHMENT_OPTIMAL);
    enc.write_array_size(0); // pResolveAttachments
    if has_depth {
        enc.write_simple_pointer(true);
        enc.write_u32(1);
        enc.write_i32(vk::image_layout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL);
    } else {
        enc.write_simple_pointer(false);
    }
    enc.write_u32(0); // preserveAttachmentCount
    enc.write_array_size(0);

    // 1 subpass dependency
    enc.write_u32(1);
    enc.write_array_size(1);
    enc.write_u32(VK_SUBPASS_EXTERNAL);
    enc.write_u32(0);
    enc.write_u32(vk::pipeline_stage::COLOR_ATTACHMENT_OUTPUT);
    enc.write_u32(vk::pipeline_stage::COLOR_ATTACHMENT_OUTPUT);
    enc.write_u32(vk::access::COLOR_ATTACHMENT_WRITE);
    enc.write_u32(vk::access::COLOR_ATTACHMENT_READ | vk::access::COLOR_ATTACHMENT_WRITE);
    enc.write_u32(0);

    enc.write_simple_pointer(false);
    enc.write_simple_pointer(true);
    enc.write_handle(render_pass_id);
}

pub fn encode_destroy_render_pass(enc: &mut CsEncoder, device: u64, rp: u64) {
    enc.begin_cmd(cmd::DESTROY_RENDER_PASS, 0);
    enc.write_handle(device);
    enc.write_handle(rp);
    enc.write_simple_pointer(false);
}

pub fn encode_create_framebuffer(
    enc: &mut CsEncoder,
    device: u64,
    render_pass: u64,
    attachments: &[u64],
    width: u32,
    height: u32,
    fb_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_FRAMEBUFFER, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::FRAMEBUFFER_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0);
    enc.write_handle(render_pass);
    enc.write_u32(attachments.len() as u32);
    enc.write_array_size(attachments.len());
    for &a in attachments {
        enc.write_handle(a);
    }
    enc.write_u32(width);
    enc.write_u32(height);
    enc.write_u32(1); // layers
    enc.write_simple_pointer(false);
    enc.write_simple_pointer(true);
    enc.write_handle(fb_id);
}

pub fn encode_destroy_framebuffer(enc: &mut CsEncoder, device: u64, fb: u64) {
    enc.begin_cmd(cmd::DESTROY_FRAMEBUFFER, 0);
    enc.write_handle(device);
    enc.write_handle(fb);
    enc.write_simple_pointer(false);
}

// ---- Pipelines ----------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VertexInputBindingDesc {
    pub binding: u32,
    pub stride: u32,
    pub input_rate: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VertexInputAttributeDesc {
    pub location: u32,
    pub binding: u32,
    pub format: i32,
    pub offset: u32,
}

pub struct GraphicsPipelineDesc<'a> {
    pub vs_module: u64,
    pub fs_module: u64,
    pub layout: u64,
    pub render_pass: u64,
    pub topology: i32,
    pub polygon_mode: i32,
    pub cull_mode: u32,
    pub front_face: i32,
    pub depth_test: bool,
    pub depth_write: bool,
    pub depth_compare: i32,
    pub blend_enable: bool,
    pub src_color: i32,
    pub dst_color: i32,
    pub src_alpha: i32,
    pub dst_alpha: i32,
    pub write_mask: u32,
    pub vertex_bindings: &'a [VertexInputBindingDesc],
    pub vertex_attrs: &'a [VertexInputAttributeDesc],
}

fn write_shader_stage(enc: &mut CsEncoder, stage: u32, module: u64) {
    enc.write_i32(stype::PIPELINE_SHADER_STAGE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0); // flags
    enc.write_u32(stage);
    enc.write_handle(module);
    enc.write_cstr_opt(Some("main"));
    enc.write_simple_pointer(false); // pSpecializationInfo
}

pub fn encode_create_graphics_pipeline(
    enc: &mut CsEncoder,
    device: u64,
    desc: &GraphicsPipelineDesc<'_>,
    pipeline_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_GRAPHICS_PIPELINES, reply_flag(sync));
    enc.write_handle(device);
    enc.write_handle(0); // pipelineCache
    enc.write_u32(1); // createInfoCount
    enc.write_array_size(1);

    enc.write_i32(stype::GRAPHICS_PIPELINE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0); // flags
    enc.write_u32(2); // stageCount
    enc.write_array_size(2);
    write_shader_stage(enc, vk::shader_stage::VERTEX, desc.vs_module);
    write_shader_stage(enc, vk::shader_stage::FRAGMENT, desc.fs_module);

    // pVertexInputState
    enc.write_simple_pointer(true);
    enc.write_i32(stype::PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0);
    enc.write_u32(desc.vertex_bindings.len() as u32);
    enc.write_array_size(desc.vertex_bindings.len());
    for b in desc.vertex_bindings {
        enc.write_u32(b.binding);
        enc.write_u32(b.stride);
        enc.write_i32(b.input_rate);
    }
    enc.write_u32(desc.vertex_attrs.len() as u32);
    enc.write_array_size(desc.vertex_attrs.len());
    for a in desc.vertex_attrs {
        enc.write_u32(a.location);
        enc.write_u32(a.binding);
        enc.write_i32(a.format);
        enc.write_u32(a.offset);
    }

    // pInputAssemblyState
    enc.write_simple_pointer(true);
    enc.write_i32(stype::PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0);
    enc.write_i32(desc.topology);
    enc.write_bool32(false); // primitiveRestartEnable

    // pTessellationState = NULL
    enc.write_simple_pointer(false);

    // pViewportState (1 dynamic viewport, 1 dynamic scissor)
    enc.write_simple_pointer(true);
    enc.write_i32(stype::PIPELINE_VIEWPORT_STATE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0);
    enc.write_u32(1); // viewportCount
    enc.write_array_size(0); // pViewports = NULL (dynamic)
    enc.write_u32(1); // scissorCount
    enc.write_array_size(0); // pScissors = NULL (dynamic)

    // pRasterizationState
    enc.write_simple_pointer(true);
    enc.write_i32(stype::PIPELINE_RASTERIZATION_STATE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0);
    enc.write_bool32(false); // depthClampEnable
    enc.write_bool32(false); // rasterizerDiscardEnable
    enc.write_i32(desc.polygon_mode);
    enc.write_u32(desc.cull_mode);
    enc.write_i32(desc.front_face);
    enc.write_bool32(false); // depthBiasEnable
    enc.write_f32(0.0);
    enc.write_f32(0.0);
    enc.write_f32(0.0);
    enc.write_f32(1.0); // lineWidth

    // pMultisampleState
    enc.write_simple_pointer(true);
    enc.write_i32(stype::PIPELINE_MULTISAMPLE_STATE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0);
    enc.write_u32(1); // rasterizationSamples = 1
    enc.write_bool32(false);
    enc.write_f32(1.0);
    enc.write_array_size(0); // pSampleMask = NULL
    enc.write_bool32(false);
    enc.write_bool32(false);

    // pDepthStencilState
    enc.write_simple_pointer(true);
    enc.write_i32(stype::PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0);
    enc.write_bool32(desc.depth_test);
    enc.write_bool32(desc.depth_write);
    enc.write_i32(desc.depth_compare);
    enc.write_bool32(false); // depthBoundsTestEnable
    enc.write_bool32(false); // stencilTestEnable
    // front & back VkStencilOpState (7 u32/i32 each)
    enc.write_i32_array(&[0; 14]);
    enc.write_f32(0.0);
    enc.write_f32(1.0);

    // pColorBlendState
    enc.write_simple_pointer(true);
    enc.write_i32(stype::PIPELINE_COLOR_BLEND_STATE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0);
    enc.write_bool32(false); // logicOpEnable
    enc.write_i32(0); // logicOp
    enc.write_u32(1); // attachmentCount
    enc.write_array_size(1);
    enc.write_bool32(desc.blend_enable);
    enc.write_i32(desc.src_color);
    enc.write_i32(desc.dst_color);
    enc.write_i32(0); // ADD
    enc.write_i32(desc.src_alpha);
    enc.write_i32(desc.dst_alpha);
    enc.write_i32(0); // ADD
    enc.write_u32(desc.write_mask);
    enc.write_array_size(4); // blendConstants[4]
    enc.write_f32_array(&[0.0; 4]);

    // pDynamicState (VIEWPORT, SCISSOR)
    enc.write_simple_pointer(true);
    enc.write_i32(stype::PIPELINE_DYNAMIC_STATE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0);
    enc.write_u32(2);
    enc.write_array_size(2);
    enc.write_i32(vk::VK_DYNAMIC_STATE_VIEWPORT);
    enc.write_i32(vk::VK_DYNAMIC_STATE_SCISSOR);

    enc.write_handle(desc.layout);
    enc.write_handle(desc.render_pass);
    enc.write_u32(0); // subpass
    enc.write_handle(0); // basePipelineHandle
    enc.write_i32(-1); // basePipelineIndex

    enc.write_simple_pointer(false); // pAllocator
    enc.write_array_size(1); // pPipelines
    enc.write_handle(pipeline_id);
}

pub fn encode_create_compute_pipeline(
    enc: &mut CsEncoder,
    device: u64,
    cs_module: u64,
    layout: u64,
    pipeline_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_COMPUTE_PIPELINES, reply_flag(sync));
    enc.write_handle(device);
    enc.write_handle(0); // pipelineCache
    enc.write_u32(1);
    enc.write_array_size(1);

    enc.write_i32(stype::COMPUTE_PIPELINE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(0); // flags
    write_shader_stage(enc, vk::shader_stage::COMPUTE, cs_module);
    enc.write_handle(layout);
    enc.write_handle(0); // basePipelineHandle
    enc.write_i32(-1);

    enc.write_simple_pointer(false);
    enc.write_array_size(1);
    enc.write_handle(pipeline_id);
}

pub fn decode_create_pipelines_reply(
    dec: &mut CsDecoder<'_>,
    expected_cmd: i32,
) -> Result<u64, DecodeError> {
    dec.expect_reply_cmd(expected_cmd)?;
    dec.read_vk_result()?;
    dec.expect_array_size(1)?;
    dec.read_handle()
}

pub fn encode_destroy_pipeline(enc: &mut CsEncoder, device: u64, pipeline: u64) {
    enc.begin_cmd(cmd::DESTROY_PIPELINE, 0);
    enc.write_handle(device);
    enc.write_handle(pipeline);
    enc.write_simple_pointer(false);
}

// ---- Fences / Command Pools / Command Buffers / Submit ------------------

pub fn encode_create_fence(enc: &mut CsEncoder, device: u64, signaled: bool, fence_id: u64, sync: bool) {
    enc.begin_cmd(cmd::CREATE_FENCE, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::FENCE_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(if signaled { 1 } else { 0 });
    enc.write_simple_pointer(false);
    enc.write_simple_pointer(true);
    enc.write_handle(fence_id);
}

pub fn encode_destroy_fence(enc: &mut CsEncoder, device: u64, fence: u64) {
    enc.begin_cmd(cmd::DESTROY_FENCE, 0);
    enc.write_handle(device);
    enc.write_handle(fence);
    enc.write_simple_pointer(false);
}

pub fn encode_reset_fences(enc: &mut CsEncoder, device: u64, fences: &[u64]) {
    enc.begin_cmd(cmd::RESET_FENCES, 0);
    enc.write_handle(device);
    enc.write_u32(fences.len() as u32);
    enc.write_array_size(fences.len());
    for &f in fences {
        enc.write_handle(f);
    }
}

pub fn encode_get_fence_status(enc: &mut CsEncoder, device: u64, fence: u64) {
    enc.begin_cmd(cmd::GET_FENCE_STATUS, VK_COMMAND_GENERATE_REPLY_BIT_EXT);
    enc.write_handle(device);
    enc.write_handle(fence);
}

pub fn encode_wait_for_fences(
    enc: &mut CsEncoder,
    device: u64,
    fences: &[u64],
    wait_all: bool,
    timeout_ns: u64,
) {
    enc.begin_cmd(cmd::WAIT_FOR_FENCES, VK_COMMAND_GENERATE_REPLY_BIT_EXT);
    enc.write_handle(device);
    enc.write_u32(fences.len() as u32);
    enc.write_array_size(fences.len());
    for &f in fences {
        enc.write_handle(f);
    }
    enc.write_bool32(wait_all);
    enc.write_u64(timeout_ns);
}

pub fn encode_create_command_pool(
    enc: &mut CsEncoder,
    device: u64,
    queue_family_index: u32,
    flags: u32,
    pool_id: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::CREATE_COMMAND_POOL, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::COMMAND_POOL_CREATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(flags);
    enc.write_u32(queue_family_index);
    enc.write_simple_pointer(false);
    enc.write_simple_pointer(true);
    enc.write_handle(pool_id);
}

pub fn encode_destroy_command_pool(enc: &mut CsEncoder, device: u64, pool: u64) {
    enc.begin_cmd(cmd::DESTROY_COMMAND_POOL, 0);
    enc.write_handle(device);
    enc.write_handle(pool);
    enc.write_simple_pointer(false);
}

pub fn encode_reset_command_pool(enc: &mut CsEncoder, device: u64, pool: u64) {
    enc.begin_cmd(cmd::RESET_COMMAND_POOL, 0);
    enc.write_handle(device);
    enc.write_handle(pool);
    enc.write_u32(0);
}

pub fn encode_allocate_command_buffers(
    enc: &mut CsEncoder,
    device: u64,
    pool: u64,
    cmd_buf_ids: &[u64],
    sync: bool,
) {
    enc.begin_cmd(cmd::ALLOCATE_COMMAND_BUFFERS, reply_flag(sync));
    enc.write_handle(device);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::COMMAND_BUFFER_ALLOCATE_INFO);
    enc.write_simple_pointer(false);
    enc.write_handle(pool);
    enc.write_i32(vk::VK_COMMAND_BUFFER_LEVEL_PRIMARY);
    enc.write_u32(cmd_buf_ids.len() as u32);
    enc.write_array_size(cmd_buf_ids.len());
    for &id in cmd_buf_ids {
        enc.write_handle(id);
    }
}

pub fn encode_begin_command_buffer(enc: &mut CsEncoder, cmd_buf: u64, flags: u32) {
    enc.begin_cmd(cmd::BEGIN_COMMAND_BUFFER, 0);
    enc.write_handle(cmd_buf);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::COMMAND_BUFFER_BEGIN_INFO);
    enc.write_simple_pointer(false);
    enc.write_u32(flags);
    enc.write_simple_pointer(false); // pInheritanceInfo
}

pub fn encode_end_command_buffer(enc: &mut CsEncoder, cmd_buf: u64) {
    enc.begin_cmd(cmd::END_COMMAND_BUFFER, 0);
    enc.write_handle(cmd_buf);
}

pub fn encode_reset_command_buffer(enc: &mut CsEncoder, cmd_buf: u64) {
    enc.begin_cmd(cmd::RESET_COMMAND_BUFFER, 0);
    enc.write_handle(cmd_buf);
    enc.write_u32(0);
}

pub fn encode_queue_submit_single(
    enc: &mut CsEncoder,
    queue: u64,
    cmd_buf: u64,
    fence: u64,
    sync: bool,
) {
    enc.begin_cmd(cmd::QUEUE_SUBMIT, reply_flag(sync));
    enc.write_handle(queue);
    enc.write_u32(1); // submitCount
    enc.write_array_size(1);
    enc.write_i32(stype::SUBMIT_INFO);
    enc.write_simple_pointer(false); // pNext
    enc.write_u32(0); // waitSemaphoreCount
    enc.write_array_size(0); // pWaitSemaphores
    enc.write_array_size(0); // pWaitDstStageMask
    enc.write_u32(1); // commandBufferCount
    enc.write_array_size(1);
    enc.write_handle(cmd_buf);
    enc.write_u32(0); // signalSemaphoreCount
    enc.write_array_size(0); // pSignalSemaphores
    enc.write_handle(fence);
}

// ---- Command Buffer Recording (`vkCmd*`) --------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageBarrier {
    pub src_access: u32,
    pub dst_access: u32,
    pub old_layout: i32,
    pub new_layout: i32,
    pub image: u64,
    pub aspect_mask: u32,
}

pub fn encode_cmd_pipeline_barrier(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    src_stage: u32,
    dst_stage: u32,
    memory_barriers: &[(u32, u32)],
    image_barriers: &[ImageBarrier],
) {
    enc.begin_cmd(cmd::CMD_PIPELINE_BARRIER, 0);
    enc.write_handle(cmd_buf);
    enc.write_u32(src_stage);
    enc.write_u32(dst_stage);
    enc.write_u32(0); // dependencyFlags
    enc.write_u32(memory_barriers.len() as u32);
    enc.write_array_size(memory_barriers.len());
    for &(src_a, dst_a) in memory_barriers {
        enc.write_i32(stype::MEMORY_BARRIER);
        enc.write_simple_pointer(false);
        enc.write_u32(src_a);
        enc.write_u32(dst_a);
    }
    enc.write_u32(0); // bufferMemoryBarrierCount
    enc.write_array_size(0);
    enc.write_u32(image_barriers.len() as u32);
    enc.write_array_size(image_barriers.len());
    for b in image_barriers {
        enc.write_i32(stype::IMAGE_MEMORY_BARRIER);
        enc.write_simple_pointer(false);
        enc.write_u32(b.src_access);
        enc.write_u32(b.dst_access);
        enc.write_i32(b.old_layout);
        enc.write_i32(b.new_layout);
        enc.write_u32(VK_QUEUE_FAMILY_IGNORED);
        enc.write_u32(VK_QUEUE_FAMILY_IGNORED);
        enc.write_handle(b.image);
        enc.write_u32(b.aspect_mask);
        enc.write_u32(0); // baseMipLevel
        enc.write_u32(1); // levelCount
        enc.write_u32(0); // baseArrayLayer
        enc.write_u32(1); // layerCount
    }
}

pub fn encode_cmd_copy_buffer(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    src_buf: u64,
    dst_buf: u64,
    src_offset: u64,
    dst_offset: u64,
    size: u64,
) {
    enc.begin_cmd(cmd::CMD_COPY_BUFFER, 0);
    enc.write_handle(cmd_buf);
    enc.write_handle(src_buf);
    enc.write_handle(dst_buf);
    enc.write_u32(1);
    enc.write_array_size(1);
    enc.write_u64(src_offset);
    enc.write_u64(dst_offset);
    enc.write_u64(size);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BufferImageCopy {
    pub buffer_offset: u64,
    pub buffer_row_length: u32,
    pub buffer_image_height: u32,
    pub aspect_mask: u32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

fn write_buffer_image_copy(enc: &mut CsEncoder, r: &BufferImageCopy) {
    enc.write_u64(r.buffer_offset);
    enc.write_u32(r.buffer_row_length);
    enc.write_u32(r.buffer_image_height);
    enc.write_u32(r.aspect_mask);
    enc.write_u32(0); // mipLevel
    enc.write_u32(0); // baseArrayLayer
    enc.write_u32(1); // layerCount
    enc.write_i32_array(&[r.x, r.y, 0]);
    enc.write_u32_array(&[r.width, r.height, 1]);
}

pub fn encode_cmd_copy_buffer_to_image(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    src_buffer: u64,
    dst_image: u64,
    dst_layout: i32,
    region: &BufferImageCopy,
) {
    enc.begin_cmd(cmd::CMD_COPY_BUFFER_TO_IMAGE, 0);
    enc.write_handle(cmd_buf);
    enc.write_handle(src_buffer);
    enc.write_handle(dst_image);
    enc.write_i32(dst_layout);
    enc.write_u32(1);
    enc.write_array_size(1);
    write_buffer_image_copy(enc, region);
}

pub fn encode_cmd_copy_image_to_buffer(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    src_image: u64,
    src_layout: i32,
    dst_buffer: u64,
    region: &BufferImageCopy,
) {
    enc.begin_cmd(cmd::CMD_COPY_IMAGE_TO_BUFFER, 0);
    enc.write_handle(cmd_buf);
    enc.write_handle(src_image);
    enc.write_i32(src_layout);
    enc.write_handle(dst_buffer);
    enc.write_u32(1);
    enc.write_array_size(1);
    write_buffer_image_copy(enc, region);
}

pub fn encode_cmd_copy_image(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    src_image: u64,
    src_layout: i32,
    dst_image: u64,
    dst_layout: i32,
    src_xy: [i32; 2],
    dst_xy: [i32; 2],
    extent: [u32; 2],
) {
    enc.begin_cmd(cmd::CMD_COPY_IMAGE, 0);
    enc.write_handle(cmd_buf);
    enc.write_handle(src_image);
    enc.write_i32(src_layout);
    enc.write_handle(dst_image);
    enc.write_i32(dst_layout);
    enc.write_u32(1);
    enc.write_array_size(1);
    enc.write_u32_array(&[vk::aspect::COLOR, 0, 0, 1]); // srcSubresource
    enc.write_i32_array(&[src_xy[0], src_xy[1], 0]);
    enc.write_u32_array(&[vk::aspect::COLOR, 0, 0, 1]); // dstSubresource
    enc.write_i32_array(&[dst_xy[0], dst_xy[1], 0]);
    enc.write_u32_array(&[extent[0], extent[1], 1]);
}

pub fn encode_cmd_blit_image(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    src_image: u64,
    src_layout: i32,
    dst_image: u64,
    dst_layout: i32,
    src_rect: [i32; 4],
    dst_rect: [i32; 4],
    linear: bool,
) {
    enc.begin_cmd(cmd::CMD_BLIT_IMAGE, 0);
    enc.write_handle(cmd_buf);
    enc.write_handle(src_image);
    enc.write_i32(src_layout);
    enc.write_handle(dst_image);
    enc.write_i32(dst_layout);
    enc.write_u32(1);
    enc.write_array_size(1);
    enc.write_u32_array(&[vk::aspect::COLOR, 0, 0, 1]);
    enc.write_array_size(2);
    enc.write_i32_array(&[src_rect[0], src_rect[1], 0]);
    enc.write_i32_array(&[src_rect[2], src_rect[3], 1]);
    enc.write_u32_array(&[vk::aspect::COLOR, 0, 0, 1]);
    enc.write_array_size(2);
    enc.write_i32_array(&[dst_rect[0], dst_rect[1], 0]);
    enc.write_i32_array(&[dst_rect[2], dst_rect[3], 1]);
    enc.write_i32(if linear {
        vk::VK_FILTER_LINEAR
    } else {
        vk::VK_FILTER_NEAREST
    });
}

pub fn encode_cmd_clear_color_image(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    image: u64,
    layout: i32,
    color: [f32; 4],
) {
    enc.begin_cmd(cmd::CMD_CLEAR_COLOR_IMAGE, 0);
    enc.write_handle(cmd_buf);
    enc.write_handle(image);
    enc.write_i32(layout);
    enc.write_simple_pointer(true); // pColor
    enc.write_u32(0); // VkClearColorValue union tag 0 (float32)
    enc.write_array_size(4);
    enc.write_f32_array(&color);
    enc.write_u32(1); // rangeCount
    enc.write_array_size(1);
    enc.write_u32_array(&[vk::aspect::COLOR, 0, 1, 0, 1]);
}

pub fn encode_cmd_clear_depth_stencil_image(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    image: u64,
    layout: i32,
    depth: f32,
    stencil: u32,
) {
    enc.begin_cmd(cmd::CMD_CLEAR_DEPTH_STENCIL_IMAGE, 0);
    enc.write_handle(cmd_buf);
    enc.write_handle(image);
    enc.write_i32(layout);
    enc.write_simple_pointer(true); // pDepthStencil
    enc.write_f32(depth);
    enc.write_u32(stencil);
    enc.write_u32(1); // rangeCount
    enc.write_array_size(1);
    enc.write_u32_array(&[vk::aspect::DEPTH, 0, 1, 0, 1]);
}

pub fn encode_cmd_begin_render_pass(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    render_pass: u64,
    framebuffer: u64,
    width: u32,
    height: u32,
    clear_color: Option<[f32; 4]>,
) {
    enc.begin_cmd(cmd::CMD_BEGIN_RENDER_PASS, 0);
    enc.write_handle(cmd_buf);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::RENDER_PASS_BEGIN_INFO);
    enc.write_simple_pointer(false);
    enc.write_handle(render_pass);
    enc.write_handle(framebuffer);
    enc.write_i32_array(&[0, 0]);
    enc.write_u32_array(&[width, height]);
    if let Some(rgba) = clear_color {
        enc.write_u32(1);
        enc.write_array_size(1);
        enc.write_u32(0); // VkClearValue tag = color
        enc.write_u32(0); // VkClearColorValue tag = float32
        enc.write_array_size(4);
        enc.write_f32_array(&rgba);
    } else {
        enc.write_u32(0);
        enc.write_array_size(0);
    }
    enc.write_i32(vk::VK_SUBPASS_CONTENTS_INLINE);
}

pub fn encode_cmd_end_render_pass(enc: &mut CsEncoder, cmd_buf: u64) {
    enc.begin_cmd(cmd::CMD_END_RENDER_PASS, 0);
    enc.write_handle(cmd_buf);
}

pub fn encode_cmd_bind_pipeline(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    bind_point: i32,
    pipeline: u64,
) {
    enc.begin_cmd(cmd::CMD_BIND_PIPELINE, 0);
    enc.write_handle(cmd_buf);
    enc.write_i32(bind_point);
    enc.write_handle(pipeline);
}

pub fn encode_cmd_bind_descriptor_sets(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    bind_point: i32,
    layout: u64,
    sets: &[u64],
) {
    enc.begin_cmd(cmd::CMD_BIND_DESCRIPTOR_SETS, 0);
    enc.write_handle(cmd_buf);
    enc.write_i32(bind_point);
    enc.write_handle(layout);
    enc.write_u32(0); // firstSet
    enc.write_u32(sets.len() as u32);
    enc.write_array_size(sets.len());
    for &s in sets {
        enc.write_handle(s);
    }
    enc.write_u32(0); // dynamicOffsetCount
    enc.write_array_size(0);
}

pub fn encode_cmd_bind_vertex_buffers(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    first_binding: u32,
    buffers: &[u64],
    offsets: &[u64],
) {
    enc.begin_cmd(cmd::CMD_BIND_VERTEX_BUFFERS, 0);
    enc.write_handle(cmd_buf);
    enc.write_u32(first_binding);
    enc.write_u32(buffers.len() as u32);
    enc.write_array_size(buffers.len());
    for &b in buffers {
        enc.write_handle(b);
    }
    enc.write_array_size(offsets.len());
    for &o in offsets {
        enc.write_u64(o);
    }
}

pub fn encode_cmd_bind_index_buffer(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    buffer: u64,
    offset: u64,
    index_type: i32,
) {
    enc.begin_cmd(cmd::CMD_BIND_INDEX_BUFFER, 0);
    enc.write_handle(cmd_buf);
    enc.write_handle(buffer);
    enc.write_u64(offset);
    enc.write_i32(index_type);
}

pub fn encode_cmd_set_viewport(enc: &mut CsEncoder, cmd_buf: u64, viewport: [f32; 6]) {
    enc.begin_cmd(cmd::CMD_SET_VIEWPORT, 0);
    enc.write_handle(cmd_buf);
    enc.write_u32(0);
    enc.write_u32(1);
    enc.write_array_size(1);
    enc.write_f32_array(&viewport);
}

pub fn encode_cmd_set_scissor(enc: &mut CsEncoder, cmd_buf: u64, scissor: [i32; 4]) {
    enc.begin_cmd(cmd::CMD_SET_SCISSOR, 0);
    enc.write_handle(cmd_buf);
    enc.write_u32(0);
    enc.write_u32(1);
    enc.write_array_size(1);
    enc.write_i32(scissor[0]);
    enc.write_i32(scissor[1]);
    enc.write_u32(scissor[2].max(0) as u32);
    enc.write_u32(scissor[3].max(0) as u32);
}

pub fn encode_cmd_draw(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    vertex_count: u32,
    instance_count: u32,
    first_vertex: u32,
    first_instance: u32,
) {
    enc.begin_cmd(cmd::CMD_DRAW, 0);
    enc.write_handle(cmd_buf);
    enc.write_u32(vertex_count);
    enc.write_u32(instance_count);
    enc.write_u32(first_vertex);
    enc.write_u32(first_instance);
}

pub fn encode_cmd_draw_indexed(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    vertex_offset: i32,
    first_instance: u32,
) {
    enc.begin_cmd(cmd::CMD_DRAW_INDEXED, 0);
    enc.write_handle(cmd_buf);
    enc.write_u32(index_count);
    enc.write_u32(instance_count);
    enc.write_u32(first_index);
    enc.write_i32(vertex_offset);
    enc.write_u32(first_instance);
}

pub fn encode_cmd_dispatch(enc: &mut CsEncoder, cmd_buf: u64, x: u32, y: u32, z: u32) {
    enc.begin_cmd(cmd::CMD_DISPATCH, 0);
    enc.write_handle(cmd_buf);
    enc.write_u32(x);
    enc.write_u32(y);
    enc.write_u32(z);
}
