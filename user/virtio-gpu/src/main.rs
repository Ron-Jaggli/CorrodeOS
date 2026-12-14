//! A display and 3D GPU driver for the virtio GPU, in ring 3.
//!
//! In 2D mode (`GPU=virtio`), this drives the VirtIO 2D scanout path using the
//! software renderer into `gpu::SCREEN`. When QEMU offers 3D + blob + context
//! init + `hostmem` SHM (`virtio-gpu-gl-pci,blob=on,venus=on,hostmem=256M`), it
//! additionally activates [`venus::VenusServer`] and serves `corrode_abi::gpu3d`
//! calls for hardware-accelerated Vulkan rendering in ring 3.

#![no_std]
#![no_main]

extern crate alloc;

mod compositor;
mod compositor_shaders;
mod venus;

use corrode_render::damage::Damage;
use corrode_render::software::SoftwareRenderer;
use corrode_render::{wire, Command, CommandList, PixelFormat, Rect, Renderer, SurfaceInfo};
use corrode_rt::abi::{gpu, gpu3d};
use corrode_rt::device::{Config, Interrupt, Mmio};
use corrode_rt::{abi, identify, println, recv, reply, Error, Message};
use corrode_virtio::gpu as cmd;
use corrode_virtio::pci::{common, Layout};
use corrode_virtio::queue::{self, Buffer, Queue};
use corrode_virtio::{status, F_VERSION_1};

corrode_rt::entry!(main);

const RESOURCE: u32 = 1;
const CONTROL_QUEUE: u16 = 0;
const PAGE: usize = 4096;

const QUEUE_RING: usize = 0;
const QUEUE_REQUESTS: usize = 1;
const QUEUE_RESPONSES: usize = 2;
const QUEUE_ENTRIES: usize = 4;
const QUEUE_SCRATCH_REQ: usize = 14;
const QUEUE_SCRATCH_RESP: usize = 15;

const REQUEST_SLOT: usize = 256;
const RESPONSE_SLOT: usize = 512;
const BATCH: usize = 9;
const MAX_COMMANDS: usize = 512;

#[derive(Clone, Copy)]
pub(crate) struct Window {
    pub bar: usize,
    pub offset: usize,
}

pub(crate) struct Device {
    bars: [Option<Mmio>; 6],
    common: Window,
    doorbell: Window,
    pub device_cfg: Option<Window>,
    pub host_shm: Option<(usize, u64, u64)>,
    pub venus_offered: bool,
    queue: Queue,
    pub pages: Pages,
    irq: Option<Interrupt>,
}

pub(crate) struct Pages {
    pub base: *mut u8,
    pub len: usize,
    pub slot: usize,
}

impl Pages {
    pub fn map(slot: usize) -> Result<Pages, Error> {
        let mapping = corrode_rt::map(slot)?;
        Ok(Pages {
            base: mapping.address,
            len: mapping.len,
            slot,
        })
    }

    pub fn page(&self, page: usize) -> *mut u8 {
        assert!(page * PAGE < self.len);
        // SAFETY: inside the mapping, just checked.
        unsafe { self.base.add(page * PAGE) }
    }

    pub fn physical(&self, page: usize) -> Result<u64, Error> {
        corrode_rt::physical(self.slot, page)
    }

    pub fn bytes(&mut self, page: usize, offset: usize, len: usize) -> &mut [u8] {
        assert!(offset + len <= PAGE);
        // SAFETY: inside one page of our owned mapping, accessed only outside device DMA.
        unsafe { core::slice::from_raw_parts_mut(self.page(page).add(offset), len) }
    }
}

impl Device {
    fn regs(&self, window: Window) -> (&Mmio, usize) {
        (
            self.bars[window.bar].as_ref().expect("mapped in bring_up"),
            window.offset,
        )
    }

    fn read8(&self, at: usize) -> u8 {
        let (mmio, base) = self.regs(self.common);
        mmio.read8(base + at)
    }

    fn write8(&self, at: usize, value: u8) {
        let (mmio, base) = self.regs(self.common);
        mmio.write8(base + at, value)
    }

    fn write16(&self, at: usize, value: u16) {
        let (mmio, base) = self.regs(self.common);
        mmio.write16(base + at, value)
    }

    fn read16(&self, at: usize) -> u16 {
        let (mmio, base) = self.regs(self.common);
        mmio.read16(base + at)
    }

    fn write32(&self, at: usize, value: u32) {
        let (mmio, base) = self.regs(self.common);
        mmio.write32(base + at, value)
    }

    fn read32(&self, at: usize) -> u32 {
        let (mmio, base) = self.regs(self.common);
        mmio.read32(base + at)
    }

    fn write64(&self, at: usize, value: u64) {
        self.write32(at, value as u32);
        self.write32(at + 4, (value >> 32) as u32);
    }

    pub(crate) fn read_device32(&self, at: usize) -> Option<u32> {
        let cfg = self.device_cfg?;
        let mmio = self.bars[cfg.bar].as_ref()?;
        Some(mmio.read32(cfg.offset + at))
    }

    pub(crate) fn host_shm_ptr(&self) -> Option<(*mut u8, usize)> {
        let (bar, offset, len) = self.host_shm?;
        let mmio = self.bars[bar].as_ref()?;
        let end = (offset as usize).checked_add(len as usize)?;
        if end > mmio.len() {
            return None;
        }
        // SAFETY: offset..offset+len fits inside the mapped BAR `bar`.
        let ptr = unsafe { (mmio.address() as *mut u8).add(offset as usize) };
        Some((ptr, len as usize))
    }

    fn ring(&self) {
        let (mmio, base) = self.regs(self.doorbell);
        mmio.write16(base, CONTROL_QUEUE);
    }

    fn wait_tokens(&mut self, tokens: &[u16]) -> Result<(), Error> {
        let mut answered = 0;
        while answered < tokens.len() {
            while let Some(used) = self.queue.take() {
                if tokens.contains(&used.token) {
                    answered += 1;
                }
            }
            if answered < tokens.len() {
                match self.irq {
                    Some(irq) => {
                        let _ = irq.wait()?;
                    }
                    None => corrode_rt::yield_now(),
                }
            }
        }
        Ok(())
    }

    fn run(&mut self, batch: &[(usize, &[Buffer], usize)]) -> Result<u32, Error> {
        let requests = self.pages.physical(QUEUE_REQUESTS)?;
        let responses = self.pages.physical(QUEUE_RESPONSES)?;
        let responses_two = self.pages.physical(QUEUE_RESPONSES + 1)?;
        let mut tokens = [u16::MAX; BATCH];

        for (i, (len, extra, response_len)) in batch.iter().enumerate() {
            let response = if i < PAGE / RESPONSE_SLOT {
                responses + (i * RESPONSE_SLOT) as u64
            } else {
                responses_two + ((i - PAGE / RESPONSE_SLOT) * RESPONSE_SLOT) as u64
            };
            let mut chain = [Buffer {
                address: 0,
                len: 0,
                device_writes: false,
            }; queue::MAX_SIZE as usize];
            chain[0] = Buffer {
                address: requests + (i * REQUEST_SLOT) as u64,
                len: *len as u32,
                device_writes: false,
            };
            chain[1..1 + extra.len()].copy_from_slice(extra);
            chain[1 + extra.len()] = Buffer {
                address: response,
                len: *response_len as u32,
                device_writes: true,
            };
            tokens[i] = self
                .queue
                .submit(&chain[..2 + extra.len()])
                .ok_or(Error::NoSpace)?;
        }
        self.ring();
        self.wait_tokens(&tokens[..batch.len()])?;

        let mut worst = cmd::RESP_OK_NODATA;
        for i in 0..batch.len() {
            let (page, offset) = if i < PAGE / RESPONSE_SLOT {
                (QUEUE_RESPONSES, i * RESPONSE_SLOT)
            } else {
                (
                    QUEUE_RESPONSES + 1,
                    (i - PAGE / RESPONSE_SLOT) * RESPONSE_SLOT,
                )
            };
            let kind = cmd::response_type(self.pages.bytes(page, offset, cmd::HEADER_LEN));
            worst = kind;
            if kind >= cmd::RESP_ERR_UNSPEC {
                return Ok(kind);
            }
        }
        Ok(worst)
    }

    pub(crate) fn one(
        &mut self,
        len: usize,
        extra: &[Buffer],
        response_len: usize,
    ) -> Result<(), Error> {
        match self.run(&[(len, extra, response_len)])? {
            kind if kind >= cmd::RESP_ERR_UNSPEC => {
                println!("the device refused a command: {:#x}", kind);
                Err(Error::Refused)
            }
            _ => Ok(()),
        }
    }

    /// Submit one command whose response goes into `QUEUE_SCRATCH_RESP` (up to 4 KiB).
    pub(crate) fn one_scratch_resp(
        &mut self,
        len: usize,
        extra: &[Buffer],
        response_len: usize,
    ) -> Result<u32, Error> {
        assert!(response_len <= PAGE);
        let req_phys = self.pages.physical(QUEUE_REQUESTS)?;
        let resp_phys = self.pages.physical(QUEUE_SCRATCH_RESP)?;
        let mut chain = [Buffer {
            address: 0,
            len: 0,
            device_writes: false,
        }; queue::MAX_SIZE as usize];
        chain[0] = Buffer {
            address: req_phys,
            len: len as u32,
            device_writes: false,
        };
        chain[1..1 + extra.len()].copy_from_slice(extra);
        chain[1 + extra.len()] = Buffer {
            address: resp_phys,
            len: response_len as u32,
            device_writes: true,
        };
        let tok = self
            .queue
            .submit(&chain[..2 + extra.len()])
            .ok_or(Error::NoSpace)?;
        self.ring();
        self.wait_tokens(&[tok])?;
        let kind = cmd::response_type(self.scratch_resp(cmd::HEADER_LEN));
        Ok(kind)
    }

    pub(crate) fn request(&mut self, slot: usize) -> &mut [u8] {
        self.pages
            .bytes(QUEUE_REQUESTS, slot * REQUEST_SLOT, REQUEST_SLOT)
    }

    pub(crate) fn response(&mut self, slot: usize, len: usize) -> &[u8] {
        assert!(len <= RESPONSE_SLOT);
        self.pages.bytes(QUEUE_RESPONSES, slot * RESPONSE_SLOT, len)
    }

    pub(crate) fn scratch_req_mut(&mut self, len: usize) -> &mut [u8] {
        self.pages.bytes(QUEUE_SCRATCH_REQ, 0, len)
    }

    pub(crate) fn scratch_req_phys(&self) -> Result<u64, Error> {
        self.pages.physical(QUEUE_SCRATCH_REQ)
    }

    pub(crate) fn scratch_resp(&mut self, len: usize) -> &[u8] {
        self.pages.bytes(QUEUE_SCRATCH_RESP, 0, len)
    }
}

fn ensure_bar(bars: &mut [Option<Mmio>; 6], bar: usize) -> Result<(), Error> {
    if bars[bar].is_none() {
        let slot = gpu::BARS + bar;
        if identify(slot).map(|(kind, _)| kind) != Ok(abi::kind::DEVICE_MEMORY) {
            println!("BAR {} holds a structure and was not given to us", bar);
            return Err(Error::Empty);
        }
        bars[bar] = Some(Mmio::map(slot)?);
    }
    Ok(())
}

fn bring_up() -> Result<Device, Error> {
    let config = Config(gpu::DEVICE);
    config.enable()?;
    let layout = Layout::read(&config);
    let (Some(common_region), Some(notify_region)) = (layout.common, layout.notify) else {
        println!("no virtio common or notify structure");
        return Err(Error::Invalid);
    };

    let mut bars: [Option<Mmio>; 6] = [None, None, None, None, None, None];
    ensure_bar(&mut bars, common_region.bar as usize)?;
    ensure_bar(&mut bars, notify_region.bar as usize)?;

    let pages = Pages::map(gpu::QUEUE)?;
    let ring = queue::Layout::new(queue::MAX_SIZE).ok_or(Error::Invalid)?;
    // SAFETY: page 0 of the queue memory is ours, mapped writable for the life of the task.
    let queue = unsafe { Queue::new(pages.page(QUEUE_RING), ring) };

    let mut device = Device {
        bars,
        common: Window {
            bar: common_region.bar as usize,
            offset: common_region.offset as usize,
        },
        doorbell: Window {
            bar: notify_region.bar as usize,
            offset: notify_region.offset as usize,
        },
        device_cfg: None,
        host_shm: None,
        venus_offered: false,
        queue,
        pages,
        irq: None,
    };

    device.write8(common::DEVICE_STATUS, 0);
    while device.read8(common::DEVICE_STATUS) != 0 {
        corrode_rt::yield_now();
    }
    let mut state = status::ACKNOWLEDGE;
    device.write8(common::DEVICE_STATUS, state);
    state |= status::DRIVER;
    device.write8(common::DEVICE_STATUS, state);

    device.write32(common::DEVICE_FEATURE_SELECT, 0);
    let offered_low = device.read32(common::DEVICE_FEATURE) as u64;
    device.write32(common::DEVICE_FEATURE_SELECT, 1);
    let offered = ((device.read32(common::DEVICE_FEATURE) as u64) << 32) | offered_low;
    if offered & F_VERSION_1 == 0 {
        println!("the device does not speak virtio 1");
        device.write8(common::DEVICE_STATUS, state | status::FAILED);
        return Err(Error::Invalid);
    }

    let shm_candidate = layout.host_visible_shm();
    let want_venus = (offered & cmd::F_VIRGL != 0)
        && (offered & cmd::F_RESOURCE_BLOB != 0)
        && (offered & cmd::F_CONTEXT_INIT != 0)
        && layout.device.is_some()
        && shm_candidate.is_some()
        && identify(gpu::POOL).is_ok()
        && shm_candidate.is_some_and(|s| {
            identify(gpu::BARS + s.bar as usize).map(|(k, _)| k) == Ok(abi::kind::DEVICE_MEMORY)
        });

    let accepted_low = if want_venus {
        (cmd::F_VIRGL | cmd::F_RESOURCE_BLOB | cmd::F_CONTEXT_INIT) as u32
    } else {
        0
    };

    device.write32(common::DRIVER_FEATURE_SELECT, 0);
    device.write32(common::DRIVER_FEATURE, accepted_low);
    device.write32(common::DRIVER_FEATURE_SELECT, 1);
    device.write32(common::DRIVER_FEATURE, (F_VERSION_1 >> 32) as u32);
    state |= status::FEATURES_OK;
    device.write8(common::DEVICE_STATUS, state);
    if device.read8(common::DEVICE_STATUS) & status::FEATURES_OK == 0 {
        println!("the device would not accept our features");
        return Err(Error::Refused);
    }

    if want_venus {
        if let (Some(dev_cfg), Some(shm)) = (layout.device, shm_candidate) {
            ensure_bar(&mut device.bars, dev_cfg.bar as usize)?;
            ensure_bar(&mut device.bars, shm.bar as usize)?;
            device.device_cfg = Some(Window {
                bar: dev_cfg.bar as usize,
                offset: dev_cfg.offset as usize,
            });
            device.host_shm = Some((shm.bar as usize, shm.offset, shm.length));
            device.venus_offered = true;
        }
    }

    device.write16(common::MSIX_CONFIG, common::NO_VECTOR);

    device.write16(common::QUEUE_SELECT, CONTROL_QUEUE);
    let offered = device.read16(common::QUEUE_SIZE);
    if offered < queue::MAX_SIZE {
        println!("the control queue only has {} entries", offered);
        return Err(Error::NoSpace);
    }
    device.write16(common::QUEUE_SIZE, queue::MAX_SIZE);
    let ring_physical = device.pages.physical(QUEUE_RING)?;
    device.write64(common::QUEUE_DESC, ring_physical + ring.desc as u64);
    device.write64(common::QUEUE_DRIVER, ring_physical + ring.avail as u64);
    device.write64(common::QUEUE_DEVICE, ring_physical + ring.used as u64);

    device.write16(common::QUEUE_MSIX_VECTOR, 0);
    if device.read16(common::QUEUE_MSIX_VECTOR) == 0
        && identify(gpu::IRQ).map(|(kind, _)| kind) == Ok(abi::kind::INTERRUPT)
    {
        device.irq = Some(Interrupt(gpu::IRQ));
    }

    let notify_offset = device.read16(common::QUEUE_NOTIFY_OFF) as usize;
    device.doorbell.offset += notify_offset * layout.notify_multiplier as usize;
    device.write16(common::QUEUE_ENABLE, 1);

    device.write8(common::DEVICE_STATUS, state | status::DRIVER_OK);
    Ok(device)
}

pub(crate) struct Screen {
    pub device: Device,
    renderer: SoftwareRenderer,
    pub info: SurfaceInfo,
    pub(crate) backing_ptr: *mut u8,
    wallpaper: Option<&'static mut [u32]>,
}

fn open_screen(mut device: Device) -> Result<(Screen, u64), Error> {
    let len = cmd::get_display_info(device.request(0));
    device.one(len, &[], cmd::DISPLAY_INFO_LEN)?;
    let answer = device.response(0, cmd::DISPLAY_INFO_LEN);
    let mut chosen = None;
    let mut displays = 0;
    for index in 0..cmd::MAX_SCANOUTS {
        if let Some(display) = cmd::display(answer, index) {
            if display.enabled {
                displays += 1;
                chosen = chosen.or(Some(display.rect));
            }
        }
    }
    let Some(mode) = chosen.filter(|mode| mode.width > 0 && mode.height > 0) else {
        println!("no display is enabled");
        return Err(Error::Invalid);
    };

    let screen = Pages::map(gpu::SCREEN)?;
    let pitch = mode.width as usize * 4;
    let bytes = pitch * mode.height as usize;
    if bytes > screen.len {
        println!(
            "{}x{} needs {} KiB, and there are {}",
            mode.width,
            mode.height,
            bytes / 1024,
            screen.len / 1024
        );
        return Err(Error::NoSpace);
    }

    let len = cmd::resource_create_2d(
        device.request(0),
        RESOURCE,
        cmd::FORMAT_B8G8R8X8_UNORM,
        mode.width,
        mode.height,
    );
    device.one(len, &[], cmd::HEADER_LEN)?;

    let pages = bytes.div_ceil(PAGE);
    let mut entries = 0usize;
    let mut run: Option<(u64, u32)> = None;
    let entry_capacity = (QUEUE_SCRATCH_REQ - QUEUE_ENTRIES) * PAGE / cmd::ENTRY_LEN;
    for page in 0..=pages {
        let next = if page < pages {
            Some(screen.physical(page)?)
        } else {
            None
        };
        match (run, next) {
            (Some((start, len)), Some(address)) if start + len as u64 == address => {
                run = Some((start, len + PAGE as u32));
            }
            (previous, next) => {
                if let Some((start, len)) = previous {
                    if entries == entry_capacity {
                        return Err(Error::NoSpace);
                    }
                    let (page, offset) = (
                        QUEUE_ENTRIES + entries * cmd::ENTRY_LEN / PAGE,
                        entries * cmd::ENTRY_LEN % PAGE,
                    );
                    cmd::backing_entry(
                        device.pages.bytes(page, offset, cmd::ENTRY_LEN),
                        start,
                        len,
                    );
                    entries += 1;
                }
                run = next.map(|address| (address, PAGE as u32));
            }
        }
    }
    let mut extra = [Buffer {
        address: 0,
        len: 0,
        device_writes: false,
    }; gpu::QUEUE_PAGES];
    let entry_pages = (entries * cmd::ENTRY_LEN).div_ceil(PAGE);
    for (i, buffer) in extra.iter_mut().enumerate().take(entry_pages) {
        let len = (entries * cmd::ENTRY_LEN - i * PAGE).min(PAGE);
        *buffer = Buffer {
            address: device.pages.physical(QUEUE_ENTRIES + i)?,
            len: len as u32,
            device_writes: false,
        };
    }
    let len = cmd::resource_attach_backing(device.request(0), RESOURCE, entries as u32);
    device.one(len, &extra[..entry_pages], cmd::HEADER_LEN)?;

    let whole = cmd::Rect {
        x: 0,
        y: 0,
        width: mode.width,
        height: mode.height,
    };
    let len = cmd::set_scanout(device.request(0), 0, RESOURCE, whole);
    device.one(len, &[], cmd::HEADER_LEN)?;

    let info = SurfaceInfo {
        width: mode.width,
        height: mode.height,
        pitch: pitch as u32,
        format: PixelFormat::XRGB8888,
    };
    let backing_ptr = screen.page(0);
    // SAFETY: `screen` is mapped writable for the life of this task.
    let mut renderer =
        unsafe { SoftwareRenderer::new(backing_ptr, info) }.map_err(|_| Error::Invalid)?;

    let atlas = Pages::map(gpu::ATLAS)?;
    let wanted = (gpu::ATLAS_WIDTH * gpu::ATLAS_HEIGHT) as usize;
    if atlas.len >= wanted {
        // SAFETY: mapped writable for the life of the task.
        let data = unsafe { core::slice::from_raw_parts_mut(atlas.base, wanted) };
        renderer.attach_mask_atlas(data, gpu::ATLAS_WIDTH);
    }

    let mut wallpaper = None;
    let screen_pixels = (info.width * info.height) as usize;
    let glass = 3 * screen_pixels + 4096;
    match Pages::map(gpu::SCRATCH) {
        Ok(scratch) if scratch.len / 4 >= glass + screen_pixels => {
            // SAFETY: mapped writable for the life of the task.
            let all = unsafe {
                core::slice::from_raw_parts_mut(scratch.base.cast::<u32>(), glass + screen_pixels)
            };
            let (glass, rest) = all.split_at_mut(glass);
            renderer.attach_glass_scratch(glass);
            wallpaper = Some(rest);
            println!("glass and a wallpaper, in {} KiB of scratch", scratch.len / 1024);
        }
        Ok(scratch) => println!("{} KiB of scratch is too little for glass", scratch.len / 1024),
        Err(error) => println!("no scratch for glass: {:?}", error),
    }

    Ok((
        Screen {
            device,
            renderer,
            info,
            backing_ptr,
            wallpaper,
        },
        displays,
    ))
}

impl Screen {
    fn present(&mut self, rects: &[Rect]) -> Result<(), Error> {
        let bounds = Rect::new(0, 0, self.info.width, self.info.height);
        let mut batch: [(usize, &[Buffer], usize); BATCH] = [(0, &[], 0); BATCH];
        let mut count = 0;
        let mut union = Rect::new(0, 0, 0, 0);
        for rect in rects.iter().take(BATCH - 1) {
            let Some(rect) = rect.intersect(&bounds) else {
                continue;
            };
            union = union.union(&rect);
            let device_rect = cmd::Rect {
                x: rect.x as u32,
                y: rect.y as u32,
                width: rect.width,
                height: rect.height,
            };
            let offset = rect.y as u64 * self.info.pitch as u64 + rect.x as u64 * 4;
            let len =
                cmd::transfer_to_host_2d(self.device.request(count), RESOURCE, device_rect, offset);
            batch[count] = (len, &[], cmd::HEADER_LEN);
            count += 1;
        }
        if count == 0 {
            return Ok(());
        }
        let len = cmd::resource_flush(
            self.device.request(count),
            RESOURCE,
            cmd::Rect {
                x: union.x as u32,
                y: union.y as u32,
                width: union.width,
                height: union.height,
            },
        );
        batch[count] = (len, &[], cmd::HEADER_LEN);
        count += 1;

        match self.device.run(&batch[..count])? {
            kind if kind >= cmd::RESP_ERR_UNSPEC => Err(Error::Refused),
            _ => Ok(()),
        }
    }
}

const HELD: usize = corrode_render::software::SURFACES;

struct Held {
    slots: [Option<u32>; HELD],
}

impl Held {
    fn free(&self) -> Option<(usize, usize)> {
        let held = self.slots.iter().position(Option::is_none)?;
        Some((held, gpu::SURFACES + held))
    }
}

fn serve_gpu2d(
    screen: &mut Option<Screen>,
    venus: &mut Option<venus::VenusServer>,
    compositor: &mut Option<compositor::VenusCompositor>,
    shared: &Pages,
    surfaces: &mut Held,
    message: Message,
) -> Result<[u64; 4], Error> {
    let words = message.words;
    if message.label == gpu::INIT {
        if let Some(screen) = screen {
            return Ok([
                screen.info.width as u64,
                screen.info.height as u64,
                screen.info.pitch as u64,
                0,
            ]);
        }
        let (mut opened, displays) = open_screen(bring_up()?)?;
        let info = opened.info;
        println!(
            "{}x{} on {} display(s), {} the device's interrupt",
            info.width,
            info.height,
            displays,
            if opened.device.irq.is_some() {
                "woken by"
            } else {
                "polling, without"
            }
        );

        if opened.device.venus_offered {
            if corrode_rt::heap::init(gpu::POOL, gpu::HEAP, gpu::HEAP_PAGES).is_ok() {
                match venus::VenusServer::init(&mut opened.device) {
                    Ok(mut server) => {
                        match compositor::VenusCompositor::init(
                            &mut opened.device,
                            &mut server,
                            info.width,
                            info.height,
                        ) {
                            Ok(comp) => *compositor = Some(comp),
                            Err(err) => println!(
                                "venus-comp : init failed ({}), using software compositor",
                                err
                            ),
                        }
                        *venus = Some(server);
                    }
                    Err(err) => {
                        println!("venus      : init failed ({:?}), continuing in 2D mode", err);
                    }
                }
            } else {
                println!("venus      : heap init failed, continuing in 2D mode");
            }
        }

        *screen = Some(opened);
        return Ok([
            info.width as u64,
            info.height as u64,
            info.pitch as u64,
            displays,
        ]);
    }

    let screen = screen.as_mut().ok_or(Error::Stale)?;
    // SAFETY: shared memory is mapped for the task's lifetime and synchronized by IPC.
    let bytes = unsafe { core::slice::from_raw_parts(shared.base, shared.len) };

    match message.label {
        gpu::SURFACE => {
            let (held, slot) = surfaces.free().ok_or(Error::Invalid)?;
            corrode_rt::copy(gpu::INCOMING, slot, abi::rights::READ)?;
            let _ = corrode_rt::delete(gpu::INCOMING);
            let mapped = corrode_rt::map_surface(slot)?;
            if mapped.pitch != mapped.width * 4 {
                return Err(Error::Invalid);
            }
            // SAFETY: `mapped` stays mapped as long as we keep `slot`.
            unsafe {
                screen.renderer.attach_surface(
                    words[0] as u32,
                    mapped.address,
                    mapped.width,
                    mapped.height,
                )
            }
            .map_err(|_| Error::Invalid)?;
            if let (Some(comp), Some(v)) = (compositor.as_mut(), venus.as_mut()) {
                if let Err(err) = comp.attach_surface(
                    &mut screen.device,
                    v,
                    words[0] as u32,
                    mapped.address.cast::<u8>(),
                    mapped.width,
                    mapped.height,
                ) {
                    println!("venus-comp : attach_surface failed ({})", err);
                }
            }
            let surface = words[0] as u32;
            if let Some(old) = surfaces.slots.iter().position(|slot| *slot == Some(surface)) {
                let _ = corrode_rt::delete(gpu::SURFACES + old);
                surfaces.slots[old] = None;
            }
            surfaces.slots[held] = Some(surface);
            Ok([0; 4])
        }

        gpu::FORGET => {
            let surface = words[0] as u32;
            screen.renderer.detach_surface(surface);
            if let (Some(comp), Some(v)) = (compositor.as_mut(), venus.as_mut()) {
                comp.detach_surface(v, &mut screen.device, surface);
            }
            if let Some(held) = surfaces.slots.iter().position(|slot| *slot == Some(surface)) {
                let _ = corrode_rt::delete(gpu::SURFACES + held);
                surfaces.slots[held] = None;
            }
            Ok([0; 4])
        }

        gpu::SUBMIT => {
            let count = words[0] as usize;
            if count > MAX_COMMANDS || count * wire::RECORD > bytes.len() {
                return Err(Error::Invalid);
            }
            let mut storage = [Command::Clear {
                color: corrode_render::Color::BLACK,
            }; MAX_COMMANDS];
            let mut list = CommandList::new(&mut storage);
            for record in bytes[..count * wire::RECORD]
                .as_chunks::<{ wire::RECORD }>()
                .0
            {
                let command = wire::decode(record).ok_or(Error::Invalid)?;
                list.push(command);
            }
            if let (Some(comp), Some(v)) = (compositor.as_mut(), venus.as_mut()) {
                if let Err(err) = comp.submit(&mut screen.device, v, &list) {
                    println!("venus-comp : submit failed ({}), falling back to CPU", err);
                    screen.renderer.submit(&list).map_err(|_| Error::Invalid)?;
                }
            } else {
                screen.renderer.submit(&list).map_err(|_| Error::Invalid)?;
            }
            Ok([0; 4])
        }

        gpu::UPLOAD => {
            let at = Rect::new(
                words[0] as i32,
                words[1] as i32,
                words[2] as u32,
                words[3] as u32,
            );
            let len = at.area() as usize;
            if len > bytes.len() {
                return Err(Error::Invalid);
            }
            screen
                .renderer
                .upload_mask(at, &bytes[..len])
                .map_err(|_| Error::Invalid)?;
            if let (Some(comp), Some(v)) = (compositor.as_mut(), venus.as_mut()) {
                if let Err(err) = comp.upload_mask(&mut screen.device, v, at, &bytes[..len]) {
                    println!("venus-comp : upload_mask failed ({})", err);
                }
            }
            Ok([0; 4])
        }

        gpu::PRESENT => {
            let count = (words[0] as usize).min(corrode_render::damage::CAPACITY);
            let mut rects = [Rect::new(0, 0, 0, 0); corrode_render::damage::CAPACITY];
            for (rect, raw) in rects
                .iter_mut()
                .zip(bytes.as_chunks::<{ wire::RECT }>().0)
                .take(count)
            {
                *rect = wire::get_rect(raw);
            }
            if let (Some(comp), Some(v)) = (compositor.as_mut(), venus.as_mut()) {
                if let Err(err) = comp.present_to_backing(
                    &mut screen.device,
                    v,
                    &rects[..count],
                    screen.backing_ptr,
                    screen.info.pitch,
                ) {
                    println!("venus-comp : present failed ({}), falling back to CPU", err);
                    let mut damage = Damage::new();
                    for rect in &rects[..count] {
                        damage.add(*rect);
                    }
                    screen
                        .renderer
                        .present(&damage)
                        .map_err(|_| Error::Invalid)?;
                }
            } else {
                let mut damage = Damage::new();
                for rect in &rects[..count] {
                    damage.add(*rect);
                }
                screen
                    .renderer
                    .present(&damage)
                    .map_err(|_| Error::Invalid)?;
            }
            screen.present(&rects[..count])?;
            Ok([0; 4])
        }

        gpu::WALLPAPER => {
            let (width, height) = (screen.info.width, screen.info.height);
            let pixels = screen.wallpaper.as_deref_mut().ok_or(Error::Invalid)?;
            corrode_theme::wallpaper::paint(
                &corrode_theme::Theme::from_words(words),
                pixels,
                width,
                height,
            );
            let base = pixels.as_ptr();
            // SAFETY: `pixels` belongs exclusively to this task for its lifetime.
            unsafe {
                screen.renderer.attach_surface(
                    corrode_render::software::SURFACES as u32 - 1,
                    base,
                    width,
                    height,
                )
            }
            .map_err(|_| Error::Invalid)?;
            if let (Some(comp), Some(v)) = (compositor.as_mut(), venus.as_mut()) {
                if let Err(err) = comp.attach_surface(
                    &mut screen.device,
                    v,
                    corrode_render::software::SURFACES as u32 - 1,
                    base.cast::<u8>(),
                    width,
                    height,
                ) {
                    println!("venus-comp : wallpaper attach failed ({})", err);
                }
            }
            Ok([0; 4])
        }

        _ => Err(Error::Invalid),
    }
}

fn main() {
    corrode_rt::log::set(gpu::LOG);

    let shared = match Pages::map(gpu::SHARED) {
        Ok(shared) => shared,
        Err(error) => {
            println!("no shared memory: {:?}", error);
            return;
        }
    };
    let mut screen = None;
    let mut venus: Option<venus::VenusServer> = None;
    let mut compositor: Option<compositor::VenusCompositor> = None;
    let mut surfaces = Held {
        slots: [None; HELD],
    };

    loop {
        let received = match recv(gpu::SERVE, Some(gpu::INCOMING), Some(gpu::REPLY)) {
            Ok(received) => received,
            Err(error) => {
                println!("cannot receive: {:?}", error);
                return;
            }
        };
        let msg = received.message;
        let is_gpu3d = (gpu3d::OPEN_CTX..=gpu3d::CLOSE_CTX).contains(&msg.label);
        let (label, words) = if is_gpu3d {
            let reply_words = match (venus.as_mut(), screen.as_mut()) {
                (Some(v), Some(s)) => v.handle(s, msg),
                _ => [gpu3d::status::UNSUPPORTED, 0, 0, 0],
            };
            (abi::STATUS_OK, reply_words)
        } else {
            match serve_gpu2d(
                &mut screen,
                &mut venus,
                &mut compositor,
                &shared,
                &mut surfaces,
                msg,
            ) {
                Ok(words) => (abi::STATUS_OK, words),
                Err(error) => (error.code(), [0; 4]),
            }
        };
        // Ensure any unconsumed transferred capability is dropped before next recv.
        let _ = corrode_rt::delete(gpu::INCOMING);
        if identify(gpu::REPLY).is_ok() {
            let _ = reply(gpu::REPLY, Message::new(label, words));
        }
    }
}
