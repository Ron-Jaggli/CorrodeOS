//! The virtio GPU's control commands (5.7.6).
//!
//! Every request starts with the same 24-byte header and so does every
//! response; the response's type says whether it worked. These functions
//! write requests into a byte buffer and read responses out of one, so the
//! layout is checked by tests rather than trusted to a `repr(C)` struct.
//!
//! Only 2D display commands and 3D / blob / Venus commands (VirtIO 1.2 §5.7).

/// Device feature bits (lower 32 bits, `DEVICE_FEATURE_SELECT = 0`).
pub const F_VIRGL: u64 = 1 << 0;
pub const F_EDID: u64 = 1 << 1;
pub const F_RESOURCE_UUID: u64 = 1 << 2;
pub const F_RESOURCE_BLOB: u64 = 1 << 3;
pub const F_CONTEXT_INIT: u64 = 1 << 4;
pub const F_BLOB_ALIGNMENT: u64 = 1 << 5;

/// Offsets into the VirtIO GPU device-specific configuration space (`DEVICE` BAR region).
pub mod config {
    pub const EVENTS_READ: usize = 0x00;
    pub const EVENTS_CLEAR: usize = 0x04;
    pub const NUM_SCANOUTS: usize = 0x08;
    pub const NUM_CAPSETS: usize = 0x0c;
    pub const BLOB_ALIGNMENT: usize = 0x10;
}

pub const CMD_GET_DISPLAY_INFO: u32 = 0x0100;
pub const CMD_RESOURCE_CREATE_2D: u32 = 0x0101;
pub const CMD_RESOURCE_UNREF: u32 = 0x0102;
pub const CMD_SET_SCANOUT: u32 = 0x0103;
pub const CMD_RESOURCE_FLUSH: u32 = 0x0104;
pub const CMD_TRANSFER_TO_HOST_2D: u32 = 0x0105;
pub const CMD_RESOURCE_ATTACH_BACKING: u32 = 0x0106;
pub const CMD_RESOURCE_DETACH_BACKING: u32 = 0x0107;
pub const CMD_GET_CAPSET_INFO: u32 = 0x0108;
pub const CMD_GET_CAPSET: u32 = 0x0109;
pub const CMD_RESOURCE_CREATE_BLOB: u32 = 0x010c;
pub const CMD_SET_SCANOUT_BLOB: u32 = 0x010d;

pub const CMD_CTX_CREATE: u32 = 0x0200;
pub const CMD_CTX_DESTROY: u32 = 0x0201;
pub const CMD_CTX_ATTACH_RESOURCE: u32 = 0x0202;
pub const CMD_CTX_DETACH_RESOURCE: u32 = 0x0203;
pub const CMD_SUBMIT_3D: u32 = 0x0207;
pub const CMD_RESOURCE_MAP_BLOB: u32 = 0x0208;
pub const CMD_RESOURCE_UNMAP_BLOB: u32 = 0x0209;

pub const RESP_OK_NODATA: u32 = 0x1100;
pub const RESP_OK_DISPLAY_INFO: u32 = 0x1101;
pub const RESP_OK_CAPSET_INFO: u32 = 0x1102;
pub const RESP_OK_CAPSET: u32 = 0x1103;
pub const RESP_OK_MAP_INFO: u32 = 0x1106;
/// The first error type; every error is at or above it.
pub const RESP_ERR_UNSPEC: u32 = 0x1200;
pub const RESP_ERR_OUT_OF_MEMORY: u32 = 0x1201;
pub const RESP_ERR_INVALID_SCANOUT_ID: u32 = 0x1202;
pub const RESP_ERR_INVALID_RESOURCE_ID: u32 = 0x1203;
pub const RESP_ERR_INVALID_CONTEXT_ID: u32 = 0x1204;
pub const RESP_ERR_INVALID_PARAMETER: u32 = 0x1205;

pub const CAPSET_VIRGL: u32 = 1;
pub const CAPSET_VIRGL2: u32 = 2;
pub const CAPSET_VENUS: u32 = 4;

pub const SHM_ID_HOST_VISIBLE: u8 = 1;

pub const FLAG_FENCE: u32 = 1 << 0;
pub const FLAG_INFO_RING_IDX: u32 = 1 << 1;

pub const BLOB_MEM_GUEST: u32 = 0x0001;
pub const BLOB_MEM_HOST3D: u32 = 0x0002;
pub const BLOB_MEM_HOST3D_GUEST: u32 = 0x0003;

pub const BLOB_FLAG_USE_MAPPABLE: u32 = 0x0001;
pub const BLOB_FLAG_USE_SHAREABLE: u32 = 0x0002;
pub const BLOB_FLAG_USE_CROSS_DEVICE: u32 = 0x0004;

pub const MAP_CACHE_MASK: u32 = 0x0f;
pub const MAP_CACHE_NONE: u32 = 0x00;
pub const MAP_CACHE_CACHED: u32 = 0x01;
pub const MAP_CACHE_UNCACHED: u32 = 0x02;
pub const MAP_CACHE_WC: u32 = 0x03;

/// Bytes, little-endian, blue then green then red then unused: the same
/// pixels as a `0x00RRGGBB` word, which is what every other surface in
/// Corrode is.
pub const FORMAT_B8G8R8A8_UNORM: u32 = 1;
pub const FORMAT_B8G8R8X8_UNORM: u32 = 2;
pub const FORMAT_R8G8B8A8_UNORM: u32 = 67;

pub const HEADER_LEN: usize = 24;
pub const MAX_SCANOUTS: usize = 16;
pub const DISPLAY_INFO_LEN: usize = HEADER_LEN + MAX_SCANOUTS * 24;
pub const CREATE_2D_LEN: usize = HEADER_LEN + 16;
pub const UNREF_LEN: usize = HEADER_LEN + 8;
pub const SET_SCANOUT_LEN: usize = HEADER_LEN + 24;
pub const FLUSH_LEN: usize = HEADER_LEN + 24;
pub const TRANSFER_LEN: usize = HEADER_LEN + 32;
pub const ATTACH_LEN: usize = HEADER_LEN + 8;
pub const DETACH_LEN: usize = HEADER_LEN + 8;
pub const GET_CAPSET_INFO_LEN: usize = HEADER_LEN + 8;
pub const CAPSET_INFO_LEN: usize = HEADER_LEN + 16;
pub const GET_CAPSET_LEN: usize = HEADER_LEN + 8;
pub const CTX_CREATE_LEN: usize = HEADER_LEN + 72;
pub const CTX_DESTROY_LEN: usize = HEADER_LEN;
pub const CTX_RESOURCE_LEN: usize = HEADER_LEN + 8;
pub const SUBMIT_3D_LEN: usize = HEADER_LEN + 8;
pub const CREATE_BLOB_LEN: usize = HEADER_LEN + 32;
pub const MAP_BLOB_LEN: usize = HEADER_LEN + 16;
pub const MAP_INFO_LEN: usize = HEADER_LEN + 8;
pub const UNMAP_BLOB_LEN: usize = HEADER_LEN + 8;
pub const SET_SCANOUT_BLOB_LEN: usize = HEADER_LEN + 72;
pub const ENTRY_LEN: usize = 16;

/// A rectangle as the device counts: unsigned, from the top left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

fn put32(out: &mut [u8], at: usize, value: u32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn put64(out: &mut [u8], at: usize, value: u64) {
    out[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

fn get32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn put_rect(out: &mut [u8], at: usize, rect: Rect) {
    put32(out, at, rect.x);
    put32(out, at + 4, rect.y);
    put32(out, at + 8, rect.width);
    put32(out, at + 12, rect.height);
}

/// Start a request: type, then zeroes. No fences, no 3D context.
fn header(out: &mut [u8], kind: u32, len: usize) -> usize {
    out[..len].fill(0);
    put32(out, 0, kind);
    len
}

/// Ask what the displays are. Answered with [`DISPLAY_INFO_LEN`] bytes.
pub fn get_display_info(out: &mut [u8]) -> usize {
    header(out, CMD_GET_DISPLAY_INFO, HEADER_LEN)
}

/// Make resource `id`: `width` by `height` pixels of `format`, held by the
/// host, with no backing yet.
pub fn resource_create_2d(out: &mut [u8], id: u32, format: u32, width: u32, height: u32) -> usize {
    let len = header(out, CMD_RESOURCE_CREATE_2D, CREATE_2D_LEN);
    put32(out, 24, id);
    put32(out, 28, format);
    put32(out, 32, width);
    put32(out, 36, height);
    len
}

/// Give resource `id` its backing: `entries` runs of guest memory, which
/// follow this header in the request as [`backing_entry`]s.
pub fn resource_attach_backing(out: &mut [u8], id: u32, entries: u32) -> usize {
    let len = header(out, CMD_RESOURCE_ATTACH_BACKING, ATTACH_LEN);
    put32(out, 24, id);
    put32(out, 28, entries);
    len
}

/// One run of backing memory: a physical address and a length in bytes.
pub fn backing_entry(out: &mut [u8], address: u64, len: u32) -> usize {
    out[..ENTRY_LEN].fill(0);
    put64(out, 0, address);
    put32(out, 8, len);
    ENTRY_LEN
}

/// Show `rect` of resource `id` on `scanout`.
pub fn set_scanout(out: &mut [u8], scanout: u32, id: u32, rect: Rect) -> usize {
    let len = header(out, CMD_SET_SCANOUT, SET_SCANOUT_LEN);
    put_rect(out, 24, rect);
    put32(out, 40, scanout);
    put32(out, 44, id);
    len
}

/// Copy `rect` of resource `id` from its backing to the host. `offset` is
/// where the rectangle's first pixel is in the backing.
pub fn transfer_to_host_2d(out: &mut [u8], id: u32, rect: Rect, offset: u64) -> usize {
    let len = header(out, CMD_TRANSFER_TO_HOST_2D, TRANSFER_LEN);
    put_rect(out, 24, rect);
    put64(out, 40, offset);
    put32(out, 48, id);
    len
}

/// Say `rect` of resource `id` has changed, so whatever shows it updates.
pub fn resource_flush(out: &mut [u8], id: u32, rect: Rect) -> usize {
    let len = header(out, CMD_RESOURCE_FLUSH, FLUSH_LEN);
    put_rect(out, 24, rect);
    put32(out, 40, id);
    len
}

/// Drop a host resource reference.
pub fn resource_unref(out: &mut [u8], id: u32) -> usize {
    let len = header(out, CMD_RESOURCE_UNREF, UNREF_LEN);
    put32(out, 24, id);
    len
}

/// Query capability set at `index`. Answered with [`CAPSET_INFO_LEN`] bytes.
pub fn get_capset_info(out: &mut [u8], index: u32) -> usize {
    let len = header(out, CMD_GET_CAPSET_INFO, GET_CAPSET_INFO_LEN);
    put32(out, 24, index);
    len
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapsetInfo {
    pub capset_id: u32,
    pub max_version: u32,
    pub max_size: u32,
}

pub fn capset_info(bytes: &[u8]) -> Option<CapsetInfo> {
    if bytes.len() < CAPSET_INFO_LEN || response_type(bytes) != RESP_OK_CAPSET_INFO {
        return None;
    }
    Some(CapsetInfo {
        capset_id: get32(bytes, 24),
        max_version: get32(bytes, 28),
        max_size: get32(bytes, 32),
    })
}

/// Request capset payload for `(capset_id, capset_version)`.
pub fn get_capset(out: &mut [u8], capset_id: u32, version: u32) -> usize {
    let len = header(out, CMD_GET_CAPSET, GET_CAPSET_LEN);
    put32(out, 24, capset_id);
    put32(out, 28, version);
    len
}

/// Return capset bytes from a `RESP_OK_CAPSET` response.
pub fn capset_data(bytes: &[u8], max_size: usize) -> Option<&[u8]> {
    if bytes.len() < HEADER_LEN || response_type(bytes) != RESP_OK_CAPSET {
        return None;
    }
    let avail = bytes.len() - HEADER_LEN;
    let take = avail.min(max_size);
    Some(&bytes[HEADER_LEN..HEADER_LEN + take])
}

/// Decoded `struct virgl_renderer_capset_venus` (`src/venus_hw.h`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VenusCapset {
    pub wire_format_version: u32,
    pub vk_xml_version: u32,
    pub vk_ext_command_serialization_spec_version: u32,
    pub vk_mesa_venus_protocol_spec_version: u32,
    pub supports_blob_id_0: bool,
    pub allow_vk_wait_syncs: bool,
    pub supports_multiple_timelines: bool,
    pub use_guest_vram: bool,
}

impl VenusCapset {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 20 {
            return None;
        }
        let get_opt = |off: usize| -> u32 {
            if off + 4 <= bytes.len() {
                get32(bytes, off)
            } else {
                0
            }
        };
        Some(Self {
            wire_format_version: get32(bytes, 0),
            vk_xml_version: get32(bytes, 4),
            vk_ext_command_serialization_spec_version: get32(bytes, 8),
            vk_mesa_venus_protocol_spec_version: get32(bytes, 12),
            supports_blob_id_0: get32(bytes, 16) != 0,
            allow_vk_wait_syncs: get_opt(148) != 0,
            supports_multiple_timelines: get_opt(152) != 0,
            use_guest_vram: get_opt(156) != 0,
        })
    }
}

/// Create a 3D context (`context_init` = capset ID when `F_CONTEXT_INIT` is negotiated).
pub fn ctx_create(out: &mut [u8], ctx_id: u32, capset_id: u32, name: &[u8]) -> usize {
    let len = header(out, CMD_CTX_CREATE, CTX_CREATE_LEN);
    put32(out, 16, ctx_id);
    let n = name.len().min(64);
    put32(out, 24, n as u32);
    put32(out, 28, capset_id);
    out[32..32 + n].copy_from_slice(&name[..n]);
    len
}

pub fn ctx_destroy(out: &mut [u8], ctx_id: u32) -> usize {
    let len = header(out, CMD_CTX_DESTROY, CTX_DESTROY_LEN);
    put32(out, 16, ctx_id);
    len
}

pub fn ctx_attach_resource(out: &mut [u8], ctx_id: u32, resource_id: u32) -> usize {
    let len = header(out, CMD_CTX_ATTACH_RESOURCE, CTX_RESOURCE_LEN);
    put32(out, 16, ctx_id);
    put32(out, 24, resource_id);
    len
}

pub fn ctx_detach_resource(out: &mut [u8], ctx_id: u32, resource_id: u32) -> usize {
    let len = header(out, CMD_CTX_DETACH_RESOURCE, CTX_RESOURCE_LEN);
    put32(out, 16, ctx_id);
    put32(out, 24, resource_id);
    len
}

/// Header for `CMD_SUBMIT_3D`; `size` payload bytes follow (in chained descriptor or inline).
pub fn submit_3d(out: &mut [u8], ctx_id: u32, cmd_size: u32) -> usize {
    let len = header(out, CMD_SUBMIT_3D, SUBMIT_3D_LEN);
    put32(out, 16, ctx_id);
    put32(out, 24, cmd_size);
    len
}

/// Create a blob resource (`ctx_id` is in header offset 16).
pub fn resource_create_blob(
    out: &mut [u8],
    ctx_id: u32,
    resource_id: u32,
    blob_mem: u32,
    blob_flags: u32,
    nr_entries: u32,
    blob_id: u64,
    size: u64,
) -> usize {
    let len = header(out, CMD_RESOURCE_CREATE_BLOB, CREATE_BLOB_LEN);
    put32(out, 16, ctx_id);
    put32(out, 24, resource_id);
    put32(out, 28, blob_mem);
    put32(out, 32, blob_flags);
    put32(out, 36, nr_entries);
    put64(out, 40, blob_id);
    put64(out, 48, size);
    len
}

/// Map a blob resource into the `HOST_VISIBLE` SHM BAR at `offset`.
pub fn resource_map_blob(out: &mut [u8], resource_id: u32, offset: u64) -> usize {
    let len = header(out, CMD_RESOURCE_MAP_BLOB, MAP_BLOB_LEN);
    put32(out, 24, resource_id);
    put64(out, 32, offset);
    len
}

pub fn map_info(bytes: &[u8]) -> Option<u32> {
    if bytes.len() < MAP_INFO_LEN || response_type(bytes) != RESP_OK_MAP_INFO {
        return None;
    }
    Some(get32(bytes, 24))
}

pub fn resource_unmap_blob(out: &mut [u8], resource_id: u32) -> usize {
    let len = header(out, CMD_RESOURCE_UNMAP_BLOB, UNMAP_BLOB_LEN);
    put32(out, 24, resource_id);
    len
}

/// Point `scanout_id` at a blob resource (`SET_SCANOUT_BLOB`).
pub fn set_scanout_blob(
    out: &mut [u8],
    scanout_id: u32,
    resource_id: u32,
    rect: Rect,
    width: u32,
    height: u32,
    format: u32,
    stride: u32,
    offset: u32,
) -> usize {
    let len = header(out, CMD_SET_SCANOUT_BLOB, SET_SCANOUT_BLOB_LEN);
    put_rect(out, 24, rect);
    put32(out, 40, scanout_id);
    put32(out, 44, resource_id);
    put32(out, 48, width);
    put32(out, 52, height);
    put32(out, 56, format);
    put32(out, 64, stride);
    put32(out, 80, offset);
    len
}

/// The type of a response: [`RESP_OK_NODATA`], [`RESP_OK_DISPLAY_INFO`],
/// or an error. A response too short to have a header is reported as the
/// unspecified error, which is what it is.
pub fn response_type(bytes: &[u8]) -> u32 {
    if bytes.len() < HEADER_LEN {
        return RESP_ERR_UNSPEC;
    }
    get32(bytes, 0)
}

/// One display, as `GET_DISPLAY_INFO` describes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Display {
    pub rect: Rect,
    pub enabled: bool,
}

/// Read display `index` out of a display-info response.
pub fn display(bytes: &[u8], index: usize) -> Option<Display> {
    if index >= MAX_SCANOUTS || bytes.len() < DISPLAY_INFO_LEN {
        return None;
    }
    if response_type(bytes) != RESP_OK_DISPLAY_INFO {
        return None;
    }
    let at = HEADER_LEN + 24 * index;
    Some(Display {
        rect: Rect {
            x: get32(bytes, at),
            y: get32(bytes, at + 4),
            width: get32(bytes, at + 8),
            height: get32(bytes, at + 12),
        },
        enabled: get32(bytes, at + 16) != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Offsets below are those of the structures in Linux's
    // include/uapi/linux/virtio_gpu.h, written out by hand.

    #[test]
    fn create_2d_is_forty_bytes_in_the_right_order() {
        let mut out = [0xffu8; 64];
        assert_eq!(resource_create_2d(&mut out, 1, 2, 1280, 800), 40);
        assert_eq!(&out[0..4], &0x0101u32.to_le_bytes());
        // flags, fence_id, ctx_id, ring_idx and padding all zero.
        assert!(out[4..24].iter().all(|b| *b == 0));
        assert_eq!(get32(&out, 24), 1);
        assert_eq!(get32(&out, 28), 2);
        assert_eq!(get32(&out, 32), 1280);
        assert_eq!(get32(&out, 36), 800);
    }

    #[test]
    fn transfer_puts_the_offset_before_the_resource() {
        let mut out = [0u8; 64];
        let rect = Rect {
            x: 10,
            y: 20,
            width: 30,
            height: 40,
        };
        assert_eq!(transfer_to_host_2d(&mut out, 7, rect, 0x1_0000_0004), 56);
        assert_eq!(get32(&out, 0), CMD_TRANSFER_TO_HOST_2D);
        assert_eq!(
            [
                get32(&out, 24),
                get32(&out, 28),
                get32(&out, 32),
                get32(&out, 36)
            ],
            [10, 20, 30, 40]
        );
        assert_eq!(&out[40..48], &0x1_0000_0004u64.to_le_bytes());
        assert_eq!(get32(&out, 48), 7);
        assert_eq!(get32(&out, 52), 0);
    }

    #[test]
    fn scanout_and_flush_share_a_shape_but_not_an_order() {
        let rect = Rect {
            x: 0,
            y: 0,
            width: 1280,
            height: 800,
        };
        let mut scanout = [0u8; 48];
        let mut flush = [0u8; 48];
        assert_eq!(set_scanout(&mut scanout, 0, 1, rect), 48);
        assert_eq!(resource_flush(&mut flush, 1, rect), 48);
        // set_scanout: rect, scanout_id, resource_id.
        assert_eq!((get32(&scanout, 40), get32(&scanout, 44)), (0, 1));
        // resource_flush: rect, resource_id, padding.
        assert_eq!((get32(&flush, 40), get32(&flush, 44)), (1, 0));
    }

    #[test]
    fn backing_is_a_header_then_entries() {
        let mut out = [0u8; 32 + 16];
        let len = resource_attach_backing(&mut out, 1, 1);
        assert_eq!(len, 32);
        assert_eq!((get32(&out, 24), get32(&out, 28)), (1, 1));
        assert_eq!(backing_entry(&mut out[32..], 0xdead_b000, 4096), 16);
        assert_eq!(&out[32..40], &0xdead_b000u64.to_le_bytes());
        assert_eq!(get32(&out, 40), 4096);
        assert_eq!(get32(&out, 44), 0);
    }

    #[test]
    fn display_info_is_read_by_index() {
        let mut response = vec![0u8; DISPLAY_INFO_LEN];
        put32(&mut response, 0, RESP_OK_DISPLAY_INFO);
        let at = HEADER_LEN + 24;
        put_rect(
            &mut response,
            at,
            Rect {
                x: 0,
                y: 0,
                width: 1024,
                height: 768,
            },
        );
        put32(&mut response, at + 16, 1);

        assert_eq!(display(&response, 0).map(|d| d.enabled), Some(false));
        let second = display(&response, 1).unwrap();
        assert!(second.enabled);
        assert_eq!((second.rect.width, second.rect.height), (1024, 768));
        assert_eq!(display(&response, MAX_SCANOUTS), None);
        assert_eq!(display(&response[..100], 0), None);

        put32(&mut response, 0, RESP_ERR_UNSPEC);
        assert_eq!(display(&response, 1), None);
    }

    #[test]
    fn a_short_response_is_an_error() {
        assert_eq!(response_type(&[0; 10]), RESP_ERR_UNSPEC);
        let mut ok = [0u8; 24];
        put32(&mut ok, 0, RESP_OK_NODATA);
        assert_eq!(response_type(&ok), RESP_OK_NODATA);
    }

    #[test]
    fn capset_and_ctx_commands_match_virtio_gpu_h() {
        let mut out = [0xffu8; 128];
        assert_eq!(get_capset_info(&mut out, 1), 32);
        assert_eq!(get32(&out, 0), CMD_GET_CAPSET_INFO);
        assert_eq!(get32(&out, 24), 1);
        assert_eq!(get32(&out, 28), 0);

        assert_eq!(get_capset(&mut out, CAPSET_VENUS, 0), 32);
        assert_eq!(get32(&out, 0), CMD_GET_CAPSET);
        assert_eq!(get32(&out, 24), CAPSET_VENUS);
        assert_eq!(get32(&out, 28), 0);

        assert_eq!(ctx_create(&mut out, 7, CAPSET_VENUS, b"corrode"), 96);
        assert_eq!(get32(&out, 0), CMD_CTX_CREATE);
        assert_eq!(get32(&out, 16), 7);
        assert_eq!(get32(&out, 24), 7);
        assert_eq!(get32(&out, 28), CAPSET_VENUS);
        assert_eq!(&out[32..39], b"corrode");
        assert!(out[39..96].iter().all(|b| *b == 0));

        assert_eq!(ctx_destroy(&mut out, 7), 24);
        assert_eq!(get32(&out, 0), CMD_CTX_DESTROY);
        assert_eq!(get32(&out, 16), 7);

        assert_eq!(ctx_attach_resource(&mut out, 7, 42), 32);
        assert_eq!(get32(&out, 0), CMD_CTX_ATTACH_RESOURCE);
        assert_eq!(get32(&out, 16), 7);
        assert_eq!(get32(&out, 24), 42);

        assert_eq!(ctx_detach_resource(&mut out, 7, 42), 32);
        assert_eq!(get32(&out, 0), CMD_CTX_DETACH_RESOURCE);
        assert_eq!(get32(&out, 16), 7);
        assert_eq!(get32(&out, 24), 42);

        assert_eq!(submit_3d(&mut out, 7, 256), 32);
        assert_eq!(get32(&out, 0), CMD_SUBMIT_3D);
        assert_eq!(get32(&out, 16), 7);
        assert_eq!(get32(&out, 24), 256);
    }

    #[test]
    fn blob_and_scanout_blob_match_virtio_gpu_h() {
        let mut out = [0xffu8; 128];
        assert_eq!(
            resource_create_blob(
                &mut out,
                3,
                11,
                BLOB_MEM_HOST3D,
                BLOB_FLAG_USE_MAPPABLE,
                0,
                0x1122_3344_5566_7788,
                0x4_0000
            ),
            56
        );
        assert_eq!(get32(&out, 0), CMD_RESOURCE_CREATE_BLOB);
        assert_eq!(get32(&out, 16), 3);
        assert_eq!(get32(&out, 24), 11);
        assert_eq!(get32(&out, 28), BLOB_MEM_HOST3D);
        assert_eq!(get32(&out, 32), BLOB_FLAG_USE_MAPPABLE);
        assert_eq!(get32(&out, 36), 0);
        assert_eq!(&out[40..48], &0x1122_3344_5566_7788u64.to_le_bytes());
        assert_eq!(&out[48..56], &0x4_0000u64.to_le_bytes());

        assert_eq!(resource_map_blob(&mut out, 11, 0x20_0000), 40);
        assert_eq!(get32(&out, 0), CMD_RESOURCE_MAP_BLOB);
        assert_eq!(get32(&out, 24), 11);
        assert_eq!(&out[32..40], &0x20_0000u64.to_le_bytes());

        assert_eq!(resource_unmap_blob(&mut out, 11), 32);
        assert_eq!(get32(&out, 0), CMD_RESOURCE_UNMAP_BLOB);
        assert_eq!(get32(&out, 24), 11);

        assert_eq!(resource_unref(&mut out, 11), 32);
        assert_eq!(get32(&out, 0), CMD_RESOURCE_UNREF);
        assert_eq!(get32(&out, 24), 11);

        let rect = Rect {
            x: 1,
            y: 2,
            width: 800,
            height: 600,
        };
        assert_eq!(
            set_scanout_blob(&mut out, 0, 11, rect, 800, 600, FORMAT_B8G8R8X8_UNORM, 3200, 0),
            96
        );
        assert_eq!(get32(&out, 0), CMD_SET_SCANOUT_BLOB);
        assert_eq!(get32(&out, 40), 0);
        assert_eq!(get32(&out, 44), 11);
        assert_eq!(get32(&out, 48), 800);
        assert_eq!(get32(&out, 52), 600);
        assert_eq!(get32(&out, 56), FORMAT_B8G8R8X8_UNORM);
        assert_eq!(get32(&out, 64), 3200);
        assert_eq!(get32(&out, 80), 0);

        let mut resp = [0u8; 40];
        put32(&mut resp, 0, RESP_OK_CAPSET_INFO);
        put32(&mut resp, 24, CAPSET_VENUS);
        put32(&mut resp, 28, 0);
        put32(&mut resp, 32, 160);
        assert_eq!(
            capset_info(&resp),
            Some(CapsetInfo {
                capset_id: CAPSET_VENUS,
                max_version: 0,
                max_size: 160,
            })
        );

        let mut map_resp = [0u8; 32];
        put32(&mut map_resp, 0, RESP_OK_MAP_INFO);
        put32(&mut map_resp, 24, MAP_CACHE_WC);
        assert_eq!(map_info(&map_resp), Some(MAP_CACHE_WC));

        let mut cap = [0u8; 160];
        put32(&mut cap, 0, 1);
        put32(&mut cap, 16, 1);
        put32(&mut cap, 148, 1);
        put32(&mut cap, 152, 1);
        let parsed = VenusCapset::parse(&cap).unwrap();
        assert_eq!(parsed.wire_format_version, 1);
        assert!(parsed.supports_blob_id_0);
        assert!(parsed.allow_vk_wait_syncs);
        assert!(parsed.supports_multiple_timelines);
        assert!(!parsed.use_guest_vram);
    }
}
