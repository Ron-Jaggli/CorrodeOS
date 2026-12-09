//! Minimal Vulkan 1.1 over VirtIO-GPU Venus (`VK_MESA_venus_protocol`) encoder.
//!
//! `no_std + alloc`, zero external crates. Used by `user/virtio-gpu` to drive host
//! Vulkan hardware inside QEMU's `virglrenderer` Venus proxy via shared SHM blobs.

#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod commands;
pub mod cs;
pub mod spirv;
pub mod transport;
pub mod vk;

#[cfg(test)]
mod tests {
    use super::*;
    use cs::{CsDecoder, CsEncoder, DecodeError};
    use transport::RingLayout;
    use vk::{cmd, stype, VK_COMMAND_GENERATE_REPLY_BIT_EXT};

    #[test]
    fn ring_layout_is_aligned_and_valid() {
        let layout = RingLayout::default_256k();
        assert!(layout.validate());
        assert!(layout.buffer_size.is_power_of_two());
        assert_eq!(layout.buffer_offset, 0x1000);
        assert_eq!(layout.reply_offset, 0x21000);
    }

    #[test]
    fn create_and_notify_ring_wire_format() {
        let layout = RingLayout::default_256k();
        let mut enc = CsEncoder::new();
        transport::encode_create_ring(&mut enc, 1, 7, &layout, 1000);
        let b = enc.as_slice();
        assert_eq!(i32::from_le_bytes(b[0..4].try_into().unwrap()), cmd::CREATE_RING_MESA);
        assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()), 0);
        assert_eq!(u64::from_le_bytes(b[8..16].try_into().unwrap()), 1); // ring
        assert_eq!(u64::from_le_bytes(b[16..24].try_into().unwrap()), 1); // simple_ptr(true)
        assert_eq!(i32::from_le_bytes(b[24..28].try_into().unwrap()), stype::RING_CREATE_INFO_MESA);
        assert_eq!(u64::from_le_bytes(b[28..36].try_into().unwrap()), 0); // pNext = NULL
        assert_eq!(u32::from_le_bytes(b[36..40].try_into().unwrap()), 0); // flags
        assert_eq!(u32::from_le_bytes(b[40..44].try_into().unwrap()), 7); // resourceId

        enc.clear();
        transport::encode_notify_ring(&mut enc, 1, 42, 0);
        assert_eq!(enc.len(), 24);
        let nb = enc.as_slice();
        assert_eq!(i32::from_le_bytes(nb[0..4].try_into().unwrap()), cmd::NOTIFY_RING_MESA);
        assert_eq!(u64::from_le_bytes(nb[8..16].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(nb[16..20].try_into().unwrap()), 42);
        assert_eq!(u32::from_le_bytes(nb[20..24].try_into().unwrap()), 0);
    }

    #[test]
    fn get_device_queue2_chains_timeline_info() {
        let mut enc = CsEncoder::new();
        commands::encode_get_device_queue2(&mut enc, 10, 0, 0, 1, 20, true);
        let b = enc.as_slice();
        assert_eq!(i32::from_le_bytes(b[0..4].try_into().unwrap()), cmd::GET_DEVICE_QUEUE_2);
        assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()), VK_COMMAND_GENERATE_REPLY_BIT_EXT);
        assert_eq!(u64::from_le_bytes(b[8..16].try_into().unwrap()), 10); // device
        assert_eq!(u64::from_le_bytes(b[16..24].try_into().unwrap()), 1); // pQueueInfo ptr
        assert_eq!(i32::from_le_bytes(b[24..28].try_into().unwrap()), stype::DEVICE_QUEUE_INFO_2);
        assert_eq!(u64::from_le_bytes(b[28..36].try_into().unwrap()), 1); // pNext ptr
        assert_eq!(i32::from_le_bytes(b[36..40].try_into().unwrap()), stype::DEVICE_QUEUE_TIMELINE_INFO_MESA);
        assert_eq!(u64::from_le_bytes(b[40..48].try_into().unwrap()), 0); // pNext null
        assert_eq!(u32::from_le_bytes(b[48..52].try_into().unwrap()), 1); // ringIdx
    }

    #[test]
    fn decodes_physical_device_properties_and_rejects_truncation() {
        let mut rep = CsEncoder::new();
        rep.write_i32(cmd::GET_PHYSICAL_DEVICE_PROPERTIES);
        rep.write_simple_pointer(true);
        rep.write_u32(vk::VK_API_VERSION_1_1);
        rep.write_u32(123);
        rep.write_u32(0x10de);
        rep.write_u32(0x2486);
        rep.write_i32(2); // discrete GPU
        let mut name = [0u8; 256];
        name[..11].copy_from_slice(b"RTX 3060 Ti");
        rep.write_array_size(256);
        rep.write_blob_array(&name);
        rep.write_array_size(16);
        rep.write_blob_array(&[7u8; 16]);
        // VkPhysicalDeviceLimits exact field count
        rep.write_u32(16384); // max 1D
        rep.write_u32(32768); // max 2D
        for _ in 0..9 { rep.write_u32(1); }
        rep.write_u64(1); rep.write_u64(1);
        for _ in 0..39 { rep.write_u32(1); }
        rep.write_array_size(3); rep.write_u32_array(&[1, 1, 1]);
        rep.write_u32(1);
        rep.write_array_size(3); rep.write_u32_array(&[1, 1, 1]);
        for _ in 0..8 { rep.write_u32(1); }
        rep.write_array_size(2); rep.write_u32_array(&[1, 1]);
        rep.write_array_size(2); rep.write_f32_array(&[0.0, 1.0]);
        rep.write_u32(8);
        for _ in 0..4 { rep.write_u64(256); }
        for _ in 0..27 { rep.write_u32(1); }
        rep.write_array_size(2); rep.write_f32_array(&[1.0, 1.0]);
        rep.write_array_size(2); rep.write_f32_array(&[1.0, 1.0]);
        for _ in 0..4 { rep.write_u32(1); }
        for _ in 0..3 { rep.write_u64(64); }
        // Sparse props
        for _ in 0..5 { rep.write_u32(0); }

        let mut dec = CsDecoder::new(rep.as_slice());
        let props = commands::decode_get_physical_device_properties_reply(&mut dec).unwrap();
        assert_eq!(props.vendor_id, 0x10de);
        assert_eq!(props.device_id, 0x2486);
        assert_eq!(props.name_str(), "RTX 3060 Ti");
        assert_eq!(props.max_image_dimension_2d, 32768);
        assert_eq!(dec.remaining(), 0);

        let mut bad = CsDecoder::new(&rep.as_slice()[..32]);
        assert_eq!(
            commands::decode_get_physical_device_properties_reply(&mut bad),
            Err(DecodeError::Truncated)
        );
    }

    #[test]
    fn encodes_memory_props_request_with_partial_array_counts() {
        let mut enc = CsEncoder::new();
        commands::encode_get_physical_device_memory_properties(&mut enc, 99);
        // Header (8) + handle (8) + simple_ptr (8) + array_size(32) (8) + array_size(16) (8)
        assert_eq!(enc.len(), 40);
        assert_eq!(u64::from_le_bytes(enc.as_slice()[24..32].try_into().unwrap()), 32);
        assert_eq!(u64::from_le_bytes(enc.as_slice()[32..40].try_into().unwrap()), 16);
    }

    #[test]
    fn spirv_reflector_handles_storage_buffer() {
        // Minimal synthetic SPIR-V with StorageBuffer at set=0, binding=0
        let words = [
            0x0723_0203u32, // magic
            0x0001_0300,    // version 1.3
            0, 10, 0,
            // OpDecorate %9 DescriptorSet 0
            (4 << 16) | 71, 9, 34, 0,
            // OpDecorate %9 Binding 0
            (4 << 16) | 71, 9, 33, 0,
            // OpTypeStruct %7
            (2 << 16) | 30, 7,
            // OpTypePointer %8 StorageBuffer %7
            (4 << 16) | 32, 8, 12, 7,
            // OpVariable %8 %9 StorageBuffer
            (4 << 16) | 59, 8, 9, 12,
        ];
        let bindings = spirv::reflect_bindings(&words, vk::shader_stage::COMPUTE);
        assert_eq!(bindings.len(), 1);
        assert_eq!(bindings[0].binding, 0);
        assert_eq!(bindings[0].descriptor_type, vk::descriptor_type::STORAGE_BUFFER);
    }

    #[test]
    fn encodes_clear_draw_and_dispatch() {
        let mut enc = CsEncoder::new();
        commands::encode_cmd_clear_color_image(
            &mut enc,
            1,
            2,
            vk::image_layout::TRANSFER_DST_OPTIMAL,
            [1.0, 0.0, 0.0, 1.0],
        );
        commands::encode_cmd_clear_depth_stencil_image(
            &mut enc,
            1,
            3,
            vk::image_layout::TRANSFER_DST_OPTIMAL,
            1.0,
            0,
        );
        commands::encode_cmd_draw(&mut enc, 1, 3, 1, 0, 0);
        commands::encode_cmd_dispatch(&mut enc, 1, 2, 1, 1);
        assert!(enc.len() > 64);
    }

    #[test]
    fn decodes_memory_properties_reply() {
        let mut rep = CsEncoder::new();
        rep.write_i32(cmd::GET_PHYSICAL_DEVICE_MEMORY_PROPERTIES);
        rep.write_simple_pointer(true);
        rep.write_u32(2); // 2 memory types
        rep.write_array_size(vk::VK_MAX_MEMORY_TYPES);
        rep.write_u32(vk::memory_property::DEVICE_LOCAL);
        rep.write_u32(0);
        rep.write_u32(vk::memory_property::HOST_VISIBLE | vk::memory_property::HOST_COHERENT);
        rep.write_u32(1);
        for _ in 2..vk::VK_MAX_MEMORY_TYPES {
            rep.write_u32(0);
            rep.write_u32(0);
        }
        rep.write_u32(2); // 2 heaps
        rep.write_array_size(vk::VK_MAX_MEMORY_HEAPS);
        rep.write_u64(8 * 1024 * 1024 * 1024);
        rep.write_u32(1); // DEVICE_LOCAL_BIT
        rep.write_u64(4 * 1024 * 1024 * 1024);
        rep.write_u32(0);
        for _ in 2..vk::VK_MAX_MEMORY_HEAPS {
            rep.write_u64(0);
            rep.write_u32(0);
        }
        let mut dec = CsDecoder::new(rep.as_slice());
        let mem = commands::decode_get_physical_device_memory_properties_reply(&mut dec).unwrap();
        assert_eq!(mem.total_device_local_bytes(), 8 * 1024 * 1024 * 1024);
        assert_eq!(
            mem.find_memory_type(
                0b11,
                vk::memory_property::HOST_VISIBLE | vk::memory_property::HOST_COHERENT
            ),
            Some(1)
        );
    }
}
