//! Venus transport commands (`VK_MESA_venus_protocol`).
//!
//! Verified against `vn_protocol_renderer_transport.h` and `vkr_ring.c`.

use crate::cs::CsEncoder;
use crate::vk::{cmd, stype, VK_COMMAND_GENERATE_REPLY_BIT_EXT};

/// Fixed 256 KiB shared-memory ring + reply stream layout inside one
/// `VIRTIO_GPU_BLOB_MEM_HOST3D` mappable blob resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingLayout {
    pub total_size: usize,
    pub head_offset: usize,
    pub tail_offset: usize,
    pub status_offset: usize,
    pub extra_offset: usize,
    pub extra_size: usize,
    pub buffer_offset: usize,
    pub buffer_size: usize,
    pub reply_offset: usize,
    pub reply_size: usize,
}

impl RingLayout {
    /// Standard 256 KiB ring: 128 KiB circular command ring + 124 KiB reply stream.
    pub const fn default_256k() -> Self {
        Self {
            total_size: 256 * 1024,
            head_offset: 0x0,
            tail_offset: 0x40,
            status_offset: 0x80,
            extra_offset: 0x100,
            extra_size: 4,
            buffer_offset: 0x1000,
            buffer_size: 0x20000, // 128 KiB (power of two)
            reply_offset: 0x21000,
            reply_size: 0x1F000, // 124 KiB
        }
    }

    pub const fn validate(&self) -> bool {
        self.buffer_size.is_power_of_two()
            && self.head_offset + 4 <= self.tail_offset
            && self.tail_offset + 4 <= self.status_offset
            && self.status_offset + 4 <= self.extra_offset
            && self.extra_offset + self.extra_size <= self.buffer_offset
            && self.buffer_offset + self.buffer_size <= self.reply_offset
            && self.reply_offset + self.reply_size <= self.total_size
    }
}

/// Encode `vkSetReplyCommandStreamMESA` (flags = 0).
pub fn encode_set_reply_command_stream(
    enc: &mut CsEncoder,
    resource_id: u32,
    offset: usize,
    size: usize,
) {
    enc.begin_cmd(cmd::SET_REPLY_COMMAND_STREAM_MESA, 0);
    enc.write_simple_pointer(true);
    enc.write_u32(resource_id);
    enc.write_size(offset);
    enc.write_size(size);
}

/// Encode `vkSeekReplyCommandStreamMESA` (flags = 0).
pub fn encode_seek_reply_command_stream(enc: &mut CsEncoder, position: usize) {
    enc.begin_cmd(cmd::SEEK_REPLY_COMMAND_STREAM_MESA, 0);
    enc.write_size(position);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandStreamDesc {
    pub resource_id: u32,
    pub offset: usize,
    pub size: usize,
}

/// Encode `vkExecuteCommandStreamsMESA`.
pub fn encode_execute_command_streams(
    enc: &mut CsEncoder,
    streams: &[CommandStreamDesc],
    reply_positions: Option<&[usize]>,
    flags: u32,
) {
    enc.begin_cmd(cmd::EXECUTE_COMMAND_STREAMS_MESA, 0);
    enc.write_u32(streams.len() as u32);
    enc.write_array_size(streams.len());
    for s in streams {
        enc.write_u32(s.resource_id);
        enc.write_size(s.offset);
        enc.write_size(s.size);
    }
    match reply_positions {
        Some(pos) => {
            enc.write_array_size(pos.len());
            for &p in pos {
                enc.write_size(p);
            }
        }
        None => enc.write_array_size(0),
    }
    enc.write_u32(0); // dependencyCount
    enc.write_array_size(0); // pDependencies
    enc.write_u32(flags);
}

/// Encode `vkCreateRingMESA` (sent initially via `VIRTIO_GPU_CMD_SUBMIT_3D`).
pub fn encode_create_ring(
    enc: &mut CsEncoder,
    ring_id: u64,
    resource_id: u32,
    layout: &RingLayout,
    idle_timeout_us: u64,
) {
    enc.begin_cmd(cmd::CREATE_RING_MESA, 0);
    enc.write_u64(ring_id);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::RING_CREATE_INFO_MESA);
    enc.write_simple_pointer(false); // pNext
    enc.write_u32(0); // flags
    enc.write_u32(resource_id);
    enc.write_size(0); // offset in resource
    enc.write_size(layout.buffer_offset + layout.buffer_size);
    enc.write_u64(idle_timeout_us);
    enc.write_size(layout.head_offset);
    enc.write_size(layout.tail_offset);
    enc.write_size(layout.status_offset);
    enc.write_size(layout.buffer_offset);
    enc.write_size(layout.buffer_size);
    enc.write_size(layout.extra_offset);
    enc.write_size(layout.extra_size);
}

/// Encode `vkDestroyRingMESA`.
pub fn encode_destroy_ring(enc: &mut CsEncoder, ring_id: u64) {
    enc.begin_cmd(cmd::DESTROY_RING_MESA, 0);
    enc.write_u64(ring_id);
}

/// Encode `vkNotifyRingMESA` (sent via `VIRTIO_GPU_CMD_SUBMIT_3D` to wake the host ring thread).
pub fn encode_notify_ring(enc: &mut CsEncoder, ring_id: u64, seqno: u32, flags: u32) {
    enc.begin_cmd(cmd::NOTIFY_RING_MESA, 0);
    enc.write_u64(ring_id);
    enc.write_u32(seqno);
    enc.write_u32(flags);
}

/// Encode `vkGetMemoryResourcePropertiesMESA` (sync, with reply bit).
pub fn encode_get_memory_resource_properties(enc: &mut CsEncoder, device: u64, resource_id: u32) {
    enc.begin_cmd(
        cmd::GET_MEMORY_RESOURCE_PROPERTIES_MESA,
        VK_COMMAND_GENERATE_REPLY_BIT_EXT,
    );
    enc.write_handle(device);
    enc.write_u32(resource_id);
    enc.write_simple_pointer(true);
    enc.write_i32(stype::MEMORY_RESOURCE_PROPERTIES_MESA);
    enc.write_simple_pointer(false); // pNext
}
