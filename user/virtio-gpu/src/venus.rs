//! VirtIO-GPU Venus (`VK_MESA_venus_protocol`) 3D acceleration server.
//!
//! Uses a single VirtIO Venus context (`ctx_id = 1`) and 256 KiB SHM ring inside
//! BAR4 `hostmem` to multiplex isolated per-client `corrode_abi::gpu3d` contexts
//! onto the host Vulkan GPU (`virglrenderer 1.3.0`).

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{fence, Ordering};

use corrode_gpu3d::{
    decode_stream, pack_adapter_name_words, validate_spirv, AdapterCaps, BlendFactor, CmpFunc,
    Command, CullMode, FillMode, Format, ShaderStage,
};
use corrode_rt::abi::{gpu, gpu3d};
use corrode_rt::{println, Error};
use corrode_venus::commands::{
    self, BufferImageCopy, DescriptorPoolSize, DescriptorSetLayoutBinding, DescriptorWriteInfo,
    GraphicsPipelineDesc, ImageBarrier, VertexInputAttributeDesc, VertexInputBindingDesc,
    WriteDescriptorSet,
};
use corrode_venus::cs::{CsDecoder, CsEncoder};
use corrode_venus::spirv::{reflect_bindings_bytes, ReflectedBinding};
use corrode_venus::transport::{self, RingLayout};
use corrode_venus::vk::{self, PhysicalDeviceMemoryProperties, PhysicalDeviceProperties};
use corrode_virtio::gpu as vcmd;

use crate::{Device, Pages, Screen, PAGE};

const VENUS_CTX_ID: u32 = 1;
const RING_ID: u64 = 1;
const STAGING_TOTAL: usize = 4 * 1024 * 1024;
const STAGING_HALF: usize = STAGING_TOTAL / 2;
const FENCE_TIMEOUT_NS: u64 = 5_000_000_000;

/// Free-list allocator over mapped BAR4 `hostmem`.
struct HostMemAlloc {
    base_ptr: *mut u8,
    total_len: u64,
    free_ranges: Vec<(u64, u64)>,
}

impl HostMemAlloc {
    fn new(base_ptr: *mut u8, total_len: u64) -> Self {
        let mut free_ranges = Vec::new();
        if total_len > 0 {
            free_ranges.push((0, total_len));
        }
        Self {
            base_ptr,
            total_len,
            free_ranges,
        }
    }

    fn alloc(&mut self, bytes: u64) -> Option<u64> {
        let aligned = bytes.div_ceil(PAGE as u64) * PAGE as u64;
        if aligned == 0 || aligned > self.total_len {
            return None;
        }
        for i in 0..self.free_ranges.len() {
            let (off, len) = self.free_ranges[i];
            if len >= aligned {
                if len == aligned {
                    self.free_ranges.remove(i);
                } else {
                    self.free_ranges[i] = (off + aligned, len - aligned);
                }
                return Some(off);
            }
        }
        None
    }

    fn free(&mut self, off: u64, bytes: u64) {
        let aligned = bytes.div_ceil(PAGE as u64) * PAGE as u64;
        self.free_ranges.push((off, aligned));
        self.free_ranges.sort_by_key(|r| r.0);
        let mut merged: Vec<(u64, u64)> = Vec::with_capacity(self.free_ranges.len());
        for (o, l) in self.free_ranges.drain(..) {
            if let Some(last) = merged.last_mut() {
                if last.0 + last.1 == o {
                    last.1 += l;
                    continue;
                }
            }
            merged.push((o, l));
        }
        self.free_ranges = merged;
    }

    fn ptr(&self, off: u64) -> *mut u8 {
        // SAFETY: `off` was allocated within `0..self.total_len`.
        unsafe { self.base_ptr.add(off as usize) }
    }
}

pub(crate) struct VenusRing {
    base: *mut u8,
    layout: RingLayout,
    tail: u32,
    reply_cursor: usize,
}

impl VenusRing {
    fn head(&self) -> u32 {
        // SAFETY: `base + head_offset` is 4B-aligned inside the mapped 256 KiB SHM blob.
        unsafe { self.base.add(self.layout.head_offset).cast::<u32>().read_volatile() }
    }

    fn write_tail(&mut self, tail: u32) {
        self.tail = tail;
        // SAFETY: `base + tail_offset` is 4B-aligned inside the mapped 256 KiB SHM blob.
        unsafe {
            self.base
                .add(self.layout.tail_offset)
                .cast::<u32>()
                .write_volatile(tail);
        }
    }

    fn status(&self) -> u32 {
        // SAFETY: `base + status_offset` is 4B-aligned inside the mapped 256 KiB SHM blob.
        unsafe {
            self.base
                .add(self.layout.status_offset)
                .cast::<u32>()
                .read_volatile()
        }
    }

    fn notify_host(&self, dev: &mut Device, seqno: u32) -> Result<(), Error> {
        let mut enc = CsEncoder::with_capacity(32);
        transport::encode_notify_ring(&mut enc, RING_ID, seqno, 0);
        submit_3d_bytes(dev, VENUS_CTX_ID, enc.as_slice())
    }

    fn wait_space(&mut self, dev: &mut Device, needed: usize) -> Result<(), Error> {
        let cap = self.layout.buffer_size;
        if needed > cap {
            return Err(Error::NoSpace);
        }
        for iter in 0..2_000_000u32 {
            let st = self.status();
            if (st & vk::VK_RING_STATUS_FATAL_BIT_MESA) != 0 {
                println!("venus      : ring fatal status {:#x} while waiting space", st);
                return Err(Error::Refused);
            }
            let used = self.tail.wrapping_sub(self.head()) as usize;
            if cap.saturating_sub(used) >= needed {
                return Ok(());
            }
            if (st & vk::VK_RING_STATUS_IDLE_BIT_MESA) != 0 || (iter & 1023) == 1023 {
                let _ = self.notify_host(dev, self.tail);
            }
            corrode_rt::yield_now();
        }
        Err(Error::Invalid)
    }

    pub(crate) fn submit_bytes(&mut self, dev: &mut Device, bytes: &[u8]) -> Result<u32, Error> {
        if bytes.is_empty() {
            return Ok(self.tail);
        }
        self.wait_space(dev, bytes.len())?;

        let cap = self.layout.buffer_size;
        let off = (self.tail as usize) & (cap - 1);
        let first = (cap - off).min(bytes.len());
        // SAFETY: ring buffer is mapped writable inside our 256 KiB SHM blob and
        // `wait_space` ensured `bytes.len()` free space ahead of `head`.
        unsafe {
            let dst1 = self.base.add(self.layout.buffer_offset + off);
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), dst1, first);
            if first < bytes.len() {
                let dst2 = self.base.add(self.layout.buffer_offset);
                core::ptr::copy_nonoverlapping(bytes.as_ptr().add(first), dst2, bytes.len() - first);
            }
        }
        fence(Ordering::SeqCst);
        let target = self.tail.wrapping_add(bytes.len() as u32);
        self.write_tail(target);
        fence(Ordering::SeqCst);

        let st = self.status();
        if (st & vk::VK_RING_STATUS_FATAL_BIT_MESA) != 0 {
            println!("venus      : ring fatal bit set after tail update");
            return Err(Error::Refused);
        }
        if (st & vk::VK_RING_STATUS_IDLE_BIT_MESA) != 0 {
            self.notify_host(dev, target)?;
        }
        Ok(target)
    }

    pub(crate) fn wait_target(&mut self, dev: &mut Device, target: u32) -> Result<(), Error> {
        for iter in 0..5_000_000u32 {
            let head = self.head();
            if (head.wrapping_sub(target) as i32) >= 0 {
                fence(Ordering::Acquire);
                return Ok(());
            }
            let st = self.status();
            if (st & vk::VK_RING_STATUS_FATAL_BIT_MESA) != 0 {
                println!(
                    "venus      : ring fatal status {:#x} (head={}, target={})",
                    st, head, target
                );
                return Err(Error::Refused);
            }
            if (st & vk::VK_RING_STATUS_IDLE_BIT_MESA) != 0 || (iter & 2047) == 512 {
                let _ = self.notify_host(dev, target);
            }
            corrode_rt::yield_now();
        }
        println!("venus      : ring wait timeout (head={}, target={})", self.head(), target);
        Err(Error::Invalid)
    }

    fn maybe_reset_reply_stream(&mut self, dev: &mut Device) -> Result<(), Error> {
        if self.reply_cursor > self.layout.reply_size / 2 {
            let mut enc = CsEncoder::with_capacity(24);
            transport::encode_seek_reply_command_stream(&mut enc, 0);
            let target = self.submit_bytes(dev, enc.as_slice())?;
            self.wait_target(dev, target)?;
            self.reply_cursor = 0;
        }
        Ok(())
    }

    pub(crate) fn call_sync<F, T>(&mut self, dev: &mut Device, cmd_bytes: &[u8], decode: F) -> Result<T, Error>
    where
        F: FnOnce(&mut CsDecoder<'_>) -> Result<T, corrode_venus::cs::DecodeError>,
    {
        self.maybe_reset_reply_stream(dev)?;
        let target = self.submit_bytes(dev, cmd_bytes)?;
        self.wait_target(dev, target)?;
        // SAFETY: reply stream lies within the 256 KiB SHM blob and host signaled
        // completion via `head >= target` before our `Acquire` fence.
        let reply_slice = unsafe {
            core::slice::from_raw_parts(
                self.base.add(self.layout.reply_offset + self.reply_cursor),
                self.layout.reply_size - self.reply_cursor,
            )
        };
        let mut dec = CsDecoder::new(reply_slice);
        let val = decode(&mut dec).map_err(|e| {
            let w0 = u32::from_le_bytes([reply_slice[0], reply_slice[1], reply_slice[2], reply_slice[3]]);
            let w1 = u32::from_le_bytes([reply_slice[4], reply_slice[5], reply_slice[6], reply_slice[7]]);
            let w2 = u32::from_le_bytes([reply_slice[8], reply_slice[9], reply_slice[10], reply_slice[11]]);
            println!(
                "venus      : reply decode error at cursor={}: {:?} (words={:#x}, {:#x}, {:#x})",
                self.reply_cursor, e, w0, w1, w2
            );
            Error::Refused
        })?;
        self.reply_cursor += dec.position();
        Ok(val)
    }
}

fn submit_3d_bytes(dev: &mut Device, ctx_id: u32, payload: &[u8]) -> Result<(), Error> {
    if payload.len() > PAGE {
        return Err(Error::NoSpace);
    }
    let header_len = vcmd::submit_3d(dev.request(0), ctx_id, payload.len() as u32);
    dev.scratch_req_mut(payload.len()).copy_from_slice(payload);
    let buf = corrode_virtio::queue::Buffer {
        address: dev.scratch_req_phys()?,
        len: payload.len() as u32,
        device_writes: false,
    };
    dev.one(header_len, &[buf], vcmd::HEADER_LEN)
}

fn ctx_attach_resource(dev: &mut Device, ctx_id: u32, res_id: u32) -> Result<(), Error> {
    let len = vcmd::ctx_attach_resource(dev.request(0), ctx_id, res_id);
    dev.one(len, &[], vcmd::HEADER_LEN)
}

fn ctx_detach_resource(dev: &mut Device, ctx_id: u32, res_id: u32) -> Result<(), Error> {
    let len = vcmd::ctx_detach_resource(dev.request(0), ctx_id, res_id);
    dev.one(len, &[], vcmd::HEADER_LEN)
}

fn resource_unref(dev: &mut Device, res_id: u32) -> Result<(), Error> {
    let len = vcmd::resource_unref(dev.request(0), res_id);
    dev.one(len, &[], vcmd::HEADER_LEN)
}

fn resource_map_blob(dev: &mut Device, res_id: u32, offset: u64) -> Result<(), Error> {
    let len = vcmd::resource_map_blob(dev.request(0), res_id, offset);
    let kind = dev.one_scratch_resp(len, &[], vcmd::MAP_INFO_LEN)?;
    if kind >= vcmd::RESP_ERR_UNSPEC {
        println!("venus      : RESOURCE_MAP_BLOB failed ({:#x})", kind);
        return Err(Error::Refused);
    }
    Ok(())
}

fn resource_unmap_blob(dev: &mut Device, res_id: u32) -> Result<(), Error> {
    let len = vcmd::resource_unmap_blob(dev.request(0), res_id);
    dev.one(len, &[], vcmd::HEADER_LEN)
}

#[derive(Clone)]
struct BufferObj {
    vk_buf: u64,
    vk_mem: u64,
    size: u64,
}

#[derive(Clone)]
struct TextureObj {
    vk_img: u64,
    vk_mem: u64,
    vk_view: u64,
    width: u32,
    height: u32,
    format: Format,
    aspect: u32,
    layout: i32,
}

#[derive(Clone)]
struct ShaderObj {
    vk_module: u64,
    stage: ShaderStage,
    bindings: Vec<ReflectedBinding>,
}

#[derive(Clone)]
struct GraphicsPipelineObj {
    vk_pipeline: u64,
    vk_layout: u64,
    vk_desc_layout: u64,
    vk_render_pass: u64,
    bindings: Vec<ReflectedBinding>,
}

#[derive(Clone)]
struct ComputePipelineObj {
    vk_pipeline: u64,
    vk_layout: u64,
    vk_desc_layout: u64,
    bindings: Vec<ReflectedBinding>,
}

struct PendingReadback {
    staging_off: usize,
    shmem_off: usize,
    width: u32,
    height: u32,
    row_pitch: u32,
    bpp: u32,
    is_texture: bool,
}

struct FrameSlot {
    cmd_buf: u64,
    fence: u64,
    desc_pool: u64,
    in_flight: bool,
    fence_id: u64,
    staging_cursor: usize,
    readbacks: Vec<PendingReadback>,
    transient_fbs: Vec<u64>,
}

struct ClientCtx {
    slot: usize,
    ctx_id: u32,
    shmem: Pages,
    staging_res_id: u32,
    staging_hostmem_off: u64,
    staging_ptr: *mut u8,
    staging_buf: u64,
    staging_mem: u64,
    cmd_pool: u64,
    frames: [FrameSlot; gpu3d::MAX_FRAMES_IN_FLIGHT],
    next_fence_id: u64,
    last_fence_id: u64,
    buffers: BTreeMap<u32, BufferObj>,
    textures: BTreeMap<u32, TextureObj>,
    shaders: BTreeMap<u32, ShaderObj>,
    gfx_pipelines: BTreeMap<u32, GraphicsPipelineObj>,
    comp_pipelines: BTreeMap<u32, ComputePipelineObj>,
}

pub(crate) struct VenusServer {
    hostmem: HostMemAlloc,
    pub(crate) ring: VenusRing,
    next_res_id: u32,
    next_vk_id: u64,
    pub(crate) vk_device: u64,
    pub(crate) vk_queue: u64,
    pub(crate) queue_family: u32,
    mem_props: PhysicalDeviceMemoryProperties,
    phys_props: PhysicalDeviceProperties,
    pub(crate) default_sampler: u64,
    adapter_caps: AdapterCaps,
    ctxs: [Option<ClientCtx>; gpu::MAX_CTXS],
}

impl VenusServer {
    pub(crate) fn alloc_vk_id(&mut self) -> u64 {
        let id = self.next_vk_id;
        self.next_vk_id += 1;
        id
    }

    pub(crate) fn alloc_res_id(&mut self) -> u32 {
        let id = self.next_res_id;
        self.next_res_id += 1;
        id
    }

    pub(crate) fn init(dev: &mut Device) -> Result<Self, Error> {
        let Some((shm_ptr, shm_len)) = dev.host_shm_ptr() else {
            println!("venus      : no BAR4 hostmem window");
            return Err(Error::Empty);
        };
        let num_capsets = dev.read_device32(vcmd::config::NUM_CAPSETS).unwrap_or(0);
        let mut venus_info = None;
        for idx in 0..num_capsets {
            let len = vcmd::get_capset_info(dev.request(0), idx);
            dev.one(len, &[], vcmd::CAPSET_INFO_LEN)?;
            let info = vcmd::capset_info(dev.response(0, vcmd::CAPSET_INFO_LEN))
                .ok_or(Error::Invalid)?;
            if info.capset_id == vcmd::CAPSET_VENUS {
                venus_info = Some(info);
                break;
            }
        }
        let Some(info) = venus_info else {
            println!("venus      : CAPSET_VENUS not advertised by device");
            return Err(Error::Refused);
        };
        let len = vcmd::get_capset(dev.request(0), vcmd::CAPSET_VENUS, info.max_version);
        let resp_kind = dev.one_scratch_resp(len, &[], PAGE)?;
        if resp_kind >= vcmd::RESP_ERR_UNSPEC {
            println!("venus      : GET_CAPSET failed ({:#x})", resp_kind);
            return Err(Error::Refused);
        }
        let capset_bytes = dev.scratch_resp(PAGE);
        let Some(capset_payload) = vcmd::capset_data(capset_bytes, info.max_size as usize) else {
            println!("venus      : truncated Venus capset");
            return Err(Error::Invalid);
        };
        let Some(capset) = vcmd::VenusCapset::parse(capset_payload) else {
            println!("venus      : invalid Venus capset");
            return Err(Error::Invalid);
        };
        if capset.wire_format_version != 1 {
            println!("venus      : unsupported wire_format_version {}", capset.wire_format_version);
            return Err(Error::Invalid);
        }

        // Create single VirtIO-GPU Venus context (`ctx_id = 1`, capset_id = CAPSET_VENUS).
        let len = vcmd::ctx_create(dev.request(0), VENUS_CTX_ID, vcmd::CAPSET_VENUS, b"corrode-venus");
        dev.one(len, &[], vcmd::HEADER_LEN)?;

        let mut hostmem = HostMemAlloc::new(shm_ptr, shm_len as u64);
        let layout = RingLayout::default_256k();
        let ring_hostmem_off = hostmem.alloc(layout.total_size as u64).ok_or(Error::NoSpace)?;
        let ring_res_id = 2u32;

        let len = vcmd::resource_create_blob(
            dev.request(0),
            VENUS_CTX_ID,
            ring_res_id,
            vcmd::BLOB_MEM_HOST3D,
            vcmd::BLOB_FLAG_USE_MAPPABLE,
            0,
            0,
            layout.total_size as u64,
        );
        dev.one(len, &[], vcmd::HEADER_LEN)?;
        ctx_attach_resource(dev, VENUS_CTX_ID, ring_res_id)?;
        resource_map_blob(dev, ring_res_id, ring_hostmem_off)?;

        let ring_ptr = hostmem.ptr(ring_hostmem_off);
        // SAFETY: newly mapped 256 KiB SHM blob inside BAR4.
        unsafe { core::ptr::write_bytes(ring_ptr, 0, layout.total_size) };
        fence(Ordering::SeqCst);

        let mut ring = VenusRing {
            base: ring_ptr,
            layout,
            tail: 0,
            reply_cursor: 0,
        };

        let mut enc = CsEncoder::with_capacity(256);
        transport::encode_create_ring(&mut enc, RING_ID, ring_res_id, &layout, 50_000_000);
        submit_3d_bytes(dev, VENUS_CTX_ID, enc.as_slice())?;

        enc.clear();
        transport::encode_set_reply_command_stream(
            &mut enc,
            ring_res_id,
            layout.reply_offset,
            layout.reply_size,
        );
        let target = ring.submit_bytes(dev, enc.as_slice())?;
        ring.wait_target(dev, target)?;

        let mut next_vk_id = 1u64;
        let mut alloc_id = || {
            let id = next_vk_id;
            next_vk_id += 1;
            id
        };

        // 1. vkCreateInstance (no layers/extensions allowed in virglrenderer 1.3.0)
        let vk_instance = alloc_id();
        enc.clear();
        commands::encode_create_instance(
            &mut enc,
            "corrode-virtio-gpu",
            vk::VK_API_VERSION_1_1,
            vk_instance,
            true,
        );
        let _ = ring.call_sync(dev, enc.as_slice(), |d| {
            commands::decode_create_handle_reply(d, vk::cmd::CREATE_INSTANCE)
        })?;

        // 2. vkEnumeratePhysicalDevices (count -> ids)
        enc.clear();
        commands::encode_enumerate_physical_devices(&mut enc, vk_instance, &[]);
        let (pd_count, _) = ring.call_sync(dev, enc.as_slice(), |d| {
            commands::decode_enumerate_physical_devices_reply(d)
        })?;
        if pd_count == 0 {
            println!("venus      : no Vulkan physical devices visible");
            return Err(Error::Empty);
        }
        let pd_want = (pd_count as usize).min(8);
        let mut pd_ids = Vec::with_capacity(pd_want);
        for _ in 0..pd_want {
            pd_ids.push(alloc_id());
        }
        enc.clear();
        commands::encode_enumerate_physical_devices(&mut enc, vk_instance, &pd_ids);
        let (_, phys_devs) = ring.call_sync(dev, enc.as_slice(), |d| {
            commands::decode_enumerate_physical_devices_reply(d)
        })?;

        // Prefer a discrete/integrated GPU if multiple adapters exist.
        let mut chosen_pd = phys_devs[0];
        let mut chosen_props = None;
        for &pd in &phys_devs {
            enc.clear();
            commands::encode_get_physical_device_properties(&mut enc, pd);
            let props = ring.call_sync(dev, enc.as_slice(), |d| {
                commands::decode_get_physical_device_properties_reply(d)
            })?;
            if chosen_props.is_none() || props.device_type == 2 {
                let is_discrete = props.device_type == 2;
                chosen_pd = pd;
                chosen_props = Some(props);
                if is_discrete {
                    break;
                }
            }
        }
        let phys_props = chosen_props.ok_or(Error::Empty)?;

        // 3. Queue families
        enc.clear();
        commands::encode_get_physical_device_queue_family_properties(&mut enc, chosen_pd, 0);
        let (qf_count, _) = ring.call_sync(dev, enc.as_slice(), |d| {
            commands::decode_get_physical_device_queue_family_properties_reply(d)
        })?;
        enc.clear();
        commands::encode_get_physical_device_queue_family_properties(
            &mut enc,
            chosen_pd,
            qf_count.min(32),
        );
        let (_, qf_props) = ring.call_sync(dev, enc.as_slice(), |d| {
            commands::decode_get_physical_device_queue_family_properties_reply(d)
        })?;
        let queue_family = qf_props
            .iter()
            .position(|q| {
                let want = vk::queue_flags::GRAPHICS | vk::queue_flags::COMPUTE;
                (q.queue_flags & want) == want
            })
            .unwrap_or(0) as u32;

        // 4. Memory properties
        enc.clear();
        commands::encode_get_physical_device_memory_properties(&mut enc, chosen_pd);
        let mem_props = ring.call_sync(dev, enc.as_slice(), |d| {
            commands::decode_get_physical_device_memory_properties_reply(d)
        })?;

        // 5. vkCreateDevice + vkGetDeviceQueue2 (ringIdx = 1!)
        let vk_device = alloc_id();
        enc.clear();
        commands::encode_create_device(&mut enc, chosen_pd, queue_family, vk_device, true);
        let _ = ring.call_sync(dev, enc.as_slice(), |d| {
            commands::decode_create_handle_reply(d, vk::cmd::CREATE_DEVICE)
        })?;

        let vk_queue = alloc_id();
        enc.clear();
        commands::encode_get_device_queue2(
            &mut enc,
            vk_device,
            queue_family,
            0,
            RING_ID as u32,
            vk_queue,
            true,
        );
        let _ = ring.call_sync(dev, enc.as_slice(), |d| {
            commands::decode_get_device_queue2_reply(d)
        })?;

        let default_sampler = alloc_id();
        enc.clear();
        commands::encode_create_sampler(&mut enc, vk_device, true, default_sampler, true);
        let _ = ring.call_sync(dev, enc.as_slice(), |d| {
            commands::decode_create_handle_reply(d, vk::cmd::CREATE_SAMPLER)
        })?;

        let vram_mib = (mem_props.total_device_local_bytes() / (1024 * 1024)) as u32;
        let caps_bits = (gpu3d::CAP_CLEAR_PRESENT
            | gpu3d::CAP_COPY_DMA
            | gpu3d::CAP_DRAW_3D
            | gpu3d::CAP_COMPUTE) as u32;
        let adapter_caps = AdapterCaps::from_name(
            phys_props.name_bytes(),
            vram_mib,
            caps_bits,
            gpu3d::MAX_FRAMES_IN_FLIGHT as u32,
            phys_props.vendor_id,
            phys_props.device_id,
        );

        let api_maj = phys_props.api_version >> 22;
        let api_min = (phys_props.api_version >> 12) & 0x3ff;
        println!(
            "venus      : {} ({:04x}:{:04x}), {} MiB VRAM, Vulkan {}.{} (SHM {} MiB)",
            phys_props.name_str(),
            phys_props.vendor_id,
            phys_props.device_id,
            vram_mib,
            api_maj,
            api_min,
            shm_len / (1024 * 1024)
        );

        Ok(Self {
            hostmem,
            ring,
            next_res_id: 3,
            next_vk_id,
            vk_device,
            vk_queue,
            queue_family,
            mem_props,
            phys_props,
            default_sampler,
            adapter_caps,
            ctxs: [const { None }; gpu::MAX_CTXS],
        })
    }

    pub(crate) fn handle(&mut self, screen: &mut Screen, msg: corrode_rt::Message) -> [u64; 4] {
        match msg.label {
            gpu3d::QUERY_CAPS => self.handle_query_caps(msg.words),
            gpu3d::OPEN_CTX => self.handle_open_ctx(&mut screen.device, msg.words),
            gpu3d::SUBMIT => self.handle_submit(&mut screen.device, msg.words),
            gpu3d::WAIT_FENCE => self.handle_wait_fence(&mut screen.device, msg.words),
            gpu3d::PRESENT_SURFACE => self.handle_present_surface(screen, msg.words),
            gpu3d::CLOSE_CTX => self.handle_close_ctx(&mut screen.device, msg.words),
            _ => [gpu3d::status::INVALID, 0, 0, 0],
        }
    }

    fn handle_query_caps(&self, words: [u64; 4]) -> [u64; 4] {
        let ctx_id = words[0];
        let part_or_off = words[1];
        if ctx_id == 0 {
            let (w1, w2, n) = pack_adapter_name_words(self.phys_props.name_bytes());
            return match part_or_off {
                0 => [
                    gpu3d::status::OK,
                    self.adapter_caps.caps as u64,
                    self.adapter_caps.vram_mib as u64,
                    n as u64,
                ],
                1 => w1,
                2 => w2,
                _ => [gpu3d::status::INVALID, 0, 0, 0],
            };
        }
        let Some(slot) = ctx_id.checked_sub(1).and_then(|s| usize::try_from(s).ok()) else {
            return [gpu3d::status::BAD_CTX, 0, 0, 0];
        };
        let Some(ctx) = self.ctxs.get(slot).and_then(|c| c.as_ref()) else {
            return [gpu3d::status::BAD_CTX, 0, 0, 0];
        };
        let off = part_or_off as usize;
        if off.saturating_add(corrode_gpu3d::ADAPTER_CAPS_LEN) > ctx.shmem.len {
            return [gpu3d::status::INVALID, 0, 0, 0];
        }
        // SAFETY: `off..+ADAPTER_CAPS_LEN` checked inside `ctx.shmem`.
        let out = unsafe {
            core::slice::from_raw_parts_mut(ctx.shmem.base.add(off), corrode_gpu3d::ADAPTER_CAPS_LEN)
        };
        if self.adapter_caps.encode(out).is_err() {
            return [gpu3d::status::INVALID, 0, 0, 0];
        }
        [
            gpu3d::status::OK,
            self.adapter_caps.caps as u64,
            self.adapter_caps.vram_mib as u64,
            self.adapter_caps.name_bytes().len() as u64,
        ]
    }

    fn handle_open_ctx(&mut self, dev: &mut Device, words: [u64; 4]) -> [u64; 4] {
        let Some(slot) = self.ctxs.iter().position(Option::is_none) else {
            return [gpu3d::status::TOO_MANY_CTXS, 0, 0, 0];
        };
        let shmem_slot = gpu::CTX_SHMEM_BASE + slot;
        let rw = corrode_rt::abi::rights::READ | corrode_rt::abi::rights::WRITE;
        let Ok(rights) = corrode_rt::copy(gpu::INCOMING, shmem_slot, rw) else {
            return [gpu3d::status::INVALID, 0, 0, 0];
        };
        if (rights & rw) != rw {
            let _ = corrode_rt::delete(shmem_slot);
            return [gpu3d::status::INVALID, 0, 0, 0];
        }
        let Ok(shmem) = Pages::map(shmem_slot) else {
            let _ = corrode_rt::delete(shmem_slot);
            return [gpu3d::status::NO_MEMORY, 0, 0, 0];
        };
        if words[0] != 0 && shmem.len < words[0] as usize {
            let _ = corrode_rt::delete(shmem_slot);
            return [gpu3d::status::INVALID, 0, 0, 0];
        }

        match self.create_client_ctx(dev, slot, shmem) {
            Ok(ctx) => {
                let ctx_id = ctx.ctx_id as u64;
                let mapped_bytes = ctx.shmem.len as u64;
                self.ctxs[slot] = Some(ctx);
                [
                    gpu3d::status::OK,
                    ctx_id,
                    gpu3d::MAX_FRAMES_IN_FLIGHT as u64,
                    mapped_bytes,
                ]
            }
            Err(status) => {
                let _ = corrode_rt::delete(shmem_slot);
                [status, 0, 0, 0]
            }
        }
    }

    fn create_client_ctx(
        &mut self,
        dev: &mut Device,
        slot: usize,
        shmem: Pages,
    ) -> Result<ClientCtx, u64> {
        let staging_buf = self.alloc_vk_id();
        let staging_mem = self.alloc_vk_id();
        let cmd_pool = self.alloc_vk_id();
        let cb0 = self.alloc_vk_id();
        let cb1 = self.alloc_vk_id();
        let f0 = self.alloc_vk_id();
        let f1 = self.alloc_vk_id();
        let dp0 = self.alloc_vk_id();
        let dp1 = self.alloc_vk_id();

        let mut enc = CsEncoder::with_capacity(512);
        commands::encode_create_buffer(
            &mut enc,
            self.vk_device,
            STAGING_TOTAL as u64,
            vk::buffer_usage::TRANSFER_SRC | vk::buffer_usage::TRANSFER_DST,
            staging_buf,
            true,
        );
        if self
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_create_handle_reply(d, vk::cmd::CREATE_BUFFER)
            })
            .is_err()
        {
            return Err(gpu3d::status::NO_MEMORY);
        }

        enc.clear();
        commands::encode_get_buffer_memory_requirements(&mut enc, self.vk_device, staging_buf);
        let Ok(reqs) = self.ring.call_sync(dev, enc.as_slice(), |d| {
            commands::decode_memory_requirements_reply(
                d,
                vk::cmd::GET_BUFFER_MEMORY_REQUIREMENTS,
            )
        }) else {
            return Err(gpu3d::status::DEVICE_LOST);
        };

        let host_flags = vk::memory_property::HOST_VISIBLE | vk::memory_property::HOST_COHERENT;
        let Some(mem_type) = self.mem_props.find_memory_type(reqs.memory_type_bits, host_flags)
        else {
            return Err(gpu3d::status::NO_MEMORY);
        };
        let alloc_size = reqs.size.max(STAGING_TOTAL as u64).div_ceil(PAGE as u64) * PAGE as u64;

        enc.clear();
        commands::encode_allocate_memory(
            &mut enc,
            self.vk_device,
            alloc_size,
            mem_type,
            Some(vk::external_memory::OPAQUE_FD | vk::external_memory::DMA_BUF),
            staging_mem,
            true,
        );
        if self
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_create_handle_reply(d, vk::cmd::ALLOCATE_MEMORY)
            })
            .is_err()
        {
            enc.clear();
            commands::encode_allocate_memory(
                &mut enc,
                self.vk_device,
                alloc_size,
                mem_type,
                Some(vk::external_memory::OPAQUE_FD),
                staging_mem,
                true,
            );
            if self
                .ring
                .call_sync(dev, enc.as_slice(), |d| {
                    commands::decode_create_handle_reply(d, vk::cmd::ALLOCATE_MEMORY)
                })
                .is_err()
            {
                return Err(gpu3d::status::NO_MEMORY);
            }
        }

        enc.clear();
        commands::encode_bind_buffer_memory(
            &mut enc,
            self.vk_device,
            staging_buf,
            staging_mem,
            0,
            true,
        );
        if self
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_result_reply(d, vk::cmd::BIND_BUFFER_MEMORY)
            })
            .is_err()
        {
            return Err(gpu3d::status::DEVICE_LOST);
        }

        // Export & map the 4 MiB VkDeviceMemory blob via VirtIO-GPU `hostmem`.
        let staging_res_id = self.alloc_res_id();
        let Some(staging_off) = self.hostmem.alloc(alloc_size) else {
            return Err(gpu3d::status::NO_MEMORY);
        };
        let len = vcmd::resource_create_blob(
            dev.request(0),
            VENUS_CTX_ID,
            staging_res_id,
            vcmd::BLOB_MEM_HOST3D,
            vcmd::BLOB_FLAG_USE_MAPPABLE,
            0,
            staging_mem,
            alloc_size,
        );
        if dev.one(len, &[], vcmd::HEADER_LEN).is_err()
            || ctx_attach_resource(dev, VENUS_CTX_ID, staging_res_id).is_err()
            || resource_map_blob(dev, staging_res_id, staging_off).is_err()
        {
            self.hostmem.free(staging_off, alloc_size);
            return Err(gpu3d::status::NO_MEMORY);
        }

        let staging_ptr = self.hostmem.ptr(staging_off);

        // Create command pool, 2 command buffers, 2 fences, 2 descriptor pools.
        enc.clear();
        commands::encode_create_command_pool(
            &mut enc,
            self.vk_device,
            self.queue_family,
            vk::pool_flags::COMMAND_POOL_RESET_COMMAND_BUFFER,
            cmd_pool,
            false,
        );
        commands::encode_allocate_command_buffers(&mut enc, self.vk_device, cmd_pool, &[cb0, cb1], false);
        commands::encode_create_fence(&mut enc, self.vk_device, false, f0, false);
        commands::encode_create_fence(&mut enc, self.vk_device, false, f1, false);
        let pool_sizes = [
            DescriptorPoolSize {
                descriptor_type: vk::descriptor_type::UNIFORM_BUFFER,
                count: 512,
            },
            DescriptorPoolSize {
                descriptor_type: vk::descriptor_type::STORAGE_BUFFER,
                count: 512,
            },
            DescriptorPoolSize {
                descriptor_type: vk::descriptor_type::SAMPLED_IMAGE,
                count: 512,
            },
            DescriptorPoolSize {
                descriptor_type: vk::descriptor_type::COMBINED_IMAGE_SAMPLER,
                count: 512,
            },
            DescriptorPoolSize {
                descriptor_type: vk::descriptor_type::SAMPLER,
                count: 256,
            },
            DescriptorPoolSize {
                descriptor_type: vk::descriptor_type::STORAGE_IMAGE,
                count: 64,
            },
        ];
        commands::encode_create_descriptor_pool(
            &mut enc,
            self.vk_device,
            vk::pool_flags::DESCRIPTOR_POOL_FREE_DESCRIPTOR_SET,
            512,
            &pool_sizes,
            dp0,
            false,
        );
        commands::encode_create_descriptor_pool(
            &mut enc,
            self.vk_device,
            vk::pool_flags::DESCRIPTOR_POOL_FREE_DESCRIPTOR_SET,
            512,
            &pool_sizes,
            dp1,
            true,
        );
        if self
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_create_handle_reply(d, vk::cmd::CREATE_DESCRIPTOR_POOL)
            })
            .is_err()
        {
            return Err(gpu3d::status::DEVICE_LOST);
        }

        let make_slot = |cmd_buf, fence_h, desc_pool| FrameSlot {
            cmd_buf,
            fence: fence_h,
            desc_pool,
            in_flight: false,
            fence_id: 0,
            staging_cursor: 0,
            readbacks: Vec::new(),
            transient_fbs: Vec::new(),
        };

        Ok(ClientCtx {
            slot,
            ctx_id: (slot + 1) as u32,
            shmem,
            staging_res_id,
            staging_hostmem_off: staging_off,
            staging_ptr,
            staging_buf,
            staging_mem,
            cmd_pool,
            frames: [make_slot(cb0, f0, dp0), make_slot(cb1, f1, dp1)],
            next_fence_id: 1,
            last_fence_id: 0,
            buffers: BTreeMap::new(),
            textures: BTreeMap::new(),
            shaders: BTreeMap::new(),
            gfx_pipelines: BTreeMap::new(),
            comp_pipelines: BTreeMap::new(),
        })
    }

    pub(crate) fn wait_fence_loop(
        ring: &mut VenusRing,
        dev: &mut Device,
        vk_device: u64,
        fence_h: u64,
        timeout_ns: u64,
    ) -> Result<(), u64> {
        let deadline = corrode_rt::now_ns().saturating_add(timeout_ns);
        let mut enc = CsEncoder::with_capacity(64);
        loop {
            enc.clear();
            commands::encode_wait_for_fences(&mut enc, vk_device, &[fence_h], true, 10_000_000);
            match ring.call_sync(dev, enc.as_slice(), |d| {
                commands::decode_result_reply(d, vk::cmd::WAIT_FOR_FENCES)
            }) {
                Ok(vk::result::SUCCESS) => return Ok(()),
                Ok(vk::result::TIMEOUT) => {
                    if corrode_rt::now_ns() >= deadline {
                        return Err(gpu3d::status::TIMEOUT);
                    }
                    corrode_rt::yield_now();
                }
                Ok(_) | Err(_) => return Err(gpu3d::status::DEVICE_LOST),
            }
        }
    }

    fn wait_and_flush_slot(
        ring: &mut VenusRing,
        dev: &mut Device,
        vk_device: u64,
        ctx: &mut ClientCtx,
        frame_idx: usize,
        timeout_ns: u64,
    ) -> Result<(), u64> {
        let f_handle = ctx.frames[frame_idx].fence;
        if !ctx.frames[frame_idx].in_flight {
            return Ok(());
        }

        Self::wait_fence_loop(ring, dev, vk_device, f_handle, timeout_ns)?;

        fence(Ordering::Acquire);
        let staging_base = ctx.staging_ptr;
        let slot_base_off = frame_idx * STAGING_HALF;

        let readbacks = core::mem::take(&mut ctx.frames[frame_idx].readbacks);
        for rb in readbacks {
            let src = unsafe { staging_base.add(slot_base_off + rb.staging_off) };
            let row_bytes = rb.width as usize * rb.bpp as usize;
            let pitch = rb.row_pitch as usize;
            if rb.is_texture && pitch != row_bytes {
                for row in 0..rb.height as usize {
                    let s = unsafe { core::slice::from_raw_parts(src.add(row * row_bytes), row_bytes) };
                    let d_off = rb.shmem_off + row * pitch;
                    if d_off + row_bytes <= ctx.shmem.len {
                        unsafe {
                            core::ptr::copy_nonoverlapping(
                                s.as_ptr(),
                                ctx.shmem.base.add(d_off),
                                row_bytes,
                            );
                        }
                    }
                }
            } else {
                let total = if rb.is_texture {
                    row_bytes * rb.height as usize
                } else {
                    rb.width as usize
                };
                if rb.shmem_off + total <= ctx.shmem.len {
                    unsafe {
                        core::ptr::copy_nonoverlapping(src, ctx.shmem.base.add(rb.shmem_off), total);
                    }
                }
            }
        }

        let fbs = core::mem::take(&mut ctx.frames[frame_idx].transient_fbs);
        if !fbs.is_empty() {
            let mut enc = CsEncoder::with_capacity(64);
            for fb in fbs {
                commands::encode_destroy_framebuffer(&mut enc, vk_device, fb);
            }
            let _ = ring.submit_bytes(dev, enc.as_slice());
        }

        ctx.frames[frame_idx].in_flight = false;
        ctx.frames[frame_idx].staging_cursor = 0;
        Ok(())
    }

    fn handle_wait_fence(&mut self, dev: &mut Device, words: [u64; 4]) -> [u64; 4] {
        let [ctx_id, fence_id, timeout_ns, _] = words;
        let Some(slot) = ctx_id.checked_sub(1).and_then(|s| usize::try_from(s).ok()) else {
            return [gpu3d::status::BAD_CTX, fence_id, 0, 0];
        };
        let Some(ctx) = self.ctxs.get_mut(slot).and_then(|c| c.as_mut()) else {
            return [gpu3d::status::BAD_CTX, fence_id, 0, 0];
        };
        let timeout = if timeout_ns == 0 {
            FENCE_TIMEOUT_NS
        } else {
            timeout_ns
        };
        for fidx in 0..gpu3d::MAX_FRAMES_IN_FLIGHT {
            if ctx.frames[fidx].in_flight && ctx.frames[fidx].fence_id == fence_id {
                return match Self::wait_and_flush_slot(
                    &mut self.ring,
                    dev,
                    self.vk_device,
                    ctx,
                    fidx,
                    timeout,
                ) {
                    Ok(()) => [gpu3d::status::OK, fence_id, 0, 0],
                    Err(st) => [st, fence_id, 0, 0],
                };
            }
        }
        if fence_id <= ctx.last_fence_id && fence_id > 0 {
            [gpu3d::status::OK, fence_id, 0, 0]
        } else {
            [gpu3d::status::INVALID, fence_id, 0, 0]
        }
    }

    fn handle_submit(&mut self, dev: &mut Device, words: [u64; 4]) -> [u64; 4] {
        let [ctx_id, cmd_off, cmd_len, _] = words;
        let Some(slot) = ctx_id.checked_sub(1).and_then(|s| usize::try_from(s).ok()) else {
            return [gpu3d::status::BAD_CTX, 0, 0, 0];
        };
        let Some(mut ctx) = self.ctxs[slot].take() else {
            return [gpu3d::status::BAD_CTX, 0, 0, 0];
        };

        let result = self.execute_submit(dev, &mut ctx, cmd_off as usize, cmd_len as usize);
        self.ctxs[slot] = Some(ctx);
        match result {
            Ok(fence_id) => [gpu3d::status::OK, fence_id, 0, 0],
            Err((status, idx, detail)) => [status, 0, idx as u64, detail],
        }
    }

    pub(crate) fn create_host_buffer(
        &mut self,
        dev: &mut Device,
        size: usize,
        usage: u32,
    ) -> Result<(u64, u64, *mut u8, u64), u64> {
        let buf_id = self.alloc_vk_id();
        let mem_id = self.alloc_vk_id();
        let mut enc = CsEncoder::with_capacity(256);
        commands::encode_create_buffer(&mut enc, self.vk_device, size as u64, usage, buf_id, true);
        self.ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_create_handle_reply(d, vk::cmd::CREATE_BUFFER)
            })
            .map_err(|_| gpu3d::status::NO_MEMORY)?;

        enc.clear();
        commands::encode_get_buffer_memory_requirements(&mut enc, self.vk_device, buf_id);
        let reqs = self
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_memory_requirements_reply(
                    d,
                    vk::cmd::GET_BUFFER_MEMORY_REQUIREMENTS,
                )
            })
            .map_err(|_| gpu3d::status::DEVICE_LOST)?;

        let host_flags = vk::memory_property::HOST_VISIBLE | vk::memory_property::HOST_COHERENT;
        let mem_type = self
            .mem_props
            .find_memory_type(reqs.memory_type_bits, host_flags)
            .ok_or(gpu3d::status::NO_MEMORY)?;
        let alloc_size = reqs.size.max(size as u64).div_ceil(PAGE as u64) * PAGE as u64;

        enc.clear();
        commands::encode_allocate_memory(
            &mut enc,
            self.vk_device,
            alloc_size,
            mem_type,
            Some(vk::external_memory::OPAQUE_FD | vk::external_memory::DMA_BUF),
            mem_id,
            true,
        );
        if self
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_create_handle_reply(d, vk::cmd::ALLOCATE_MEMORY)
            })
            .is_err()
        {
            enc.clear();
            commands::encode_allocate_memory(
                &mut enc,
                self.vk_device,
                alloc_size,
                mem_type,
                Some(vk::external_memory::OPAQUE_FD),
                mem_id,
                true,
            );
            self.ring
                .call_sync(dev, enc.as_slice(), |d| {
                    commands::decode_create_handle_reply(d, vk::cmd::ALLOCATE_MEMORY)
                })
                .map_err(|_| gpu3d::status::NO_MEMORY)?;
        }

        enc.clear();
        commands::encode_bind_buffer_memory(&mut enc, self.vk_device, buf_id, mem_id, 0, true);
        self.ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_result_reply(d, vk::cmd::BIND_BUFFER_MEMORY)
            })
            .map_err(|_| gpu3d::status::DEVICE_LOST)?;

        let res_id = self.alloc_res_id();
        let off = self.hostmem.alloc(alloc_size).ok_or(gpu3d::status::NO_MEMORY)?;
        let len = vcmd::resource_create_blob(
            dev.request(0),
            VENUS_CTX_ID,
            res_id,
            vcmd::BLOB_MEM_HOST3D,
            vcmd::BLOB_FLAG_USE_MAPPABLE,
            0,
            mem_id,
            alloc_size,
        );
        if dev.one(len, &[], vcmd::HEADER_LEN).is_err()
            || ctx_attach_resource(dev, VENUS_CTX_ID, res_id).is_err()
            || resource_map_blob(dev, res_id, off).is_err()
        {
            self.hostmem.free(off, alloc_size);
            return Err(gpu3d::status::NO_MEMORY);
        }

        Ok((buf_id, mem_id, self.hostmem.ptr(off), alloc_size))
    }

    pub(crate) fn alloc_ctx_memory(&mut self, dev: &mut Device, reqs: vk::MemoryRequirements, preferred: u32) -> Result<(u64, u64), u64> {
        let mem_type = self
            .mem_props
            .find_memory_type(reqs.memory_type_bits, preferred)
            .or_else(|| self.mem_props.find_memory_type(reqs.memory_type_bits, 0))
            .ok_or(gpu3d::status::NO_MEMORY)?;
        let mem_id = self.alloc_vk_id();
        let alloc_size = reqs.size.max(256).div_ceil(reqs.alignment.max(256)) * reqs.alignment.max(256);
        let mut enc = CsEncoder::with_capacity(64);
        commands::encode_allocate_memory(&mut enc, self.vk_device, alloc_size, mem_type, None, mem_id, true);
        if self
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_create_handle_reply(d, vk::cmd::ALLOCATE_MEMORY)
            })
            .is_err()
        {
            return Err(gpu3d::status::NO_MEMORY);
        }
        Ok((mem_id, alloc_size))
    }

    fn execute_submit(
        &mut self,
        dev: &mut Device,
        ctx: &mut ClientCtx,
        cmd_off: usize,
        cmd_len: usize,
    ) -> Result<u64, (u64, usize, u64)> {
        if cmd_off.checked_add(cmd_len).is_none_or(|e| e > ctx.shmem.len) {
            return Err((gpu3d::status::INVALID, 0, 1));
        }
        // SAFETY: `cmd_off..+cmd_len` lies inside `ctx.shmem` and client is blocked in IPC call.
        let stream = unsafe { core::slice::from_raw_parts(ctx.shmem.base.add(cmd_off), cmd_len) };
        let cmds = decode_stream(stream).map_err(|_| (gpu3d::status::INVALID, 0, 2))?;

        let fidx = ((ctx.next_fence_id - 1) as usize) % gpu3d::MAX_FRAMES_IN_FLIGHT;
        Self::wait_and_flush_slot(
            &mut self.ring,
            dev,
            self.vk_device,
            ctx,
            fidx,
            FENCE_TIMEOUT_NS,
        )
        .map_err(|st| (st, 0, 3))?;

        let cmd_buf = ctx.frames[fidx].cmd_buf;
        let fence_h = ctx.frames[fidx].fence;
        let desc_pool = ctx.frames[fidx].desc_pool;
        let slot_base = fidx * STAGING_HALF;

        let mut enc = CsEncoder::with_capacity(4096);
        commands::encode_reset_fences(&mut enc, self.vk_device, &[fence_h]);
        commands::encode_reset_descriptor_pool(&mut enc, self.vk_device, desc_pool);
        commands::encode_reset_command_buffer(&mut enc, cmd_buf);
        commands::encode_begin_command_buffer(
            &mut enc,
            cmd_buf,
            vk::VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
        );
        let target = self
            .ring
            .submit_bytes(dev, enc.as_slice())
            .map_err(|_| (gpu3d::status::DEVICE_LOST, 0, 4))?;
        self.ring
            .wait_target(dev, target)
            .map_err(|_| (gpu3d::status::DEVICE_LOST, 0, 5))?;

        let mut rec = CsEncoder::with_capacity(4096);
        for (idx, cmd) in cmds.iter().enumerate() {
            match cmd {
                Command::CreateBuffer { id, size, .. } => {
                    if *size == 0 || *size > 64 * 1024 * 1024 {
                        return Err((gpu3d::status::INVALID, idx, 10));
                    }
                    let vk_buf = self.alloc_vk_id();
                    let all_usage = vk::buffer_usage::TRANSFER_SRC
                        | vk::buffer_usage::TRANSFER_DST
                        | vk::buffer_usage::UNIFORM_BUFFER
                        | vk::buffer_usage::STORAGE_BUFFER
                        | vk::buffer_usage::INDEX_BUFFER
                        | vk::buffer_usage::VERTEX_BUFFER;
                    enc.clear();
                    commands::encode_create_buffer(&mut enc, self.vk_device, *size, all_usage, vk_buf, false);
                    commands::encode_get_buffer_memory_requirements(&mut enc, self.vk_device, vk_buf);
                    let reqs = self
                        .ring
                        .call_sync(dev, enc.as_slice(), |d| {
                            commands::decode_memory_requirements_reply(
                                d,
                                vk::cmd::GET_BUFFER_MEMORY_REQUIREMENTS,
                            )
                        })
                        .map_err(|_| (gpu3d::status::DEVICE_LOST, idx, 11))?;
                    let (vk_mem, _) = self
                        .alloc_ctx_memory(dev, reqs, vk::memory_property::DEVICE_LOCAL)
                        .map_err(|st| (st, idx, 12))?;
                    enc.clear();
                    commands::encode_bind_buffer_memory(&mut enc, self.vk_device, vk_buf, vk_mem, 0, true);
                    self.ring
                        .call_sync(dev, enc.as_slice(), |d| {
                            commands::decode_result_reply(d, vk::cmd::BIND_BUFFER_MEMORY)
                        })
                        .map_err(|_| (gpu3d::status::DEVICE_LOST, idx, 13))?;
                    ctx.buffers.insert(
                        *id,
                        BufferObj {
                            vk_buf,
                            vk_mem,
                            size: *size,
                        },
                    );
                }

                Command::DestroyBuffer { id } => {
                    if let Some(b) = ctx.buffers.remove(id) {
                        Self::wait_and_flush_slot(&mut self.ring, dev, self.vk_device, ctx, 1 - fidx, FENCE_TIMEOUT_NS)
                            .map_err(|st| (st, idx, 14))?;
                        enc.clear();
                        commands::encode_destroy_buffer(&mut enc, self.vk_device, b.vk_buf);
                        commands::encode_free_memory(&mut enc, self.vk_device, b.vk_mem);
                        let _ = self.ring.submit_bytes(dev, enc.as_slice());
                    }
                }

                Command::UploadBuffer {
                    id,
                    dst_offset,
                    shmem_offset,
                    len,
                } => {
                    let b = ctx.buffers.get(id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 15))?.clone();
                    let sz = *len as usize;
                    let s_off = *shmem_offset as usize;
                    if dst_offset.checked_add(*len).is_none_or(|e| e > b.size)
                        || s_off.checked_add(sz).is_none_or(|e| e > ctx.shmem.len)
                    {
                        return Err((gpu3d::status::INVALID, idx, 16));
                    }
                    let st_off = Self::alloc_staging(ctx, fidx, sz, 16)
                        .ok_or((gpu3d::status::NO_MEMORY, idx, 17))?;
                    // SAFETY: `s_off..+sz` in `shmem` and `slot_base+st_off..+sz` in staging.
                    unsafe {
                        core::ptr::copy_nonoverlapping(
                            ctx.shmem.base.add(s_off),
                            ctx.staging_ptr.add(slot_base + st_off),
                            sz,
                        );
                    }
                    fence(Ordering::SeqCst);
                    commands::encode_cmd_copy_buffer(
                        &mut rec,
                        cmd_buf,
                        ctx.staging_buf,
                        b.vk_buf,
                        (slot_base + st_off) as u64,
                        *dst_offset,
                        *len,
                    );
                    commands::encode_cmd_pipeline_barrier(
                        &mut rec,
                        cmd_buf,
                        vk::pipeline_stage::TRANSFER,
                        vk::pipeline_stage::VERTEX_INPUT
                            | vk::pipeline_stage::VERTEX_SHADER
                            | vk::pipeline_stage::FRAGMENT_SHADER
                            | vk::pipeline_stage::COMPUTE_SHADER,
                        &[(
                            vk::access::TRANSFER_WRITE,
                            vk::access::VERTEX_ATTRIBUTE_READ
                                | vk::access::INDEX_READ
                                | vk::access::UNIFORM_READ
                                | vk::access::SHADER_READ,
                        )],
                        &[],
                    );
                }

                Command::ReadbackBuffer {
                    id,
                    src_offset,
                    shmem_offset,
                    len,
                } => {
                    let b = ctx.buffers.get(id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 18))?.clone();
                    let sz = *len as usize;
                    let s_off = *shmem_offset as usize;
                    if src_offset.checked_add(*len).is_none_or(|e| e > b.size)
                        || s_off.checked_add(sz).is_none_or(|e| e > ctx.shmem.len)
                    {
                        return Err((gpu3d::status::INVALID, idx, 19));
                    }
                    let st_off = Self::alloc_staging(ctx, fidx, sz, 16)
                        .ok_or((gpu3d::status::NO_MEMORY, idx, 20))?;
                    commands::encode_cmd_pipeline_barrier(
                        &mut rec,
                        cmd_buf,
                        vk::pipeline_stage::ALL_COMMANDS,
                        vk::pipeline_stage::TRANSFER,
                        &[(
                            vk::access::SHADER_WRITE
                                | vk::access::MEMORY_WRITE
                                | vk::access::TRANSFER_WRITE,
                            vk::access::TRANSFER_READ,
                        )],
                        &[],
                    );
                    commands::encode_cmd_copy_buffer(
                        &mut rec,
                        cmd_buf,
                        b.vk_buf,
                        ctx.staging_buf,
                        *src_offset,
                        (slot_base + st_off) as u64,
                        *len,
                    );
                    commands::encode_cmd_pipeline_barrier(
                        &mut rec,
                        cmd_buf,
                        vk::pipeline_stage::TRANSFER,
                        vk::pipeline_stage::HOST,
                        &[(vk::access::TRANSFER_WRITE, vk::access::HOST_READ)],
                        &[],
                    );
                    ctx.frames[fidx].readbacks.push(PendingReadback {
                        staging_off: st_off,
                        shmem_off: s_off,
                        width: sz as u32,
                        height: 1,
                        row_pitch: sz as u32,
                        bpp: 1,
                        is_texture: false,
                    });
                }

                Command::CreateTexture {
                    id,
                    width,
                    height,
                    format,
                    ..
                } => {
                    if *width == 0 || *height == 0 || *width > 4096 || *height > 4096 {
                        return Err((gpu3d::status::INVALID, idx, 21));
                    }
                    let (vk_fmt, aspect, usage) = match format {
                        Format::R8G8B8A8Unorm => (
                            vk::format::R8G8B8A8_UNORM,
                            vk::aspect::COLOR,
                            vk::image_usage::TRANSFER_SRC
                                | vk::image_usage::TRANSFER_DST
                                | vk::image_usage::SAMPLED
                                | vk::image_usage::COLOR_ATTACHMENT,
                        ),
                        Format::B8G8R8A8Unorm => (
                            vk::format::B8G8R8A8_UNORM,
                            vk::aspect::COLOR,
                            vk::image_usage::TRANSFER_SRC
                                | vk::image_usage::TRANSFER_DST
                                | vk::image_usage::SAMPLED
                                | vk::image_usage::COLOR_ATTACHMENT,
                        ),
                        Format::D32Sfloat => (
                            vk::format::D32_SFLOAT,
                            vk::aspect::DEPTH,
                            vk::image_usage::TRANSFER_SRC
                                | vk::image_usage::TRANSFER_DST
                                | vk::image_usage::DEPTH_STENCIL_ATTACHMENT,
                        ),
                        _ => return Err((gpu3d::status::INVALID, idx, 22)),
                    };
                    let vk_img = self.alloc_vk_id();
                    let vk_view = self.alloc_vk_id();
                    enc.clear();
                    commands::encode_create_image(
                        &mut enc,
                        self.vk_device,
                        *width,
                        *height,
                        vk_fmt,
                        usage,
                        vk_img,
                        false,
                    );
                    commands::encode_get_image_memory_requirements(&mut enc, self.vk_device, vk_img);
                    let reqs = self
                        .ring
                        .call_sync(dev, enc.as_slice(), |d| {
                            commands::decode_memory_requirements_reply(
                                d,
                                vk::cmd::GET_IMAGE_MEMORY_REQUIREMENTS,
                            )
                        })
                        .map_err(|_| (gpu3d::status::DEVICE_LOST, idx, 23))?;
                    let (vk_mem, _) = self
                        .alloc_ctx_memory(dev, reqs, vk::memory_property::DEVICE_LOCAL)
                        .map_err(|st| (st, idx, 24))?;
                    enc.clear();
                    commands::encode_bind_image_memory(
                        &mut enc,
                        self.vk_device,
                        vk_img,
                        vk_mem,
                        0,
                        false,
                    );
                    commands::encode_create_image_view(
                        &mut enc,
                        self.vk_device,
                        vk_img,
                        vk_fmt,
                        aspect,
                        vk_view,
                        true,
                    );
                    self.ring
                        .call_sync(dev, enc.as_slice(), |d| {
                            commands::decode_create_handle_reply(d, vk::cmd::CREATE_IMAGE_VIEW)
                        })
                        .map_err(|_| (gpu3d::status::DEVICE_LOST, idx, 25))?;

                    ctx.textures.insert(
                        *id,
                        TextureObj {
                            vk_img,
                            vk_mem,
                            vk_view,
                            width: *width,
                            height: *height,
                            format: *format,
                            aspect,
                            layout: vk::image_layout::UNDEFINED,
                        },
                    );
                }

                Command::DestroyTexture { id } => {
                    if let Some(t) = ctx.textures.remove(id) {
                        Self::wait_and_flush_slot(&mut self.ring, dev, self.vk_device, ctx, 1 - fidx, FENCE_TIMEOUT_NS)
                            .map_err(|st| (st, idx, 26))?;
                        enc.clear();
                        commands::encode_destroy_image_view(&mut enc, self.vk_device, t.vk_view);
                        commands::encode_destroy_image(&mut enc, self.vk_device, t.vk_img);
                        commands::encode_free_memory(&mut enc, self.vk_device, t.vk_mem);
                        let _ = self.ring.submit_bytes(dev, enc.as_slice());
                    }
                }

                Command::UploadTexture {
                    id,
                    x,
                    y,
                    width,
                    height,
                    row_pitch,
                    shmem_offset,
                } => {
                    let mut tex = ctx.textures.get(id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 27))?.clone();
                    let bpp = tex.format.bytes_per_pixel().unwrap_or(4);
                    let row_bytes = *width as usize * bpp as usize;
                    let pitch = if *row_pitch == 0 {
                        row_bytes
                    } else {
                        *row_pitch as usize
                    };
                    let s_off = *shmem_offset as usize;
                    if x.checked_add(*width).is_none_or(|e| e > tex.width)
                        || y.checked_add(*height).is_none_or(|e| e > tex.height)
                        || pitch < row_bytes
                        || s_off.checked_add(pitch * *height as usize).is_none_or(|e| e > ctx.shmem.len)
                    {
                        return Err((gpu3d::status::INVALID, idx, 28));
                    }
                    let total = row_bytes * *height as usize;
                    let st_off = Self::alloc_staging(ctx, fidx, total, 16)
                        .ok_or((gpu3d::status::NO_MEMORY, idx, 29))?;
                    for row in 0..*height as usize {
                        unsafe {
                            core::ptr::copy_nonoverlapping(
                                ctx.shmem.base.add(s_off + row * pitch),
                                ctx.staging_ptr.add(slot_base + st_off + row * row_bytes),
                                row_bytes,
                            );
                        }
                    }
                    fence(Ordering::SeqCst);
                    Self::transition_image(
                        &mut rec,
                        cmd_buf,
                        &mut tex,
                        vk::image_layout::TRANSFER_DST_OPTIMAL,
                        vk::pipeline_stage::TRANSFER,
                        vk::access::TRANSFER_WRITE,
                    );
                    ctx.textures.insert(*id, tex.clone());
                    commands::encode_cmd_copy_buffer_to_image(
                        &mut rec,
                        cmd_buf,
                        ctx.staging_buf,
                        tex.vk_img,
                        vk::image_layout::TRANSFER_DST_OPTIMAL,
                        &BufferImageCopy {
                            buffer_offset: (slot_base + st_off) as u64,
                            buffer_row_length: 0,
                            buffer_image_height: 0,
                            aspect_mask: tex.aspect,
                            x: *x as i32,
                            y: *y as i32,
                            width: *width,
                            height: *height,
                        },
                    );
                }

                Command::ReadbackTexture {
                    id,
                    x,
                    y,
                    width,
                    height,
                    row_pitch,
                    shmem_offset,
                } => {
                    let mut tex = ctx.textures.get(id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 30))?.clone();
                    let bpp = tex.format.bytes_per_pixel().unwrap_or(4);
                    let row_bytes = *width as usize * bpp as usize;
                    let pitch = if *row_pitch == 0 {
                        row_bytes
                    } else {
                        *row_pitch as usize
                    };
                    let s_off = *shmem_offset as usize;
                    if x.checked_add(*width).is_none_or(|e| e > tex.width)
                        || y.checked_add(*height).is_none_or(|e| e > tex.height)
                        || pitch < row_bytes
                        || s_off.checked_add(pitch * *height as usize).is_none_or(|e| e > ctx.shmem.len)
                    {
                        return Err((gpu3d::status::INVALID, idx, 31));
                    }
                    let total = row_bytes * *height as usize;
                    let st_off = Self::alloc_staging(ctx, fidx, total, 16)
                        .ok_or((gpu3d::status::NO_MEMORY, idx, 32))?;
                    Self::transition_image(
                        &mut rec,
                        cmd_buf,
                        &mut tex,
                        vk::image_layout::TRANSFER_SRC_OPTIMAL,
                        vk::pipeline_stage::TRANSFER,
                        vk::access::TRANSFER_READ,
                    );
                    ctx.textures.insert(*id, tex.clone());
                    commands::encode_cmd_copy_image_to_buffer(
                        &mut rec,
                        cmd_buf,
                        tex.vk_img,
                        vk::image_layout::TRANSFER_SRC_OPTIMAL,
                        ctx.staging_buf,
                        &BufferImageCopy {
                            buffer_offset: (slot_base + st_off) as u64,
                            buffer_row_length: 0,
                            buffer_image_height: 0,
                            aspect_mask: tex.aspect,
                            x: *x as i32,
                            y: *y as i32,
                            width: *width,
                            height: *height,
                        },
                    );
                    commands::encode_cmd_pipeline_barrier(
                        &mut rec,
                        cmd_buf,
                        vk::pipeline_stage::TRANSFER,
                        vk::pipeline_stage::HOST,
                        &[(vk::access::TRANSFER_WRITE, vk::access::HOST_READ)],
                        &[],
                    );
                    ctx.frames[fidx].readbacks.push(PendingReadback {
                        staging_off: st_off,
                        shmem_off: s_off,
                        width: *width,
                        height: *height,
                        row_pitch: pitch as u32,
                        bpp,
                        is_texture: true,
                    });
                }

                Command::CreateShader {
                    id,
                    stage,
                    spirv_offset,
                    spirv_len,
                } => {
                    let s_off = *spirv_offset as usize;
                    let s_len = *spirv_len as usize;
                    if s_off.checked_add(s_len).is_none_or(|e| e > ctx.shmem.len) {
                        return Err((gpu3d::status::INVALID, idx, 33));
                    }
                    let spv = unsafe { core::slice::from_raw_parts(ctx.shmem.base.add(s_off), s_len) };
                    validate_spirv(spv).map_err(|_| (gpu3d::status::INVALID, idx, 34))?;
                    let words: Vec<u32> = spv
                        .chunks_exact(4)
                        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                        .collect();
                    let stage_flag = match stage {
                        ShaderStage::Vertex => vk::shader_stage::VERTEX,
                        ShaderStage::Fragment => vk::shader_stage::FRAGMENT,
                        ShaderStage::Compute => vk::shader_stage::COMPUTE,
                    };
                    let bindings = reflect_bindings_bytes(spv, stage_flag);
                    let vk_module = self.alloc_vk_id();
                    enc.clear();
                    commands::encode_create_shader_module(&mut enc, self.vk_device, &words, vk_module, true);
                    self.ring
                        .call_sync(dev, enc.as_slice(), |d| {
                            commands::decode_create_handle_reply(d, vk::cmd::CREATE_SHADER_MODULE)
                        })
                        .map_err(|_| (gpu3d::status::INVALID, idx, 35))?;
                    ctx.shaders.insert(
                        *id,
                        ShaderObj {
                            vk_module,
                            stage: *stage,
                            bindings,
                        },
                    );
                }

                Command::CreateGraphicsPipeline {
                    id,
                    vs_id,
                    fs_id,
                    color_format,
                    depth_format,
                    topology,
                    raster,
                    depth,
                    blend,
                    vertex_bindings,
                    vertex_attrs,
                } => {
                    let vs = ctx.shaders.get(vs_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 36))?.clone();
                    let fs = ctx.shaders.get(fs_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 37))?.clone();
                    if vs.stage != ShaderStage::Vertex || fs.stage != ShaderStage::Fragment {
                        return Err((gpu3d::status::INVALID, idx, 38));
                    }
                    let mut bindings = vs.bindings.clone();
                    for fb in &fs.bindings {
                        if !bindings.iter().any(|b| b.set == fb.set && b.binding == fb.binding) {
                            bindings.push(*fb);
                        } else if let Some(b) = bindings.iter_mut().find(|b| b.set == fb.set && b.binding == fb.binding) {
                            b.stage_flags |= fb.stage_flags;
                        }
                    }
                    let dsl_bindings: Vec<DescriptorSetLayoutBinding> = bindings
                        .iter()
                        .filter(|b| b.set == 0)
                        .map(|b| DescriptorSetLayoutBinding {
                            binding: b.binding,
                            descriptor_type: b.descriptor_type,
                            descriptor_count: 1,
                            stage_flags: b.stage_flags,
                        })
                        .collect();

                    let vk_desc_layout = self.alloc_vk_id();
                    let vk_layout = self.alloc_vk_id();
                    let vk_render_pass = self.alloc_vk_id();
                    let vk_pipeline = self.alloc_vk_id();

                    let cfmt = to_vk_format(*color_format).ok_or((gpu3d::status::INVALID, idx, 39))?;
                    let dfmt = match depth_format {
                        Format::None => None,
                        _ => Some(to_vk_format(*depth_format).ok_or((gpu3d::status::INVALID, idx, 40))?),
                    };

                    enc.clear();
                    commands::encode_create_descriptor_set_layout(
                        &mut enc,
                        self.vk_device,
                        &dsl_bindings,
                        vk_desc_layout,
                        false,
                    );
                    commands::encode_create_pipeline_layout(
                        &mut enc,
                        self.vk_device,
                        &[vk_desc_layout],
                        vk_layout,
                        false,
                    );
                    commands::encode_create_render_pass_single_color(
                        &mut enc,
                        self.vk_device,
                        cfmt,
                        dfmt,
                        vk::VK_ATTACHMENT_LOAD_OP_LOAD,
                        vk_render_pass,
                        false,
                    );
                    let vb: Vec<VertexInputBindingDesc> = vertex_bindings
                        .iter()
                        .map(|v| VertexInputBindingDesc {
                            binding: v.binding,
                            stride: v.stride,
                            input_rate: v.input_rate as i32,
                        })
                        .collect();
                    let va: Vec<VertexInputAttributeDesc> = vertex_attrs
                        .iter()
                        .filter_map(|a| {
                            Some(VertexInputAttributeDesc {
                                location: a.location,
                                binding: a.binding,
                                format: to_vk_format(a.format)?,
                                offset: a.offset,
                            })
                        })
                        .collect();
                    commands::encode_create_graphics_pipeline(
                        &mut enc,
                        self.vk_device,
                        &GraphicsPipelineDesc {
                            vs_module: vs.vk_module,
                            fs_module: fs.vk_module,
                            layout: vk_layout,
                            render_pass: vk_render_pass,
                            topology: *topology as i32,
                            polygon_mode: match raster.fill_mode {
                                FillMode::Solid => 0,
                                FillMode::Wireframe => 1,
                            },
                            cull_mode: match raster.cull_mode {
                                CullMode::None => 0,
                                CullMode::Front => 1,
                                CullMode::Back => 2,
                            },
                            front_face: if raster.front_ccw { 0 } else { 1 },
                            depth_test: depth.test,
                            depth_write: depth.write,
                            depth_compare: to_vk_cmp(depth.func),
                            blend_enable: blend.enable,
                            src_color: to_vk_blend(blend.src_color),
                            dst_color: to_vk_blend(blend.dst_color),
                            src_alpha: to_vk_blend(blend.src_alpha),
                            dst_alpha: to_vk_blend(blend.dst_alpha),
                            write_mask: blend.write_mask as u32 & 0xf,
                            vertex_bindings: &vb,
                            vertex_attrs: &va,
                        },
                        vk_pipeline,
                        true,
                    );
                    self.ring
                        .call_sync(dev, enc.as_slice(), |d| {
                            commands::decode_create_pipelines_reply(
                                d,
                                vk::cmd::CREATE_GRAPHICS_PIPELINES,
                            )
                        })
                        .map_err(|_| (gpu3d::status::INVALID, idx, 41))?;

                    ctx.gfx_pipelines.insert(
                        *id,
                        GraphicsPipelineObj {
                            vk_pipeline,
                            vk_layout,
                            vk_desc_layout,
                            vk_render_pass,
                            bindings,
                        },
                    );
                }

                Command::CreateComputePipeline { id, cs_id, .. } => {
                    let cs = ctx.shaders.get(cs_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 42))?.clone();
                    if cs.stage != ShaderStage::Compute {
                        return Err((gpu3d::status::INVALID, idx, 43));
                    }
                    let dsl_bindings: Vec<DescriptorSetLayoutBinding> = cs
                        .bindings
                        .iter()
                        .filter(|b| b.set == 0)
                        .map(|b| DescriptorSetLayoutBinding {
                            binding: b.binding,
                            descriptor_type: b.descriptor_type,
                            descriptor_count: 1,
                            stage_flags: b.stage_flags,
                        })
                        .collect();
                    let vk_desc_layout = self.alloc_vk_id();
                    let vk_layout = self.alloc_vk_id();
                    let vk_pipeline = self.alloc_vk_id();
                    enc.clear();
                    commands::encode_create_descriptor_set_layout(
                        &mut enc,
                        self.vk_device,
                        &dsl_bindings,
                        vk_desc_layout,
                        false,
                    );
                    commands::encode_create_pipeline_layout(
                        &mut enc,
                        self.vk_device,
                        &[vk_desc_layout],
                        vk_layout,
                        false,
                    );
                    commands::encode_create_compute_pipeline(
                        &mut enc,
                        self.vk_device,
                        cs.vk_module,
                        vk_layout,
                        vk_pipeline,
                        true,
                    );
                    self.ring
                        .call_sync(dev, enc.as_slice(), |d| {
                            commands::decode_create_pipelines_reply(
                                d,
                                vk::cmd::CREATE_COMPUTE_PIPELINES,
                            )
                        })
                        .map_err(|_| (gpu3d::status::INVALID, idx, 44))?;

                    ctx.comp_pipelines.insert(
                        *id,
                        ComputePipelineObj {
                            vk_pipeline,
                            vk_layout,
                            vk_desc_layout,
                            bindings: cs.bindings,
                        },
                    );
                }

                Command::Clear {
                    tex_id,
                    color,
                    depth,
                    clear_flags,
                } => {
                    let mut tex = ctx.textures.get(tex_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 45))?.clone();
                    Self::transition_image(
                        &mut rec,
                        cmd_buf,
                        &mut tex,
                        vk::image_layout::TRANSFER_DST_OPTIMAL,
                        vk::pipeline_stage::TRANSFER,
                        vk::access::TRANSFER_WRITE,
                    );
                    ctx.textures.insert(*tex_id, tex.clone());
                    if tex.format == Format::D32Sfloat
                        || (*clear_flags & corrode_gpu3d::clear_flags::DEPTH) != 0
                    {
                        commands::encode_cmd_clear_depth_stencil_image(
                            &mut rec,
                            cmd_buf,
                            tex.vk_img,
                            vk::image_layout::TRANSFER_DST_OPTIMAL,
                            *depth,
                            0,
                        );
                    } else {
                        commands::encode_cmd_clear_color_image(
                            &mut rec,
                            cmd_buf,
                            tex.vk_img,
                            vk::image_layout::TRANSFER_DST_OPTIMAL,
                            *color,
                        );
                    }
                }

                Command::Draw {
                    pipeline_id,
                    color_tex,
                    depth_tex,
                    viewport,
                    scissor,
                    vertex_buffers,
                    uniform_buffers,
                    sampled_textures,
                    vertex_count,
                    instance_count,
                    first_vertex,
                    first_instance,
                } => {
                    let p = ctx.gfx_pipelines.get(pipeline_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 46))?.clone();
                    let mut ct = ctx.textures.get(color_tex).ok_or((gpu3d::status::BAD_RESOURCE, idx, 47))?.clone();
                    Self::transition_image(
                        &mut rec,
                        cmd_buf,
                        &mut ct,
                        vk::image_layout::COLOR_ATTACHMENT_OPTIMAL,
                        vk::pipeline_stage::COLOR_ATTACHMENT_OUTPUT,
                        vk::access::COLOR_ATTACHMENT_READ | vk::access::COLOR_ATTACHMENT_WRITE,
                    );
                    ctx.textures.insert(*color_tex, ct.clone());

                    let mut atts = vec![ct.vk_view];
                    if *depth_tex != 0 {
                        let mut dt = ctx.textures.get(depth_tex).ok_or((gpu3d::status::BAD_RESOURCE, idx, 48))?.clone();
                        Self::transition_image(
                            &mut rec,
                            cmd_buf,
                            &mut dt,
                            vk::image_layout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                            vk::pipeline_stage::EARLY_FRAGMENT_TESTS | vk::pipeline_stage::LATE_FRAGMENT_TESTS,
                            vk::access::DEPTH_STENCIL_ATTACHMENT_READ | vk::access::DEPTH_STENCIL_ATTACHMENT_WRITE,
                        );
                        ctx.textures.insert(*depth_tex, dt.clone());
                        atts.push(dt.vk_view);
                    }

                    let fb_id = self.alloc_vk_id();
                    enc.clear();
                    commands::encode_create_framebuffer(
                        &mut enc,
                        self.vk_device,
                        p.vk_render_pass,
                        &atts,
                        ct.width,
                        ct.height,
                        fb_id,
                        true,
                    );
                    self.ring
                        .call_sync(dev, enc.as_slice(), |d| {
                            commands::decode_create_handle_reply(d, vk::cmd::CREATE_FRAMEBUFFER)
                        })
                        .map_err(|_| (gpu3d::status::DEVICE_LOST, idx, 49))?;
                    ctx.frames[fidx].transient_fbs.push(fb_id);

                    for tb in sampled_textures {
                        if let Some(mut st) = ctx.textures.get(&tb.tex_id).cloned() {
                            Self::transition_image(
                                &mut rec,
                                cmd_buf,
                                &mut st,
                                vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
                                vk::pipeline_stage::FRAGMENT_SHADER,
                                vk::access::SHADER_READ,
                            );
                            ctx.textures.insert(tb.tex_id, st);
                        }
                    }

                    commands::encode_cmd_begin_render_pass(
                        &mut rec,
                        cmd_buf,
                        p.vk_render_pass,
                        fb_id,
                        ct.width,
                        ct.height,
                        None,
                    );
                    commands::encode_cmd_bind_pipeline(
                        &mut rec,
                        cmd_buf,
                        vk::VK_PIPELINE_BIND_POINT_GRAPHICS,
                        p.vk_pipeline,
                    );
                    commands::encode_cmd_set_viewport(&mut rec, cmd_buf, *viewport);
                    commands::encode_cmd_set_scissor(&mut rec, cmd_buf, *scissor);

                    if !p.bindings.is_empty() {
                        self.bind_descriptors_for_draw(
                            dev,
                            ctx,
                            desc_pool,
                            cmd_buf,
                            &mut rec,
                            vk::VK_PIPELINE_BIND_POINT_GRAPHICS,
                            p.vk_layout,
                            p.vk_desc_layout,
                            &p.bindings,
                            uniform_buffers,
                            &[],
                            sampled_textures,
                        )
                        .map_err(|st| (st, idx, 50))?;
                    }

                    if !vertex_buffers.is_empty() {
                        let mut vbufs = Vec::with_capacity(vertex_buffers.len());
                        let mut voffs = Vec::with_capacity(vertex_buffers.len());
                        for vb in vertex_buffers {
                            let bo = ctx.buffers.get(&vb.buffer_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 51))?;
                            vbufs.push(bo.vk_buf);
                            voffs.push(vb.offset);
                        }
                        commands::encode_cmd_bind_vertex_buffers(&mut rec, cmd_buf, 0, &vbufs, &voffs);
                    }

                    commands::encode_cmd_draw(
                        &mut rec,
                        cmd_buf,
                        *vertex_count,
                        *instance_count,
                        *first_vertex,
                        *first_instance,
                    );
                    commands::encode_cmd_end_render_pass(&mut rec, cmd_buf);
                }

                Command::DrawIndexed {
                    pipeline_id,
                    color_tex,
                    depth_tex,
                    viewport,
                    scissor,
                    vertex_buffers,
                    index_buffer,
                    index_offset,
                    index_u16,
                    uniform_buffers,
                    sampled_textures,
                    index_count,
                    instance_count,
                    first_index,
                    vertex_offset,
                    first_instance,
                } => {
                    let p = ctx.gfx_pipelines.get(pipeline_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 52))?.clone();
                    let mut ct = ctx.textures.get(color_tex).ok_or((gpu3d::status::BAD_RESOURCE, idx, 53))?.clone();
                    let ib = ctx.buffers.get(index_buffer).ok_or((gpu3d::status::BAD_RESOURCE, idx, 54))?.clone();
                    Self::transition_image(
                        &mut rec,
                        cmd_buf,
                        &mut ct,
                        vk::image_layout::COLOR_ATTACHMENT_OPTIMAL,
                        vk::pipeline_stage::COLOR_ATTACHMENT_OUTPUT,
                        vk::access::COLOR_ATTACHMENT_READ | vk::access::COLOR_ATTACHMENT_WRITE,
                    );
                    ctx.textures.insert(*color_tex, ct.clone());

                    let mut atts = vec![ct.vk_view];
                    if *depth_tex != 0 {
                        let mut dt = ctx.textures.get(depth_tex).ok_or((gpu3d::status::BAD_RESOURCE, idx, 55))?.clone();
                        Self::transition_image(
                            &mut rec,
                            cmd_buf,
                            &mut dt,
                            vk::image_layout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                            vk::pipeline_stage::EARLY_FRAGMENT_TESTS | vk::pipeline_stage::LATE_FRAGMENT_TESTS,
                            vk::access::DEPTH_STENCIL_ATTACHMENT_READ | vk::access::DEPTH_STENCIL_ATTACHMENT_WRITE,
                        );
                        ctx.textures.insert(*depth_tex, dt.clone());
                        atts.push(dt.vk_view);
                    }
                    let fb_id = self.alloc_vk_id();
                    enc.clear();
                    commands::encode_create_framebuffer(
                        &mut enc,
                        self.vk_device,
                        p.vk_render_pass,
                        &atts,
                        ct.width,
                        ct.height,
                        fb_id,
                        true,
                    );
                    self.ring
                        .call_sync(dev, enc.as_slice(), |d| {
                            commands::decode_create_handle_reply(d, vk::cmd::CREATE_FRAMEBUFFER)
                        })
                        .map_err(|_| (gpu3d::status::DEVICE_LOST, idx, 56))?;
                    ctx.frames[fidx].transient_fbs.push(fb_id);

                    for tb in sampled_textures {
                        if let Some(mut st) = ctx.textures.get(&tb.tex_id).cloned() {
                            Self::transition_image(
                                &mut rec,
                                cmd_buf,
                                &mut st,
                                vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
                                vk::pipeline_stage::FRAGMENT_SHADER,
                                vk::access::SHADER_READ,
                            );
                            ctx.textures.insert(tb.tex_id, st);
                        }
                    }

                    commands::encode_cmd_begin_render_pass(
                        &mut rec,
                        cmd_buf,
                        p.vk_render_pass,
                        fb_id,
                        ct.width,
                        ct.height,
                        None,
                    );
                    commands::encode_cmd_bind_pipeline(
                        &mut rec,
                        cmd_buf,
                        vk::VK_PIPELINE_BIND_POINT_GRAPHICS,
                        p.vk_pipeline,
                    );
                    commands::encode_cmd_set_viewport(&mut rec, cmd_buf, *viewport);
                    commands::encode_cmd_set_scissor(&mut rec, cmd_buf, *scissor);
                    if !p.bindings.is_empty() {
                        self.bind_descriptors_for_draw(
                            dev,
                            ctx,
                            desc_pool,
                            cmd_buf,
                            &mut rec,
                            vk::VK_PIPELINE_BIND_POINT_GRAPHICS,
                            p.vk_layout,
                            p.vk_desc_layout,
                            &p.bindings,
                            uniform_buffers,
                            &[],
                            sampled_textures,
                        )
                        .map_err(|st| (st, idx, 57))?;
                    }
                    if !vertex_buffers.is_empty() {
                        let mut vbufs = Vec::with_capacity(vertex_buffers.len());
                        let mut voffs = Vec::with_capacity(vertex_buffers.len());
                        for vb in vertex_buffers {
                            let bo = ctx.buffers.get(&vb.buffer_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 58))?;
                            vbufs.push(bo.vk_buf);
                            voffs.push(vb.offset);
                        }
                        commands::encode_cmd_bind_vertex_buffers(&mut rec, cmd_buf, 0, &vbufs, &voffs);
                    }
                    commands::encode_cmd_bind_index_buffer(
                        &mut rec,
                        cmd_buf,
                        ib.vk_buf,
                        *index_offset,
                        if *index_u16 {
                            vk::VK_INDEX_TYPE_UINT16
                        } else {
                            vk::VK_INDEX_TYPE_UINT32
                        },
                    );
                    commands::encode_cmd_draw_indexed(
                        &mut rec,
                        cmd_buf,
                        *index_count,
                        *instance_count,
                        *first_index,
                        *vertex_offset,
                        *first_instance,
                    );
                    commands::encode_cmd_end_render_pass(&mut rec, cmd_buf);
                }

                Command::Dispatch {
                    pipeline_id,
                    uniform_buffers,
                    storage_buffers,
                    sampled_textures,
                    groups,
                } => {
                    let p = ctx.comp_pipelines.get(pipeline_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 59))?.clone();
                    commands::encode_cmd_bind_pipeline(
                        &mut rec,
                        cmd_buf,
                        vk::VK_PIPELINE_BIND_POINT_COMPUTE,
                        p.vk_pipeline,
                    );
                    if !p.bindings.is_empty() {
                        self.bind_descriptors_for_draw(
                            dev,
                            ctx,
                            desc_pool,
                            cmd_buf,
                            &mut rec,
                            vk::VK_PIPELINE_BIND_POINT_COMPUTE,
                            p.vk_layout,
                            p.vk_desc_layout,
                            &p.bindings,
                            uniform_buffers,
                            storage_buffers,
                            sampled_textures,
                        )
                        .map_err(|st| (st, idx, 60))?;
                    }
                    commands::encode_cmd_dispatch(&mut rec, cmd_buf, groups[0], groups[1], groups[2]);
                    commands::encode_cmd_pipeline_barrier(
                        &mut rec,
                        cmd_buf,
                        vk::pipeline_stage::COMPUTE_SHADER,
                        vk::pipeline_stage::TRANSFER | vk::pipeline_stage::COMPUTE_SHADER,
                        &[(vk::access::SHADER_WRITE, vk::access::SHADER_READ | vk::access::TRANSFER_READ)],
                        &[],
                    );
                }

                Command::CopyBuffer {
                    src_id,
                    src_offset,
                    dst_id,
                    dst_offset,
                    len,
                } => {
                    let s = ctx.buffers.get(src_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 61))?.clone();
                    let d = ctx.buffers.get(dst_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 62))?.clone();
                    if src_offset.checked_add(*len).is_none_or(|e| e > s.size)
                        || dst_offset.checked_add(*len).is_none_or(|e| e > d.size)
                    {
                        return Err((gpu3d::status::INVALID, idx, 63));
                    }
                    commands::encode_cmd_pipeline_barrier(
                        &mut rec,
                        cmd_buf,
                        vk::pipeline_stage::ALL_COMMANDS,
                        vk::pipeline_stage::TRANSFER,
                        &[(vk::access::MEMORY_WRITE, vk::access::TRANSFER_READ | vk::access::TRANSFER_WRITE)],
                        &[],
                    );
                    commands::encode_cmd_copy_buffer(
                        &mut rec,
                        cmd_buf,
                        s.vk_buf,
                        d.vk_buf,
                        *src_offset,
                        *dst_offset,
                        *len,
                    );
                }

                Command::CopyTexture {
                    src_id,
                    src_x,
                    src_y,
                    dst_id,
                    dst_x,
                    dst_y,
                    width,
                    height,
                } => {
                    let mut s = ctx.textures.get(src_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 64))?.clone();
                    let mut d = ctx.textures.get(dst_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 65))?.clone();
                    Self::transition_image(
                        &mut rec,
                        cmd_buf,
                        &mut s,
                        vk::image_layout::TRANSFER_SRC_OPTIMAL,
                        vk::pipeline_stage::TRANSFER,
                        vk::access::TRANSFER_READ,
                    );
                    Self::transition_image(
                        &mut rec,
                        cmd_buf,
                        &mut d,
                        vk::image_layout::TRANSFER_DST_OPTIMAL,
                        vk::pipeline_stage::TRANSFER,
                        vk::access::TRANSFER_WRITE,
                    );
                    ctx.textures.insert(*src_id, s.clone());
                    ctx.textures.insert(*dst_id, d.clone());
                    commands::encode_cmd_copy_image(
                        &mut rec,
                        cmd_buf,
                        s.vk_img,
                        vk::image_layout::TRANSFER_SRC_OPTIMAL,
                        d.vk_img,
                        vk::image_layout::TRANSFER_DST_OPTIMAL,
                        [*src_x as i32, *src_y as i32],
                        [*dst_x as i32, *dst_y as i32],
                        [*width, *height],
                    );
                }

                Command::Blit {
                    src_id,
                    src_rect,
                    dst_id,
                    dst_rect,
                    linear,
                } => {
                    let mut s = ctx.textures.get(src_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 66))?.clone();
                    let mut d = ctx.textures.get(dst_id).ok_or((gpu3d::status::BAD_RESOURCE, idx, 67))?.clone();
                    Self::transition_image(
                        &mut rec,
                        cmd_buf,
                        &mut s,
                        vk::image_layout::TRANSFER_SRC_OPTIMAL,
                        vk::pipeline_stage::TRANSFER,
                        vk::access::TRANSFER_READ,
                    );
                    Self::transition_image(
                        &mut rec,
                        cmd_buf,
                        &mut d,
                        vk::image_layout::TRANSFER_DST_OPTIMAL,
                        vk::pipeline_stage::TRANSFER,
                        vk::access::TRANSFER_WRITE,
                    );
                    ctx.textures.insert(*src_id, s.clone());
                    ctx.textures.insert(*dst_id, d.clone());
                    commands::encode_cmd_blit_image(
                        &mut rec,
                        cmd_buf,
                        s.vk_img,
                        vk::image_layout::TRANSFER_SRC_OPTIMAL,
                        d.vk_img,
                        vk::image_layout::TRANSFER_DST_OPTIMAL,
                        *src_rect,
                        *dst_rect,
                        *linear,
                    );
                }

                Command::Present { .. } => {
                    // Explicit surface pixel delivery happens synchronously via `PRESENT_SURFACE`.
                }
            }
        }

        commands::encode_end_command_buffer(&mut rec, cmd_buf);
        commands::encode_queue_submit_single(&mut rec, self.vk_queue, cmd_buf, fence_h, true);
        self.ring
            .call_sync(dev, rec.as_slice(), |d| {
                commands::decode_result_reply(d, vk::cmd::QUEUE_SUBMIT)
            })
            .map_err(|_| (gpu3d::status::DEVICE_LOST, cmds.len(), 68))?;

        let fence_id = ctx.next_fence_id;
        ctx.next_fence_id += 1;
        ctx.last_fence_id = fence_id;
        ctx.frames[fidx].in_flight = true;
        ctx.frames[fidx].fence_id = fence_id;
        Ok(fence_id)
    }

    #[allow(clippy::too_many_arguments)]
    fn bind_descriptors_for_draw(
        &mut self,
        dev: &mut Device,
        ctx: &ClientCtx,
        desc_pool: u64,
        cmd_buf: u64,
        rec: &mut CsEncoder,
        bind_point: i32,
        pipe_layout: u64,
        desc_layout: u64,
        reflected: &[ReflectedBinding],
        uniforms: &[corrode_gpu3d::BufferBind],
        storages: &[corrode_gpu3d::BufferBind],
        textures: &[corrode_gpu3d::TextureBind],
    ) -> Result<(), u64> {
        let dset_id = self.alloc_vk_id();
        let mut enc = CsEncoder::with_capacity(256);
        commands::encode_allocate_descriptor_sets(
            &mut enc,
            self.vk_device,
            desc_pool,
            &[desc_layout],
            &[dset_id],
            true,
        );
        self.ring
            .call_sync(dev, enc.as_slice(), |d| {
                d.expect_reply_cmd(vk::cmd::ALLOCATE_DESCRIPTOR_SETS)?;
                d.read_vk_result()?;
                d.expect_array_size(1)?;
                d.read_handle()
            })
            .map_err(|_| gpu3d::status::DEVICE_LOST)?;

        let mut writes = Vec::new();
        for rb in reflected.iter().filter(|b| b.set == 0) {
            match rb.descriptor_type {
                vk::descriptor_type::UNIFORM_BUFFER => {
                    if let Some(ub) = uniforms.iter().find(|u| u.binding == rb.binding) {
                        let b = ctx.buffers.get(&ub.buffer_id).ok_or(gpu3d::status::BAD_RESOURCE)?;
                        writes.push(WriteDescriptorSet {
                            dst_set: dset_id,
                            dst_binding: rb.binding,
                            descriptor_type: rb.descriptor_type,
                            info: DescriptorWriteInfo::Buffer {
                                buffer: b.vk_buf,
                                offset: ub.offset,
                                range: if ub.range == 0 { vk::VK_WHOLE_SIZE } else { ub.range },
                            },
                        });
                    }
                }
                vk::descriptor_type::STORAGE_BUFFER => {
                    let found = storages
                        .iter()
                        .find(|s| s.binding == rb.binding)
                        .or_else(|| uniforms.iter().find(|u| u.binding == rb.binding));
                    if let Some(sb) = found {
                        let b = ctx.buffers.get(&sb.buffer_id).ok_or(gpu3d::status::BAD_RESOURCE)?;
                        writes.push(WriteDescriptorSet {
                            dst_set: dset_id,
                            dst_binding: rb.binding,
                            descriptor_type: rb.descriptor_type,
                            info: DescriptorWriteInfo::Buffer {
                                buffer: b.vk_buf,
                                offset: sb.offset,
                                range: if sb.range == 0 { vk::VK_WHOLE_SIZE } else { sb.range },
                            },
                        });
                    }
                }
                vk::descriptor_type::SAMPLED_IMAGE | vk::descriptor_type::COMBINED_IMAGE_SAMPLER => {
                    if let Some(tb) = textures.iter().find(|t| t.binding == rb.binding) {
                        let t = ctx.textures.get(&tb.tex_id).ok_or(gpu3d::status::BAD_RESOURCE)?;
                        writes.push(WriteDescriptorSet {
                            dst_set: dset_id,
                            dst_binding: rb.binding,
                            descriptor_type: rb.descriptor_type,
                            info: DescriptorWriteInfo::Image {
                                sampler: self.default_sampler,
                                image_view: t.vk_view,
                                image_layout: vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
                            },
                        });
                    }
                }
                vk::descriptor_type::SAMPLER => {
                    writes.push(WriteDescriptorSet {
                        dst_set: dset_id,
                        dst_binding: rb.binding,
                        descriptor_type: rb.descriptor_type,
                        info: DescriptorWriteInfo::Image {
                            sampler: self.default_sampler,
                            image_view: 0,
                            image_layout: 0,
                        },
                    });
                }
                _ => {}
            }
        }
        if !writes.is_empty() {
            enc.clear();
            commands::encode_update_descriptor_sets(&mut enc, self.vk_device, &writes);
            self.ring
                .submit_bytes(dev, enc.as_slice())
                .map_err(|_| gpu3d::status::DEVICE_LOST)?;
        }
        commands::encode_cmd_bind_descriptor_sets(rec, cmd_buf, bind_point, pipe_layout, &[dset_id]);
        Ok(())
    }

    fn alloc_staging(ctx: &mut ClientCtx, fidx: usize, bytes: usize, align: usize) -> Option<usize> {
        let cur = ctx.frames[fidx].staging_cursor;
        let off = (cur + align - 1) & !(align - 1);
        if off.checked_add(bytes)? > STAGING_HALF {
            return None;
        }
        ctx.frames[fidx].staging_cursor = off + bytes;
        Some(off)
    }

    fn transition_image(
        rec: &mut CsEncoder,
        cmd_buf: u64,
        tex: &mut TextureObj,
        new_layout: i32,
        dst_stage: u32,
        dst_access: u32,
    ) {
        if tex.layout == new_layout {
            return;
        }
        let (src_stage, src_access) = match tex.layout {
            vk::image_layout::UNDEFINED => (vk::pipeline_stage::TOP_OF_PIPE, vk::access::NONE),
            vk::image_layout::TRANSFER_DST_OPTIMAL => {
                (vk::pipeline_stage::TRANSFER, vk::access::TRANSFER_WRITE)
            }
            vk::image_layout::TRANSFER_SRC_OPTIMAL => {
                (vk::pipeline_stage::TRANSFER, vk::access::TRANSFER_READ)
            }
            vk::image_layout::COLOR_ATTACHMENT_OPTIMAL => (
                vk::pipeline_stage::COLOR_ATTACHMENT_OUTPUT,
                vk::access::COLOR_ATTACHMENT_READ | vk::access::COLOR_ATTACHMENT_WRITE,
            ),
            vk::image_layout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL => (
                vk::pipeline_stage::LATE_FRAGMENT_TESTS,
                vk::access::DEPTH_STENCIL_ATTACHMENT_WRITE,
            ),
            vk::image_layout::SHADER_READ_ONLY_OPTIMAL => {
                (vk::pipeline_stage::FRAGMENT_SHADER, vk::access::SHADER_READ)
            }
            _ => (vk::pipeline_stage::ALL_COMMANDS, vk::access::MEMORY_WRITE),
        };
        commands::encode_cmd_pipeline_barrier(
            rec,
            cmd_buf,
            src_stage,
            dst_stage,
            &[],
            &[ImageBarrier {
                src_access,
                dst_access,
                old_layout: tex.layout,
                new_layout,
                image: tex.vk_img,
                aspect_mask: tex.aspect,
            }],
        );
        tex.layout = new_layout;
    }

    fn handle_present_surface(&mut self, screen: &mut Screen, words: [u64; 4]) -> [u64; 4] {
        let [ctx_id, tex_id, _fence_id, flags] = words;
        let Some(slot) = ctx_id.checked_sub(1).and_then(|s| usize::try_from(s).ok()) else {
            return [gpu3d::status::BAD_CTX, 0, 0, 0];
        };
        let Some(mut ctx) = self.ctxs[slot].take() else {
            return [gpu3d::status::BAD_CTX, 0, 0, 0];
        };

        let res = self.present_inner(screen, &mut ctx, tex_id as u32, flags);
        self.ctxs[slot] = Some(ctx);
        match res {
            Ok((w, h)) => [gpu3d::status::OK, w as u64, h as u64, 0],
            Err(st) => [st, 0, 0, 0],
        }
    }

    fn present_inner(
        &mut self,
        screen: &mut Screen,
        ctx: &mut ClientCtx,
        tex_id: u32,
        flags: u64,
    ) -> Result<(u32, u32), u64> {
        let dev = &mut screen.device;
        for fidx in 0..gpu3d::MAX_FRAMES_IN_FLIGHT {
            Self::wait_and_flush_slot(&mut self.ring, dev, self.vk_device, ctx, fidx, FENCE_TIMEOUT_NS)?;
        }

        let Some(mut tex) = ctx.textures.get(&tex_id).cloned() else {
            return Err(gpu3d::status::BAD_RESOURCE);
        };
        let Ok(mapped) = corrode_rt::map_surface(gpu::INCOMING) else {
            return Err(gpu3d::status::INVALID);
        };
        let copy_w = tex.width.min(mapped.width);
        let copy_h = tex.height.min(mapped.height);
        if copy_w == 0 || copy_h == 0 {
            return Ok((0, 0));
        }

        let cmd_buf = ctx.frames[0].cmd_buf;
        let fence_h = ctx.frames[0].fence;
        let max_rows_per_chunk = (STAGING_TOTAL / (copy_w as usize * 4)).max(1) as u32;
        let mut y_done = 0u32;

        while y_done < copy_h {
            let chunk_h = (copy_h - y_done).min(max_rows_per_chunk);
            let mut enc = CsEncoder::with_capacity(512);
            commands::encode_reset_fences(&mut enc, self.vk_device, &[fence_h]);
            commands::encode_reset_command_buffer(&mut enc, cmd_buf);
            commands::encode_begin_command_buffer(
                &mut enc,
                cmd_buf,
                vk::VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
            );
            Self::transition_image(
                &mut enc,
                cmd_buf,
                &mut tex,
                vk::image_layout::TRANSFER_SRC_OPTIMAL,
                vk::pipeline_stage::TRANSFER,
                vk::access::TRANSFER_READ,
            );
            commands::encode_cmd_copy_image_to_buffer(
                &mut enc,
                cmd_buf,
                tex.vk_img,
                vk::image_layout::TRANSFER_SRC_OPTIMAL,
                ctx.staging_buf,
                &BufferImageCopy {
                    buffer_offset: 0,
                    buffer_row_length: 0,
                    buffer_image_height: 0,
                    aspect_mask: tex.aspect,
                    x: 0,
                    y: y_done as i32,
                    width: copy_w,
                    height: chunk_h,
                },
            );
            commands::encode_cmd_pipeline_barrier(
                &mut enc,
                cmd_buf,
                vk::pipeline_stage::TRANSFER,
                vk::pipeline_stage::HOST,
                &[(vk::access::TRANSFER_WRITE, vk::access::HOST_READ)],
                &[],
            );
            commands::encode_end_command_buffer(&mut enc, cmd_buf);
            commands::encode_queue_submit_single(&mut enc, self.vk_queue, cmd_buf, fence_h, true);
            self.ring
                .call_sync(dev, enc.as_slice(), |d| {
                    commands::decode_result_reply(d, vk::cmd::QUEUE_SUBMIT)
                })
                .map_err(|_| gpu3d::status::DEVICE_LOST)?;
            Self::wait_fence_loop(&mut self.ring, dev, self.vk_device, fence_h, FENCE_TIMEOUT_NS)?;

            fence(Ordering::Acquire);
            let dst_stride = mapped.pitch as usize / 4;
            let src = ctx.staging_ptr;
            for row in 0..chunk_h as usize {
                let dy = y_done as usize + row;
                for col in 0..copy_w as usize {
                    let s_off = (row * copy_w as usize + col) * 4;
                    let b0 = unsafe { src.add(s_off).read() };
                    let b1 = unsafe { src.add(s_off + 1).read() };
                    let b2 = unsafe { src.add(s_off + 2).read() };
                    let xrgb = match tex.format {
                        Format::R8G8B8A8Unorm => {
                            ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32)
                        }
                        Format::B8G8R8A8Unorm => {
                            ((b2 as u32) << 16) | ((b1 as u32) << 8) | (b0 as u32)
                        }
                        _ => ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32),
                    };
                    // SAFETY: `dy < copy_h <= mapped.height` and `col < copy_w <= mapped.width`.
                    unsafe {
                        mapped.address.add(dy * dst_stride + col).write_volatile(xrgb);
                    }
                }
            }
            y_done += chunk_h;
        }
        ctx.textures.insert(tex_id, tex);
        fence(Ordering::SeqCst);

        if (flags & gpu3d::PRESENT_FLAG_COMMIT) != 0 {
            let _ = corrode_rt::commit(gpu::INCOMING, 0, 0, copy_w, copy_h);
        }
        Ok((copy_w, copy_h))
    }

    fn handle_close_ctx(&mut self, dev: &mut Device, words: [u64; 4]) -> [u64; 4] {
        let [ctx_id, ..] = words;
        let Some(slot) = ctx_id.checked_sub(1).and_then(|s| usize::try_from(s).ok()) else {
            return [gpu3d::status::BAD_CTX, 0, 0, 0];
        };
        let Some(mut ctx) = self.ctxs.get_mut(slot).and_then(Option::take) else {
            return [gpu3d::status::BAD_CTX, 0, 0, 0];
        };

        for fidx in 0..gpu3d::MAX_FRAMES_IN_FLIGHT {
            let _ = Self::wait_and_flush_slot(&mut self.ring, dev, self.vk_device, &mut ctx, fidx, FENCE_TIMEOUT_NS);
        }

        let mut enc = CsEncoder::with_capacity(512);
        for (_, p) in ctx.gfx_pipelines {
            commands::encode_destroy_pipeline(&mut enc, self.vk_device, p.vk_pipeline);
            commands::encode_destroy_pipeline_layout(&mut enc, self.vk_device, p.vk_layout);
            commands::encode_destroy_descriptor_set_layout(&mut enc, self.vk_device, p.vk_desc_layout);
            commands::encode_destroy_render_pass(&mut enc, self.vk_device, p.vk_render_pass);
        }
        for (_, p) in ctx.comp_pipelines {
            commands::encode_destroy_pipeline(&mut enc, self.vk_device, p.vk_pipeline);
            commands::encode_destroy_pipeline_layout(&mut enc, self.vk_device, p.vk_layout);
            commands::encode_destroy_descriptor_set_layout(&mut enc, self.vk_device, p.vk_desc_layout);
        }
        for (_, s) in ctx.shaders {
            commands::encode_destroy_shader_module(&mut enc, self.vk_device, s.vk_module);
        }
        for (_, t) in ctx.textures {
            commands::encode_destroy_image_view(&mut enc, self.vk_device, t.vk_view);
            commands::encode_destroy_image(&mut enc, self.vk_device, t.vk_img);
            commands::encode_free_memory(&mut enc, self.vk_device, t.vk_mem);
        }
        for (_, b) in ctx.buffers {
            commands::encode_destroy_buffer(&mut enc, self.vk_device, b.vk_buf);
            commands::encode_free_memory(&mut enc, self.vk_device, b.vk_mem);
        }
        for fs in &ctx.frames {
            commands::encode_destroy_descriptor_pool(&mut enc, self.vk_device, fs.desc_pool);
            commands::encode_destroy_fence(&mut enc, self.vk_device, fs.fence);
        }
        commands::encode_destroy_command_pool(&mut enc, self.vk_device, ctx.cmd_pool);
        commands::encode_destroy_buffer(&mut enc, self.vk_device, ctx.staging_buf);
        commands::encode_free_memory(&mut enc, self.vk_device, ctx.staging_mem);
        let _ = self.ring.submit_bytes(dev, enc.as_slice());

        let _ = resource_unmap_blob(dev, ctx.staging_res_id);
        let _ = ctx_detach_resource(dev, VENUS_CTX_ID, ctx.staging_res_id);
        let _ = resource_unref(dev, ctx.staging_res_id);
        self.hostmem.free(ctx.staging_hostmem_off, STAGING_TOTAL as u64);
        let _ = corrode_rt::delete(gpu::CTX_SHMEM_BASE + ctx.slot);
        [gpu3d::status::OK, 0, 0, 0]
    }
}

fn to_vk_format(fmt: Format) -> Option<i32> {
    match fmt {
        Format::None => None,
        Format::R8G8B8A8Unorm => Some(vk::format::R8G8B8A8_UNORM),
        Format::B8G8R8A8Unorm => Some(vk::format::B8G8R8A8_UNORM),
        Format::D32Sfloat => Some(vk::format::D32_SFLOAT),
        Format::R32Sfloat => Some(vk::format::R32_SFLOAT),
        Format::R32G32Sfloat => Some(vk::format::R32G32_SFLOAT),
        Format::R32G32B32Sfloat => Some(vk::format::R32G32B32_SFLOAT),
        Format::R32G32B32A32Sfloat => Some(vk::format::R32G32B32A32_SFLOAT),
    }
}

fn to_vk_cmp(c: CmpFunc) -> i32 {
    c as i32
}

fn to_vk_blend(b: BlendFactor) -> i32 {
    match b {
        BlendFactor::Zero => 0,
        BlendFactor::One => 1,
        BlendFactor::SrcColor => 2,
        BlendFactor::InvSrcColor => 3,
        BlendFactor::DstColor => 4,
        BlendFactor::InvDstColor => 5,
        BlendFactor::SrcAlpha => 6,
        BlendFactor::InvSrcAlpha => 7,
        BlendFactor::DstAlpha => 8,
        BlendFactor::InvDstAlpha => 9,
    }
}
