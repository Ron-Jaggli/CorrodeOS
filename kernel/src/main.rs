//! Corrode kernel entry point.
//!
//! Brings the machine up, runs the boot self-checks, starts the demo tasks,
//! and then becomes the painter: a loop that repaints whatever the running
//! animations made stale and sleeps when nothing is moving.

#![no_std]
#![no_main]

extern crate alloc;

mod acpi;
mod arch;
mod blob;
mod cap;
mod device;
mod dock;
mod rtc;
mod banner;
mod clipboard;
mod tmpfs;
mod context;
mod notify;
mod spotlight;
mod switcher;
#[cfg(feature = "efi-log")]
mod efi_log;
mod frames;
mod gpu3d;
mod store;
mod net;
mod input;
mod ipc;
mod irq;
mod limine;
mod look;
mod memory;
mod mm;
mod modules;
mod pci;
mod prompt;
mod grants;
mod report;
mod ports;
mod remote;
#[cfg(feature = "hw-log")]
mod screen_log;
mod seal;
mod secure_core;
mod serial;
mod smp;
mod surface;
mod sync;
mod syscall;
mod task;
mod time;
mod usb;
mod vault;
mod verdigris;
mod windows;

use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use arch::x86_64::{self, cpu, halt_forever, ioapic, lapic, pic, pit, vectors};
use corrode_render::{
    anim::{Animation, Ease, Fx, Spring, Velocity},
    blend::{self, Blend},
    scene::{Layer, LayerId, Painted, Scene},
    software::SoftwareRenderer,
    Color, PixelFormat, Rect, Renderer, SurfaceInfo,
};
use corrode_text::{Coverage, Style, Weight};
use sync::SpinLock;

// Section boundaries emitted by kernel/linker.ld. Only their addresses are
// ever taken -- the values are meaningless.
#[allow(non_upper_case_globals)]
extern "C" {
    static __text_start: u8;
    static __text_end: u8;
    static __rodata_start: u8;
    static __rodata_end: u8;
    static __data_start: u8;
    static __data_end: u8;
}

/// Scheduling tick rate. Both the LAPIC timer and the PIT run at this.
const TICK_HZ: u32 = 100;

const BACKGROUND: Color = Color::rgb(0x10, 0x12, 0x18);
const RUST: Color = Color::rgb(0xb7, 0x41, 0x0e);
const VEIL: Color = Color::rgb(0x9f, 0xc4, 0xe8);
const TITLE: Color = Color::rgb(0xf2, 0xee, 0xe8);
const CAPTION: Color = Color::rgb(0x8a, 0x90, 0x9c);

/// Entry point. Limine jumps here with paging on, in 64-bit long mode, on a
/// stack it provided. `kmain` never returns.
#[no_mangle]
pub extern "C" fn kmain() -> ! {
    serial::init();

    println!();
    println!("Corrode v{}", env!("CARGO_PKG_VERSION"));
    println!("=================================");

    if let Some(info) = limine::BOOTLOADER_INFO.response.get() {
        println!("bootloader : {} {}", info.name(), info.version());
    } else {
        println!("bootloader : <no response>");
    }
    println!(
        "base rev 2 : {}",
        if limine::base_revision_supported() {
            "supported"
        } else {
            "NOT supported (running degraded)"
        }
    );

    report_boot_framebuffer();

    // Descriptor tables before anything else: the IDT names a code selector
    // from our GDT, and until both are in place any fault is a silent reboot.
    x86_64::gdt::init();
    println!("gdt        : loaded (TSS + IST1 for #DF)");
    x86_64::idt::init();
    println!("idt        : 256 vectors installed");

    // Prove the trap path round-trips before trusting it with a real fault.
    x86_64::breakpoint();

    // Before the first task: every switch saves and loads SSE state.
    // SAFETY: ring 0; nothing on this CPU relies on SSE being off.
    unsafe { x86_64::enable_sse() };
    println!("sse        : on (saved per task)");

    report_memory();
    init_frames();
    init_paging();
    init_heap();

    heap_test();

    // The first point a firmware call can be made from: it needs frames and
    // the kernel's page tables. A machine that dies later still leaves this.
    efi_checkpoint("early");

    // Interrupts last: everything they can reach has to exist first.
    //
    // The PIC still gets remapped even though we intend to mask it: a masked
    // 8259 can still emit a spurious IRQ7, and if that arrives on its power-on
    // vector it looks like a double fault.
    pic::init();
    println!("pit        : channel 0 at {} Hz", pit::init(TICK_HZ));

    if init_apic() {
        pic::disable();
    } else {
        println!("apic       : unavailable, falling back to the PIC");
        pic::unmask(pit::IRQ);
    }

    init_pci();

    // Still before interrupts: a handler inside the measurement window would
    // skew it, and nothing can run one yet.
    match time::init() {
        Some(clock) => println!(
            "clock      : tsc at {} MHz, {}",
            clock.hz / 1_000_000,
            if clock.invariant {
                "invariant"
            } else {
                "not advertised as invariant"
            }
        ),
        None => println!("clock      : no usable tsc, falling back to the {TICK_HZ} Hz tick"),
    }

    // SAFETY: the IDT has a handler for all 256 vectors, and every source we
    // have unmasked -- LAPIC timer, the PIT via one I/O APIC line, and the
    // spurious vector -- is dispatched explicitly.
    unsafe { x86_64::enable_interrupts() };

    timer_check();

    // Scheduler next: it adopts the current context as task 0, and from the
    // next timer tick onwards this function is running under preemption.
    task::init();

    // Other CPUs last of all, because an AP's first act is to become a task,
    // which needs the scheduler to exist. From here on "this CPU" is a real
    // question and the answer is `cpu::index()`.
    let (online, reported) = smp::start_aps();
    println!(
        "smp        : {} of {} cpu(s) online, {} Hz tick on each",
        online, reported, TICK_HZ
    );
    smp_check(online);
    secure_core_check(online);
    efi_checkpoint("smp");

    // Seed the capability system, then check its invariants while execution is
    // still single-threaded and the output is deterministic.
    cap_bootstrap();
    cap_checks();
    pci_checks();
    anim_checks();
    blend_checks();
    text_checks();

    // Spawn, grant, then start. Masking interrupts would not do here: a task
    // created on this CPU can be picked up by another one, and disabling
    // interrupts binds only the core that does it. `start` is the ordering.
    let scribe = task::spawn("scribe", scribe_task);
    let mute = task::spawn("mute", mute_task);
    cap_grants(scribe, mute);
    start_all(&[scribe, mute]);

    let server = task::spawn("console-srv", console_server);
    let client = task::spawn("ipc-client", ipc_client);
    ipc_grants(server, client);
    start_all(&[server, client]);

    // Blocks until the server picks it up, which is the rendezvous working.
    cap_check(
        "bootstrap sent a Frame capability over IPC",
        ipc::send(
            BOOT_ENDPOINT,
            ipc::Message::from_text(LABEL_DONATE, "have a frame"),
            Some((8, cap::Rights::READ)),
        )
        .is_ok(),
    );

    // Ring 3. Spawn, grant, start, as above.
    #[cfg(not(feature = "user-test"))]
    {
        let user = task::spawn_user("user", user_program);
        user_grants(user);
        cap_check("spawned a ring 3 task", user.is_some());
        start_all(&[user]);
        serve_user();
        let service = call_user_service();
        check_address_spaces(user, service);
    }

    // Programs: ring 3 tasks that came from files rather than from the
    // kernel image. Then a device, driven by one.
    program_checks();
    verdigris::checks();
    orphan_checks();
    thread_space_checks();
    timeout_checks();
    #[cfg(not(feature = "user-test"))]
    {
        device_checks();
        blob_checks();
        nvidia_checks();
        if cfg!(feature = "hw-log") {
            hw_log_stop();
        }
        start_input();
        start_desktop();
    }

    #[cfg(feature = "user-test")]
    user_fault_test();

    start_all(&[
        task::spawn("worker", worker_a),
        task::spawn("yielder", worker_b),
    ]);
    #[cfg(feature = "stack-test")]
    start_all(&[task::spawn("stack-bomb", stack_bomb)]);
    println!(
        "sched      : preemptive round-robin at {} Hz across {} cpu(s)",
        TICK_HZ,
        smp::online()
    );

    #[cfg(feature = "fault-test")]
    fault_test();

    #[cfg(feature = "wx-test")]
    wx_test();

    match init_renderer() {
        Some(mut renderer) => render_loop(&mut renderer),
        None => {
            println!("framebuffer: none -- serial only");
            println!();
            idle_loop()
        }
    }
}

/// Summarise the Limine memory map. Cheap, and it is the first thing you want
/// when the physical allocator starts misbehaving.
fn report_memory() {
    let Some(memmap) = limine::MEMMAP.response.get() else {
        println!("memory     : <no response>");
        return;
    };

    let mut usable = 0u64;
    let mut reclaimable = 0u64;
    for entry in memmap.entries() {
        match entry.kind {
            limine::MEMMAP_USABLE => usable += entry.length,
            limine::MEMMAP_BOOTLOADER_RECLAIMABLE => reclaimable += entry.length,
            _ => {}
        }
    }

    println!(
        "memory     : {} MiB usable, {} KiB bootloader-reclaimable, {} regions",
        usable / (1024 * 1024),
        reclaimable / 1024,
        memmap.entry_count
    );

    if let Some(hhdm) = limine::HHDM.response.get() {
        println!("hhdm       : {:#018x}", hhdm.offset);
    }
}

/// Build the physical frame allocator and check it round-trips.
fn init_frames() {
    let (Some(memmap), Some(hhdm)) = (limine::MEMMAP.response.get(), limine::HHDM.response.get())
    else {
        println!("frames     : unavailable (no memmap or hhdm)");
        return;
    };

    mm::frame::init(hhdm.offset, memmap.entries());

    let (free, total) = mm::frame::stats();
    println!(
        "frames     : {} free / {} total ({} MiB)",
        free,
        total,
        total as u64 * mm::frame::FRAME_SIZE / (1024 * 1024)
    );

    // Smoke test: take three frames, hand them back, confirm the count returns
    // to where it started. Cheap, and it catches a broken free list on the very
    // first boot rather than whenever paging starts failing.
    let before = free;
    let frames = [mm::frame::alloc(), mm::frame::alloc(), mm::frame::alloc()];
    match frames {
        [Some(a), Some(b), Some(c)] => {
            println!(
                "alloc      : {:#x} {:#x} {:#x}",
                a.addr(),
                b.addr(),
                c.addr()
            );
            for frame in [a, b, c] {
                // SAFETY: each frame came straight from `alloc` above, is freed
                // exactly once, and nothing ever referenced its contents.
                unsafe { mm::frame::free(frame) };
            }
            let (after, _) = mm::frame::stats();
            println!(
                "free list  : {} -> {} -> {} ({})",
                before,
                before - 3,
                after,
                if after == before {
                    "balanced"
                } else {
                    "LEAKED"
                }
            );
        }
        _ => println!("alloc      : FAILED -- allocator returned nothing"),
    }
}

/// Replace Limine's page tables with our own.
///
/// Ordering matters: this needs the frame allocator (tables come from it) and
/// must happen before interrupts are enabled, so nothing can preempt the CR3
/// switch.
fn init_paging() {
    let (Some(hhdm), Some(memmap), Some(kernel)) = (
        limine::HHDM.response.get(),
        limine::MEMMAP.response.get(),
        limine::KERNEL_ADDRESS.response.get(),
    ) else {
        println!("paging     : unavailable (missing limine response)");
        return;
    };

    // NX and WP must be on before we install entries that depend on them.
    // SAFETY: called once, before any page table entry using the NX bit exists.
    unsafe { x86_64::enable_memory_protections() };

    let Some(mut mapper) = mm::paging::Mapper::new(hhdm.offset) else {
        println!("paging     : out of frames building PML4");
        return;
    };

    // Direct-map everything physical, not just usable RAM: the framebuffer,
    // ACPI tables and Limine's own structures all live in non-usable regions we
    // still need to reach.
    let mut hhdm_pages = 0u64;
    let mut highest = 0u64;
    for entry in memmap.entries() {
        hhdm_pages += mapper.map_hhdm_region(entry.base, entry.length);
        highest = highest.max(entry.base + entry.length);
    }

    let virt_base = kernel.virtual_base;
    let phys_base = kernel.physical_base;

    let addr = |sym: &u8| sym as *const u8 as u64;
    // SAFETY: these are linker-emitted symbols; taking their addresses is the
    // only thing we do with them, and they are always in bounds of the image.
    let (text, rodata, data) = unsafe {
        (
            (addr(&__text_start), addr(&__text_end)),
            (addr(&__rodata_start), addr(&__rodata_end)),
            (addr(&__data_start), addr(&__data_end)),
        )
    };

    // W^X: executable and writable are never both set.
    let text_pages = mapper.map_kernel_range(text.0, text.1, virt_base, phys_base, 0);
    let rodata_pages = mapper.map_kernel_range(
        rodata.0,
        rodata.1,
        virt_base,
        phys_base,
        mm::paging::NO_EXECUTE,
    );
    let data_pages = mapper.map_kernel_range(
        data.0,
        data.1,
        virt_base,
        phys_base,
        mm::paging::WRITABLE | mm::paging::NO_EXECUTE,
    );

    println!(
        "paging     : pml4 {:#x}, hhdm {} x 2MiB ({} MiB mapped, top {:#x})",
        mapper.root(),
        hhdm_pages,
        hhdm_pages * 2,
        highest
    );
    println!(
        "sections   : text {} pages (RX), rodata {} (R+NX), data {} (RW+NX)",
        text_pages, rodata_pages, data_pages
    );

    // SAFETY: the new tables map the kernel image (so RIP stays valid), the
    // whole of physical memory through the HHDM (so the stack, the GDT/IDT and
    // the page tables themselves stay reachable), and the framebuffer.
    unsafe { mapper.activate() };

    let (free, total) = mm::frame::stats();
    println!(
        "paging     : CR3 loaded, {} frames spent ({} free / {})",
        total - free,
        free,
        total
    );

    // Keep the address space around: the heap maps through it next, and the
    // APIC will want MMIO mappings later.
    mm::paging::set_kernel_image_base(virt_base, phys_base);
    mm::paging::set_kernel_mapper(mapper);
}

/// Map the heap region and hand it to the allocator.
///
/// Runs after the CR3 switch, through the stored kernel mapper. Adding a
/// mapping for a previously-unmapped address needs no TLB flush -- there is no
/// stale entry to evict -- so doing this after activation is safe.
fn init_heap() {
    let pages = mm::paging::with_kernel_mapper(map_heap).unwrap_or(0);

    if pages == 0 {
        println!("heap       : no address space, heap unavailable");
        return;
    }
    if pages * 4096 < mm::heap::HEAP_SIZE {
        println!(
            "heap       : only {} of {} pages mapped",
            pages,
            mm::heap::HEAP_SIZE / 4096
        );
    }

    // SAFETY: `map_heap` just mapped exactly this region writable, nothing else
    // uses it, and this runs exactly once.
    unsafe { mm::heap::init(mm::heap::HEAP_START, pages * 4096) };

    let (free, total, _) = mm::heap::stats();
    println!(
        "heap       : {:#x} + {} KiB ({} KiB free)",
        mm::heap::HEAP_START,
        total / 1024,
        free / 1024
    );
}

/// Map the kernel heap, one 4 KiB frame at a time.
///
/// 4 KiB rather than 2 MiB because the frame allocator hands out single frames
/// with no contiguity guarantee, and a huge page needs 2 MiB of physically
/// contiguous memory.
fn map_heap(mapper: &mut mm::paging::Mapper) -> usize {
    let pages = mm::heap::HEAP_SIZE / 4096;
    for i in 0..pages {
        let Some(frame) = mm::frame::alloc() else {
            return i;
        };
        let va = mm::heap::HEAP_START as u64 + (i as u64) * 4096;
        if !mapper.map_4k(
            va,
            frame.addr(),
            mm::paging::WRITABLE | mm::paging::NO_EXECUTE | mm::paging::GLOBAL,
        ) {
            return i;
        }
    }
    pages
}

/// Exercise the heap and confirm it comes back clean.
///
/// The block count is the interesting number: one free block after everything
/// is dropped means coalescing actually merged the pieces back together. A
/// non-coalescing allocator would leave dozens and still report the right
/// number of free bytes.
fn heap_test() {
    use alloc::boxed::Box;
    use alloc::string::String;
    use alloc::vec::Vec;

    let (before, _, blocks_before) = mm::heap::stats();

    let boxed = Box::new(0xc0ff_ee00_u64);
    let mut numbers: Vec<u64> = Vec::new();
    for i in 0..1024 {
        numbers.push(i * i);
    }
    let mut text = String::from("corrode");
    text.push_str(" heap");

    let (during, _, _) = mm::heap::stats();
    println!(
        "heap test  : box {:#x}, vec {} items (last {}), string {:?}",
        *boxed,
        numbers.len(),
        numbers[numbers.len() - 1],
        text.as_str()
    );

    drop(boxed);
    drop(numbers);
    drop(text);

    let (after, _, blocks_after) = mm::heap::stats();
    println!(
        "heap test  : {} -> {} -> {} bytes free ({})",
        before,
        during,
        after,
        if after == before {
            "balanced"
        } else {
            "LEAKED"
        }
    );
    println!(
        "coalescing : {} -> {} free blocks ({})",
        blocks_before,
        blocks_after,
        if blocks_after == 1 {
            "fully merged"
        } else {
            "FRAGMENTED"
        }
    );
}

/// Where the firmware's ACPI root pointer is, physically, and the direct map
/// offset to read it through.
fn rsdp() -> Option<(u64, u64)> {
    let (rsdp, hhdm) = (limine::RSDP.response.get()?, limine::HHDM.response.get()?);
    // Limine has handed this back as a physical address in some base revisions
    // and an HHDM pointer in others, so normalise rather than assume.
    let raw = rsdp.address;
    let physical = if raw >= hhdm.offset {
        raw - hhdm.offset
    } else {
        raw
    };
    Some((physical, hhdm.offset))
}

/// Bring up the APIC: parse the MADT, start the LAPIC timer, and route the PIT
/// through the I/O APIC.
///
/// Returns false if anything is missing, in which case the caller keeps the
/// PIC. Routing the PIT here as well as running the LAPIC timer is deliberate:
/// two independent counters advancing proves both the LAPIC *and* the I/O APIC
/// delivery paths, which a single timer would not.
fn init_apic() -> bool {
    let Some((rsdp_phys, hhdm)) = rsdp() else {
        println!("acpi       : no RSDP from the bootloader");
        return false;
    };

    // SAFETY: the bootloader guarantees this points at the firmware's RSDP, and
    // init_paging mapped every region the memory map reports, ACPI included.
    let Some(madt) = (unsafe { acpi::find_madt(rsdp_phys, hhdm) }) else {
        println!("acpi       : MADT not found or failed checksum");
        return false;
    };

    println!(
        "acpi       : MADT ok -- {} cpu(s), {} I/O APIC(s), {} override(s)",
        madt.cpu_count,
        madt.io_apics.len(),
        madt.overrides.len()
    );

    if !lapic::init(madt.lapic_address) {
        println!("lapic      : could not map registers");
        return false;
    }
    println!(
        "lapic      : id {} version {:#x} at {:#x}",
        lapic::id(),
        lapic::version(),
        madt.lapic_address
    );

    let rate = lapic::calibrate();
    if rate == 0 {
        println!("lapic      : calibration failed");
        return false;
    }
    let count = lapic::start_timer(vectors::LAPIC_TIMER, TICK_HZ);
    println!(
        "lapic      : timer {} Hz measured, {} Hz requested, count {}",
        rate, TICK_HZ, count
    );

    // Route the PIT. The MADT usually remaps ISA IRQ0 onto GSI 2; ignoring that
    // override is the classic reason a correctly-programmed timer never fires.
    let (gsi, active_low, level) = madt.gsi_for_irq(pit::IRQ);
    let Some(info) = madt.io_apic_for_gsi(gsi) else {
        println!("ioapic     : no controller owns GSI {}", gsi);
        return true;
    };
    let Some(io) = ioapic::IoApic::new(info.address, info.gsi_base) else {
        println!("ioapic     : could not map registers");
        return true;
    };

    // Firmware does not promise a quiet controller on handover.
    io.mask_all();
    println!(
        "ioapic     : id {} at {:#x}, {} entries from GSI {}",
        io.id(),
        info.address,
        io.entry_count(),
        io.gsi_base()
    );

    if io.route(gsi, vectors::IOAPIC_TIMER, lapic::id(), active_low, level) {
        println!(
            "ioapic     : IRQ{} -> GSI {} -> vector {:#x}{}",
            pit::IRQ,
            gsi,
            vectors::IOAPIC_TIMER,
            if gsi != pit::IRQ as u32 {
                " (via MADT override)"
            } else {
                ""
            }
        );
    } else {
        println!("ioapic     : GSI {} out of range", gsi);
    }

    if let Some((low, high)) = io.entry(gsi) {
        println!(
            "ioapic     : gsi{} entry lo {:#010x} hi {:#010x} (vec {:#x}, {}, {}, {})",
            gsi,
            low,
            high,
            low & 0xff,
            if low & (1 << 13) != 0 { "low" } else { "high" },
            if low & (1 << 15) != 0 {
                "level"
            } else {
                "edge"
            },
            if low & (1 << 16) != 0 {
                "MASKED"
            } else {
                "unmasked"
            },
        );
    }

    // Kept, so that a driver can later be given an ISA line -- the PS/2
    // keyboard and mouse have no other kind.
    irq::keep_isa(
        io,
        core::array::from_fn(|line| madt.gsi_for_irq(line as u8)),
    );
    true
}

/// Walk the PCI bus and say what is on it.
///
/// Nothing here hands a device to anybody. The scan fills a table; authority
/// over an entry in it is a capability, minted later for whichever task is to
/// drive that device.
fn init_pci() {
    // SAFETY: as for the MADT -- the bootloader's RSDP, read through a direct
    // map that covers every region the memory map reports.
    let mcfg = rsdp().and_then(|(physical, hhdm)| unsafe { acpi::find_mcfg(physical, hhdm) });

    let Some(summary) = pci::init(mcfg) else {
        println!("pci        : no ECAM and no configuration ports -- no bus");
        return;
    };

    match summary.mechanism {
        pci::Mechanism::Ecam(ecam) => println!(
            "pci        : ECAM at {:#x} for buses {}..={} (ACPI MCFG), {} pages mapped",
            ecam.base,
            ecam.first_bus,
            ecam.last_bus,
            pci::ecam_pages()
        ),
        pci::Mechanism::Ports => {
            println!("pci        : no usable MCFG, configuration space through ports 0xcf8/0xcfc")
        }
    }

    for index in 0..summary.functions {
        let Some(device) = pci::device(index) else {
            continue;
        };
        print!(
            "pci        : {} {:04x}:{:04x} {}",
            device.address,
            device.header.vendor,
            device.header.device,
            device.header.class_name()
        );
        for (bar, decoded) in device.bars.iter().enumerate() {
            match *decoded {
                corrode_pci::Bar::Memory { address, size, .. } if size < 1024 => {
                    print!(", bar{bar} {size} bytes at {address:#x}")
                }
                corrode_pci::Bar::Memory { address, size, .. } => {
                    print!(", bar{bar} {} KiB at {address:#x}", size / 1024)
                }
                corrode_pci::Bar::Io { port, size } => {
                    print!(", bar{bar} {size} ports at {port:#x}")
                }
                corrode_pci::Bar::None => {}
            }
        }
        if let Some((_, size)) = device.rom {
            print!(", rom {} KiB", size / 1024);
        }
        if device.msi.is_some() {
            print!(", msi");
        }
        if let Some(msix) = device.msix {
            print!(", msi-x {}", msix.entries);
        }
        println!();
    }
    println!(
        "pci        : {} function(s) on {} bus(es)",
        summary.functions, summary.buses
    );

    check(
        "pci check",
        "the host bridge is at 00:00.0",
        pci::device(0).is_some_and(|device| {
            device.address == corrode_pci::Address::new(0, 0, 0, 0) && device.header.class == 0x06
        }),
    );
    // Two paths to the same registers that share no code below the decoder.
    // Skipped, not passed, on a machine with only one of them.
    if summary.cross_checked > 0 {
        check(
            "pci check",
            "ECAM and the port pair agree on every function",
            summary.agreed == summary.cross_checked && summary.agreed == summary.functions,
        );
    }
}

/// Bootstrap's capability to the first device on the bus, with every right.
const BOOT_PCI: cap::CapPtr = 16;
/// A read-only copy of it.
const BOOT_PCI_READ: cap::CapPtr = 17;
/// Bootstrap's capability to one BAR of some device.
const BOOT_BAR: cap::CapPtr = 18;

/// A device and its memory, as capabilities.
///
/// The scan is the kernel reading the bus for itself. These are the rules a
/// task is held to when it is handed one entry from that table.
fn pci_checks() {
    use cap::{CapError, ObjectKind, Rights};
    use corrode_pci::{ConfigSpace, BAR0, COMMAND, VENDOR_ID};

    let Some(first) = pci::device(0) else {
        return;
    };
    check(
        "pci check",
        "mint a PciDevice capability into slot 16",
        cap::mint(0, BOOT_PCI, cap::Object::PciDevice(0), Rights::ALL).is_ok()
            && cap::identify(BOOT_PCI) == Ok((ObjectKind::PciDevice, Rights::ALL)),
    );
    check(
        "pci check",
        "the capability reads the device the scan found",
        pci::config_read(BOOT_PCI, VENDOR_ID as u64, 2) == Ok(first.header.vendor as u32)
            && pci::config_read(BOOT_PCI, VENDOR_ID as u64, 4)
                == Ok((first.header.device as u32) << 16 | first.header.vendor as u32),
    );
    check(
        "pci check",
        "a Console capability is not a device",
        pci::config_read(0, 0, 4) == Err(CapError::WrongType),
    );
    check(
        "pci check",
        "reading past the end of config space is Invalid",
        pci::config_read(BOOT_PCI, 4096, 4) == Err(CapError::Invalid)
            && pci::config_read(BOOT_PCI, u64::MAX, 1) == Err(CapError::Invalid),
    );
    check(
        "pci check",
        "a misaligned or three-byte read is Invalid",
        pci::config_read(BOOT_PCI, 1, 2) == Err(CapError::Invalid)
            && pci::config_read(BOOT_PCI, 0, 3) == Err(CapError::Invalid),
    );

    let command = pci::config_read(BOOT_PCI, COMMAND as u64, 2);
    check(
        "pci check",
        "a read-only device capability cannot write",
        cap::copy(BOOT_PCI, BOOT_PCI_READ, Rights::READ) == Ok(Rights::READ)
            && command.is_ok_and(|value| {
                pci::config_write(BOOT_PCI_READ, COMMAND as u64, 2, value as u64)
                    == Err(CapError::InsufficientRights)
            }),
    );
    // Written with what it already holds: this is a check of the rule, not a
    // reason to reconfigure the host bridge.
    check(
        "pci check",
        "the command register is the holder's to write",
        command.is_ok_and(|value| {
            pci::config_write(BOOT_PCI, COMMAND as u64, 2, value as u64).is_ok()
                && pci::config_read(BOOT_PCI, COMMAND as u64, 2) == Ok(value)
        }),
    );
    let bar = pci::config_read(BOOT_PCI, BAR0 as u64, 4);
    check(
        "pci check",
        "a BAR is not, whatever rights are held",
        pci::config_write(BOOT_PCI, BAR0 as u64, 4, 0xffff_ffff) == Err(CapError::Invalid)
            && pci::config_read(BOOT_PCI, BAR0 as u64, 4) == bar,
    );

    // Memory: the first BAR of anything that has one.
    let Some(region) = pci::region(0) else {
        println!("pci        : no device has a memory BAR");
        return;
    };
    let Some(owner) = pci::device(region.device) else {
        return;
    };
    check(
        "pci check",
        "mint a DeviceMemory capability into slot 18",
        cap::mint(0, BOOT_BAR, cap::Object::DeviceMemory(0), Rights::ALL).is_ok()
            && cap::identify(BOOT_BAR) == Ok((ObjectKind::DeviceMemory, Rights::ALL)),
    );
    check(
        "pci check",
        "a BAR is a power of two in size, and aligned to it",
        region.len.is_power_of_two() && region.physical % region.len == 0,
    );
    // The register itself, read back now through the port pair if there is
    // one: sizing wrote all ones to it and should have left no trace.
    let low = owner.config().read32(BAR0 + 4 * region.bar as u16);
    check(
        "pci check",
        "sizing a BAR left it where the firmware put it",
        (low & !0xf) as u64 == region.physical & 0xffff_ffff,
    );
    check(
        "pci check",
        "device memory is not a device, nor the reverse",
        pci::config_read(BOOT_BAR, 0, 4) == Err(CapError::WrongType)
            && cap::device_memory_of(BOOT_PCI, Rights::READ).err() == Some(CapError::WrongType),
    );
}

/// Physical address of the frame minted into slot 8, so the checks can confirm
/// the capability reports the same one back.
static FRAME_CAP_ADDR: AtomicU64 = AtomicU64::new(0);

/// Bootstrap's endpoint capability: full rights, so it can hand out narrowed
/// send-only and receive-only copies.
const BOOT_ENDPOINT: cap::CapPtr = 9;

/// A second endpoint, served by the bootstrap task itself, for the ring 3 task.
/// Separate from the console server's so the two conversations cannot interleave
/// and make the boot log order-dependent.
const USER_ENDPOINT: cap::CapPtr = 10;
const USER_REPLY: cap::CapPtr = 11;

/// The user task's only capability: a send-only handle on [`USER_ENDPOINT`].
const USER_TASK_ENDPOINT: cap::CapPtr = 0;
/// A slot the user task holds nothing in, so it can demonstrate being denied.
const USER_TASK_EMPTY: cap::CapPtr = 5;

/// Labels the ring 3 task uses. It cannot print, so everything it wants
/// observed it has to say through a capability it was given.
const LABEL_USER_DENIED: u64 = 5;
const LABEL_USER_ECHO: u64 = 6;
/// Rights it got back from narrowing a capability in its own space.
const LABEL_USER_RIGHTS: u64 = 8;
/// Status of trying to pass on a capability it has no GRANT for.
const LABEL_USER_NOGRANT: u64 = 9;
/// A capability it is handing over.
const LABEL_USER_GIVE: u64 = 10;

/// Further slots in the user task's capability space.
const USER_TASK_FRAME: cap::CapPtr = 2;
const USER_TASK_COPY: cap::CapPtr = 3;

/// Where bootstrap puts a capability the ring 3 task sends it.
const USER_TRANSFER: cap::CapPtr = 13;

/// Messages the ring 3 task sends before it settles.
const USER_MESSAGES: usize = 6;

/// Eight bytes the user task asks the kernel to count, chosen so the expected
/// answer is simply its length.
const USER_PING: u64 = u64::from_le_bytes(*b"userping");
const USER_PING_LEN: u64 = 8;

/// A third endpoint, this one served *by* a ring 3 task and called by the
/// kernel. Bootstrap keeps the send half; the server gets receive-only.
const SERVICE_ENDPOINT: cap::CapPtr = 12;

/// Slots inside the ring 3 server's capability space.
const SERVICE_TASK_ENDPOINT: cap::CapPtr = 0;
const SERVICE_TASK_REPLY: cap::CapPtr = 1;

/// The service's protocol: add one to a number and hand it back.
///
/// Deliberately trivial. What is being demonstrated is not the arithmetic but
/// which side of the ring boundary it happened on.
const LABEL_INCREMENT: u64 = 7;
const SERVICE_INPUT: u64 = 41;

/// Slots inside the server's capability space.
const SERVER_ENDPOINT: cap::CapPtr = 0;
const SERVER_CONSOLE: cap::CapPtr = 1;
const SERVER_RECEIVE: cap::CapPtr = 2;
/// Where the kernel puts the one-shot capability to answer a caller.
const SERVER_REPLY: cap::CapPtr = 3;
/// A deliberate second reference to the same reply capability, kept so the
/// checks can prove that spending one copy kills every copy.
const SERVER_REPLY_COPY: cap::CapPtr = 4;

/// The client's only capability.
const CLIENT_ENDPOINT: cap::CapPtr = 0;

/// Messages the server expects before it exits.
const SERVER_MESSAGES: usize = 4;

/// The console server's protocol. A message's label is the operation; the
/// server dispatches on it rather than assuming every message means the same
/// thing.
const LABEL_PRINT: u64 = 1;
const LABEL_DONATE: u64 = 2;
/// Print, and answer with how many bytes were printed. The one request that
/// needs `call` rather than `send`, because it has a result.
const LABEL_COUNT: u64 = 3;
/// The server's answer to [`LABEL_COUNT`].
const LABEL_RESULT: u64 = 4;

/// Let a batch of freshly spawned tasks run, now that they have been granted
/// whatever they were going to be granted.
fn start_all(tasks: &[Option<usize>]) {
    for id in tasks.iter().flatten() {
        task::start(*id);
    }
}

/// Report one boot self-check.
fn check(subsystem: &str, name: &str, ok: bool) {
    println!(
        "{:<11}: {:<52}{}",
        subsystem,
        name,
        if ok { "PASS" } else { "FAIL" }
    );
}

/// Report one capability invariant.
fn cap_check(name: &str, ok: bool) {
    check("cap check", name, ok);
}

/// Exercise the animation formulas on the machine they will run on.
///
/// The render crate's own tests compare them against a numerical integration
/// of the spring equation, on the build host. These are the properties a
/// desktop relies on, checked here because this is where the arithmetic is
/// actually executed: integer-only, in ring 0, with no FPU state to lean on.
fn anim_checks() {
    let (from, to) = (Fx::from_int(0), Fx::from_int(1000));
    let bouncy = Animation::spring(0, from, to, Velocity::ZERO, Spring::BOUNCY);
    let snappy = Animation::spring(0, from, to, Velocity::ZERO, Spring::SNAPPY);

    check(
        "anim check",
        "a spring starts where it was released",
        bouncy.sample(0).value == from,
    );
    let end = bouncy.sample(bouncy.end_ns());
    check(
        "anim check",
        "a spring ends exactly on its target",
        end.done && end.value == to,
    );

    let peak = |animation: &Animation| {
        (0..400u64)
            .map(|step| animation.sample(step * 5_000_000).value)
            .max()
            .unwrap_or(from)
    };
    check(
        "anim check",
        "an underdamped spring overshoots",
        peak(&bouncy) > to,
    );
    check(
        "anim check",
        "a critically damped spring does not",
        peak(&snappy) <= to,
    );

    // The operation a desktop performs constantly: something already moving
    // is sent somewhere else. It must carry on from where it is, at the speed
    // it is going.
    const MID_FLIGHT: u64 = 120_000_000;
    let before = bouncy.sample(MID_FLIGHT);
    let turned = bouncy.retarget(MID_FLIGHT, Fx::from_int(-300), Spring::SNAPPY);
    let after = turned.sample(MID_FLIGHT);
    check(
        "anim check",
        "retargeting mid-flight keeps position and velocity",
        before.velocity.0 > 0
            && (before.value.0 - after.value.0).abs() <= 1
            && (before.velocity.0 - after.velocity.0).abs() <= 4,
    );

    // No state is advanced by sampling, so order cannot matter.
    let late = bouncy.sample(400_000_000);
    let early = bouncy.sample(100_000_000);
    check(
        "anim check",
        "sampling out of order gives the same answers",
        late != early && bouncy.sample(400_000_000) == late && bouncy.sample(100_000_000) == early,
    );

    println!(
        "anim       : over 1000 units, bouncy settles in {} ms and snappy in {} ms",
        bouncy.end_ns() / 1_000_000,
        snappy.end_ns() / 1_000_000
    );
}

/// Exercise alpha blending on the machine it will run on.
///
/// The host tests compare every source, destination and opacity against the
/// formula in floating point. These are the three properties a fade is judged
/// by on screen: it starts as nothing, ends as the colour itself, and leaves
/// no seam where it crosses something already that colour.
fn blend_checks() {
    let ends = (0..=255u8).all(|value| {
        blend::mix(value, !value, 255) == value && blend::mix(value, !value, 0) == !value
    });
    check(
        "blend check",
        "full and zero opacity are exact, not off by one",
        ends,
    );

    let seamless = (0..=255u8).all(|alpha| {
        [0u8, 1, 127, 254, 255]
            .iter()
            .all(|v| blend::mix(*v, *v, alpha) == *v)
    });
    check(
        "blend check",
        "a colour over itself is unchanged at any opacity",
        seamless,
    );

    // The path the rasteriser takes: all four bytes of a pixel in two
    // multiplies. 0x33 is exactly a fifth of the way from 0 to 0xff.
    let fifth = Blend::new(&PixelFormat::XRGB8888, Color::rgb(255, 100, 0), 51);
    check(
        "blend check",
        "a whole pixel blends the same as channel by channel",
        fifth.over(0x0000_64ff) == 0x0033_64cc,
    );
}

/// Exercise the text engine on the machine it will run on.
///
/// The host tests compare whole strings against the distance formula in
/// floating point. Here it is the two things that would go wrong first if the
/// integer version misbehaved in ring 0: ink landing outside the block that
/// was measured for it, and a stroke coming out the wrong thickness.
fn text_checks() {
    let rendered = |text: &str, style: Style| {
        let extent = corrode_text::measure(text, style);
        let mut coverage = alloc::vec![0u8; extent.area()];
        corrode_text::draw(
            text,
            style,
            &mut Coverage::new(&mut coverage, extent.width as usize),
        );
        (coverage, extent)
    };

    let (coverage, extent) = rendered("Corrode {jg}", Style::px(32).weight(Weight::Bold));
    let (width, height) = (extent.width as usize, extent.height as usize);
    let edge_clear = (0..width)
        .all(|x| coverage[x] == 0 && coverage[(height - 1) * width + x] == 0)
        && (0..height).all(|y| coverage[y * width] == 0 && coverage[y * width + width - 1] == 0);
    check(
        "text check",
        "letters are inked only inside what was measured",
        edge_clear && coverage.contains(&255),
    );

    // Coverage summed across a stem is its width in 255ths of a pixel. A
    // regular stroke is a twelfth of the em: 8 pixels at 96.
    let (coverage, extent) = rendered("I", Style::px(96));
    let row = (extent.baseline as usize - 20) * extent.width as usize;
    let stem: u32 = coverage[row..row + extent.width as usize]
        .iter()
        .map(|covered| *covered as u32)
        .sum();
    check(
        "text check",
        "a stem is as thick as its weight says, to 1/10 px",
        stem.abs_diff(8 * 255) <= 25,
    );
}

/// Create the system's first authority. The one call to `cap::mint`.
fn cap_bootstrap() {
    let result = cap::mint(0, 0, cap::Object::Console, cap::Rights::ALL);
    cap_check(
        "mint console capability into bootstrap slot 0",
        result.is_ok(),
    );

    cap_check(
        "mint an Endpoint capability into slot 9",
        cap::mint(
            0,
            BOOT_ENDPOINT,
            cap::Object::Endpoint(ipc::Endpoint::new()),
            cap::Rights::ALL,
        )
        .is_ok(),
    );

    cap_check(
        "mint the ring 3 task's Endpoint into slot 10",
        cap::mint(
            0,
            USER_ENDPOINT,
            cap::Object::Endpoint(ipc::Endpoint::new()),
            cap::Rights::ALL,
        )
        .is_ok(),
    );

    cap_check(
        "mint the ring 3 service's Endpoint into slot 12",
        cap::mint(
            0,
            SERVICE_ENDPOINT,
            cap::Object::Endpoint(ipc::Endpoint::new()),
            cap::Rights::ALL,
        )
        .is_ok(),
    );

    // Memory is an object like any other: a frame you hold, not a number you
    // happen to know.
    if let Some(frame) = mm::frame::alloc() {
        FRAME_CAP_ADDR.store(frame.addr(), Ordering::Relaxed);
        cap_check(
            "mint a Frame capability into slot 8",
            cap::mint(0, 8, cap::Object::Frame(frame.addr()), cap::Rights::ALL).is_ok(),
        );
    }
}

/// Exercise the rules the whole model rests on.
fn cap_checks() {
    use cap::{CapError, ObjectKind, Rights};

    cap_check(
        "slot 0 identifies as Console with rwg",
        cap::identify(0) == Ok((ObjectKind::Console, Rights::ALL)),
    );

    cap_check(
        "copy 0 -> 1 masked to READ yields r--",
        cap::copy(0, 1, Rights::READ) == Ok(Rights::READ),
    );

    // The invariant. Slot 1 holds r--; ask for rwg and you still get r--.
    cap_check(
        "copying r-- while requesting rwg still yields r--",
        cap::copy(1, 2, Rights::ALL) == Ok(Rights::READ),
    );

    cap_check(
        "write through an r-- capability is denied",
        cap::console_write(1, "this must never appear\n") == Err(CapError::InsufficientRights),
    );

    cap_check(
        "write through an rwg capability succeeds",
        cap::console_write(0, "").is_ok(),
    );

    cap_check(
        "empty slot reports Empty",
        cap::identify(7) == Err(CapError::Empty),
    );

    cap_check(
        "out-of-range slot reports OutOfRange",
        cap::identify(999) == Err(CapError::OutOfRange),
    );

    cap_check(
        "copy into an occupied slot reports Occupied",
        cap::copy(0, 1, Rights::ALL) == Err(CapError::Occupied),
    );

    cap_check(
        "delete frees the slot",
        cap::delete(1).is_ok() && cap::identify(1) == Err(CapError::Empty),
    );

    // Narrowing all the way to nothing is legal. The capability still names the
    // object; it just confers no authority over it.
    cap_check(
        "narrowing to NONE yields an empty rights set",
        cap::copy(0, 3, Rights::NONE).map(Rights::is_empty) == Ok(true),
    );
    cap_check(
        "a rights-less capability cannot write",
        cap::console_write(3, "this must never appear\n") == Err(CapError::InsufficientRights),
    );

    cap_check(
        "slot 8 identifies as Frame with rwg",
        cap::identify(8) == Ok((ObjectKind::Frame, Rights::ALL)),
    );
    cap_check(
        "Frame capability reports the address it was minted for",
        cap::frame_address(8) == Ok(FRAME_CAP_ADDR.load(Ordering::Relaxed)),
    );

    // Type confusion: holding a console capability does not let you use it as
    // memory, whatever rights it carries.
    cap_check(
        "using a Console capability as a Frame is WrongType",
        cap::frame_address(0) == Err(CapError::WrongType),
    );
}

/// Hand narrowed console capabilities to the two demo tasks.
fn cap_grants(scribe: Option<usize>, mute: Option<usize>) {
    use cap::Rights;

    if let Some(id) = scribe {
        cap_check(
            "grant scribe a rw- console capability",
            cap::grant(id, 0, 0, Rights::READ_WRITE) == Ok(Rights::READ_WRITE),
        );
    }
    if let Some(id) = mute {
        cap_check(
            "grant mute an r-- console capability",
            cap::grant(id, 0, 0, Rights::READ) == Ok(Rights::READ),
        );
    }

    // A task is an object too, so "may inspect that task" is a capability
    // rather than something every caller implicitly has.
    if let Some(id) = scribe {
        cap_check(
            "mint a Task capability naming scribe",
            cap::mint(0, 6, cap::Object::Task(id), Rights::READ).is_ok(),
        );
        cap_check(
            "slot 6 identifies as Task with r--",
            cap::identify(6) == Ok((cap::ObjectKind::Task, Rights::READ)),
        );
        cap_check("Task capability names scribe", cap::task_of(6) == Ok(id));
    }

    println!(
        "cap        : slots held -- bootstrap {}, scribe {}, mute {}",
        cap::slots_used(0).unwrap_or(0),
        scribe.and_then(cap::slots_used).unwrap_or(0),
        mute.and_then(cap::slots_used).unwrap_or(0),
    );
}

/// Split the endpoint into a receive-only half for the server and a send-only
/// half for the client. Same object, different authority.
fn ipc_grants(server: Option<usize>, client: Option<usize>) {
    use cap::Rights;

    if let Some(id) = server {
        cap_check(
            "grant server a receive-only endpoint capability",
            cap::grant(id, BOOT_ENDPOINT, SERVER_ENDPOINT, Rights::READ) == Ok(Rights::READ),
        );
        cap_check(
            "grant server a rw- console capability",
            cap::grant(id, 0, SERVER_CONSOLE, Rights::READ_WRITE) == Ok(Rights::READ_WRITE),
        );
    }
    if let Some(id) = client {
        cap_check(
            "grant client a send-only endpoint capability",
            cap::grant(id, BOOT_ENDPOINT, CLIENT_ENDPOINT, Rights::WRITE) == Ok(Rights::WRITE),
        );
    }
}

/// Holds the only writable console capability, plus a receive-only endpoint.
///
/// This is the microkernel argument in miniature: the console is a service, and
/// a task that wants output asks for it rather than having it.
extern "C" fn console_server() {
    // The endpoint capability is receive-only, so this task cannot send on the
    // very endpoint it serves -- it cannot impersonate a client.
    cap_check(
        "server cannot send on a receive-only endpoint",
        ipc::send(SERVER_ENDPOINT, ipc::Message::EMPTY, None)
            == Err(cap::CapError::InsufficientRights),
    );

    for _ in 0..SERVER_MESSAGES {
        let received = match ipc::recv(SERVER_ENDPOINT, Some(SERVER_RECEIVE), Some(SERVER_REPLY)) {
            Ok(received) => received,
            Err(error) => {
                println!("ipc        : server recv failed: {:?}", error);
                return;
            }
        };

        let mut buffer = [0u8; ipc::TEXT_CAPACITY];
        let length = received.message.text_bytes(&mut buffer);
        let text = core::str::from_utf8(&buffer[..length]).unwrap_or("<non-utf8>");

        match received.message.label {
            LABEL_PRINT => {
                // Every byte of this goes out through the capability, not
                // through println!. A server without a console capability would
                // print nothing at all.
                let line = alloc::format!(
                    "ipc        : print from task {}: {:?}\n",
                    received.from,
                    text
                );
                let _ = cap::console_write(SERVER_CONSOLE, &line);

                // Nobody is waiting on a one-way send, so there is nothing to
                // answer and the kernel issues no authority to answer it.
                cap_check(
                    "a one-way send carries no reply capability",
                    received.reply.is_none(),
                );
            }

            LABEL_DONATE => {
                let line = alloc::format!(
                    "ipc        : donation from task {}: {:?}\n",
                    received.from,
                    text
                );
                let _ = cap::console_write(SERVER_CONSOLE, &line);

                match received.capability {
                    Some((kind, rights)) => {
                        let line = alloc::format!(
                            "ipc        : received a {kind:?} capability with {rights:?}\n"
                        );
                        let _ = cap::console_write(SERVER_CONSOLE, &line);

                        cap_check(
                            "transferred Frame capability is usable by the server",
                            cap::frame_address(SERVER_RECEIVE).is_ok(),
                        );
                        cap_check(
                            "transferred capability arrived narrowed to r--",
                            rights == cap::Rights::READ,
                        );
                    }
                    None => cap_check("donation carried a capability", false),
                }
            }

            LABEL_COUNT => {
                let line = alloc::format!(
                    "ipc        : call from task {}: {:?}\n",
                    received.from,
                    text
                );
                let _ = cap::console_write(SERVER_CONSOLE, &line);

                let Some(slot) = received.reply else {
                    cap_check("call arrived with a reply capability", false);
                    continue;
                };
                cap_check(
                    "reply capability arrived as Reply with -w-",
                    cap::identify(slot) == Ok((cap::ObjectKind::Reply, cap::Rights::WRITE)),
                );
                cap_check(
                    "a reply capability cannot be handed on without GRANT",
                    cap::grant(received.from, slot, 9, cap::Rights::WRITE)
                        == Err(cap::CapError::InsufficientRights),
                );

                // Keep a second reference before spending the first. Copying
                // inside our own space needs no GRANT -- and buys nothing,
                // which is exactly what the check below demonstrates.
                let copied = cap::copy(slot, SERVER_REPLY_COPY, cap::Rights::WRITE).is_ok();

                cap_check(
                    "server answered the call",
                    ipc::reply(
                        slot,
                        ipc::Message::from_word(LABEL_RESULT, length as u64),
                        None,
                    )
                    .is_ok(),
                );
                cap_check(
                    "replying consumed the capability's slot",
                    cap::identify(slot) == Err(cap::CapError::Empty),
                );
                cap_check(
                    "a kept copy of a spent reply capability is stale",
                    copied
                        && ipc::reply(SERVER_REPLY_COPY, ipc::Message::EMPTY, None)
                            == Err(cap::CapError::Stale),
                );
                let _ = cap::delete(SERVER_REPLY_COPY);
            }

            other => {
                let line = alloc::format!("ipc        : unknown label {other}\n");
                let _ = cap::console_write(SERVER_CONSOLE, &line);
            }
        }
    }

    // One last receive, declared one-way only by passing no reply slot. A call
    // arriving here is declined and its caller told; this server is not woken
    // for it, and the plain send queued behind it is served as normal.
    match ipc::recv(SERVER_ENDPOINT, None, None) {
        Ok(received) => {
            let mut buffer = [0u8; ipc::TEXT_CAPACITY];
            let length = received.message.text_bytes(&mut buffer);
            let text = core::str::from_utf8(&buffer[..length]).unwrap_or("<non-utf8>");
            let line = alloc::format!("ipc        : one-way server took {text:?}\n");
            let _ = cap::console_write(SERVER_CONSOLE, &line);
            cap_check(
                "a one-way-only receive still serves plain sends",
                received.reply.is_none() && received.message.label == LABEL_PRINT,
            );
        }
        Err(error) => {
            println!("ipc        : one-way recv failed: {:?}", error);
            cap_check("a one-way-only receive still serves plain sends", false);
        }
    }
}

/// Holds one send-only endpoint capability and nothing else.
extern "C" fn ipc_client() {
    cap_check(
        "client holds no console capability at all",
        cap::console_write(1, "this must never appear\n") == Err(cap::CapError::Empty),
    );
    cap_check(
        "client cannot receive on a send-only endpoint",
        ipc::recv(CLIENT_ENDPOINT, None, None).is_err(),
    );
    cap_check(
        "client cannot reply without a reply capability",
        ipc::reply(1, ipc::Message::EMPTY, None) == Err(cap::CapError::Empty),
    );

    for text in ["hello from the client", "and a second message"] {
        let result = ipc::send(
            CLIENT_ENDPOINT,
            ipc::Message::from_text(LABEL_PRINT, text),
            None,
        );
        cap_check("client send rendezvoused with the server", result.is_ok());
    }

    // The same send-only capability, used to ask a question rather than make a
    // statement. Being answered needs no extra authority: the client is already
    // blocked, and the reply is the other half of a send it could already make.
    const QUESTION: &str = "how long is this?";
    match ipc::call(
        CLIENT_ENDPOINT,
        ipc::Message::from_text(LABEL_COUNT, QUESTION),
        None,
        None,
    ) {
        Ok(answer) => {
            cap_check(
                "client call returned the server's answer",
                answer.message.label == LABEL_RESULT
                    && answer.message.words[0] == QUESTION.len() as u64,
            );
        }
        Err(error) => {
            println!("ipc        : client call failed: {:?}", error);
            cap_check("client call returned the server's answer", false);
        }
    }

    // The server's next receive takes no calls. Whichever of us reaches the
    // endpoint first, the answer is the same: the call is refused rather than
    // parked forever, and the send behind it still gets through.
    cap_check(
        "calling a one-way-only server is refused, not hung",
        ipc::call(
            CLIENT_ENDPOINT,
            ipc::Message::from_text(LABEL_COUNT, "nobody can answer this"),
            None,
            None,
        )
        .err()
            == Some(cap::CapError::Refused),
    );
    cap_check(
        "a send behind a refused call is still delivered",
        ipc::send(
            CLIENT_ENDPOINT,
            ipc::Message::from_text(LABEL_PRINT, "one-way still works"),
            None,
        )
        .is_ok(),
    );
}

/// A program that runs in **ring 3**.
///
/// Naked assembly, and it has to be: this function's frames get mapped a second
/// time at a user address, and nothing else in the kernel does. A call to
/// another function or a `&str` in `.rodata` would be a reference to an address
/// ring 3 cannot reach, and the compiler has no way to be told that. Hand-written
/// assembly is the only way to be sure the code touches nothing but its own page
/// and its own stack.
///
/// It holds exactly one capability -- a send-only endpoint -- and so the only
/// way it can report anything at all is to say it through that. Which is the
/// whole argument: a task with an empty capability space is not restricted, it
/// is inert.
#[unsafe(naked)]
extern "C" fn user_program() {
    core::arch::naked_asm!(
        // Try to call through a slot holding nothing. Expect a refusal, and
        // keep it: this is the only evidence we can produce that being denied
        // is what actually happened.
        "mov rax, {call}",
        "mov rdi, {empty_slot}",
        "mov rsi, {label_count}",
        "xor rdx, rdx",
        "xor r10, r10",
        "xor r8, r8",
        "xor r9, r9",
        "mov r12, {no_slot}",
        "int {gate}",
        "mov rbx, rax",

        // Report that refusal through the capability we do hold.
        "mov rax, {send}",
        "mov rdi, {endpoint}",
        "mov rsi, {label_denied}",
        "mov rdx, rbx",
        "xor r10, r10",
        "xor r8, r8",
        "xor r9, r9",
        // No capability rides along with this one.
        "mov r12, {no_slot}",
        "int {gate}",

        // A real request, and one with an answer: how long is this word?
        "mov rax, {call}",
        "mov rdi, {endpoint}",
        "mov rsi, {label_count}",
        "movabs rdx, {ping}",
        "xor r10, r10",
        "xor r8, r8",
        "xor r9, r9",
        "mov r12, {no_slot}",
        "int {gate}",
        "mov rbx, rdx",

        // Echo the answer back, so the kernel can see we received it.
        "mov rax, {send}",
        "mov rdi, {endpoint}",
        "mov rsi, {label_echo}",
        "mov rdx, rbx",
        "xor r10, r10",
        "xor r8, r8",
        "xor r9, r9",
        "mov r12, {no_slot}",
        "int {gate}",

        // Narrow our own endpoint capability into a spare slot, asking for
        // every right. We hold -w-, so that is what we must get back.
        "mov rax, {copy}",
        "mov rdi, {endpoint}",
        "mov rsi, {copy_slot}",
        "mov rdx, {rights_all}",
        "int {gate}",
        "mov rbx, rdx",

        "mov rax, {send}",
        "mov rdi, {endpoint}",
        "mov rsi, {label_rights}",
        "mov rdx, rbx",
        "xor r10, r10",
        "xor r8, r8",
        "xor r9, r9",
        "mov r12, {no_slot}",
        "int {gate}",

        // Try to pass that copy on. It carries no GRANT, so this must fail --
        // and failing means it sends nothing, so the result has to be reported
        // by a second message that transfers nothing.
        "mov rax, {send}",
        "mov rdi, {endpoint}",
        "mov rsi, {label_give}",
        "xor rdx, rdx",
        "xor r10, r10",
        "xor r8, r8",
        "xor r9, r9",
        "mov r12, {copy_slot}",
        "mov r13, {rights_all}",
        "int {gate}",
        "mov rbx, rax",

        "mov rax, {send}",
        "mov rdi, {endpoint}",
        "mov rsi, {label_nogrant}",
        "mov rdx, rbx",
        "xor r10, r10",
        "xor r8, r8",
        "xor r9, r9",
        "mov r12, {no_slot}",
        "int {gate}",

        // Now hand over something we *were* given with GRANT, narrowed on the
        // way out to read-only.
        "mov rax, {send}",
        "mov rdi, {endpoint}",
        "mov rsi, {label_give}",
        "xor rdx, rdx",
        "xor r10, r10",
        "xor r8, r8",
        "xor r9, r9",
        "mov r12, {frame_slot}",
        "mov r13, {rights_read}",
        "int {gate}",

        // Done talking. Stay a live ring 3 task in the rotation rather than
        // returning -- there is no ring 3 runtime to return to.
        "2:",
        "mov rax, {yield_op}",
        "int {gate}",
        "jmp 2b",

        call = const syscall::SYS_CALL,
        send = const syscall::SYS_SEND,
        copy = const syscall::SYS_COPY,
        yield_op = const syscall::SYS_YIELD,
        no_slot = const syscall::NO_SLOT,
        gate = const vectors::SYSCALL,
        endpoint = const USER_TASK_ENDPOINT,
        empty_slot = const USER_TASK_EMPTY,
        frame_slot = const USER_TASK_FRAME,
        copy_slot = const USER_TASK_COPY,
        rights_all = const cap::Rights::ALL.bits(),
        rights_read = const cap::Rights::READ.bits(),
        label_count = const LABEL_COUNT,
        label_denied = const LABEL_USER_DENIED,
        label_echo = const LABEL_USER_ECHO,
        label_rights = const LABEL_USER_RIGHTS,
        label_nogrant = const LABEL_USER_NOGRANT,
        label_give = const LABEL_USER_GIVE,
        ping = const USER_PING,
    )
}

/// A **service** that runs in ring 3.
///
/// This is the shape every userspace driver has to take: receive, act, answer,
/// repeat. It holds a receive-only endpoint capability, so it cannot send on
/// the endpoint it serves and therefore cannot impersonate one of its own
/// clients -- and it still answers them, because a reply capability is separate
/// authority that the kernel hands over per call.
#[unsafe(naked)]
extern "C" fn user_service() {
    core::arch::naked_asm!(
        // No capability rides along with anything this task sends or answers.
        "mov r12, {no_slot}",
        "2:",
        // Receive. No slot for a transferred capability, but one for the
        // capability that lets us answer.
        "mov rax, {recv}",
        "mov rdi, {endpoint}",
        "mov rsi, {no_slot}",
        "mov rdx, {reply_slot}",
        "int {gate}",
        // Anything other than success means there is nobody to answer, so
        // going round again would spin. Park instead.
        "test rax, rax",
        "jnz 3f",

        // The work: add one. rdx holds word 0 of what arrived.
        "mov rbx, rdx",

        // Before answering, try to *send* on the endpoint we serve. We hold it
        // read-only, so this must be refused -- a server that could send on its
        // own endpoint could answer its clients' requests by impersonating one
        // of them. r14 rather than rcx or r11 to hold the result: those two are
        // the registers fast syscalls clobber, and r12 names a capability to
        // send.
        "mov rax, {send}",
        "mov rdi, {endpoint}",
        "xor rsi, rsi",
        "xor rdx, rdx",
        "xor r10, r10",
        "xor r8, r8",
        "xor r9, r9",
        "int {gate}",
        "mov r14, rax",

        // Answer, carrying both the result and the status of that attempt --
        // the only way a task with no console can report on itself.
        "mov rax, {reply}",
        "mov rdi, {reply_slot}",
        "mov rsi, {label_result}",
        "lea rdx, [rbx + 1]",
        "mov r10, r14",
        "xor r8, r8",
        "xor r9, r9",
        "int {gate}",
        "jmp 2b",

        "3:",
        "mov rax, {yield_op}",
        "int {gate}",
        "jmp 3b",

        recv = const syscall::SYS_RECV,
        reply = const syscall::SYS_REPLY,
        send = const syscall::SYS_SEND,
        yield_op = const syscall::SYS_YIELD,
        no_slot = const syscall::NO_SLOT,
        gate = const vectors::SYSCALL,
        endpoint = const SERVICE_TASK_ENDPOINT,
        reply_slot = const SERVICE_TASK_REPLY,
        label_result = const LABEL_RESULT,
    )
}

/// Hand the ring 3 service the receive half of its endpoint, and call it.
///
/// The kernel is the client here, which is the microkernel argument at its
/// sharpest: the privileged side asking an unprivileged task to do work, and
/// having no way to do it except by holding a capability to that task's
/// endpoint.
fn call_user_service() -> Option<usize> {
    let service = task::spawn_user("user-srv", user_service);
    if let Some(id) = service {
        cap_check(
            "grant the ring 3 service a receive-only endpoint capability",
            cap::grant(
                id,
                SERVICE_ENDPOINT,
                SERVICE_TASK_ENDPOINT,
                cap::Rights::READ,
            ) == Ok(cap::Rights::READ),
        );
    }
    start_all(&[service]);

    if service.is_none() {
        cap_check("spawned a ring 3 service", false);
        return None;
    }

    match ipc::call(
        SERVICE_ENDPOINT,
        ipc::Message::from_word(LABEL_INCREMENT, SERVICE_INPUT),
        None,
        None,
    ) {
        Ok(answer) => {
            println!(
                "service    : kernel asked ring 3 for {} + 1, got {}",
                SERVICE_INPUT, answer.message.words[0]
            );
            cap_check(
                "a ring 3 server answered a call from the kernel",
                answer.message.label == LABEL_RESULT
                    && answer.message.words[0] == SERVICE_INPUT + 1,
            );
            cap_check(
                "the ring 3 server cannot send on the endpoint it serves",
                answer.message.words[1] == cap::CapError::InsufficientRights.code(),
            );
        }
        Err(error) => {
            println!("service    : call into ring 3 failed: {:?}", error);
            cap_check("a ring 3 server answered a call from the kernel", false);
        }
    }

    service
}

/// Bootstrap's end of the driver's endpoint, and its capabilities to the test
/// device, one BAR of it, and its interrupt.
const PROBE_ENDPOINT: cap::CapPtr = 19;
const BOOT_EDU: cap::CapPtr = 20;
const BOOT_EDU_BAR: cap::CapPtr = 21;
const BOOT_EDU_IRQ: cap::CapPtr = 22;
/// A copy of the interrupt capability with nothing on it.
const BOOT_EDU_IRQ_NONE: cap::CapPtr = 23;
/// Bootstrap's end of the log: every right, to hand out send-only copies.
const LOG_ENDPOINT: cap::CapPtr = 24;

/// Reports the `edu` driver makes before it settles.
const PROBE_MESSAGES: usize = 4;

/// The log server's two capabilities.
const LOG_TASK_ENDPOINT: cap::CapPtr = 0;
const LOG_TASK_CONSOLE: cap::CapPtr = 1;

/// Most bytes of one line the log will hold for a program before printing
/// what it has. A program cannot make the kernel remember more than this.
const LOG_LINE_MAX: usize = 240;

/// Where ring 3 programs print.
///
/// A kernel task holding the receive half of one endpoint and a console
/// capability. A program that was handed the send half can put a line on the
/// console; a program that was not cannot, and nothing in the runtime changes
/// that. Lines arrive thirty-two bytes at a time, because that is what fits
/// in a message, and are printed whole under the name of the task that sent
/// them -- which the kernel knows, and the sender cannot fake.
extern "C" fn log_server() {
    use alloc::string::String;
    use alloc::vec::Vec;
    use corrode_abi::log;

    // One unfinished line per sender, and whether it has filled up.
    let mut partial: Vec<(usize, String, bool)> = Vec::new();

    loop {
        let Ok(received) = ipc::recv(LOG_TASK_ENDPOINT, None, None) else {
            return;
        };
        let mut buffer = [0u8; ipc::TEXT_CAPACITY];
        let length = received.message.text_bytes(&mut buffer);
        let text = core::str::from_utf8(&buffer[..length]).unwrap_or("?");

        let index = match partial.iter().position(|(from, _, _)| *from == received.from) {
            Some(index) => index,
            None => {
                partial.push((received.from, String::new(), false));
                partial.len() - 1
            }
        };
        // Only text: `log::END` and anything else are for other readers.
        if !matches!(received.message.label, log::TEXT | log::LINE) {
            continue;
        }
        let (_, line, full) = &mut partial[index];
        // A line too long keeps its beginning: the piece that overflows is
        // cut to the room left, and nothing after it is added, so the end
        // is never pieces glued on past a gap.
        if !*full {
            let mut room = (LOG_LINE_MAX - line.len()).min(text.len());
            while !text.is_char_boundary(room) {
                room -= 1;
            }
            line.push_str(&text[..room]);
            *full = room < text.len();
        }

        if received.message.label == log::LINE {
            let name = task::name_of(received.from).unwrap_or("?");
            let out = alloc::format!("{:<11}: {}\n", name, line);
            let _ = cap::console_write(LOG_TASK_CONSOLE, &out);
            partial.swap_remove(index);
        }
    }
}

/// Start the log server, and keep the endpoint to hand out.
fn start_log() {
    use cap::Rights;

    let minted = cap::mint(
        0,
        LOG_ENDPOINT,
        cap::Object::Endpoint(ipc::Endpoint::new()),
        Rights::ALL,
    )
    .is_ok();
    let server = task::spawn("log", log_server);
    let granted = server.is_some_and(|id| {
        cap::grant(id, LOG_ENDPOINT, LOG_TASK_ENDPOINT, Rights::READ).is_ok()
            && cap::grant(id, 0, LOG_TASK_CONSOLE, Rights::READ_WRITE).is_ok()
    });
    check(
        "program",
        "start a log server holding the console",
        minted && granted,
    );
    start_all(&[server]);
}

fn program_check(name: &str, ok: bool) {
    check("program", name, ok);
}

/// Bootstrap's capabilities for the PS/2 driver: its two ports, its
/// interrupt, and every right on the endpoint it reports to.
const PS2_DATA: cap::CapPtr = 56;
const PS2_COMMAND: cap::CapPtr = 57;
const PS2_IRQ: cap::CapPtr = 58;
const INPUT_ENDPOINT: cap::CapPtr = 59;
/// A read-only copy of the data port, to check what that forbids.
const PS2_DATA_READ: cap::CapPtr = 60;

/// The controller's ports, and the ISA interrupts of its two devices.
const PS2_DATA_PORT: u16 = 0x60;
const PS2_COMMAND_PORT: u16 = 0x64;
const PS2_KEYBOARD_IRQ: u8 = 1;
const PS2_MOUSE_IRQ: u8 = 12;

fn input_check(name: &str, ok: bool) {
    check("input", name, ok);
}

/// Start the keyboard and mouse driver, and the task that passes what it
/// says on to the painter.
///
/// The driver gets each of the controller's two ports as a range of one,
/// so the three ports between them -- one of which gates the speaker and
/// reports memory errors -- are out of its reach.
fn start_input() {
    use cap::{CapError, Object, Rights};
    use corrode_abi::ps2;

    let Some(driver) = spawn_program("ps2") else {
        input_check("load the keyboard and mouse driver", false);
        return;
    };
    let line = task::cpu_of(driver)
        .and_then(|cpu| irq::create_isa(&[PS2_KEYBOARD_IRQ, PS2_MOUSE_IRQ], cpu));
    input_check(
        "route the keyboard and the mouse to one line",
        line.is_some(),
    );
    let Some(line) = line else { return };

    let ports = |base| Object::IoPorts { base, count: 1 };
    let minted = cap::mint(0, PS2_DATA, ports(PS2_DATA_PORT), Rights::ALL).is_ok()
        && cap::mint(0, PS2_COMMAND, ports(PS2_COMMAND_PORT), Rights::ALL).is_ok()
        && cap::mint(0, PS2_IRQ, Object::Interrupt(line), Rights::ALL).is_ok()
        && cap::mint(
            0,
            INPUT_ENDPOINT,
            Object::Endpoint(ipc::Endpoint::new()),
            Rights::ALL,
        )
        .is_ok();
    input_check("mint two ports, an interrupt and an endpoint", minted);

    // The rules, from this side. Only reads and refused writes: a write
    // that went through would reach the controller.
    input_check(
        "a port range reaches only the ports in it",
        ports::read(PS2_DATA, 1, 1) == Err(CapError::Invalid)
            && ports::read(PS2_DATA, 0, 2) == Err(CapError::Invalid)
            && ports::read(PS2_DATA, u64::MAX, 1) == Err(CapError::Invalid)
            && ports::read(PS2_DATA, 0, 3) == Err(CapError::Invalid),
    );
    input_check(
        "a read-only port range cannot write",
        cap::copy(PS2_DATA, PS2_DATA_READ, Rights::READ) == Ok(Rights::READ)
            && ports::write(PS2_DATA_READ, 0, 1, 0xff) == Err(CapError::InsufficientRights),
    );
    input_check(
        "an endpoint is not a port",
        ports::read(INPUT_ENDPOINT, 0, 1) == Err(CapError::WrongType),
    );

    let receiver = task::spawn("input", input::receiver);
    let granted = receiver.is_some_and(|id| {
        cap::grant(id, INPUT_ENDPOINT, input::TASK_ENDPOINT, Rights::READ).is_ok()
    }) && cap::grant(driver, PS2_DATA, ps2::DATA, Rights::READ_WRITE).is_ok()
        && cap::grant(driver, PS2_COMMAND, ps2::COMMAND, Rights::READ_WRITE).is_ok()
        && cap::grant(driver, PS2_IRQ, ps2::IRQ, Rights::READ).is_ok()
        && cap::grant(driver, INPUT_ENDPOINT, ps2::EVENTS, Rights::WRITE).is_ok()
        && cap::grant(driver, LOG_ENDPOINT, ps2::LOG, Rights::WRITE).is_ok();
    input_check(
        "grant the driver two ports, a line and an endpoint",
        granted && cap::slots_used(driver) == Some(5),
    );
    start_all(&[receiver, Some(driver)]);
    // USB keyboards and pointers, if there is a controller, into the same
    // endpoint.
    usb::start(INPUT_ENDPOINT);
}

/// Bootstrap's ends of the window server's and the launcher's endpoints,
/// with every right, to hand out send-only copies.
const WINDOWS_ENDPOINT: cap::CapPtr = 64;
const LAUNCHER_ENDPOINT: cap::CapPtr = 65;
/// The desktop shell's: the window server's calls that act beyond the
/// caller's own windows, for the few programs that are the desktop.
/// Clear of the pool slots just below it (66-69).
const SHELL_ENDPOINT: cap::CapPtr = 80;
/// The runner's: the window server's calls that run a Windows program from
/// the files (`window::RUN`), for the programs given the files.
const RUNNER_ENDPOINT: cap::CapPtr = 81;
/// The grants service's: what the terminal asks it for a capability by.
const GRANTS_ENDPOINT: cap::CapPtr = 79;
/// The sealers: Settings' and the lock screen's, each with a key of its own
/// in the secure core. 70 and up, clear of the pool's (66-69) and of the
/// disk's (82-91, in `store`).
const SETTINGS_SEALER: cap::CapPtr = 70;
const LOCK_SEALER: cap::CapPtr = 71;
/// Where bootstrap is given each window's surface -- at this slot plus the
/// surface's number -- so the renderer can be shown it.
const WINDOW_SURFACES: cap::CapPtr = 96;

/// A service's capabilities: the receive half of its endpoint, where the
/// answer to a call lands, and a slot for what it is about to hand over.
const SERVICE_ENDPOINT_SLOT: cap::CapPtr = 0;
const SERVICE_REPLY_SLOT: cap::CapPtr = 1;
const SERVICE_SPARE_SLOT: cap::CapPtr = 2;
/// The window server's: the log, send-only, to hand the views of the
/// programs the terminal runs; and where a run's view endpoint and page are
/// while they are handed out.
const SERVICE_LOG_SLOT: cap::CapPtr = 5;
const SERVICE_VIEW_SLOT: cap::CapPtr = 6;
const SERVICE_PAGE_SLOT: cap::CapPtr = 7;
/// The runner's, as well: the window server, send-only, to hand a Windows
/// program that uses GUI or 3D windows.
const SERVICE_WINDOWS_SLOT: cap::CapPtr = 8;
/// The launcher also holds what it gives the programs it starts.
const LAUNCHER_WINDOWS_SLOT: cap::CapPtr = 3;
const LAUNCHER_LOG_SLOT: cap::CapPtr = 4;
/// The files from `root/`, for the terminal, if the boot medium has them.
const LAUNCHER_FILES_SLOT: cap::CapPtr = 5;
/// A send endpoint to itself, for Control Center to ask for Settings by.
const LAUNCHER_SELF_SLOT: cap::CapPtr = 6;
/// The shell's endpoint, to hand Settings, Control Center and the menu.
const LAUNCHER_SHELL_SLOT: cap::CapPtr = 7;
/// The sealers, to hand Settings and the lock screen, one each.
const LAUNCHER_SETTINGS_SEALER: cap::CapPtr = 8;
const LAUNCHER_LOCK_SEALER: cap::CapPtr = 9;
/// The runner's endpoint, handed with the files.
const LAUNCHER_RUNNER_SLOT: cap::CapPtr = 10;
/// The grants endpoint, handed to the terminal alone.
const LAUNCHER_GRANTS_SLOT: cap::CapPtr = 11;

fn desktop_check(name: &str, ok: bool) {
    check("desktop", name, ok);
}

/// The window server: open a window for whoever calls, and answer with the
/// one capability to it.
///
/// The window's surface goes to bootstrap as well, where the painter can
/// show it to the renderer. Placing the window, and everything after, is the
/// painter's: this task only makes them.
extern "C" fn window_server() {
    serve(Serves::Windows);
}

/// The desktop shell: the same calls, and those that reach past the
/// caller's windows, for whoever holds its endpoint.
extern "C" fn shell_server() {
    serve(Serves::Shell);
}

/// The runner: the same calls, and `window::RUN`, for whoever holds its
/// endpoint -- the programs given the files to read.
extern "C" fn runner_server() {
    serve(Serves::Runner);
}

/// Which endpoint a window server task answers on, and so which calls it
/// takes beyond the ones every window does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Serves {
    Windows,
    /// `window::SHELL_ONLY`.
    Shell,
    /// `window::RUN_TEXT` and `RUN`.
    Runner,
}

/// Answer window calls on the endpoint in this task's service slot. Only
/// the shell's takes `window::SHELL_ONLY`; the window server's answers
/// those with `window::DENIED`, so holding a window is not holding the
/// desktop.
fn serve(serves: Serves) {
    let (shell, runner) = (serves == Serves::Shell, serves == Serves::Runner);
    use corrode_abi::window;

    // `window::RUN_TEXT` so far: whose, and what.
    let mut run_text: Option<(usize, alloc::string::String)> = None;
    // Set once a `WIN_MISSING` has read the text: the next `RUN_TEXT` starts
    // new text rather than adding to a path that was only asked about.
    let mut run_text_read = false;
    loop {
        let Ok(received) = ipc::recv(SERVICE_ENDPOINT_SLOT, None, Some(SERVICE_REPLY_SLOT)) else {
            return;
        };
        let words = received.message.words;
        if !shell && window::SHELL_ONLY.contains(&received.message.label) {
            println!(
                "desktop    : refused call {} from task {}: it holds no shell capability",
                received.message.label, received.from
            );
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: window::DENIED,
                    words: [0; 4],
                },
                None,
            );
            continue;
        }
        // A new look for the desktop: kept, and picked up by the painter on
        // its next frame.
        // A notification, filed under the sender's window title.
        if received.message.label == window::GROW {
            if received.message.label == window::DESTROY {
            let done = windows::close(received.from, words[0] as usize);
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: window::DESTROY,
                    words: [done as u64, 0, 0, 0],
                },
                None,
            );
            continue;
        }
        let size = |word: u64| word.min(u32::MAX as u64) as u32;
            let queued = windows::grow(received.from, size(words[0]), size(words[1]));
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: window::GROW,
                    words: [queued as u64, 0, 0, 0],
                },
                None,
            );
            continue;
        }
        if received.message.label == window::UNLOCK {
            // Only the lock screen may try: anyone else could guess, or use
            // up the tries and keep the person out.
            let from_lock = task::name_of(received.from) == Some("lock");
            let answer = if !from_lock {
                println!("desktop    : task {} is not the lock screen; no passcode tries", received.from);
                [0, 0, 0, 0]
            } else if words == [0; 4] {
                [!look::has_passcode() as u64, 0, 0, 0]
            } else {
                let was_sealed = vault::locked();
                match look::try_passcode(passcode_of(words), time::now_ns()) {
                    Ok(right) => {
                        if !right {
                            println!("desktop    : a wrong passcode from task {}", received.from);
                        } else if was_sealed {
                            give_files();
                        }
                        [right as u64, 0, 0, 0]
                    }
                    Err(wait) => [0, wait, 0, 0],
                }
            };
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: window::UNLOCK,
                    words: answer,
                },
                None,
            );
            continue;
        }
        if matches!(received.message.label, window::PASSCODE_CHECK | window::PASSCODE_SET) {
            let label = received.message.label;
            let answer = change_passcode(received.from, label, words);
            let _ = ipc::reply(SERVICE_REPLY_SLOT, ipc::Message { label, words: answer }, None);
            continue;
        }
        if received.message.label == window::RUN_TEXT {
            // Collected for the `RUN` after it, on the runner's endpoint
            // alone: anywhere else nothing is kept, so no other program can
            // spoil a run between its text and its `RUN`.
            if core::mem::take(&mut run_text_read) {
                run_text = None;
            }
            if runner && run_text.as_ref().is_none_or(|(from, _)| *from != received.from) {
                run_text = Some((received.from, alloc::string::String::new()));
            }
            let raw = passcode_of(words);
            let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
            let taken = match (&mut run_text, core::str::from_utf8(&raw[..end])) {
                (Some((_, text)), Ok(part)) if runner && text.len() + part.len() <= window::RUN_TEXT_MOST => {
                    text.push_str(part);
                    1
                }
                _ => 0,
            };
            let answer = ipc::Message { label: window::RUN_TEXT, words: [taken, 0, 0, 0] };
            let _ = ipc::reply(SERVICE_REPLY_SLOT, answer, None);
            continue;
        }
        if matches!(received.message.label, window::WIN_EXPORTS | window::WIN_MISSING) {
            let label = received.message.label;
            let (which, part) = ((words[0] >> 1) as usize, words[0] & 1);
            if label == window::WIN_MISSING {
                run_text_read = true;
            }
            let staged = run_text.as_ref().filter(|(from, _)| *from == received.from).map(|(_, text)| text.as_str());
            let answer = if !runner {
                [u64::MAX, 5, 0, 0]
            } else {
                verdigris::listed(label == window::WIN_MISSING, staged.unwrap_or(""), which, part)
            };
            let _ = ipc::reply(SERVICE_REPLY_SLOT, ipc::Message { label, words: answer }, None);
            continue;
        }
        if received.message.label == window::RUN && !runner {
            println!(
                "desktop    : refused to run a program for task {}: it holds no runner capability",
                received.from
            );
            let answer = ipc::Message { label: window::RUN, words: [0, 5, 0, 0] };
            let _ = ipc::reply(SERVICE_REPLY_SLOT, answer, None);
            continue;
        }
        if received.message.label == window::RUN {
            run_text_read = false;
            let text = run_text.take().filter(|(from, _)| *from == received.from).map(|(_, text)| text);
            let (answer, transfer) = verdigris::run_windows(received.from, text.as_deref().unwrap_or(""));
            let _ = ipc::reply(SERVICE_REPLY_SLOT, ipc::Message { label: window::RUN, words: answer }, transfer);
            // The window server's endpoint stays: it is the runner's own, to
            // hand on again.
            for slot in [SERVICE_SPARE_SLOT, SERVICE_VIEW_SLOT, SERVICE_PAGE_SLOT] {
                let _ = cap::delete(slot);
            }
            continue;
        }
        if received.message.label == window::NOTIFY {
            // Under the caller's window's title, which `windows::open` has
            // already kept from being another app's; a caller with no window
            // is named by its program, never as the desktop itself.
            let from = windows::title_of_owner(received.from).unwrap_or_else(|| {
                alloc::string::String::from(task::name_of(received.from).unwrap_or("A program"))
            });
            notify::post(from, notify::unpack(words));
            // Control Center, if it is open, shows the list: now, not at
            // its next look.
            windows::tell_titled(b"Control", window::NOTIFIED);
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: window::NOTIFY,
                    words: [0; 4],
                },
                None,
            );
            continue;
        }
        // The desktop menu's list of every window, and picking one.
        if received.message.label == window::WINDOWS || received.message.label == window::RAISE_WINDOW {
            let answer = if received.message.label == window::WINDOWS {
                match (context::listed(words[0] as usize), words[1]) {
                    ((count, Some(listed)), 0) => [
                        count as u64,
                        listed.window as u64,
                        (listed.front as u64 * window::LISTED_FRONT)
                            | (listed.minimized as u64 * window::LISTED_MINIMIZED)
                            | (listed.color as u64) << 8,
                        0,
                    ],
                    ((_, Some(listed)), _) => {
                        let mut text = [0u8; 32];
                        for (slot, byte) in text.iter_mut().zip(windows::caption(listed.window).bytes()) {
                            *slot = byte;
                        }
                        let word = |at: usize| u64::from_le_bytes(text[at..at + 8].try_into().unwrap_or([0; 8]));
                        [word(0), word(8), word(16), word(24)]
                    }
                    ((count, None), _) => [count as u64, 0, 0, 0],
                }
            } else {
                let window = words[0] as usize;
                let raised = context::is_listed(window) && windows::raise(window);
                if raised {
                    println!("desktop    : the menu brought window {window} forward");
                }
                [raised as u64, 0, 0, 0]
            };
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: received.message.label,
                    words: answer,
                },
                None,
            );
            continue;
        }
        // A dock icon's menu, listing its app's windows or picking one.
        if received.message.label == window::LIST || received.message.label == window::RAISE {
            let answer = if received.message.label == window::LIST {
                let (count, subtitle) = windows::list_titled(words[0], words[1] as usize);
                [count as u64, subtitle[0], subtitle[1], subtitle[2]]
            } else {
                [windows::raise_titled(words[0], words[1] as usize) as u64, 0, 0, 0]
            };
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: received.message.label,
                    words: answer,
                },
                None,
            );
            continue;
        }
        // A program naming what its windows show, after their title.
        // /tmp, from any program with a window.
        if matches!(received.message.label, window::TMP_GET | window::TMP_PUT | window::TMP_COMMIT) {
            let answer = match received.message.label {
                window::TMP_GET => {
                    let (version, len, part) = tmpfs::get(words[0] as usize);
                    let word = |at: usize| u64::from_le_bytes(part[at..at + 8].try_into().unwrap_or([0; 8]));
                    [(version as u64) << 32 | len as u64, word(0), word(8), word(16)]
                }
                window::TMP_PUT => {
                    let offset = (words[0] & 0xffff_ffff) as usize;
                    let len = ((words[0] >> 32) as usize).min(24);
                    let mut bytes = [0u8; 24];
                    for (chunk, word) in bytes.chunks_mut(8).zip(&words[1..]) {
                        chunk.copy_from_slice(&word.to_le_bytes());
                    }
                    [tmpfs::put(received.from, offset, &bytes[..len]) as u64, 0, 0, 0]
                }
                _ => {
                    let (ok, version) = tmpfs::commit(received.from, words[0] as u32, words[1] as usize);
                    if ok {
                        println!("tmp        : task {} wrote /tmp, {} bytes, version {version}", received.from, words[1]);
                    }
                    [ok as u64, version as u64, 0, 0]
                }
            };
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: received.message.label,
                    words: answer,
                },
                None,
            );
            continue;
        }
        // The clipboard, from any program with a window.
        if received.message.label == window::CLIP_PUT || received.message.label == window::CLIP_GET {
            let answer = if received.message.label == window::CLIP_PUT {
                let offset = (words[0] & 0xffff_ffff) as usize;
                let len = ((words[0] >> 32) as usize).min(24);
                let mut bytes = [0u8; 24];
                for (chunk, word) in bytes.chunks_mut(8).zip(&words[1..]) {
                    chunk.copy_from_slice(&word.to_le_bytes());
                }
                let (taken, total) = clipboard::put(received.from, offset, &bytes[..len]);
                if taken && len < 24 {
                    // The last part: say how much, never what.
                    println!("clipboard  : holds {total} bytes from task {}", received.from);
                }
                [taken as u64, total as u64, 0, 0]
            } else {
                let (total, part) = clipboard::get(words[0] as usize);
                if words[0] == 0 {
                    println!("clipboard  : task {} took {total} bytes", received.from);
                }
                let word = |at: usize| u64::from_le_bytes(part[at..at + 8].try_into().unwrap_or([0; 8]));
                [total as u64, word(0), word(8), word(16)]
            };
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: received.message.label,
                    words: answer,
                },
                None,
            );
            continue;
        }
        if received.message.label == window::SUBTITLE {
            let count = windows::set_subtitle(received.from, [words[0], words[1], words[2]]);
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: window::SUBTITLE,
                    words: [count as u64, 0, 0, 0],
                },
                None,
            );
            continue;
        }
        // The menu program asking what it was opened for.
        if received.message.label == window::CONTEXT || received.message.label == window::QUIT {
            let answer = if received.message.label == window::CONTEXT {
                context::get()
            } else {
                let asked = windows::close_titled(words[0]);
                println!("desktop    : quit asked {} window(s) to close", asked);
                [asked as u64, 0, 0, 0]
            };
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: received.message.label,
                    words: answer,
                },
                None,
            );
            continue;
        }
        // Control Center asking what has been said lately.
        if received.message.label == window::HISTORY {
            if words[1] == 2 {
                notify::clear();
                println!("notify     : recent notifications cleared");
            }
            let (count, entry) = notify::recent(words[0] as usize);
            let answer = match (entry, words[1]) {
                (Some((from, _, age)), 0) => [count as u64, notify::pack(&from)[0], age, 0],
                (Some((_, text, _)), _) => notify::pack(&text),
                (None, _) => [count as u64, 0, 0, 0],
            };
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: window::HISTORY,
                    words: answer,
                },
                None,
            );
            continue;
        }
        if received.message.label == window::SET_THEME {
            look::set(corrode_theme::Theme::from_words(words));
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: window::SET_THEME,
                    words: [0; 4],
                },
                None,
            );
            continue;
        }
        if received.message.label == window::DESTROY {
            let done = windows::close(received.from, words[0] as usize);
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: window::DESTROY,
                    words: [done as u64, 0, 0, 0],
                },
                None,
            );
            continue;
        }
        let size = |word: u64| word.min(u32::MAX as u64) as u32;
        let opened = (received.message.label == window::OPEN)
            .then(|| {
                windows::open(
                    size(words[0]),
                    size(words[1]),
                    words[2],
                    words[3],
                    received.from,
                )
            })
            .flatten();

        let Some(index) = opened else {
            let _ = ipc::reply(
                SERVICE_REPLY_SLOT,
                ipc::Message {
                    label: window::OPENED,
                    words: [0; 4],
                },
                None,
            );
            continue;
        };
        let Some((surface, width, height, _)) = windows::shape(index) else {
            continue;
        };
        let screen = windows::screen();
        let shown = cap::issue_to(
            0,
            WINDOW_SURFACES + surface,
            cap::Object::Surface(surface),
            cap::Rights::ALL,
        )
        .is_ok();
        // Only now, with the painter's capability in place, is the window
        // the painter's to show.
        windows::announce(index);
        let issued = shown
            && cap::issue(
                SERVICE_SPARE_SLOT,
                cap::Object::Window(index),
                cap::Rights::ALL,
            )
            .is_ok();
        let answer = ipc::Message {
            label: window::OPENED,
            words: [
                width as u64,
                height as u64,
                index as u64,
                ((screen.0 as u64) << 32) | screen.1 as u64,
            ],
        };
        // Handed over without GRANT: a window is its program's to draw in,
        // not to give away.
        let transfer = issued.then_some((SERVICE_SPARE_SLOT, cap::Rights::READ_WRITE));
        let _ = ipc::reply(SERVICE_REPLY_SLOT, answer, transfer);
        let _ = cap::delete(SERVICE_SPARE_SLOT);
    }
}

/// The launcher: start one of the programs the system was booted with, on
/// request. Only the panel holds an endpoint to it.
extern "C" fn launcher() {
    use corrode_abi::launcher;

    loop {
        let Ok(received) = ipc::recv(SERVICE_ENDPOINT_SLOT, None, Some(SERVICE_REPLY_SLOT)) else {
            return;
        };
        let words = received.message.words;
        let status = match (received.message.label, words[0]) {
            (
                launcher::LAUNCH,
                program @ (launcher::TERMINAL
                | launcher::SETTINGS
                | launcher::ABOUT
                | launcher::FILES
                | launcher::CONTROL
                | launcher::LOCK
                | launcher::MENU),
            ) => {
                let name = match program {
                    launcher::TERMINAL => "terminal",
                    launcher::SETTINGS => "settings",
                    launcher::FILES => "files",
                    launcher::CONTROL => "control",
                    launcher::LOCK => "lock",
                    launcher::MENU => "menu",
                    _ => "about",
                };
                // Control Center may ask for Settings, and so holds the
                // launcher too -- able to send, not to give it on.
                let launcher = matches!(program, launcher::CONTROL | launcher::MENU)
                    .then_some(LAUNCHER_SELF_SLOT);
                // The programs that are the desktop: they change the look,
                // read notifications and act on other apps' windows.
                let shell = matches!(program, launcher::SETTINGS | launcher::CONTROL | launcher::MENU)
                    .then_some(LAUNCHER_SHELL_SLOT);
                // One lock screen is enough.
                if program == launcher::LOCK && crate::windows::locked() {
                    let _ = ipc::reply(
                        SERVICE_REPLY_SLOT,
                        ipc::Message {
                            label: launcher::LAUNCHED,
                            words: [0, 0, 0, 0],
                        },
                        None,
                    );
                    continue;
                }
                // Only the terminal and Files read files.
                let files = (matches!(program, launcher::TERMINAL | launcher::FILES)
                    && cap::identify(LAUNCHER_FILES_SLOT).is_ok())
                .then_some(LAUNCHER_FILES_SLOT);
                // Sealing: Settings and the lock screen, each its own.
                let sealer = match program {
                    launcher::SETTINGS => Some(LAUNCHER_SETTINGS_SEALER),
                    launcher::LOCK => Some(LAUNCHER_LOCK_SEALER),
                    _ => None,
                };
                // Only the terminal may ask for more than it starts with.
                let grants = (program == launcher::TERMINAL).then_some(LAUNCHER_GRANTS_SLOT);
                match start_app(name, LAUNCHER_WINDOWS_SLOT, LAUNCHER_LOG_SLOT, launcher, files, shell, sealer, grants) {
                    Ok(_) => 0,
                    Err(error) => error.code(),
                }
            }
            _ => cap::CapError::Invalid.code(),
        };
        let _ = ipc::reply(
            SERVICE_REPLY_SLOT,
            ipc::Message {
                label: launcher::LAUNCHED,
                words: [status, 0, 0, 0],
            },
            None,
        );
    }
}

/// Start the program called `name` as a desktop program: an endpoint to the
/// window server, a pool of memory of its own, the log -- and, for the
/// panel, the launcher, and for the terminal, the files. The capabilities are derived from the caller's
/// slots, so whoever starts a program can give it only what it holds.
fn start_app(
    name: &'static str,
    windows_slot: cap::CapPtr,
    log_slot: cap::CapPtr,
    launcher_slot: Option<cap::CapPtr>,
    files_slot: Option<cap::CapPtr>,
    shell_slot: Option<cap::CapPtr>,
    sealer_slot: Option<cap::CapPtr>,
    grants_slot: Option<cap::CapPtr>,
) -> Result<usize, cap::CapError> {
    use cap::{CapError, Object, Rights};
    use corrode_abi::app;

    let id = spawn_program(name).ok_or(CapError::NoSpace)?;
    cap::grant(id, windows_slot, app::WINDOWS, Rights::WRITE)?;
    cap::grant(id, log_slot, app::LOG, Rights::WRITE)?;
    if let Some(slot) = launcher_slot {
        cap::grant(id, slot, app::LAUNCHER, Rights::WRITE)?;
    }
    // Running a program from the files goes with the files: only the
    // launcher hands them out, and holds the runner's endpoint to give with.
    if let Some(slot) = files_slot {
        cap::grant(id, slot, app::FILES, Rights::READ)?;
        cap::grant(id, LAUNCHER_RUNNER_SLOT, app::RUNNER, Rights::WRITE)?;
    }
    if let Some(slot) = shell_slot {
        cap::grant(id, slot, app::SHELL, Rights::WRITE)?;
    }
    // To seal and open, not to pass on.
    if let Some(slot) = sealer_slot {
        cap::grant(id, slot, app::SEAL, Rights::READ_WRITE)?;
    }
    // To ask, not to pass on: only the terminal gets to ask for more.
    if let Some(slot) = grants_slot {
        cap::grant(id, slot, app::GRANTS, Rights::WRITE)?;
    }
    cap::issue_to(
        id,
        app::POOL,
        Object::Pool(core::sync::atomic::AtomicU64::new(app::POOL_PAGES)),
        Rights::READ_WRITE,
    )?;
    task::start(id);
    Ok(id)
}

/// The desktop's services, and the panel.
fn start_desktop() {
    use cap::{CapError, Object, Rights};

    let minted = cap::mint(
        0,
        WINDOWS_ENDPOINT,
        Object::Endpoint(ipc::Endpoint::new()),
        Rights::ALL,
    )
    .is_ok()
        && cap::mint(
            0,
            LAUNCHER_ENDPOINT,
            Object::Endpoint(ipc::Endpoint::new()),
            Rights::ALL,
        )
        .is_ok()
        && cap::mint(
            0,
            SHELL_ENDPOINT,
            Object::Endpoint(ipc::Endpoint::new()),
            Rights::ALL,
        )
        .is_ok()
        && cap::mint(
            0,
            RUNNER_ENDPOINT,
            Object::Endpoint(ipc::Endpoint::new()),
            Rights::ALL,
        )
        .is_ok()
        && cap::mint(
            0,
            GRANTS_ENDPOINT,
            Object::Endpoint(ipc::Endpoint::new()),
            Rights::ALL,
        )
        .is_ok();
    desktop_check("mint the window server's and launcher's endpoints", minted);
    let sealers = cap::mint(0, SETTINGS_SEALER, Object::Sealer(seal::SETTINGS), Rights::ALL).is_ok()
        && cap::mint(0, LOCK_SEALER, Object::Sealer(seal::LOCK), Rights::ALL).is_ok();
    desktop_check("mint a sealer for Settings and one for the lock screen", sealers);
    seal_checks();

    // The pool's rules, from this side, on a pool of four pages.
    let pool_rules = cap::issue(
        BOOT_POOL,
        Object::Pool(core::sync::atomic::AtomicU64::new(4)),
        Rights::ALL,
    )
    .is_ok()
        && memory::allocate(BOOT_POOL, 8, BOOT_POOL_MEMORY) == Err(CapError::NoSpace)
        && memory::allocate(BOOT_POOL, 0, BOOT_POOL_MEMORY) == Err(CapError::Invalid)
        && memory::allocate(BOOT_POOL, 3, BOOT_POOL_MEMORY) == Ok(3 * 4096)
        && memory::allocate(BOOT_POOL, 1, BOOT_POOL_MEMORY) == Err(CapError::Occupied)
        && memory::allocate(BOOT_POOL, 2, BOOT_POOL_SPARE) == Err(CapError::NoSpace)
        && memory::allocate(BOOT_POOL, 1, BOOT_POOL_SPARE) == Ok(4096)
        && memory::allocate(WINDOWS_ENDPOINT, 1, BOOT_POOL_SPARE + 1) == Err(CapError::WrongType);
    desktop_check("a pool gives what it has and no more", pool_rules);
    // Titles say which app a window is, so the desktop's own are its own.
    let word = |text: &[u8]| {
        let mut bytes = [0u8; 8];
        bytes[..text.len()].copy_from_slice(text);
        u64::from_le_bytes(bytes)
    };
    desktop_check(
        "an app's own title is its own",
        windows::allowed_title(word(b"Settings"), "settings") == *b"Settings"
            && windows::allowed_title(word(b"Notes"), "fault") == *b"Notes\0\0\0",
    );
    desktop_check(
        "but no app may take another's, or the desktop's",
        windows::allowed_title(word(b"Settings"), "terminal") == *b"terminal"
            && windows::allowed_title(word(b"Files"), "fault") == *b"fault\0\0\0"
            && windows::allowed_title(word(b"CorrodeO"), "settings") == *b"settings",
    );

    let server = task::spawn("windows", window_server);
    let shell = task::spawn("shell", shell_server);
    let runner = task::spawn("runner", runner_server);
    let launcher_task = task::spawn("launcher", launcher);
    let grants_task = task::spawn("grants", grants::service);
    let granted = server.is_some_and(|id| {
        cap::grant(id, WINDOWS_ENDPOINT, SERVICE_ENDPOINT_SLOT, Rights::READ).is_ok()
    }) && shell.is_some_and(|id| {
        cap::grant(id, SHELL_ENDPOINT, SERVICE_ENDPOINT_SLOT, Rights::READ).is_ok()
    }) && runner.is_some_and(|id| {
        cap::grant(id, RUNNER_ENDPOINT, SERVICE_ENDPOINT_SLOT, Rights::READ).is_ok()
            // For the views of the programs it runs (`window::RUN`).
            && cap::grant(id, LOG_ENDPOINT, SERVICE_LOG_SLOT, Rights::WRITE_GRANT).is_ok()
            && cap::grant(id, WINDOWS_ENDPOINT, SERVICE_WINDOWS_SLOT, Rights::WRITE_GRANT).is_ok()
    }) && launcher_task.is_some_and(|id| {
        cap::grant(id, LAUNCHER_ENDPOINT, SERVICE_ENDPOINT_SLOT, Rights::READ).is_ok()
            && cap::grant(id, WINDOWS_ENDPOINT, LAUNCHER_WINDOWS_SLOT, Rights::ALL).is_ok()
            && cap::grant(id, LOG_ENDPOINT, LAUNCHER_LOG_SLOT, Rights::ALL).is_ok()
            && cap::grant(id, LAUNCHER_ENDPOINT, LAUNCHER_SELF_SLOT, Rights::ALL).is_ok()
            && cap::grant(id, SHELL_ENDPOINT, LAUNCHER_SHELL_SLOT, Rights::ALL).is_ok()
            && cap::grant(id, RUNNER_ENDPOINT, LAUNCHER_RUNNER_SLOT, Rights::ALL).is_ok()
            && cap::grant(id, SETTINGS_SEALER, LAUNCHER_SETTINGS_SEALER, Rights::ALL).is_ok()
            && cap::grant(id, LOCK_SEALER, LAUNCHER_LOCK_SEALER, Rights::ALL).is_ok()
            && cap::grant(id, GRANTS_ENDPOINT, LAUNCHER_GRANTS_SLOT, Rights::ALL).is_ok()
    }) && grants_task.is_some_and(|id| {
        cap::grant(id, GRANTS_ENDPOINT, 0, Rights::READ).is_ok()
    });
    desktop_check("start the window server and the launcher", granted);

    // The terminal's files come later, from `give_files`: whether they are
    // the boot medium's or a vault's is known once the disk has been read.
    if let Some(id) = launcher_task {
        LAUNCHER_TASK.store(id, Ordering::Release);
    }
    if let Some(id) = server {
        WINDOW_SERVER.store(id, Ordering::Release);
    }
    if let Some(id) = grants_task {
        grants::set_task(id);
    }
    start_all(&[server, shell, runner, launcher_task, grants_task]);
    // A network card, if QEMU was given one: after the grants service, which
    // is handed the way to it.
    net::start(grants_task);
    grants::checks(GRANTS_ENDPOINT);
    // A network card, if QEMU was given one: after the grants service, which
    // is handed the way to it.
    net::start(grants_task);
}

/// A passcode as `window::UNLOCK` and the change calls carry it.
fn passcode_of(words: [u64; 4]) -> corrode_theme::passcode::Code {
    let mut code = [0u8; corrode_theme::passcode::MOST];
    for (bytes, word) in code.as_chunks_mut::<8>().0.iter_mut().zip(words) {
        *bytes = word.to_le_bytes();
    }
    code
}

/// Which task proved the passcode for a change, and until when.
static PROVEN: SpinLock<Option<(usize, u64)>> = SpinLock::new(None);
const PROOF_NS: u64 = 60_000_000_000;

/// `window::PASSCODE_CHECK` and `PASSCODE_SET`: Settings changes the
/// vault's passcode, proving the old one first. Only Settings may: anyone
/// else could guess, or use up the lock screen's tries.
fn change_passcode(from: usize, label: u64, words: [u64; 4]) -> [u64; 4] {
    use corrode_abi::window;
    if task::name_of(from) != Some("settings") {
        println!("desktop    : task {from} is not Settings; the passcode is not its to change");
        return [0; 4];
    }
    if !vault::present() {
        return [0, 0, 1, 0];
    }
    let now = time::now_ns();
    if label == window::PASSCODE_CHECK {
        return match look::try_passcode(passcode_of(words), now) {
            Ok(true) => {
                arch::x86_64::without_interrupts(|| *PROVEN.lock() = Some((from, now + PROOF_NS)));
                [1, 0, 0, 0]
            }
            Ok(false) => {
                println!("desktop    : a wrong passcode from Settings");
                [0; 4]
            }
            Err(wait) => [0, wait, 0, 0],
        };
    }
    // Set: only for the task that just proved it, once.
    let proven = arch::x86_64::without_interrupts(|| PROVEN.lock().take());
    let code = passcode_of(words);
    let chars = corrode_theme::passcode::chars(&code);
    if !proven.is_some_and(|(task, until)| task == from && now < until) {
        println!("desktop    : a new passcode without the old one first; not changed");
        return [0; 4];
    }
    if !corrode_theme::passcode::allowed(chars) || !vault::reseal(chars) {
        return [0; 4];
    }
    look::set_passcode(code);
    [1, 0, 0, 0]
}

/// The launcher, once started, for `give_files`.
static LAUNCHER_TASK: AtomicUsize = AtomicUsize::new(usize::MAX);
/// The window server, once started: `store::start` lets it call the disk,
/// which changing the vault's passcode needs.
pub static WINDOW_SERVER: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Give the launcher the root directory, which it hands the terminal and
/// Files: the boot medium's, or the vault's once it is open. A boot medium
/// without them still gets a terminal, with nothing to read. Called by the
/// painter after reading the disk, and again when the vault opens.
fn give_files() {
    let id = LAUNCHER_TASK.load(Ordering::Acquire);
    if id == usize::MAX {
        return;
    }
    if vault::locked() {
        println!("files      : sealed on the disk until the passcode is given");
        return;
    }
    if let Some((index, module)) = vault::root() {
        let given = cap::issue_to(
            id,
            LAUNCHER_FILES_SLOT,
            cap::Object::Blob(index),
            cap::Rights::READ_GRANT,
        )
        .is_ok();
        desktop_check("give the launcher the terminal's files", given);
        println!("files      : root.tar, {} KiB", module.bytes.len() / 1024);
    }
}

/// Start the panel. Done by the painter once it knows the screen's size --
/// which, with a GPU driver, is whatever mode the driver set -- because the
/// panel asks for a window as wide as the screen.
fn start_panel() {
    if cap::identify(WINDOWS_ENDPOINT).is_err() {
        return;
    }
    let panel = start_app(
        "panel",
        WINDOWS_ENDPOINT,
        LOG_ENDPOINT,
        Some(LAUNCHER_ENDPOINT),
        None,
        None,
        None,
        None,
    );
    // Four, and not the shell: the panel shows the desktop, it does not
    // run it.
    desktop_check(
        "start the panel with four capabilities",
        panel.is_ok_and(|id| cap::slots_used(id) == Some(4)),
    );
}

/// Bootstrap's slots for the sealing checks: a pool of one page, the page,
/// a read-only copy of Settings' sealer, and one left empty: 72 to 75.
const SEAL_POOL: cap::CapPtr = 72;
const SEAL_PAGE: cap::CapPtr = 73;
const SEAL_READ_ONLY: cap::CapPtr = 74;
const SEAL_NONE: cap::CapPtr = 75;

fn seal_check(name: &str, ok: bool) {
    check("seal", name, ok);
}

/// What a sealer lets its holder do and nothing more, by the same calls
/// `SYS_SEAL` and `SYS_UNSEAL` make, from bootstrap's side.
fn seal_checks() {
    use cap::{CapError, Object, Rights};
    use corrode_abi::seal::{MOST, OVERHEAD};

    if secure_core::status().secure.is_none() {
        println!("seal       : no secure core; sealing checks skipped");
        return;
    }
    let made = cap::issue(
        SEAL_POOL,
        Object::Pool(core::sync::atomic::AtomicU64::new(1)),
        Rights::ALL,
    )
    .is_ok()
        && memory::allocate(SEAL_POOL, 1, SEAL_PAGE).is_ok()
        && cap::copy(SETTINGS_SEALER, SEAL_READ_ONLY, Rights::READ).is_ok();
    seal_check("make a page to seal in", made);
    if !made {
        return;
    }
    let Ok(page) = seal::page(SEAL_PAGE) else {
        seal_check("find the page", false);
        return;
    };
    // SAFETY: the page is a whole frame of memory bootstrap just made, mapped
    // by the HHDM, and nothing else holds it.
    let bytes = unsafe { core::slice::from_raw_parts_mut(page, 4096) };
    const PLAIN: &[u8] = b"a message for this boot only";
    let len = PLAIN.len();
    let write = |bytes: &mut [u8]| {
        bytes.fill(0);
        bytes[OVERHEAD..OVERHEAD + len].copy_from_slice(PLAIN);
    };

    // Without a sealer -- nothing there, or something else there -- nothing
    // is sealed and the page is untouched.
    write(bytes);
    let refused = seal::seal(SEAL_NONE, SEAL_PAGE, len as u64) == Err(CapError::Empty)
        && seal::seal(WINDOWS_ENDPOINT, SEAL_PAGE, len as u64) == Err(CapError::WrongType)
        && seal::unseal(SEAL_NONE, SEAL_PAGE, (OVERHEAD + len) as u64) == Err(CapError::Empty)
        && bytes[OVERHEAD..OVERHEAD + len] == *PLAIN
        && bytes[..OVERHEAD] == [0; OVERHEAD];
    seal_check("a program without a sealer is refused", refused);
    let read_only = seal::seal(SEAL_READ_ONLY, SEAL_PAGE, len as u64)
        == Err(CapError::InsufficientRights);
    seal_check("and one that may only open cannot seal", read_only);

    let sealed = seal::seal(SETTINGS_SEALER, SEAL_PAGE, len as u64);
    let first: alloc::vec::Vec<u8> = bytes[..OVERHEAD + len].to_vec();
    let hidden = sealed == Ok((OVERHEAD + len) as u64)
        && !first.windows(8).any(|w| w == &PLAIN[..8]);
    let opened = seal::unseal(SEAL_READ_ONLY, SEAL_PAGE, (OVERHEAD + len) as u64)
        == Ok(len as u64)
        && bytes[OVERHEAD..OVERHEAD + len] == *PLAIN;
    seal_check("sealed, it is hidden; opened, it is back", hidden && opened);

    write(bytes);
    let again = seal::seal(SETTINGS_SEALER, SEAL_PAGE, len as u64).is_ok()
        && bytes[..OVERHEAD + len] != first[..];
    seal_check("the same message sealed twice looks different", again);

    let tampered = |bytes: &mut [u8], at: usize| {
        bytes[..OVERHEAD + len].copy_from_slice(&first);
        bytes[at] ^= 1;
        seal::unseal(SETTINGS_SEALER, SEAL_PAGE, (OVERHEAD + len) as u64) == Err(CapError::Forged)
            && bytes[..OVERHEAD + len].iter().all(|&b| b == 0)
    };
    let forged = tampered(bytes, 0) && tampered(bytes, NONCE_AT_TAG) && tampered(bytes, OVERHEAD + 3);
    bytes[..OVERHEAD + len].copy_from_slice(&first);
    let short = seal::unseal(SETTINGS_SEALER, SEAL_PAGE, (OVERHEAD + len - 1) as u64)
        == Err(CapError::Forged);
    seal_check("a changed or cut message is refused, and nothing comes out", forged && short);

    bytes[..OVERHEAD + len].copy_from_slice(&first);
    let apart = seal::unseal(LOCK_SEALER, SEAL_PAGE, (OVERHEAD + len) as u64)
        == Err(CapError::Forged);
    seal_check("the lock screen cannot open what Settings sealed", apart);

    let sizes = seal::seal(SETTINGS_SEALER, SEAL_PAGE, MOST as u64 + 1) == Err(CapError::Invalid)
        && seal::unseal(SETTINGS_SEALER, SEAL_PAGE, OVERHEAD as u64 - 1) == Err(CapError::Invalid)
        && seal::seal(SETTINGS_SEALER, SEAL_PAGE, MOST as u64) == Ok((OVERHEAD + MOST) as u64)
        && seal::unseal(SETTINGS_SEALER, SEAL_PAGE, (OVERHEAD + MOST) as u64) == Ok(MOST as u64);
    seal_check("the most the mailbox carries, and not a byte more", sizes);

    bytes.fill(0);
    let _ = cap::delete(SEAL_PAGE);
    let _ = cap::delete(SEAL_POOL);
    let _ = cap::delete(SEAL_READ_ONLY);
}

/// Where the tag starts in a sealed message.
const NONCE_AT_TAG: usize = corrode_seal::NONCE;

/// Bootstrap's pool, for the checks, and where its memory goes.
const BOOT_POOL: cap::CapPtr = 66;
const BOOT_POOL_MEMORY: cap::CapPtr = 67;
const BOOT_POOL_SPARE: cap::CapPtr = 68;

/// Load a program from the bootloader's modules and make a task of it.
///
/// Says why not, if not: a missing module is a boot medium built without
/// it, and a refused one is a file the loader will not run.
fn spawn_program(name: &'static str) -> Option<usize> {
    let Some(module) = modules::find(name) else {
        println!("program    : no module called {name:?} was loaded");
        return None;
    };
    match task::spawn_program(name, module.bytes) {
        Ok(id) => Some(id),
        Err(error) => {
            println!("program    : {name:?} was not loaded: {error:?}");
            None
        }
    }
}

/// What the bootloader left in RAM, and the loader's rules on the target.
///
/// The host tests feed the ELF reader files that lie. These are the things
/// only a boot can show: that a real program built by the real toolchain
/// loads, and that what ends up in its page tables is what its file asked
/// for and no more.
fn program_checks() {
    use mm::paging::{NO_EXECUTE, USER, WRITABLE};

    let mut count = 0;
    for module in modules::all() {
        println!(
            "module     : {} -- {} KiB at {:#x}",
            module.path,
            module.bytes.len().div_ceil(1024),
            module.physical
        );
        count += 1;
    }
    if count == 0 {
        println!("module     : none -- the boot medium carries no programs");
        return;
    }

    start_log();

    // A file that is not a program, straight to the loader.
    program_check(
        "a file that is not a program is refused",
        matches!(
            task::user::load(b"not an ELF file, whatever its name says"),
            Err(task::user::LoadError::Format(_))
        ),
    );

    // A program that reads kernel memory. It gets nothing at all: no
    // capability, so no way to say anything, and it does not need one.
    let Some(module) = modules::find("fault") else {
        return;
    };
    let Some(bomb) = spawn_program("fault") else {
        program_check("load a program from a module", false);
        return;
    };
    program_check(
        "load a program from a module",
        cap::slots_used(bomb) == Some(0),
    );

    if let (Some(space), Ok(elf)) = (
        task::space_of(bomb),
        corrode_elf::Elf::parse(
            module.bytes,
            corrode_abi::layout::IMAGE_BASE..corrode_abi::layout::IMAGE_END,
        ),
    ) {
        // Every page of every segment, against the flags its file asked for.
        let honoured = elf.segments().all(|segment| {
            segment.pages().step_by(4096).all(|page| {
                space.leaf_flags(page).is_some_and(|flags| {
                    flags & USER != 0
                        && (flags & WRITABLE != 0) == segment.writable
                        && (flags & NO_EXECUTE == 0) == segment.executable
                })
            })
        });
        program_check(
            "its pages carry the permissions its file asked for",
            honoured,
        );
        let exclusive = elf.segments().all(|segment| {
            segment.pages().step_by(4096).all(|page| {
                space
                    .leaf_flags(page)
                    .is_some_and(|flags| flags & WRITABLE == 0 || flags & NO_EXECUTE != 0)
            })
        });
        program_check("no page of it is writable and executable", exclusive);

        let entry = space.translate(elf.entry());
        let file = (module.physical..module.physical + module.bytes.len() as u64)
            .contains(&entry.unwrap_or(0));
        program_check(
            "it runs from its own frames, not the file's",
            entry.is_some() && !file,
        );
    }

    #[cfg(not(feature = "user-test"))]
    {
        println!("program    : starting one that reads kernel memory (expect a task fault)");
        start_all(&[Some(bomb)]);
        // Wait for it to be stopped. Bounded: if the fault were somehow
        // survivable this would otherwise sit here for good.
        let deadline = time::now_ns() + 2_000_000_000;
        while task::state_of(bomb) != Some(task::State::Finished) && time::now_ns() < deadline {
            task::yield_now();
        }
        program_check(
            "a program that faults is stopped",
            task::state_of(bomb) == Some(task::State::Finished),
        );
        // This line being printed at all is the other half.
        program_check("and the machine is not", true);
    }
}

/// What the founder of [`program_pair`] leaves in its stack's top, for the
/// thread's program to be seen reading the same memory.
const PAIR_MARK: u64 = 0x7e4a_0001_5eed_c0de;

/// Two ring 3 programs in one routine, for [`thread_space_checks`]. At +0
/// the founder: a short jump (two bytes) over the thread's code, then it
/// leaves [`PAIR_MARK`] 24 bytes under the stack's top and exits. At +2
/// the thread: it counts, forever, in the word 16 under the top, until it
/// is stopped. Neither touches its stack, so they share one safely.
#[unsafe(naked)]
extern "C" fn program_pair() {
    core::arch::naked_asm!(
        "jmp 3f",
        "movabs rbx, {counter}",
        "2:",
        "inc qword ptr [rbx]",
        "jmp 2b",
        "3:",
        "movabs rbx, {mark_at}",
        "movabs rax, {mark}",
        "mov [rbx], rax",
        "mov rax, {exit}",
        "xor rdi, rdi",
        "int {gate}",
        "ud2",
        counter = const task::user::STACK_TOP - 16,
        mark_at = const task::user::STACK_TOP - 24,
        mark = const PAIR_MARK,
        exit = const syscall::SYS_EXIT,
        gate = const vectors::SYSCALL,
    );
}

/// The eight bytes at `va` in `space`, read through the direct map, or
/// None if nothing is mapped there.
fn read_user_word(space: mm::paging::Mapper, va: u64) -> Option<u64> {
    let hhdm = limine::HHDM.response.get()?.offset;
    let phys = space.translate(va)?;
    // SAFETY: a frame mapped in a live space, through the direct map;
    // `va` is 8-aligned, so the word is inside one page. Read volatile:
    // a thread may be writing it right now.
    Some(unsafe { core::ptr::read_volatile((hhdm + phys) as *const u64) })
}

/// One run of a program of two tasks: the founder ends first, and the space
/// must stay, with the thread still in it, until the thread ends too. Says
/// whether each step held, and the frames reaping gave back.
fn program_pair_run() -> ([bool; 6], usize) {
    use task::user::STACK_TOP;
    let mut held = [false; 6];
    let wait = |id: usize| {
        let deadline = time::now_ns() + 2_000_000_000;
        while task::state_of(id) != Some(task::State::Finished) && time::now_ns() < deadline {
            task::sleep_until(time::now_ns() + 5_000_000);
        }
        task::state_of(id) == Some(task::State::Finished)
    };
    // Its CPU leaves a finished task at a later tick, which on a quiet CPU
    // can be a while; reap until the task's record lets its space go.
    let reap_until_gone = |id: usize| {
        let deadline = time::now_ns() + 2_000_000_000;
        let mut freed = task::reap();
        while task::space_of(id).is_some() && time::now_ns() < deadline {
            task::sleep_until(time::now_ns() + 5_000_000);
            freed += task::reap();
        }
        (freed, task::space_of(id).is_none())
    };
    // SAFETY: the routine's first byte, in the kernel's own image.
    let short_jump = unsafe { *(program_pair as *const u8) } == 0xeb;
    let entry = task::user::CODE_BASE + (program_pair as *const () as u64 & 0xfff);
    let Some(founder) = task::spawn_user("founder", program_pair) else {
        return (held, 0);
    };
    let Some(thread) = task::spawn_thread(founder, "thread", entry + 2, STACK_TOP - 8, 0, 0) else {
        task::stop(founder);
        start_all(&[Some(founder)]);
        wait(founder);
        reap_until_gone(founder);
        return (held, 0);
    };
    let same_space = task::space_of(founder).map(|space| space.root()) == task::space_of(thread).map(|space| space.root());
    held[0] = short_jump && same_space && task::cpu_of(founder) == task::cpu_of(thread);
    start_all(&[Some(founder), Some(thread)]);

    // The founder ends; its CPU leaves it; it is reaped, all but the space.
    let founder_ended = wait(founder);
    let (freed_early, founder_reaped) = reap_until_gone(founder);
    held[1] = founder_ended
        && founder_reaped
        && freed_early == 0
        && task::state_of(thread) != Some(task::State::Finished);

    // The thread still runs in the space, which still holds what the
    // founder wrote.
    // A quiet CPU picks up a task made ready at its next tick, so the
    // count is watched until it moves, not for a fixed while.
    let space = task::space_of(thread);
    let count = || space.and_then(|space| read_user_word(space, STACK_TOP - 16));
    let first = count();
    let deadline = time::now_ns() + 2_000_000_000;
    while count() == first && time::now_ns() < deadline {
        task::sleep_until(time::now_ns() + 5_000_000);
    }
    held[2] = matches!((first, count()), (Some(a), Some(b)) if b > a);
    held[3] = space.and_then(|space| read_user_word(space, STACK_TOP - 24)) == Some(PAIR_MARK);

    // The thread ends; with it the program; the space goes back.
    task::stop(thread);
    let thread_ended = wait(thread);
    let (freed, thread_reaped) = reap_until_gone(thread);
    held[4] = thread_ended && thread_reaped && freed > 0;
    // A program that has ended cannot be joined.
    held[5] = task::spawn_thread(founder, "late", entry + 2, STACK_TOP - 8, 0, 0).is_none()
        && task::spawn_thread(thread, "late", entry + 2, STACK_TOP - 8, 0, 0).is_none();
    (held, freed)
}

/// Threads, step 1 of `verdigris/THREADS.md`: a program is a group of
/// tasks sharing one address space, given back when the last one leaves.
/// Run twice: the first run carves the kernel stacks the second then
/// reuses, so the second must end with the allocator exactly where it
/// started.
fn thread_space_checks() {
    let (first, _) = program_pair_run();
    task::reap();
    let (free_before, _) = mm::frame::stats();
    let (second, freed) = program_pair_run();
    task::reap();
    let (free_after, _) = mm::frame::stats();
    println!(
        "program    : two tasks, one space: {} frames given back with the last, {} free before, {} after",
        freed, free_before, free_after
    );
    let both = |i: usize| first[i] && second[i];
    check("program", "a second task joins a program's space and CPU", both(0));
    check("program", "the first ends and the space is not given back", both(1));
    check("program", "...the second still runs in it", both(2));
    check("program", "...and reads what the first wrote", both(3));
    check("program", "the last one's end gives the space back", both(4));
    check("program", "an ended program cannot be joined", both(5));
    check("program", "...and keeps no frame", free_after == free_before);
}
/// Where task 0 holds each check's endpoint while handing it out, and then
/// no longer: a reader left in task 0 would keep the endpoint alive.
const ORPHAN_ENDPOINT: cap::CapPtr = 78;
/// The servers' and callers' own slots.
const ORPHAN_SLOT: cap::CapPtr = 0;
const ORPHAN_REPLY: cap::CapPtr = 1;

/// How each check's caller came back: 0 not yet, 1 refused, 2 otherwise.
static ORPHAN_CALLS: [core::sync::atomic::AtomicU64; 2] =
    [core::sync::atomic::AtomicU64::new(0), core::sync::atomic::AtomicU64::new(0)];

/// A server that ends leaves no caller waiting for good: one that ended
/// before taking a call, and one that took it and ended without answering.
/// Both callers are refused once the servers are reaped (`task::reap`).
fn orphan_checks() {
    extern "C" fn quits() {}
    extern "C" fn takes_and_quits() {
        let _ = ipc::recv(ORPHAN_SLOT, None, Some(ORPHAN_REPLY));
    }
    fn caller(which: usize) {
        let answer = ipc::call(ORPHAN_SLOT, ipc::Message::EMPTY, None, None);
        let how = if matches!(answer, Err(cap::CapError::Refused)) { 1 } else { 2 };
        ORPHAN_CALLS[which].store(how, core::sync::atomic::Ordering::SeqCst);
    }
    extern "C" fn calls_first() {
        caller(0);
    }
    extern "C" fn calls_second() {
        caller(1);
    }
    let cases: [(&str, extern "C" fn(), extern "C" fn()); 2] = [
        ("a call to a server that ended unheard is refused", quits, calls_first),
        ("a call taken and never answered is refused", takes_and_quits, calls_second),
    ];
    for (which, (name, server, client)) in cases.into_iter().enumerate() {
        let (server, client) = (task::spawn("ipc-server", server), task::spawn("ipc-caller", client));
        let (Some(server), Some(client)) = (server, client) else {
            check("ipc", name, false);
            continue;
        };
        let handed = cap::issue(ORPHAN_ENDPOINT, cap::Object::Endpoint(ipc::Endpoint::new()), cap::Rights::ALL).is_ok()
            && cap::grant(server, ORPHAN_ENDPOINT, ORPHAN_SLOT, cap::Rights::READ).is_ok()
            && cap::grant(client, ORPHAN_ENDPOINT, ORPHAN_SLOT, cap::Rights::WRITE).is_ok();
        let _ = cap::delete(ORPHAN_ENDPOINT);
        start_all(&[Some(server), Some(client)]);
        // The server finishes (having taken the call, in the second case),
        // its CPU leaves it, and it is reaped; then the caller must return.
        let deadline = time::now_ns() + 2_000_000_000;
        while ORPHAN_CALLS[which].load(core::sync::atomic::Ordering::SeqCst) == 0 && time::now_ns() < deadline {
            if task::state_of(server) == Some(task::State::Finished) {
                task::reap();
            }
            task::sleep_until(time::now_ns() + 10_000_000);
        }
        check("ipc", name, handed && ORPHAN_CALLS[which].load(core::sync::atomic::Ordering::SeqCst) == 1);
    }
}

/// How each timeout check's caller came back, as [`timeout_checks`] reads
/// it: 0 not yet, then 1 + what it saw.
static TIMEOUT_SEEN: [core::sync::atomic::AtomicU64; 3] = [
    core::sync::atomic::AtomicU64::new(0),
    core::sync::atomic::AtomicU64::new(0),
    core::sync::atomic::AtomicU64::new(0),
];
/// What the late server's reply to the call that timed out came back as:
/// 0 not yet, 1 refused as stale, 2 anything else.
static TIMEOUT_LATE_REPLY: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
/// Set when the checks are over: the servers that never answer then end.
static TIMEOUT_OVER: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
/// What a caller saw: a timeout (1), an answer labelled 222 (2), anything
/// else (3).
const SAW_TIMEOUT: u64 = 1;
const SAW_FRESH: u64 = 2;
const SAW_OTHER: u64 = 3;

/// A live server that never answers holds its caller only until the
/// deadline of `ipc::call_until`: one that never takes the call, one that
/// takes it and sleeps, and one that answers too late -- whose late answer
/// must be refused as stale and never read as the answer to the caller's
/// next call.
fn timeout_checks() {
    use core::sync::atomic::Ordering::SeqCst;
    const MS: u64 = 1_000_000;
    fn nap(ms: u64) {
        if task::sleep_until(time::now_ns() + ms * MS) {
            task::yield_now();
        }
    }
    fn until_over() {
        while !TIMEOUT_OVER.load(SeqCst) {
            nap(10);
        }
    }
    extern "C" fn never_takes() {
        until_over();
    }
    extern "C" fn takes_and_sleeps() {
        let _ = ipc::recv(ORPHAN_SLOT, None, Some(ORPHAN_REPLY));
        until_over();
    }
    extern "C" fn answers_late() {
        if ipc::recv(ORPHAN_SLOT, None, Some(ORPHAN_REPLY)).is_err() {
            return;
        }
        // Past the caller's 50 ms.
        nap(120);
        let late = ipc::reply(ORPHAN_REPLY, ipc::Message { label: 111, words: [0; 4] }, None);
        TIMEOUT_LATE_REPLY.store(if late == Err(cap::CapError::Stale) { 1 } else { 2 }, SeqCst);
        let _ = cap::delete(ORPHAN_REPLY);
        // The caller's next call: answered at once.
        if ipc::recv(ORPHAN_SLOT, None, Some(ORPHAN_REPLY)).is_ok() {
            let _ = ipc::reply(ORPHAN_REPLY, ipc::Message { label: 222, words: [0; 4] }, None);
        }
    }
    fn saw(answer: Result<ipc::Received, cap::CapError>) -> u64 {
        match answer {
            Err(cap::CapError::TimedOut) => SAW_TIMEOUT,
            Ok(answer) if answer.message.label == 222 => SAW_FRESH,
            _ => SAW_OTHER,
        }
    }
    fn caller(which: usize) {
        let asked = time::now_ns();
        let first = saw(ipc::call_until(ORPHAN_SLOT, ipc::Message::EMPTY, None, None, asked + 50 * MS));
        let waited = time::now_ns() - asked;
        // Timed out, and not long after the deadline: a tick or so.
        let first = if first == SAW_TIMEOUT && !(50 * MS..500 * MS).contains(&waited) { SAW_OTHER } else { first };
        if which < 2 {
            TIMEOUT_SEEN[which].store(1 + first, SeqCst);
            return;
        }
        // The late server: wait out its late reply, then call again.
        while TIMEOUT_LATE_REPLY.load(SeqCst) == 0 && time::now_ns() < asked + 2_000 * MS {
            nap(10);
        }
        let second = saw(ipc::call(ORPHAN_SLOT, ipc::Message::EMPTY, None, None));
        TIMEOUT_SEEN[2].store(1 + if first == SAW_TIMEOUT { second } else { SAW_OTHER }, SeqCst);
    }
    extern "C" fn calls_0() {
        caller(0);
    }
    extern "C" fn calls_1() {
        caller(1);
    }
    extern "C" fn calls_2() {
        caller(2);
    }
    let cases: [(&str, extern "C" fn(), extern "C" fn(), u64); 3] = [
        ("a call nobody takes times out, and is taken back", never_takes, calls_0, SAW_TIMEOUT),
        ("a call taken and never answered times out", takes_and_sleeps, calls_1, SAW_TIMEOUT),
        ("a late answer is stale; the next call gets its own", answers_late, calls_2, SAW_FRESH),
    ];
    let mut servers = alloc::vec::Vec::new();
    for (which, (name, server, client, want)) in cases.into_iter().enumerate() {
        let (server, client) = (task::spawn("ipc-slow", server), task::spawn("ipc-caller", client));
        let (Some(server), Some(client)) = (server, client) else {
            check("ipc", name, false);
            continue;
        };
        let handed = cap::issue(ORPHAN_ENDPOINT, cap::Object::Endpoint(ipc::Endpoint::new()), cap::Rights::ALL).is_ok()
            && cap::grant(server, ORPHAN_ENDPOINT, ORPHAN_SLOT, cap::Rights::READ).is_ok()
            && cap::grant(client, ORPHAN_ENDPOINT, ORPHAN_SLOT, cap::Rights::WRITE).is_ok();
        let _ = cap::delete(ORPHAN_ENDPOINT);
        start_all(&[Some(server), Some(client)]);
        servers.push(server);
        let deadline = time::now_ns() + 3_000 * MS;
        while TIMEOUT_SEEN[which].load(SeqCst) == 0 && time::now_ns() < deadline {
            nap(10);
        }
        let late_ok = which < 2 || TIMEOUT_LATE_REPLY.load(SeqCst) == 1;
        check("ipc", name, handed && late_ok && TIMEOUT_SEEN[which].load(SeqCst) == 1 + want);
    }
    // Let the servers that never answer end, so they can be reaped.
    TIMEOUT_OVER.store(true, SeqCst);
}

/// Bootstrap's capability to the test blob, and the endpoint its reader
/// reports on.
const BOOT_BLOB: cap::CapPtr = 39;
const BLOB_ENDPOINT: cap::CapPtr = 40;

fn blob_check(name: &str, ok: bool) {
    check("blob", name, ok);
}

/// FNV-1a over some bytes, from `hash`. The same few lines as the reader's,
/// written again rather than shared.
fn fnv1a(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(corrode_abi::blob::FNV_PRIME);
    }
    hash
}

/// Hand a large file from the boot medium to one task, and check what it
/// read is what the bootloader loaded.
///
/// The file is made by the build: thirty-two megabytes of numbered records,
/// standing in for GPU firmware, which is the same shape of problem and
/// which a QEMU boot does not need. The kernel hashes it through the direct
/// map; the reader hashes it through its own mapping, in ring 3; the two
/// share no code and must agree.
fn blob_checks() {
    use cap::{CapError, Rights};
    use corrode_abi::blob;

    let Some((index, module)) = modules::position("test.blob") else {
        println!("blob       : no test blob on the boot medium");
        return;
    };
    println!(
        "blob       : {} MiB in RAM before the kernel started, at {:#x}",
        module.bytes.len() >> 20,
        module.physical
    );
    blob_check(
        "the bootloader loaded all of it",
        module.bytes.len() == blob::RECORD * blob::RECORDS,
    );
    let expected = fnv1a(blob::FNV_OFFSET, module.bytes);

    let minted = cap::mint(0, BOOT_BLOB, cap::Object::Blob(index), Rights::READ_GRANT).is_ok()
        && cap::mint(
            0,
            BLOB_ENDPOINT,
            cap::Object::Endpoint(ipc::Endpoint::new()),
            Rights::ALL,
        )
        .is_ok();
    blob_check("mint a read-only Blob capability", minted);
    blob_check(
        "a kernel task has nowhere to map it",
        crate::blob::map(BOOT_BLOB).err() == Some(CapError::NoSpace),
    );

    let Some(reader) = spawn_program("blob-reader") else {
        blob_check("load the reader", false);
        return;
    };
    let granted = cap::grant(reader, BLOB_ENDPOINT, blob::REPORT, Rights::WRITE).is_ok()
        && cap::grant(reader, BOOT_BLOB, blob::BLOB, Rights::READ_WRITE) == Ok(Rights::READ)
        && cap::grant(reader, LOG_ENDPOINT, blob::LOG, Rights::WRITE).is_ok();
    blob_check(
        "hand one task READ, though WRITE was asked for",
        granted && cap::slots_used(reader) == Some(3),
    );
    start_all(&[Some(reader)]);

    for _ in 0..2 {
        let Ok(received) = ipc::recv(BLOB_ENDPOINT, None, None) else {
            return;
        };
        let words = received.message.words;
        match received.message.label {
            blob::LABEL_READ => {
                println!(
                    "blob       : ring 3 read {} MiB and hashed it to {:#018x}",
                    words[1] >> 20,
                    words[2]
                );
                blob_check(
                    "ring 3 mapped every byte of it",
                    words[0] == syscall::STATUS_OK && words[1] == module.bytes.len() as u64,
                );
                blob_check("and read what the bootloader loaded", words[2] == expected);
                blob_check("its first and last records are in place", words[3] == 1);
                let space = task::space_of(reader);
                let address = crate::blob::user_address(index);
                blob_check(
                    "the pages are the module's own, not a copy",
                    space.and_then(|space| space.translate(address)) == Some(module.physical),
                );
                blob_check(
                    "and no page of it is writable",
                    space.is_some_and(|space| {
                        (0..module.bytes.len() as u64).step_by(4096).all(|offset| {
                            space
                                .leaf_flags(address + offset)
                                .is_some_and(|flags| flags & mm::paging::WRITABLE == 0)
                        })
                    }),
                );
            }
            blob::LABEL_PHYSICAL => {
                // Refused for want of WRITE, which no holder of a blob has;
                // with it, it would be the wrong kind of object.
                blob_check(
                    "a blob gives up no physical address",
                    words[0] == CapError::InsufficientRights.code()
                        || words[0] == CapError::WrongType.code(),
                );
            }
            other => println!("blob       : unexpected label {other}"),
        }
    }
}

/// Bootstrap's capabilities for the NVIDIA driver: its report endpoint, the
/// card, BAR0, and memory for the VBIOS. Firmware blobs follow.
const NV_ENDPOINT: cap::CapPtr = 41;
const NV_DEVICE: cap::CapPtr = 42;
const NV_BAR0: cap::CapPtr = 43;
const NV_ROM: cap::CapPtr = 44;
const NV_FIRMWARE: cap::CapPtr = 45;

fn nvidia_check(name: &str, ok: bool) {
    check("nvidia", name, ok);
}

/// Start the NVIDIA driver's first stage, if there is anything for it to
/// look at: a card, or the firmware for one.
///
/// In QEMU there is never a card, so what runs here is the half that reads
/// the firmware files -- the real ones, if `scripts/fetch-firmware.sh` put
/// them on the boot medium -- in ring 3, with the parsers the build host
/// tests. The half that reads a card has never run.
fn nvidia_checks() {
    use cap::Rights;
    use corrode_abi::nvidia;

    let card =
        pci::find(|device| device.header.vendor == nvidia::VENDOR && device.header.class == 0x03);
    let files = [
        (nvidia::BOOTER_LOAD, "booter_load-570.144.bin"),
        (nvidia::BOOTER_UNLOAD, "booter_unload-570.144.bin"),
        (nvidia::BOOTLOADER, "bootloader-570.144.bin"),
        (nvidia::GSP, "gsp-570.144.bin"),
    ];
    let present: alloc::vec::Vec<(usize, usize)> = files
        .iter()
        .filter_map(|(slot, name)| modules::position(name).map(|(index, _)| (*slot, index)))
        .collect();
    if card.is_none() && present.is_empty() {
        println!("nvidia     : no NVIDIA card and no firmware for one -- nothing to look at");
        return;
    }
    match card {
        Some((_, found)) => println!(
            "nvidia     : {:04x}:{:04x} at {}, handing it over read-only",
            found.header.vendor, found.header.device, found.address
        ),
        None => println!(
            "nvidia     : no card; starting the driver for its {} firmware file(s) alone",
            present.len()
        ),
    }

    let Some(driver) = spawn_program("nvidia") else {
        nvidia_check("load the driver", false);
        return;
    };
    let mut granted = cap::mint(
        0,
        NV_ENDPOINT,
        cap::Object::Endpoint(ipc::Endpoint::new()),
        Rights::ALL,
    )
    .is_ok()
        && cap::grant(driver, NV_ENDPOINT, nvidia::REPORT, Rights::WRITE).is_ok()
        && cap::grant(driver, LOG_ENDPOINT, nvidia::LOG, Rights::WRITE).is_ok();
    let mut held = 2;

    if let Some((index, _)) = card {
        // READ, and only READ: what this stage cannot change, it does not.
        granted &= cap::mint(0, NV_DEVICE, cap::Object::PciDevice(index), Rights::ALL).is_ok()
            && cap::grant(driver, NV_DEVICE, nvidia::DEVICE, Rights::READ).is_ok();
        held += 1;
        if let Some(region) = pci::region_of(index, 0) {
            granted &= cap::mint(0, NV_BAR0, cap::Object::DeviceMemory(region), Rights::ALL)
                .is_ok()
                && cap::grant(driver, NV_BAR0, nvidia::BAR0, Rights::READ).is_ok();
            held += 1;
        }
        if let Some(rom) = memory::create(nvidia::ROM_PAGES, false) {
            granted &= cap::mint(0, NV_ROM, cap::Object::Memory(memory::hold(rom)), Rights::ALL).is_ok()
                && cap::grant(driver, NV_ROM, nvidia::ROM, Rights::READ_WRITE).is_ok();
            held += 1;
        }
    }
    for (offset, (slot, index)) in present.iter().enumerate() {
        let mine = NV_FIRMWARE + offset;
        granted &= cap::mint(0, mine, cap::Object::Blob(*index), Rights::READ_GRANT).is_ok()
            && cap::grant(driver, mine, *slot, Rights::READ).is_ok();
        held += 1;
    }
    nvidia_check(
        "hand the driver what it may look at, read-only",
        granted && cap::slots_used(driver) == Some(held),
    );
    start_all(&[Some(driver)]);

    loop {
        let Ok(received) = ipc::recv(NV_ENDPOINT, None, None) else {
            return;
        };
        let words = received.message.words;
        match received.message.label {
            nvidia::LABEL_FIRMWARE => {
                let expected = present.iter().fold(0u64, |mask, (slot, _)| {
                    mask | 1 << (slot - nvidia::BOOTER_LOAD)
                });
                if !present.is_empty() {
                    nvidia_check(
                        "ring 3 parsed every firmware file it was handed",
                        words[0] == expected,
                    );
                }
            }
            nvidia::LABEL_CARD => println!(
                "nvidia     : BOOT_0 {:#010x}, BOOT_42 {:#010x}, chipset {:#x}, {} MiB",
                words[0], words[1], words[2], words[3]
            ),
            nvidia::LABEL_VBIOS => println!(
                "nvidia     : {} KiB of VBIOS, {} image(s), BIT {:#06x}, FWSEC at {:#x}",
                words[0] / 1024,
                words[1],
                words[2],
                words[3]
            ),
            nvidia::LABEL_DONE => return,
            other => println!("nvidia     : unexpected label {other}"),
        }
    }
}

fn device_check(name: &str, ok: bool) {
    check("device", name, ok);
}

/// Hand one device to one ring 3 task and watch it drive it.
///
/// The device is QEMU's `edu`, which exists to be poked: a register that
/// answers with what was written inverted, one that raises an interrupt when
/// told to, and one that works out a factorial and interrupts when it has.
/// On a machine without it there is nothing to check and this says so.
fn device_checks() {
    use cap::{CapError, Rights};

    use corrode_abi::edu;

    let Some((index, found)) = pci::find(|device| {
        device.header.vendor == edu::VENDOR && device.header.device == edu::DEVICE_ID
    }) else {
        println!("device     : no edu test device on the bus -- nothing to drive");
        return;
    };
    let Some(region) = pci::region_of(index, 0) else {
        println!("device     : the edu device has no memory BAR");
        return;
    };
    let Some(bar) = pci::region(region) else {
        return;
    };

    // The task first: its interrupt is aimed at the CPU it is pinned to.
    let Some(driver) = spawn_program("edu") else {
        device_check("load the driver from a module", false);
        return;
    };
    let line = task::cpu_of(driver).and_then(|cpu| irq::create(index, 0, cpu));

    let minted = cap::mint(
        0,
        PROBE_ENDPOINT,
        cap::Object::Endpoint(ipc::Endpoint::new()),
        Rights::ALL,
    )
    .is_ok()
        && cap::mint(0, BOOT_EDU, cap::Object::PciDevice(index), Rights::ALL).is_ok()
        && cap::mint(
            0,
            BOOT_EDU_BAR,
            cap::Object::DeviceMemory(region),
            Rights::ALL,
        )
        .is_ok()
        && line.is_some_and(|line| {
            cap::mint(0, BOOT_EDU_IRQ, cap::Object::Interrupt(line), Rights::ALL).is_ok()
        });
    device_check("mint a device, its memory and its interrupt", minted);
    let Some(line) = line else {
        println!(
            "device     : no interrupt line for {} -- it has no MSI",
            found.address
        );
        return;
    };

    // The rules, tried from this side before anybody else holds anything.
    device_check(
        "a kernel task has nowhere to map device memory",
        device::map(BOOT_EDU_BAR).err() == Some(CapError::NoSpace),
    );
    device_check(
        "device memory is not an interrupt",
        irq::wait(BOOT_EDU_BAR) == Err(CapError::WrongType),
    );
    device_check(
        "an interrupt capability without READ cannot wait",
        cap::copy(BOOT_EDU_IRQ, BOOT_EDU_IRQ_NONE, Rights::WRITE) == Ok(Rights::WRITE)
            && irq::wait(BOOT_EDU_IRQ_NONE) == Err(CapError::InsufficientRights),
    );

    let granted = cap::grant(driver, PROBE_ENDPOINT, edu::REPORT, Rights::WRITE).is_ok()
        && cap::grant(driver, BOOT_EDU, edu::DEVICE, Rights::READ_WRITE).is_ok()
        && cap::grant(driver, BOOT_EDU_BAR, edu::BAR, Rights::READ_WRITE).is_ok()
        && cap::grant(driver, BOOT_EDU_IRQ, edu::IRQ, Rights::READ).is_ok()
        && cap::grant(driver, LOG_ENDPOINT, edu::LOG, Rights::WRITE).is_ok();
    device_check(
        "grant the driver its device and somewhere to report",
        granted && cap::slots_used(driver) == Some(5),
    );
    start_all(&[Some(driver)]);

    for _ in 0..PROBE_MESSAGES {
        let received = match ipc::recv(PROBE_ENDPOINT, None, None) {
            Ok(received) => received,
            Err(error) => {
                println!("device     : recv failed: {:?}", error);
                return;
            }
        };
        let words = received.message.words;

        match received.message.label {
            edu::LABEL_CONFIG => {
                println!(
                    "device     : ring 3 read {:04x}:{:04x} from its configuration space",
                    words[0] & 0xffff,
                    words[0] >> 16
                );
                device_check(
                    "ring 3 read its device's identity",
                    words[0] == (edu::DEVICE_ID as u64) << 16 | edu::VENDOR as u64,
                );
                device_check(
                    "ring 3 cannot move its device's BAR",
                    words[1] == CapError::Invalid.code(),
                );
                device_check(
                    "ring 3 turned on decoding and bus mastering",
                    words[2] == syscall::STATUS_OK
                        && pci::config_read(BOOT_EDU, corrode_pci::COMMAND as u64, 2)
                            .is_ok_and(|command| command & 0x6 == 0x6),
                );
            }

            edu::LABEL_MEMORY => {
                println!(
                    "device     : {} KiB of registers at {:#x} in ring 3, identifying as {:#010x}",
                    words[2] / 1024,
                    words[3],
                    words[0]
                );
                device_check(
                    "the kernel chose where the registers went",
                    words[3] == device::user_address(region) && words[2] == bar.len,
                );
                device_check(
                    "ring 3 read a device register",
                    words[0] == edu::IDENT as u64,
                );
                device_check(
                    "ring 3 wrote one, and the device answered",
                    words[1] == !edu::PROBE as u64,
                );
                let theirs = task::space_of(driver)
                    .and_then(|space| space.translate(device::user_address(region)));
                device_check(
                    "that address is the BAR, by its page tables",
                    theirs == Some(bar.physical),
                );
            }

            edu::LABEL_RAISED => {
                device_check(
                    "an interrupt arrived in ring 3 as a message",
                    words[0] == syscall::STATUS_OK
                        && words[1] == 1
                        && words[3] == syscall::FROM_HARDWARE,
                );
                device_check("the device agrees it was the one asking", words[2] == 1);
            }

            edu::LABEL_WORKED => {
                println!(
                    "device     : ring 3 asked for {}!, slept, and was woken with {}",
                    edu::INPUT,
                    words[2]
                );
                device_check(
                    "the device interrupted when its work was done",
                    words[0] == syscall::STATUS_OK && words[1] == 1 && words[3] == 1,
                );
                device_check(
                    "and the answer was there to read",
                    words[2] == edu::FACTORIAL as u64,
                );
            }

            other => println!("device     : unexpected label {other}"),
        }
    }

    device_check(
        "two interrupts were taken, and no more",
        irq::total(line) == 2,
    );
}

/// Compare the two ring 3 tasks' address spaces directly.
///
/// This walks the page tables rather than observing behaviour, which is the
/// point: two tasks that happen not to collide prove nothing, and arranging a
/// collision to watch it fail means racing them. Reading the tables answers the
/// actual question -- does this address mean different memory over there.
fn check_address_spaces(user: Option<usize>, service: Option<usize>) {
    let (Some(first), Some(second)) = (
        user.and_then(task::space_of),
        service.and_then(task::space_of),
    ) else {
        cap_check("each ring 3 task got its own address space", false);
        return;
    };

    cap_check(
        "each ring 3 task got its own address space",
        first.root() != second.root(),
    );

    // The same address in both, deliberately: once the spaces are separate,
    // every user task can put its stack in the same place.
    let stack_page = task::user::STACK_TOP - 4096;
    let (a, b) = (first.translate(stack_page), second.translate(stack_page));
    println!(
        "address    : user {:#x} -> {:#x} in one space, {:#x} in the other",
        stack_page,
        a.unwrap_or(0),
        b.unwrap_or(0)
    );
    cap_check(
        "the same user address is mapped in both",
        a.is_some() && b.is_some(),
    );
    cap_check("...and backed by different memory", a != b);

    // The kernel half is shared, which is what lets a trap taken in ring 3 land
    // on a mapped kernel stack whichever space happened to be installed.
    let shared = alloc::boxed::Box::new(0u64);
    let kernel_va = &*shared as *const u64 as u64;
    cap_check(
        "a kernel address resolves identically in both",
        first.translate(kernel_va) == second.translate(kernel_va)
            && first.translate(kernel_va).is_some(),
    );
}

/// A ring 3 program that reaches for kernel memory. Off by default: it ends the
/// boot, which is the proof.
#[cfg(feature = "user-test")]
#[unsafe(naked)]
extern "C" fn user_fault_program() {
    core::arch::naked_asm!(
        // A kernel address, mapped and readable -- from ring 0. The USER bit is
        // absent, so from here this must fault.
        "movabs rax, {kernel_address}",
        "mov rax, [rax]",
        "2:",
        "mov rax, {yield_op}",
        "int {gate}",
        "jmp 2b",
        kernel_address = sym kmain,
        yield_op = const syscall::SYS_YIELD,
        gate = const vectors::SYSCALL,
    )
}

/// Hand the ring 3 task the one capability it gets.
fn user_grants(user: Option<usize>) {
    let Some(id) = user else { return };

    cap_check(
        "grant the user task a send-only endpoint capability",
        cap::grant(id, USER_ENDPOINT, USER_TASK_ENDPOINT, cap::Rights::WRITE)
            == Ok(cap::Rights::WRITE),
    );
    // A second capability, and this one carries GRANT: something it is allowed
    // to hand on to somebody else. Narrowed from bootstrap's own Frame
    // capability, which holds every right.
    cap_check(
        "grant the user task a Frame capability it may pass on",
        cap::grant(id, 8, USER_TASK_FRAME, cap::Rights::READ_GRANT) == Ok(cap::Rights::READ_GRANT),
    );
    cap_check(
        "the user task holds exactly two capabilities",
        cap::slots_used(id) == Some(2),
    );
}

/// Serve the ring 3 task from the bootstrap task.
///
/// Three messages, in the order it sends them, so nothing here depends on
/// scheduling. The middle one is a call and gets answered.
fn serve_user() {
    for _ in 0..USER_MESSAGES {
        let received = match ipc::recv(USER_ENDPOINT, Some(USER_TRANSFER), Some(USER_REPLY)) {
            Ok(received) => received,
            Err(error) => {
                println!("user       : recv failed: {:?}", error);
                return;
            }
        };

        match received.message.label {
            LABEL_USER_DENIED => {
                println!(
                    "user       : ring 3 task reported status {} calling an empty slot",
                    received.message.words[0]
                );
                cap_check(
                    "ring 3 call through an empty slot was denied",
                    received.message.words[0] == cap::CapError::Empty.code(),
                );
            }

            LABEL_COUNT => {
                let mut buffer = [0u8; ipc::TEXT_CAPACITY];
                let length = received.message.text_bytes(&mut buffer);
                let text = core::str::from_utf8(&buffer[..length]).unwrap_or("<non-utf8>");
                println!("user       : ring 3 task called with {text:?}");

                let Some(slot) = received.reply else {
                    cap_check("ring 3 call arrived with a reply capability", false);
                    continue;
                };
                cap_check(
                    "answered the ring 3 task's call",
                    ipc::reply(
                        slot,
                        ipc::Message::from_word(LABEL_RESULT, length as u64),
                        None,
                    )
                    .is_ok(),
                );
            }

            LABEL_USER_ECHO => {
                cap_check(
                    "ring 3 task received the answer to its call",
                    received.message.words[0] == USER_PING_LEN,
                );
            }

            LABEL_USER_RIGHTS => {
                // It asked for every right while holding only WRITE. The
                // narrowing rule is the same code on both sides of the ring
                // boundary, so the answer has to be the same too.
                cap_check(
                    "ring 3 narrowing yields only what the task already held",
                    received.message.words[0] == cap::Rights::WRITE.bits() as u64,
                );
            }

            LABEL_USER_NOGRANT => {
                cap_check(
                    "ring 3 cannot pass on a capability it has no GRANT for",
                    received.message.words[0] == cap::CapError::InsufficientRights.code(),
                );
            }

            LABEL_USER_GIVE => match received.capability {
                Some((kind, rights)) => {
                    println!("user       : ring 3 task handed over a {kind:?} with {rights:?}");
                    cap_check(
                        "a capability transferred out of ring 3 arrives narrowed",
                        kind == cap::ObjectKind::Frame && rights == cap::Rights::READ,
                    );
                    cap_check(
                        "the transferred Frame names the frame bootstrap minted",
                        cap::frame_address(USER_TRANSFER)
                            == Ok(FRAME_CAP_ADDR.load(Ordering::Relaxed)),
                    );
                    let _ = cap::delete(USER_TRANSFER);
                }
                None => cap_check(
                    "a capability transferred out of ring 3 arrives narrowed",
                    false,
                ),
            },

            other => println!("user       : unexpected label {other}"),
        }
    }

    // The CPU writes CS into the trap frame on the way in, so this is the one
    // claim about privilege the measured code could not have faked.
    cap_check("syscalls arrived from ring 3", syscall::seen_cs() & 3 == 3);
}

/// Holds rw-: can print, cannot pass the console on.
extern "C" fn scribe_task() {
    if let Err(error) = cap::console_write(0, "cap        : scribe printed via its capability\n") {
        println!("cap        : scribe unexpectedly denied: {:?}", error);
    }

    cap_check(
        "scribe cannot grant onward without GRANT",
        cap::grant(0, 0, 5, cap::Rights::READ) == Err(cap::CapError::InsufficientRights),
    );
}

/// Holds r--: has a console capability and still cannot print with it.
extern "C" fn mute_task() {
    cap_check(
        "mute cannot write with an r-- capability",
        cap::console_write(0, "this must never appear\n") == Err(cap::CapError::InsufficientRights),
    );
}

/// Busy counters, one per worker task. If these all advance, every task is
/// actually being scheduled rather than one of them hogging the CPU.
static WORK: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// Burn a slice of time, bump a counter, repeat.
fn work(index: usize, cooperative: bool) -> ! {
    loop {
        for _ in 0..500_000 {
            core::hint::spin_loop();
        }
        WORK[index].fetch_add(1, Ordering::Relaxed);

        // One task yields voluntarily so both paths into the scheduler get
        // exercised, not just preemption.
        if cooperative {
            task::yield_now();
        }
    }
}

extern "C" fn worker_a() {
    work(0, false)
}

extern "C" fn worker_b() {
    work(1, true)
}

/// Recurse until the stack guard page stops us. Off by default: it ends the
/// boot, which is the point.
#[cfg(feature = "stack-test")]
extern "C" fn stack_bomb() {
    fn recurse(depth: u64) -> u64 {
        // Big enough frame that this reaches the guard quickly.
        let pad = [depth; 64];
        core::hint::black_box(&pad);
        depth + recurse(depth + 1)
    }

    println!();
    println!("stack test : recursing until the guard page stops us");
    core::hint::black_box(recurse(0));
}

/// Print what each task has been doing.
fn report_tasks() {
    let mut buffer = [task::TaskInfo::default(); 16];
    let count = task::snapshot(&mut buffer);

    let finished = buffer[..count]
        .iter()
        .filter(|i| i.state == task::State::Finished)
        .count();

    print!("tasks      :");
    for info in buffer[..count]
        .iter()
        .filter(|i| i.state != task::State::Finished)
    {
        print!(
            " {}:{}{}@{} {:?} {}sw |",
            info.id,
            info.name,
            if info.user { "(r3)" } else { "" },
            info.cpu,
            info.state,
            info.switches
        );
    }
    println!(" ({finished} finished)");
    println!(
        "work       : worker={} yielder={}",
        WORK[0].load(Ordering::Relaxed),
        WORK[1].load(Ordering::Relaxed)
    );
}

/// Check every CPU that came online is actually taking its own timer
/// interrupts.
///
/// Measured against PIT channel 2, polled, exactly as [`timer_check`] is and
/// for the same reason: judging the CPUs' timers by a counter those timers
/// drive is circular, and hides the case that matters -- a core that reported
/// itself online and then went quiet. A CPU whose LAPIC timer never starts
/// looks perfectly healthy from the bootstrap processor, right up until a task
/// pinned to it never runs again.
fn smp_check(online: usize) {
    let mut before = [0u64; arch::x86_64::cpu::MAX_CPUS];
    for (cpu, slot) in before.iter_mut().enumerate().take(online) {
        *slot = lapic::ticks_on(cpu);
    }

    const WINDOW_US: u32 = 200_000;
    pit::delay_us(WINDOW_US);
    let expected = (TICK_HZ as u64 * WINDOW_US as u64) / 1_000_000;

    // Half the expected rate is the bar. The bootstrap processor is
    // preemptible by now, so the polled window can stretch, and the question
    // being asked is "is this core ticking at all", not "to what accuracy".
    let mut all_ticking = true;
    print!("smp check  : {WINDOW_US}us wall ->");
    for (cpu, was) in before.iter().enumerate().take(online) {
        let delta = lapic::ticks_on(cpu) - was;
        print!(" cpu{cpu}={delta}");
        if delta < expected / 2 {
            all_ticking = false;
        }
    }
    println!(" (expect ~{expected} each)");

    cap_check(
        "every online cpu is taking its own timer ticks",
        all_ticking,
    );
}

/// Say which core was set aside, and check it stayed out of the scheduler.
///
/// Run after [`smp_check`], so the general CPUs have already been ticking for
/// a measured window: a secure CPU with a timer running would have counted
/// some of those ticks too.
fn secure_core_check(online: usize) {
    let status = secure_core::status();
    let Some(secure) = status.secure else {
        println!("secure     : no core reserved -- the machine has one physical core");
        return;
    };

    println!(
        "secure     : cpu{} reserved, {} sibling(s) parked, {} general cpu(s) left",
        secure, status.parked, online
    );
    check(
        "secure",
        "the secure cpu is numbered outside the scheduler's",
        secure >= online,
    );
    check(
        "secure",
        "the secure cpu has taken no timer ticks",
        lapic::ticks_on(secure) == 0,
    );
    check(
        "secure",
        "the secure core answers its mailbox",
        secure_core::ping().is_ok(),
    );

    if !status.aes {
        println!("secure     : no AES-NI/RDRAND on this cpu -- no key, so nothing to encrypt with");
        return;
    }
    check(
        "secure",
        "AES-128 gives the FIPS-197 answer on the secure core",
        status.self_test,
    );
    check(
        "secure",
        "a per-boot key was made in a register, not in RAM",
        status.key,
    );

    // Round trip through the mailbox. The kernel sees plaintext and
    // ciphertext; the key that relates them stays in the secure core.
    let original = *b"the secure core shows what it did, never the key";
    let mut data = original;
    let first = secure_core::crypt(&[7; 12], &mut data);
    let sealed = data;
    check(
        "secure",
        "encrypting through the mailbox changes the data",
        first.is_ok() && sealed != original,
    );
    let second = secure_core::crypt(&[7; 12], &mut data);
    check(
        "secure",
        "the same call again gives the data back",
        second.is_ok() && data == original,
    );
    let mut other = original;
    let third = secure_core::crypt(&[8; 12], &mut other);
    check(
        "secure",
        "a different nonce gives different ciphertext",
        third.is_ok() && other != sealed,
    );
    // The edges of counter mode: nothing at all, a last block cut short, and
    // a mailbox filled to the byte.
    check(
        "secure",
        "an empty request is answered",
        secure_core::crypt(&[9; 12], &mut []).is_ok(),
    );
    let mut ragged = [0x5au8; 33];
    let ragged_out = secure_core::crypt(&[10; 12], &mut ragged);
    let ragged_sealed = ragged;
    let ragged_back = secure_core::crypt(&[10; 12], &mut ragged);
    check(
        "secure",
        "a length that is not a whole number of blocks round-trips",
        ragged_out.is_ok()
            && ragged_back.is_ok()
            && ragged_sealed != [0x5a; 33]
            && ragged == [0x5a; 33],
    );
    let mut full = alloc::vec![0xa5u8; secure_core::PAYLOAD];
    let full_out = secure_core::crypt(&[11; 12], &mut full);
    // Every block of the keystream is different, so no two blocks of the
    // same plaintext may come out alike.
    let blocks_differ =
        full[..16] != full[16..32] && full[..16] != full[secure_core::PAYLOAD - 16..];
    let full_back = secure_core::crypt(&[11; 12], &mut full);
    check(
        "secure",
        "a full mailbox round-trips, each block under its own counter",
        full_out.is_ok() && full_back.is_ok() && blocks_differ && full.iter().all(|b| *b == 0xa5),
    );
    let mut too_long = [0u8; secure_core::PAYLOAD + 1];
    check(
        "secure",
        "a request bigger than the mailbox is refused",
        secure_core::crypt(&[9; 12], &mut too_long) == Err(secure_core::CallError::TooLong),
    );
}

/// Measure both timers against a known second of wall time.
///
/// The tick counters cannot check each other -- deriving "elapsed seconds" from
/// one of them and then using that to judge the other is circular, and hides
/// exactly the case where a timer runs at the wrong rate. PIT channel 2 is
/// polled, independent of both, and its accuracy is what made LAPIC calibration
/// possible in the first place, so it is the honest reference here.
fn timer_check() {
    let lapic_before = lapic::ticks();
    let pit_before = pit::ticks();
    let clock_before = time::now_ns();

    pit::delay_us(1_000_000);

    let lapic_ticks = lapic::ticks() - lapic_before;
    let pit_ticks = pit::ticks() - pit_before;
    let clock_us = (time::now_ns() - clock_before) / 1000;

    println!(
        "timer check: 1.00s wall -> lapic {} ticks, pit via ioapic {} ticks (expect ~{})",
        lapic_ticks, pit_ticks, TICK_HZ
    );

    println!("clock check: 1.00s wall -> {clock_us} us by the monotonic clock (one window, for the log)");

    // The check itself: fifteen windows of 20 ms, each timed by the
    // monotonic clock against PIT channel 2, and the least disturbed one
    // judged. Under virtualisation a window can only look longer than it
    // was (the vCPU was not running when the PIT reached its count; see
    // `time::init`), never shorter, so the shortest is the truest. A TSC
    // whose rate was measured wrong is wrong in every window alike, and
    // fails all the same: 1% fast or slow is 1% in the best window too.
    const SAMPLE_US: u32 = 20_000;
    let mut samples = [0u64; 15];
    for sample in samples.iter_mut() {
        let before = time::now_ns();
        pit::delay_us(SAMPLE_US);
        *sample = (time::now_ns() - before) / 1000;
    }
    samples.sort_unstable();
    let (best, median, worst) = (samples[0], samples[samples.len() / 2], samples[samples.len() - 1]);
    println!(
        "clock check: 20 ms of PIT, 15 times -> {best} us at best, {median} median, {worst} at worst"
    );
    check(
        "clock check",
        "the monotonic clock agrees with the PIT to 1%",
        best.abs_diff(SAMPLE_US as u64) * 100 <= SAMPLE_US as u64,
    );
}

/// Ticks from whichever timer is actually running.
fn ticks() -> u64 {
    if lapic::timer_hz() > 0 {
        lapic::ticks()
    } else {
        pit::ticks()
    }
}

/// What the compositor draws through: the software renderer on the
/// firmware's framebuffer, or a display driver in ring 3.
///
/// Both are a `Renderer`, and nothing that draws knows which it has. The one
/// thing that differs is how a window's pixels are shown to them: the
/// kernel's own renderer is handed an address, a driver a capability.
enum Screen {
    Software(alloc::boxed::Box<SoftwareRenderer>),
    Remote(remote::RemoteRenderer),
}

enum ScreenError {
    Software(corrode_render::software::Error),
    Remote(remote::Error),
}

impl core::fmt::Debug for ScreenError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ScreenError::Software(error) => write!(f, "software renderer: {error:?}"),
            ScreenError::Remote(error) => write!(f, "display driver: {error:?}"),
        }
    }
}

impl Renderer for Screen {
    type Error = ScreenError;

    fn surface_info(&self) -> SurfaceInfo {
        match self {
            Screen::Software(renderer) => renderer.surface_info(),
            Screen::Remote(renderer) => renderer.surface_info(),
        }
    }

    fn submit(&mut self, list: &corrode_render::CommandList<'_>) -> Result<(), ScreenError> {
        let start = time::now_ns();
        let result = match self {
            Screen::Software(renderer) => renderer.submit(list).map_err(ScreenError::Software),
            Screen::Remote(renderer) => renderer.submit(list).map_err(ScreenError::Remote),
        };
        frames::submitted(list, time::now_ns() - start);
        result
    }

    fn upload_mask(&mut self, at: Rect, coverage: &[u8]) -> Result<(), ScreenError> {
        match self {
            Screen::Software(renderer) => renderer
                .upload_mask(at, coverage)
                .map_err(ScreenError::Software),
            Screen::Remote(renderer) => renderer
                .upload_mask(at, coverage)
                .map_err(ScreenError::Remote),
        }
    }

    fn present(&mut self, damage: &corrode_render::damage::Damage) -> Result<(), ScreenError> {
        let start = time::now_ns();
        let result = match self {
            Screen::Software(renderer) => renderer.present(damage).map_err(ScreenError::Software),
            Screen::Remote(renderer) => renderer.present(damage).map_err(ScreenError::Remote),
        };
        frames::presented(time::now_ns() - start);
        result
    }
}

impl Screen {
    /// Let `Command::Image` draw surface number `index`, whose capability
    /// bootstrap holds in `slot`.
    fn show_surface(&mut self, index: usize, slot: cap::CapPtr) -> bool {
        match self {
            Screen::Software(renderer) => {
                let Some((base, width, height)) = surface::pixels(index) else {
                    return false;
                };
                // SAFETY: `surface::create` mapped `width * height` pixels at
                // `base` from frames fresh off the allocator, page-aligned, so
                // they overlap nothing. The mapping is never removed.
                unsafe { renderer.attach_surface(index as u32, base, width, height) }.is_ok()
            }
            Screen::Remote(renderer) => match renderer.attach_surface(slot, index as u32) {
                Ok(()) => true,
                Err(error) => {
                    println!("desktop    : the display driver would not take surface {index}: {error:?}");
                    false
                }
            },
        }
    }

    /// Stop showing surface `index`, so it can be retired. False if the
    /// remote renderer's driver did not answer, and it is kept.
    fn forget_surface(&mut self, index: usize) -> bool {
        match self {
            Screen::Software(renderer) => {
                renderer.detach_surface(index as u32);
                true
            }
            Screen::Remote(renderer) => renderer.forget_surface(index as u32).is_ok(),
        }
    }

    /// Paint `theme`'s wallpaper and show it to the renderer as surface
    /// [`surface::WALLPAPER`]: here, or by the driver in its own memory
    /// under the remote renderer. False where there is nowhere to paint it,
    /// and the desktop keeps the plain background.
    fn show_wallpaper(&mut self, theme: &corrode_theme::Theme) -> bool {
        let renderer = match self {
            Screen::Software(renderer) => renderer,
            // The driver paints it, in its own memory.
            Screen::Remote(renderer) => return renderer.wallpaper(theme.to_words()).is_ok(),
        };
        let info = renderer.surface_info();
        let Some(pixels) = wallpaper_pixels(&info) else {
            return false;
        };
        corrode_theme::wallpaper::paint(theme, pixels, info.width, info.height);
        // SAFETY: `wallpaper_pixels` mapped them, page-aligned, from fresh
        // frames overlapping nothing, and never unmaps them. The renderer
        // reads them; only this function, on the painter, writes them.
        unsafe {
            renderer.attach_surface(
                surface::WALLPAPER,
                pixels.as_ptr(),
                info.width,
                info.height,
            )
        }
        .is_ok()
    }
}

/// Where the wallpaper's pixels live: past the glass scratch.
const WALLPAPER_BASE: u64 = GLASS_SCRATCH_BASE + BACK_BUFFER_MAX as u64;

/// The wallpaper's pixels, mapped the first time they are asked for.
fn wallpaper_pixels(info: &SurfaceInfo) -> Option<&'static mut [u32]> {
    static MAPPED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
    let pixels = info.width as usize * info.height as usize;
    if !MAPPED.load(core::sync::atomic::Ordering::Acquire) {
        map_ram(WALLPAPER_BASE, pixels * 4)?;
        MAPPED.store(true, core::sync::atomic::Ordering::Release);
    }
    // SAFETY: mapped above, writable, for `pixels` words, and only the
    // painter ever asks for them, one borrow at a time.
    Some(unsafe { core::slice::from_raw_parts_mut(WALLPAPER_BASE as *mut u32, pixels) })
}

/// The GPU driver's endpoint, the capabilities it is given, and the memory
/// it draws into, as bootstrap holds them.
const GPU_ENDPOINT: cap::CapPtr = 25;
const GPU_DEVICE: cap::CapPtr = 26;
const GPU_IRQ: cap::CapPtr = 27;
const GPU_QUEUE: cap::CapPtr = 28;
const GPU_SCREEN: cap::CapPtr = 29;
const GPU_SHARED: cap::CapPtr = 30;
const GPU_ATLAS: cap::CapPtr = 31;
const GPU_SCRATCH: cap::CapPtr = 62;
/// The device's BARs, at `GPU_BARS + n`.
const GPU_BARS: cap::CapPtr = 32;
/// A read-only copy of the screen memory, to check what that forbids.
const GPU_SCREEN_READ: cap::CapPtr = 38;

fn gpu_check(name: &str, ok: bool) {
    check("gpu", name, ok);
}

/// What the GPU checks need after the first frame.
struct Gpu {
    screen: usize,
    line: Option<usize>,
}

static GPU: SpinLock<Option<Gpu>> = SpinLock::new(None);

/// Start a display driver in ring 3, if there is a device for one.
///
/// A virtio GPU and the program to drive it. On a machine with neither --
/// any machine but an emulator, today -- this says so and the compositor
/// draws on the firmware's framebuffer as it always has. The GPU is never
/// required.
fn start_gpu() -> Option<remote::RemoteRenderer> {
    use cap::{CapError, Rights};
    use corrode_abi::gpu;

    let (index, found) = pci::find(|device| {
        device.header.vendor == gpu::VIRTIO_VENDOR && device.header.device == gpu::VIRTIO_GPU
    })?;
    println!(
        "gpu        : virtio GPU at {}, starting its driver in ring 3",
        found.address
    );

    // On this CPU: the compositor calls it every frame, and a call to a
    // task on the same core switches straight to it.
    let driver = modules::find("virtio-gpu")
        .and_then(|module| task::spawn_program_on("virtio-gpu", module.bytes, cpu::index()).ok());
    let Some(driver) = driver else {
        gpu_check("load the driver from a module", false);
        return None;
    };

    let line = task::cpu_of(driver).and_then(|cpu| irq::create(index, 0, cpu));
    let atlas_pages = (gpu::ATLAS_WIDTH * gpu::ATLAS_HEIGHT) as usize / 4096;
    let queue = memory::create(gpu::QUEUE_PAGES, false);
    let screen = memory::create(gpu::SCREEN_PAGES, true);
    let shared = memory::create(gpu::SHARED_PAGES, true);
    let atlas = memory::create(atlas_pages, false);
    // Glass and a wallpaper, if there is memory for them: the driver works
    // without, as plainly as before.
    let scratch = memory::create(gpu::SCRATCH_PAGES, false);
    let (Some(queue), Some(screen), Some(shared), Some(atlas)) = (queue, screen, shared, atlas)
    else {
        gpu_check("make the driver's memory", false);
        return None;
    };

    let minted = cap::mint(
        0,
        GPU_ENDPOINT,
        cap::Object::Endpoint(ipc::Endpoint::new()),
        Rights::ALL,
    )
    .is_ok()
        && cap::mint(0, GPU_DEVICE, cap::Object::PciDevice(index), Rights::ALL).is_ok()
        && cap::mint(0, GPU_QUEUE, cap::Object::Memory(memory::hold(queue)), Rights::ALL).is_ok()
        && cap::mint(0, GPU_SCREEN, cap::Object::Memory(memory::hold(screen)), Rights::ALL).is_ok()
        && cap::mint(0, GPU_SHARED, cap::Object::Memory(memory::hold(shared)), Rights::ALL).is_ok()
        && cap::mint(0, GPU_ATLAS, cap::Object::Memory(memory::hold(atlas)), Rights::ALL).is_ok()
        && line.is_none_or(|line| {
            cap::mint(0, GPU_IRQ, cap::Object::Interrupt(line), Rights::ALL).is_ok()
        });
    gpu_check("mint the device, its interrupt and memory", minted);

    // The rules for memory, from this side, before the driver has any.
    gpu_check(
        "memory gives up physical addresses only with WRITE",
        cap::copy(GPU_SCREEN, GPU_SCREEN_READ, Rights::READ) == Ok(Rights::READ)
            && memory::physical(GPU_SCREEN_READ, 0) == Err(CapError::InsufficientRights)
            && memory::physical(GPU_SCREEN, 0) == Ok(memory::frame_of(screen, 0).unwrap_or(1)),
    );
    gpu_check(
        "and only for pages it covers",
        memory::physical(GPU_SCREEN, gpu::SCREEN_PAGES as u64) == Err(CapError::Invalid),
    );

    let mut granted = cap::grant(driver, GPU_ENDPOINT, gpu::SERVE, Rights::READ).is_ok()
        && cap::grant(driver, LOG_ENDPOINT, gpu::LOG, Rights::WRITE).is_ok()
        && cap::grant(driver, GPU_DEVICE, gpu::DEVICE, Rights::READ_WRITE).is_ok()
        && cap::grant(driver, GPU_QUEUE, gpu::QUEUE, Rights::READ_WRITE).is_ok()
        && cap::grant(driver, GPU_SCREEN, gpu::SCREEN, Rights::READ_WRITE).is_ok()
        && cap::grant(driver, GPU_SHARED, gpu::SHARED, Rights::READ).is_ok()
        && cap::grant(driver, GPU_ATLAS, gpu::ATLAS, Rights::READ_WRITE).is_ok()
        && cap::issue_to(
            driver,
            gpu::POOL,
            cap::Object::Pool(AtomicU64::new(gpu::POOL_PAGES)),
            Rights::READ_WRITE,
        )
        .is_ok();
    if let Some(scratch) = scratch {
        let minted = cap::mint(0, GPU_SCRATCH, cap::Object::Memory(memory::hold(scratch)), Rights::ALL);
        let given = minted.and_then(|_| cap::grant(driver, GPU_SCRATCH, gpu::SCRATCH, Rights::READ_WRITE));
        if let Err(error) = given {
            println!("gpu        : glass scratch not given: {error:?}");
        }
        granted &= given.is_ok();
    } else {
        println!("gpu        : no memory for glass -- it will be a plain veil");
    }
    if line.is_some() {
        granted &= cap::grant(driver, GPU_IRQ, gpu::IRQ, Rights::READ).is_ok();
    }
    let mut bars = 0;
    for bar in 0..6u8 {
        if let Some(region) = pci::region_of(index, bar) {
            let slot = GPU_BARS + bar as usize;
            granted &= cap::mint(0, slot, cap::Object::DeviceMemory(region), Rights::ALL).is_ok()
                && cap::grant(driver, slot, gpu::BARS + bar as usize, Rights::READ_WRITE).is_ok();
            bars += 1;
        }
    }
    let expected = 8 + bars + line.map_or(0, |_| 1) + scratch.map_or(0, |_| 1);
    gpu_check(
        "the driver holds its device, its memory, and nothing else",
        granted && cap::slots_used(driver) == Some(expected),
    );
    start_all(&[Some(driver)]);

    match remote::RemoteRenderer::connect(GPU_ENDPOINT, shared) {
        Ok(renderer) => {
            let info = renderer.surface_info();
            println!(
                "gpu        : the driver drives {}x{}, pitch {}, on {} display(s)",
                info.width, info.height, info.pitch, renderer.displays
            );
            gpu_check("the driver set the device up and reported a mode", true);
            *GPU.lock() = Some(Gpu { screen, line });
            gpu3d::start(GPU_ENDPOINT, grants::task_id());
            Some(renderer)
        }
        Err(error) => {
            println!("gpu        : the driver could not start: {error:?}");
            gpu_check("the driver set the device up and reported a mode", false);
            None
        }
    }
}

/// After the first frame: did it reach the device?
///
/// The kernel cannot see the host's window, so it looks at the next best
/// thing -- the memory the driver drew into, which is what the device
/// copies to the host -- and at whether the device ever interrupted to say
/// it had done a copy. `./corrode screenshot GPU=virtio` shows the rest.
fn gpu_first_frame_checks() {
    let Some(Gpu { screen, line }) = GPU.lock().take() else {
        return;
    };
    let Some((pixels, len)) = memory::in_kernel(screen) else {
        return;
    };
    let read = |offset: usize| {
        if offset + 4 > len {
            return 0;
        }
        // SAFETY: inside the kernel's mapping of the screen memory, which
        // stays for good. The driver may be drawing; a read by value is a
        // snapshot, which is all this asks for.
        unsafe { pixels.add(offset).cast::<u32>().read_volatile() }
    };
    // The top left marker is white and the background just inside it is
    // the boot screen's dark blue-grey.
    let white = Color::WHITE;
    let corner = read(0) & 0x00ff_ffff;
    gpu_check(
        "ring 3 drew the first frame into the device's memory",
        corner == PixelFormat::XRGB8888.pack(white),
    );
    gpu_check(
        "and the device interrupted when it had copied it",
        line.is_some_and(|line| irq::total(line) > 0),
    );
}

/// Wrap the firmware framebuffer in the software renderer, if we got one.
fn init_renderer() -> Option<Screen> {
    if let Some(remote) = start_gpu() {
        return Some(Screen::Remote(remote));
    }
    init_software_renderer().map(|renderer| Screen::Software(alloc::boxed::Box::new(renderer)))
}

/// The software renderer on the firmware's framebuffer.
fn init_software_renderer() -> Option<SoftwareRenderer> {
    let fb = limine::FRAMEBUFFER.response.get()?.first()?;

    if fb.memory_model != limine::MEMORY_MODEL_RGB {
        println!("framebuffer: unsupported memory model {}", fb.memory_model);
        return None;
    }

    let info = SurfaceInfo {
        width: fb.width as u32,
        height: fb.height as u32,
        pitch: fb.pitch as u32,
        format: PixelFormat {
            bits_per_pixel: fb.bpp,
            red_mask_size: fb.red_mask_size,
            red_shift: fb.red_mask_shift,
            green_mask_size: fb.green_mask_size,
            green_shift: fb.green_mask_shift,
            blue_mask_size: fb.blue_mask_size,
            blue_shift: fb.blue_mask_shift,
        },
    };

    // SAFETY: Limine maps the framebuffer and reports its true geometry, so
    // `pitch * height` bytes from `address` are writable. Nothing else in the
    // kernel touches those pixels -- this is the only renderer we construct, and
    // it is never dropped -- so exclusive ownership holds for all of time.
    let mut renderer = match unsafe { SoftwareRenderer::new(fb.address, info) } {
        Ok(renderer) => renderer,
        Err(err) => {
            println!("framebuffer: rejected by backend: {:?}", err);
            return None;
        }
    };

    println!(
        "framebuffer: {}x{} pitch={} {}bpp",
        info.width, info.height, info.pitch, info.format.bits_per_pixel
    );

    match map_back_buffer(&info) {
        Some(back) => {
            // SAFETY: `map_back_buffer` mapped `back_buffer_len` writable
            // bytes there from frames fresh off the allocator, so they overlap
            // nothing, the framebuffer included. The mapping is never removed
            // and this renderer is the only thing given the address.
            unsafe { renderer.attach_back_buffer(back) };
            println!(
                "backbuffer : {} KiB at {:p}, the screen is only ever written",
                SoftwareRenderer::back_buffer_len(&info) / 1024,
                back
            );
        }
        // Still correct, just not pretty: a repaint is visible while it
        // happens, and blending reads video memory.
        None => println!("backbuffer : none -- drawing straight onto the screen"),
    }

    match map_glass_scratch(&info) {
        Some(scratch) => {
            println!("glass      : {} KiB to blur in", scratch.len() * 4 / 1024);
            renderer.attach_glass_scratch(scratch);
        }
        None => println!("glass      : no room to blur in -- panes are a plain veil"),
    }

    // Somewhere to keep stencils -- text, for now. Off the kernel heap, and
    // never freed: the renderer holds it for as long as there is a screen.
    let atlas = alloc::vec![0u8; (ATLAS_WIDTH * ATLAS_HEIGHT) as usize];
    renderer.attach_mask_atlas(atlas.leak(), ATLAS_WIDTH);
    println!(
        "mask atlas : {}x{}, {} KiB",
        ATLAS_WIDTH,
        ATLAS_HEIGHT,
        ATLAS_WIDTH * ATLAS_HEIGHT / 1024
    );

    Some(renderer)
}

/// The mask atlas: room for the boot screen's two lines of text, and the
/// desktop's stencils. The same size as the GPU driver's.
const ATLAS_WIDTH: u32 = corrode_abi::gpu::ATLAS_WIDTH;
const ATLAS_HEIGHT: u32 = corrode_abi::gpu::ATLAS_HEIGHT;

/// Where the back buffer is mapped: a gigabyte above the heap, in the same
/// PML4 slot. That slot is populated before any user address space is forked,
/// so pages added under it now appear in every space at once.
const BACK_BUFFER_BASE: u64 = mm::heap::HEAP_START as u64 + (1 << 30);

/// Largest back buffer we will map. A 4K screen needs 32 MiB.
const BACK_BUFFER_MAX: usize = 64 << 20;

/// Frames that must be left over after the back buffer has taken its share.
/// It is a nicety; tasks and their stacks are not.
const BACK_BUFFER_RESERVE: usize = 1024;

/// Map ordinary RAM to compose frames in.
fn map_back_buffer(info: &SurfaceInfo) -> Option<*mut u8> {
    map_ram(BACK_BUFFER_BASE, SoftwareRenderer::back_buffer_len(info))
}

/// Where glass works: just past the largest back buffer.
const GLASS_SCRATCH_BASE: u64 = BACK_BUFFER_BASE + BACK_BUFFER_MAX as u64;

/// Map the renderer room for glass to blur in: three screens of pixels, so
/// a pane as large as the screen still fits, and a line over.
fn map_glass_scratch(info: &SurfaceInfo) -> Option<&'static mut [u32]> {
    let pixels = 3 * info.width as usize * info.height as usize + 4096;
    let base = map_ram(GLASS_SCRATCH_BASE, pixels * 4)?;
    // SAFETY: `map_ram` mapped `pixels * 4` writable bytes there from frames
    // fresh off the allocator, overlapping nothing, and the mapping is never
    // removed. This slice is the only way to them.
    Some(unsafe { core::slice::from_raw_parts_mut(base.cast::<u32>(), pixels) })
}

/// Map `bytes` of fresh RAM at `base`, writable, never executable.
fn map_ram(base: u64, bytes: usize) -> Option<*mut u8> {
    if bytes == 0 || bytes > BACK_BUFFER_MAX {
        return None;
    }
    let pages = bytes.div_ceil(4096);

    // Checked up front so that running out half way, which would strand the
    // frames already taken, does not happen in practice. One table per 512
    // pages, plus the two levels above.
    let (free, _) = mm::frame::stats();
    if free < pages + pages / 512 + 2 + BACK_BUFFER_RESERVE {
        return None;
    }

    for i in 0..pages as u64 {
        let frame = mm::frame::alloc()?;
        let mapped = mm::paging::with_kernel_mapper(|mapper| {
            mapper.map_4k(
                base + i * 4096,
                frame.addr(),
                mm::paging::WRITABLE | mm::paging::NO_EXECUTE | mm::paging::GLOBAL,
            )
        });
        if mapped != Some(true) {
            return None;
        }
    }
    Some(base as *mut u8)
}

/// Side of the white corner markers.
///
/// The markers are a deliberate diagnostic -- if pitch handling is ever wrong
/// they land in the wrong place, which is obvious at a glance.
const MARKER: u32 = 16;
const BLOCK_WIDTH: u32 = 96;
const STRIP_HEIGHT: u32 = 28;

/// How solid the veil gets, out of 255.
const VEIL_OPACITY: i32 = 150;
/// How far below its resting place the veil starts and ends.
const VEIL_DROP: i32 = 28;
const VEIL_FADE_MS: u32 = 320;

/// How the block gets to its next resting place.
#[derive(Clone, Copy)]
enum Move {
    /// From wherever it is, at whatever speed it is doing.
    Spring(Spring),
    /// Over a fixed number of milliseconds.
    Ease(u32, Ease),
}

#[derive(Clone, Copy)]
enum Act {
    /// Send the block to one side.
    Block { right: bool, how: Move },
    /// Bring the veil in, or take it away.
    Veil { shown: bool },
}

struct Step {
    at_ms: u64,
    act: Act,
}

/// What the screen does, on repeat.
///
/// The two block steps 180 ms apart are deliberate: the block is sent back
/// while still in flight, which is the case a stepped or restarted animation
/// gets visibly wrong. The veil arrives and leaves while the block is moving
/// underneath it, so every one of its frames blends over something different.
const SCRIPT: [Step; 6] = [
    Step {
        at_ms: 400,
        act: Act::Block {
            right: true,
            how: Move::Spring(Spring::BOUNCY),
        },
    },
    Step {
        at_ms: 1500,
        act: Act::Veil { shown: true },
    },
    Step {
        at_ms: 2200,
        act: Act::Block {
            right: false,
            how: Move::Ease(600, Ease::STANDARD),
        },
    },
    Step {
        at_ms: 3600,
        act: Act::Block {
            right: true,
            how: Move::Spring(Spring::SMOOTH),
        },
    },
    Step {
        at_ms: 3780,
        act: Act::Block {
            right: false,
            how: Move::Spring(Spring::BOUNCY),
        },
    },
    Step {
        at_ms: 4300,
        act: Act::Veil { shown: false },
    },
];
const SCRIPT_MS: u64 = 6000;

/// Draw `text` into the next free rows of the mask atlas and say where it
/// went. `None` if it does not fit or the renderer has no atlas, in which
/// case the screen simply goes without that line.
fn upload_label(
    renderer: &mut impl Renderer,
    shelf: &mut u32,
    text: &str,
    style: Style,
) -> Option<Rect> {
    let extent = corrode_text::measure(text, style);
    if extent.width > ATLAS_WIDTH || *shelf + extent.height > ATLAS_HEIGHT {
        return None;
    }

    // The text engine draws into bytes it is handed and the renderer copies
    // them into memory it owns. Neither knows the other exists.
    let mut coverage = alloc::vec![0u8; extent.area()];
    corrode_text::draw(
        text,
        style,
        &mut Coverage::new(&mut coverage, extent.width as usize),
    );

    let at = Rect::new(0, *shelf as i32, extent.width, extent.height);
    renderer.upload_mask(at, &coverage).ok()?;
    *shelf += extent.height;
    Some(at)
}

/// How far below its resting place a line of text starts.
const TEXT_RISE: i32 = 18;

/// A line of text centred on the screen with its top at `y`, which fades in
/// and rises into place starting at `at`.
fn label_layer(screen: Rect, src: Rect, y: i32, color: Color, at: u64) -> Layer {
    let x = (screen.width as i32 - src.width as i32) / 2;
    let mut layer = Layer::mask(x, y + TEXT_RISE, src, color);
    layer.opacity = Animation::ease(at, 700, Fx::ZERO, Fx::from_int(255), Ease::Out);
    layer.y = Animation::spring(
        at,
        Fx::from_int(y + TEXT_RISE),
        Fx::from_int(y),
        Velocity::ZERO,
        Spring::SMOOTH,
    );
    layer
}

/// The boot screen: a background, the rust bar and the name above it, four
/// corner markers, a block that crosses the screen, and a translucent veil
/// that fades in over part of it and out again.
///
/// Nothing here advances per frame. Every moving quantity is a formula held by
/// a layer in the scene, and the scene works out what went stale.
struct Stage {
    /// Room for a full house: seven layers a window (shadow, frame, three
    /// buttons, title, body) for each of the renderer's 31 window surfaces,
    /// and the dock, the bar and the rest around them.
    scene: alloc::boxed::Box<Scene<320>>,
    block: LayerId,
    veil: LayerId,
    /// Where the veil rests when it is showing.
    veil_y: i32,
}

impl Stage {
    fn new(renderer: &mut impl Renderer, now: u64) -> Option<Self> {
        let info = &renderer.surface_info();
        let mut scene = Scene::boxed(info, BACKGROUND);
        let (width, height) = (info.width, info.height);
        let middle = (height / 2) as i32;
        let full_bar = (height / 8).max(1) as i32;

        // The bar opens from the middle. Its top edge and its height are two
        // springs with the same constants, so the centre holds still: the
        // spring equation is linear, and y = middle - height / 2 throughout.
        let mut bar = Layer::solid(Rect::new(0, middle, width, 0), RUST);
        let open = |from: i32, to: i32| {
            Animation::spring(
                now,
                Fx::from_int(from),
                Fx::from_int(to),
                Velocity::ZERO,
                Spring::BOUNCY,
            )
        };
        bar.height = open(0, full_bar);
        bar.y = open(middle, middle - full_bar / 2);
        scene.add(bar)?;

        let right = width.saturating_sub(MARKER) as i32;
        let bottom = height.saturating_sub(MARKER) as i32;
        for (x, y) in [(0, 0), (right, 0), (0, bottom), (right, bottom)] {
            scene.add(Layer::solid(Rect::new(x, y, MARKER, MARKER), Color::WHITE))?;
        }

        let block_y = middle + full_bar / 2 + 48;
        let block = scene.add(Layer::solid(
            Rect::new(0, block_y, BLOCK_WIDTH, STRIP_HEIGHT),
            Color::WHITE,
        ))?;

        // Over the lower half of the bar and the block's track, so it has
        // three different things underneath it, one of them moving.
        let veil_y = middle - full_bar / 4;
        let veil_bottom = block_y + STRIP_HEIGHT as i32 + 24;
        let mut veil = Layer::solid(
            Rect::new(
                (width / 3) as i32,
                veil_y + VEIL_DROP,
                width / 3,
                (veil_bottom - veil_y).max(0) as u32,
            ),
            VEIL,
        );
        veil.opacity = Animation::rest(Fx::ZERO);
        let veil = scene.add(veil)?;

        // The name, once the bar has opened, and a caption after it. Text is
        // a layer like any other: the same formulas move it and fade it.
        let mut shelf = 0;
        let screen = scene.screen();
        let title = Style::px((height / 8).clamp(24, 144)).weight(Weight::Bold);
        if let Some(src) = upload_label(renderer, &mut shelf, "CorrodeOS", title) {
            let y = middle - full_bar / 2 - src.height as i32 - 24;
            scene.add(label_layer(screen, src, y, TITLE, now + 500_000_000))?;
        }
        let caption = concat!("capability microkernel - v", env!("CARGO_PKG_VERSION"));
        if let Some(src) = upload_label(renderer, &mut shelf, caption, Style::px(20)) {
            let y = height as i32 - 96;
            scene.add(label_layer(screen, src, y, CAPTION, now + 1_100_000_000))?;
        }

        Some(Self {
            scene,
            block,
            veil,
            veil_y,
        })
    }

    /// Carry out one step of the script, starting at `at` -- the instant the
    /// script called for, not whenever this loop happened to wake up and
    /// notice.
    fn go(&mut self, step: &Step, at: u64) {
        match step.act {
            Act::Block { right, how } => {
                let travel = self.scene.screen().width.saturating_sub(BLOCK_WIDTH) as i32;
                let to = Fx::from_int(if right { travel } else { 0 });
                if let Some(block) = self.scene.layer_mut(self.block) {
                    block.x = match how {
                        Move::Spring(spring) => block.x.retarget(at, to, spring),
                        Move::Ease(ms, ease) => {
                            Animation::ease(at, ms, block.x.sample(at).value, to, ease)
                        }
                    };
                }
            }
            Act::Veil { shown } => {
                // Two formulas at once: opacity along a curve with a fixed
                // duration, position on a spring. Neither knows about the
                // other, and neither is told when the other finishes.
                let (opacity, y, ease) = if shown {
                    (VEIL_OPACITY, self.veil_y, Ease::Out)
                } else {
                    (0, self.veil_y + VEIL_DROP, Ease::In)
                };
                if let Some(veil) = self.scene.layer_mut(self.veil) {
                    veil.opacity = Animation::ease(
                        at,
                        VEIL_FADE_MS,
                        veil.opacity.sample(at).value,
                        Fx::from_int(opacity),
                        ease,
                    );
                    veil.y = veil.y.retarget(at, Fx::from_int(y), Spring::SNAPPY);
                }
            }
        }
    }
}

/// The window's size, in pixels.
const WINDOW_WIDTH: u32 = 256;
const WINDOW_HEIGHT: u32 = 192;
/// Rows at the bottom of the window that its client keeps redrawing.
const WINDOW_STRIP: u32 = 16;
/// How far in from the screen's top-right corner the window rests.
const WINDOW_MARGIN: i32 = 48;
/// How far below its resting place the window starts.
const WINDOW_RISE: i32 = 40;

/// Bootstrap's capability to the window's surface, with every right.
const BOOT_SURFACE: cap::CapPtr = 14;
/// A read-only copy of it, to check what read-only forbids.
const BOOT_SURFACE_READ: cap::CapPtr = 15;
/// The painter's one capability: the surface, to draw on and not to pass on.
const PAINTER_SURFACE: cap::CapPtr = 0;

/// The painter's clock is the timestamp counter shifted down by this much:
/// about a hundred columns a second on a 3 GHz machine.
const PAINTER_RATE: u32 = 25;
const STRIP_BRIGHT: u32 = 0x00f2_eee8;
const STRIP_DARK: u32 = 0x0040_1a08;

/// A pixel of the painter's picture the kernel looks at, and what it should
/// find there: `v = x ^ y`, as red `v`, green `v / 2`, blue `v / 8`.
const PROBE: (u32, u32) = (200, 77);
const PROBE_PIXEL: u32 = {
    let v = (PROBE.0 ^ PROBE.1) & 0xff;
    (v << 16) | ((v >> 1) << 8) | (v >> 3)
};

fn window_check(name: &str, ok: bool) {
    check("window", name, ok);
}

/// A program in **ring 3** that draws a window.
///
/// It holds one capability, to a surface, and no other way to affect
/// anything. It asks where the surface is, draws a picture into it, says so,
/// and from then on keeps a strip along the bottom moving -- writing a column
/// or two at a time and committing exactly those.
///
/// Where the strip has got to is a function of the timestamp counter, not a
/// count of times round the loop: scheduled late, it draws the columns it
/// missed in one go rather than falling behind. The window's place on the
/// screen is none of its business. The compositor springs it into view and
/// could move it anywhere without this task being scheduled at all.
#[unsafe(naked)]
extern "C" fn user_painter() {
    core::arch::naked_asm!(
        // Where are my pixels? The kernel answers; we never tell it.
        "mov rax, {map}",
        "mov rdi, {surface}",
        "int {gate}",
        "test rax, rax",
        "jnz 9f",
        "mov rbx, rdx", // base
        "mov r12, r10", // width
        "mov r13, r8",  // height
        "mov r14, r9",  // bytes from one row to the next

        // The picture: v = x ^ y, in rust.
        "xor r8d, r8d",
        "mov rdi, rbx",
        "2:",
        "xor ecx, ecx",
        "3:",
        "mov eax, ecx",
        "xor eax, r8d",
        "and eax, 0xff",
        "mov edx, eax",
        "shl edx, 16",
        "mov esi, eax",
        "shr esi, 1",
        "shl esi, 8",
        "or edx, esi",
        "shr eax, 3",
        "or edx, eax",
        "mov [rdi + rcx * 4], edx",
        "inc ecx",
        "cmp ecx, r12d",
        "jb 3b",
        "add rdi, r14",
        "inc r8d",
        "cmp r8d, r13d",
        "jb 2b",

        // All of it is new.
        "mov rax, {commit}",
        "mov rdi, {surface}",
        "xor esi, esi",
        "xor edx, edx",
        "mov r10, r12",
        "mov r8, r13",
        "int {gate}",

        // r15 counts columns drawn. Start from now.
        "rdtsc",
        "shl rdx, 32",
        "or rax, rdx",
        "shr rax, {rate}",
        "mov r15, rax",

        // How many columns should there have been by now?
        "4:",
        "rdtsc",
        "shl rdx, 32",
        "or rax, rdx",
        "shr rax, {rate}",
        "mov rbp, rax",
        "cmp r15, rbp",
        "jae 8f",
        // More than a whole strip behind: the oldest are already overdrawn.
        "mov rax, rbp",
        "sub rax, r15",
        "cmp rax, r12",
        "jbe 5f",
        "mov r15, rbp",
        "sub r15, r12",
        "5:",
        "mov r9, r15",

        // Column c is at x = c mod width, and each pass along the strip
        // alternates between the two colours.
        "6:",
        "mov rax, r15",
        "xor edx, edx",
        "div r12",
        "mov ecx, {bright}",
        "mov esi, {dark}",
        "test al, 1",
        "cmovnz ecx, esi",
        "mov rax, r13",
        "sub rax, {strip}",
        "imul rax, r14",
        "add rax, rbx",
        "lea rdi, [rax + rdx * 4]",
        "mov eax, {strip}",
        "7:",
        "mov [rdi], ecx",
        "add rdi, r14",
        "dec eax",
        "jnz 7b",
        "inc r15",
        "cmp r15, rbp",
        "jb 6b",

        // Say what changed and no more: the columns just drawn, or the
        // whole strip if they ran off its end and round.
        "mov rax, r9",
        "xor edx, edx",
        "div r12",
        "mov rsi, rdx",
        "mov r10, rbp",
        "sub r10, r9",
        "lea rax, [rsi + r10]",
        "cmp rax, r12",
        "jbe 12f",
        "xor esi, esi",
        "mov r10, r12",
        "12:",
        "mov rdx, r13",
        "sub rdx, {strip}",
        "mov r8, {strip}",
        "mov rax, {commit}",
        "mov rdi, {surface}",
        "int {gate}",

        "8:",
        "mov rax, {yield_op}",
        "int {gate}",
        "jmp 4b",

        // No surface, so nothing to do and no way to say so.
        "9:",
        "mov rax, {yield_op}",
        "int {gate}",
        "jmp 9b",

        map = const syscall::SYS_MAP,
        commit = const syscall::SYS_COMMIT,
        yield_op = const syscall::SYS_YIELD,
        gate = const vectors::SYSCALL,
        surface = const PAINTER_SURFACE,
        rate = const PAINTER_RATE,
        strip = const WINDOW_STRIP,
        bright = const STRIP_BRIGHT,
        dark = const STRIP_DARK,
    )
}

/// A window: a surface, the ring 3 task drawing in it, and -- once that task
/// has drawn something -- the layer showing it.
struct Window {
    surface: usize,
    client: usize,
    layer: Option<LayerId>,
    /// Whether a commit after the first has been looked at yet.
    seen_update: bool,
}

impl Window {
    /// Make a surface, show it to the renderer, and start a task that holds
    /// a capability to it and nothing else.
    fn open(screen: &mut Screen) -> Option<Self> {
        use cap::{CapError, Rights};

        let surface = surface::create(WINDOW_WIDTH, WINDOW_HEIGHT)?;
        let (_, width, height) = surface::pixels(surface)?;

        window_check(
            "mint a Surface capability into slot 14",
            cap::mint(0, BOOT_SURFACE, cap::Object::Surface(surface), Rights::ALL).is_ok(),
        );
        if !screen.show_surface(surface, BOOT_SURFACE) {
            println!("window     : the renderer would not take the surface");
            return None;
        }

        // The rules, tried from this side before anybody else holds it.
        let whole = Rect::new(0, 0, width, height);
        window_check(
            "a kernel task has nowhere to map a surface",
            surface::map(BOOT_SURFACE).err() == Some(CapError::NoSpace),
        );
        window_check(
            "a read-only surface capability cannot commit",
            cap::copy(BOOT_SURFACE, BOOT_SURFACE_READ, Rights::READ) == Ok(Rights::READ)
                && surface::commit(BOOT_SURFACE_READ, whole) == Err(CapError::InsufficientRights),
        );
        window_check(
            "a Frame capability is not a surface",
            surface::commit(8, whole) == Err(CapError::WrongType),
        );
        window_check(
            "a commit outside the surface claims nothing",
            surface::commit(BOOT_SURFACE, Rect::new(width as i32, 0, 50, 50)).is_ok()
                && surface::take_redrawn(surface).is_none(),
        );
        window_check(
            "a commit is clipped to the surface",
            surface::commit(BOOT_SURFACE, Rect::new(-10, -10, 20, 20)).is_ok()
                && surface::take_redrawn(surface) == Some(Rect::new(0, 0, 10, 10)),
        );

        let client = task::spawn_user("painter", user_painter)?;
        window_check(
            "grant the painter a surface to draw on, not pass on",
            cap::grant(client, BOOT_SURFACE, PAINTER_SURFACE, Rights::READ_WRITE)
                == Ok(Rights::READ_WRITE)
                && cap::slots_used(client) == Some(1),
        );
        start_all(&[Some(client)]);

        Some(Self {
            surface,
            client,
            layer: None,
            seen_update: false,
        })
    }

    /// Take whatever the client has committed since the last look.
    ///
    /// The first commit is what puts the window on the screen: until a
    /// client has drawn something there is nothing to show, so an empty
    /// window is never seen. Every later one becomes damage to that layer.
    fn poll<const N: usize>(&mut self, scene: &mut Scene<N>, now: u64) {
        let Some(redrawn) = surface::take_redrawn(self.surface) else {
            return;
        };
        let Some((base, width, height)) = surface::pixels(self.surface) else {
            return;
        };

        if let Some(layer) = self.layer {
            if !self.seen_update {
                self.seen_update = true;
                let strip = Rect::new(0, (height - WINDOW_STRIP) as i32, width, WINDOW_STRIP);
                window_check(
                    "a later commit names only what was redrawn",
                    strip.contains(&redrawn),
                );
            }
            scene.damage(layer, redrawn);
            return;
        }

        window_check(
            "the painter's first commit is its whole surface",
            redrawn == Rect::new(0, 0, width, height),
        );
        // SAFETY: PROBE is inside the surface, whose pixels are mapped
        // readable at `base` for good. Read by value: ring 3 may be writing.
        let probe = unsafe {
            base.add((PROBE.1 * width + PROBE.0) as usize)
                .read_volatile()
        };
        window_check(
            "the kernel reads the pixels ring 3 wrote",
            probe == PROBE_PIXEL,
        );
        let theirs = task::space_of(self.client)
            .and_then(|space| space.translate(surface::user_address(self.surface)));
        window_check(
            "both are looking at the same memory",
            theirs.is_some() && theirs == surface::frame_of(self.surface, 0),
        );

        let screen = scene.screen();
        let x = screen.width as i32 - width as i32 - WINDOW_MARGIN;
        let mut layer = Layer::surface(
            x,
            WINDOW_MARGIN + WINDOW_RISE,
            self.surface as u32,
            width,
            height,
        );
        layer.opacity = Animation::ease(now, 400, Fx::ZERO, Fx::from_int(255), Ease::Out);
        layer.y = Animation::spring(
            now,
            Fx::from_int(WINDOW_MARGIN + WINDOW_RISE),
            Fx::from_int(WINDOW_MARGIN),
            Velocity::ZERO,
            Spring::SMOOTH,
        );
        self.layer = scene.add(layer);
    }
}

/// How long the boot screen shows before the desktop fades in over it.
const DESKTOP_DELAY_MS: u64 = 1200;

/// Paint what moved, then sleep until the next interrupt.
///
/// There is no animation task behind this and no frame timer. The loop wakes
/// on the scheduling tick the kernel already takes, asks the formulas where
/// things are at the current nanosecond, and writes only the pixels that
/// answer changed.
fn render_loop(renderer: &mut Screen) -> ! {
    // The disk first: if it keeps the root directory sealed, the boot
    // medium's files are not read at all.
    let disk = store::start();
    if disk && vault::probe() {
        vault::self_check();
        // The painter is not Settings: it may not set a passcode, whatever
        // it sends.
        let painter = task::current_id().unwrap_or(0);
        let refused = change_passcode(painter, corrode_abi::window::PASSCODE_SET, [0x3131_3131_3131_3131; 4]);
        check("vault", "only Settings may change the passcode", refused == [0; 4]);
    }
    look::load();
    // A theme kept from an earlier boot wins over the file: it is what was
    // last picked.
    if disk {
        if let Some(theme) = store::load() {
            look::set(theme);
            look::set_kept();
        }
    }
    give_files();
    rtc::init();
    let Some(mut stage) = Stage::new(renderer, time::now_ns()) else {
        println!("scene      : no room for the boot screen's layers");
        idle_loop()
    };
    let mut window = Window::open(renderer);
    if window.is_none() {
        println!("window     : none -- no memory for a surface or its task");
    }
    // The desktop comes up over the boot screen: the wallpaper fades in once
    // the name is on screen, and the boot screen's layers go once it is
    // covered.
    let theme = look::current();
    let mut seen_changes = look::changes();
    let mut wallpaper_layer = None;
    let boot: alloc::vec::Vec<LayerId> = stage.scene.ids().collect();
    let desktop_at = time::now_ns() + DESKTOP_DELAY_MS * 1_000_000;
    let fade = theme.ms(700);
    if renderer.show_wallpaper(&theme) {
        let screen = stage.scene.screen();
        let mut wallpaper = Layer::surface(
            0,
            0,
            surface::WALLPAPER,
            screen.width,
            screen.height,
        );
        wallpaper.opacity = Animation::ease(desktop_at, fade, Fx::ZERO, Fx::from_int(255), Ease::Out);
        wallpaper_layer = stage.scene.add(wallpaper);
        if wallpaper_layer.is_none() {
            println!("desktop    : no room for the wallpaper");
        }
    } else {
        println!("desktop    : no wallpaper on this renderer");
    }
    let mut retire_at = Some(desktop_at + fade as u64 * 1_000_000);
    let mut desk = input::Desk::new(renderer, &mut *stage.scene);
    // Both renderers can be shown a surface again at a new size: the
    // remote one's driver maps it afresh.
    desk.allow_resize(true);
    {
        let screen = stage.scene.screen();
        windows::set_screen(screen.width, screen.height);
    }
    start_panel();
    // A sealed root directory: the lock screen is the first thing shown.
    if vault::locked() {
        let asked = ipc::call(
            LAUNCHER_ENDPOINT,
            ipc::Message {
                label: corrode_abi::launcher::LAUNCH,
                words: [corrode_abi::launcher::LOCK, 0, 0, 0],
            },
            None,
            None,
        );
        if asked.is_err() {
            println!("vault      : no launcher to put the lock screen up");
        }
    }
    let screen = stage.scene.screen().area();

    // A renderer that fails paints nothing, which is what the counters below
    // would then show. The first failure is reported; a renderer that fails
    // every frame would otherwise fill the log.
    let mut failed = false;
    let mut frame =
        |stage: &mut Stage, renderer: &mut Screen, now| match stage.scene.frame(renderer, now) {
            Ok(painted) => painted,
            Err(error) => {
                if !failed {
                    println!("paint      : the renderer failed: {error:?}");
                    failed = true;
                }
                Painted::default()
            }
        };

    let start = time::now_ns();
    let first = frame(&mut stage, renderer, start);
    check(
        "scene check",
        "the first frame paints the whole screen",
        first.stale == screen,
    );
    check(
        "scene check",
        "asking again at the same instant paints nothing",
        frame(&mut stage, renderer, start) == Painted::default(),
    );
    gpu_first_frame_checks();
    println!();

    let mut cycle_start = start;
    let mut next_step = 0;

    let hz = TICK_HZ as u64;
    let mut next_report = 1u64;
    let (mut wakeups, mut painted, mut stale, mut drawn) = (0u64, 0u64, 0u64, 0u64);

    loop {
        let now = time::now_ns();

        // The wallpaper covers the boot screen now: take it away, and stop
        // its script, so nothing moves behind the desktop.
        if retire_at.is_some_and(|at| now >= at) {
            retire_at = None;
            for id in &boot {
                stage.scene.remove(*id);
            }
            if let Some(layer) = window.as_ref().and_then(|window| window.layer) {
                stage.scene.remove(layer);
            }
            desk.hide_line(&mut *stage.scene);
            println!("desktop    : up");
        }

        while retire_at.is_some() {
            let due = cycle_start + SCRIPT[next_step].at_ms * 1_000_000;
            if now < due {
                break;
            }
            stage.go(&SCRIPT[next_step], due);
            next_step += 1;
            if next_step == SCRIPT.len() {
                next_step = 0;
                cycle_start += SCRIPT_MS * 1_000_000;
            }
        }

        // Has the window's client drawn anything? One lock and a compare;
        // the client itself is not asked and need not be running.
        if let Some(window) = window.as_mut() {
            window.poll(&mut *stage.scene, now);
        }

        // Windows programs have asked for since the last look: shown to the
        // renderer, then given a place.
        for index in windows::take_new() {
            let Some((surface, ..)) = windows::shape(index) else {
                continue;
            };
            if renderer.show_surface(surface, WINDOW_SURFACES + surface) {
                desk.manage(renderer, index, &mut *stage.scene, now);
            } else {
                println!("desktop    : the renderer cannot show window {index}");
            }
        }

        // Title bars whose program has given them something new to say.
        for index in windows::take_retitled() {
            desk.retitle(renderer, index, &mut *stage.scene, now);
        }
        for (index, width, height) in windows::take_grown() {
            desk.grow(index, &mut *stage.scene, (width, height));
        }
        for index in windows::take_raised() {
            desk.raise(index, &mut *stage.scene, now);
        }

        // A new look, from Settings: a new wallpaper, and everything on it
        // restyled.
        let changes = look::changes();
        if changes != seen_changes {
            seen_changes = changes;
            let theme = look::current();
            if renderer.show_wallpaper(&theme) {
                if let Some(id) = wallpaper_layer {
                    let screen = stage.scene.screen();
                    stage
                        .scene
                        .damage(id, Rect::new(0, 0, screen.width, screen.height));
                }
            }
            desk.restyle(renderer, &mut *stage.scene, theme);
            println!("theme      : changed");
            store::save(&theme);
        }

        // What the keyboard and mouse have done since the last look.
        desk.poll(renderer, &mut *stage.scene, now);

        // Closed windows' surfaces, freed for the next window. Their layers
        // left the scene this poll and are painted away below; the renderer
        // forgets them now, so it never reads them again. Under the remote
        // renderer the driver holds them mapped, so they stay as they are.
        for resized in desk.take_resized() {
            if !renderer.show_surface(resized, WINDOW_SURFACES + resized) {
                println!("desktop    : the renderer cannot show surface {resized} resized");
            }
        }
        for closed in desk.take_closed() {
            if renderer.forget_surface(closed) {
                let _ = cap::delete(WINDOW_SURFACES + closed);
                surface::retire(closed);
            }
        }

        let result = frame(&mut stage, renderer, now);
        wakeups += 1;
        if result.stale > 0 {
            painted += 1;
            stale += result.stale;
            drawn += result.drawn;
        }

        // A few seconds of proof on serial, then stop cluttering the log.
        // Both counters are reported: the LAPIC timer is delivered by the local
        // APIC, the PIT by the I/O APIC, so if both advance then both delivery
        // paths work.
        let seconds = ticks() / hz;
        if seconds >= next_report && next_report <= 5 {
            report_timers(seconds);
            report_tasks();
            println!(
                "paint      : {} wakeups, {} painted, {} KiB shown, {} KiB drawn ({} KiB had each one repainted)",
                wakeups,
                painted,
                stale * 4 / 1024,
                drawn * 4 / 1024,
                wakeups * screen * 4 / 1024
            );
            next_report = seconds + 1;
        }

        // Nothing to do until the next tick.
        x86_64::halt();
    }
}

/// No framebuffer: still prove the timer is running.
fn idle_loop() -> ! {
    let hz = TICK_HZ as u64;
    let mut next_report = 1u64;
    loop {
        let seconds = ticks() / hz;
        if seconds >= next_report && next_report <= 5 {
            report_timers(seconds);
            next_report = seconds + 1;
        }
        x86_64::halt();
    }
}

/// Print both tick counters. Two independent sources advancing is the proof
/// that the LAPIC and the I/O APIC are each delivering.
fn report_timers(seconds: u64) {
    println!(
        "timer      : {}s -- lapic {} ticks, pit via ioapic {} ticks, {} across all cpus",
        seconds,
        lapic::ticks(),
        pit::ticks(),
        lapic::ticks_total()
    );

    // Per CPU as well as in total. A single number cannot distinguish four
    // cores ticking correctly from one core ticking four times as fast, and
    // "the other CPUs are alive" is exactly what needs proving here.
    print!("cpu ticks  :");
    for cpu in 0..smp::online() {
        print!(" cpu{}={}", cpu, lapic::ticks_on(cpu));
    }
    println!();
}

/// Deliberately take a page fault, to check the handler reports something
/// useful. Off by default -- it ends the boot.
#[cfg(feature = "fault-test")]
fn fault_test() {
    println!();
    println!("fault test : reading unmapped 0xdead0000");
    // SAFETY: none -- that is the entire point. This address is not mapped, so
    // the read is expected to trap into the #PF handler and never return.
    unsafe {
        core::ptr::read_volatile(0xdead_0000usize as *const u64);
    }
}

/// Put a ring 3 task in front of kernel memory and let it reach. The USER bit
/// is absent from every kernel mapping, so this must fault -- if it returns,
/// the ring boundary is decorative and everything above it is theatre.
///
/// Off by default: it ends the boot, which is the point.
#[cfg(feature = "user-test")]
fn user_fault_test() {
    println!();
    println!("user test  : ring 3 task reading a kernel address (should fault)");
    start_all(&[task::spawn_user("user-bomb", user_fault_program)]);
}

/// Try to write to `.text`. With W^X in force this must page-fault; if it
/// silently succeeds, the mapping is wrong and everything above is theatre.
#[cfg(feature = "wx-test")]
fn wx_test() {
    println!();
    println!("wx test    : writing to .text (should fault)");
    let target = kmain as *const () as *mut u8;
    // SAFETY: none intended -- this is expected to trap. If it returns, the
    // test has failed and we say so.
    unsafe {
        target.write_volatile(0x90);
    }
    println!("wx test    : FAILED -- .text was writable");
}

/// What the firmware left lit, if anything, as the bootloader describes it.
///
/// Printed first thing, so a machine whose screen stays dark still says why
/// in a log read some other way: no framebuffer at all, or one in a format
/// the screen log declines to draw on.
fn report_boot_framebuffer() {
    let Some(response) = limine::FRAMEBUFFER.response.get() else {
        println!("boot fb    : the bootloader gave no framebuffer");
        return;
    };
    let Some(fb) = response.first() else {
        println!(
            "boot fb    : {} framebuffer(s) reported, none usable",
            response.framebuffer_count
        );
        return;
    };
    println!(
        "boot fb    : {}x{} pitch {} {}bpp model {}, r {}@{} g {}@{} b {}@{}, at {:p}, {} reported",
        fb.width,
        fb.height,
        fb.pitch,
        fb.bpp,
        fb.memory_model,
        fb.red_mask_size,
        fb.red_mask_shift,
        fb.green_mask_size,
        fb.green_mask_shift,
        fb.blue_mask_size,
        fb.blue_mask_shift,
        fb.address,
        response.framebuffer_count
    );
}

/// Under `efi-log`, save the boot log so far into UEFI variables. Nothing
/// otherwise, so call sites need no `cfg` of their own.
fn efi_checkpoint(stage: &str) {
    #[cfg(feature = "efi-log")]
    efi_log::checkpoint(stage);
    #[cfg(not(feature = "efi-log"))]
    let _ = stage;
}

/// The end of a `hw-log` boot: the NVIDIA stage has reported, so put its
/// lines on screen in order and stop before the desktop paints over them.
fn hw_log_stop() -> ! {
    println!("hw-log     : boot stops here so the log stays on screen; power off to exit");
    efi_checkpoint("end");
    #[cfg(feature = "hw-log")]
    serial::settle_screen();
    halt_forever();
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // If this is the secure CPU, its key goes before anything else runs.
    secure_core::on_fatal();

    // Stop the other CPUs first, for the same reasons as an unhandled trap.
    lapic::broadcast(vectors::HALT);

    // SAFETY: we never return from this function, so breaking the console lock
    // cannot corrupt a print that will later resume. It is only broken if this
    // CPU holds it; one held elsewhere is waited for.
    unsafe { serial::force_unlock() };

    println!();
    println!("*** KERNEL PANIC ***");
    println!("{}", info);
    efi_checkpoint("panic");
    #[cfg(feature = "hw-log")]
    serial::settle_screen();
    halt_forever();
}
