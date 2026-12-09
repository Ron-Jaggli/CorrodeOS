//! The GSP boot, end to end: FWSEC-FRTS -> Booter -> GSP start.
//!
//! **Written, never run on a card.** [`boot_gsp`] takes a [`BarWrite`],
//! which only the simulator implements, so this whole sequence has only
//! ever run against [`crate::sim`] -- on the build host and, in a dry run,
//! in ring 3 under QEMU. Passing there shows the steps happen in the order
//! and with the values our reading of the references gives; it does not
//! show a card would accept any of them.
//!
//! The order is Nova v6.19's `Gsp::boot` (`gsp/boot.rs`), whose first half
//! (VBIOS, layout, FWSEC-FRTS) is also v6.18's:
//!
//! 1. identify the chip and read the VBIOS ([`crate::probe`]);
//! 2. lay out video memory ([`crate::fb`]);
//! 3. FWSEC-FRTS on the GSP falcon: check WPR2 is not already there, patch
//!    the FRTS command and the signature for the GSP's fuse version into
//!    FWSEC, load it, run it with mailbox 0 = 0; then check FWSEC's error
//!    code in `NV_PBUS_SW_SCRATCH(0xe)` and that WPR2 now starts where FRTS
//!    was asked to go (`run_fwsec_frts`);
//! 4. the radix3 tables over the GSP-RM image and the `GspFwWprMeta`;
//! 5. reset the GSP falcon and boot it with the LIBOS arguments' address in
//!    its mailboxes;
//! 6. Booter-load on SEC2 with the meta's address ([`crate::booter`]);
//! 7. tell the GSP falcon the bootloader's version (`NV_PFALCON_FALCON_OS`)
//!    and wait (5 s) for its RISC-V core to say it is active.
//!
//! What comes after in Nova -- the sequencer, then waiting for GSP-RM over
//! the message queues -- is not here. In a
//! dry run nothing is copied anywhere: the bus addresses in [`Placement`]
//! are made up, and only the tables and the meta that would be put at them
//! are built.

use crate::bar::BarWrite;
use crate::booter::{self, Booter};
use crate::chip::Chipset;
use crate::falcon::{self, BromParams, Clock, Falcon, LoadImage, LoadTarget, GSP, SEC2};
use crate::fb::{self, FbLayout};
use crate::firmware::{self, RiscvDescriptor};
use crate::radix3::{self, Shape};
use crate::vbios::{self, Vbios};
use crate::wpr::{self, GspFwWprMeta, Sysmem};
use crate::{fwsec, probe};

/// `NV_PFB_PRI_MMU_WPR2_ADDR_LO` and `_HI`: bits 31:4 are address bits
/// 40:12 of WPR2's bounds (`regs.rs`). HI reads zero while there is none.
pub const PFB_PRI_MMU_WPR2_ADDR_LO: usize = 0x001f_a824;
pub const PFB_PRI_MMU_WPR2_ADDR_HI: usize = 0x001f_a828;
/// `NV_PBUS_SW_SCRATCH(0xe)`: FWSEC-FRTS's error code in bits 31:16.
pub const PBUS_SW_SCRATCH_0E: usize = 0x0000_1400 + 0xe * 4;
/// `NV_PRISCV_RISCV_CPUCTL`, from an engine's `base2`; bit 7 `active_stat`.
pub const RISCV_CPUCTL: usize = 0x388;
pub const RISCV_CPUCTL_ACTIVE: u32 = 1 << 7;
/// `NV_PFALCON_FALCON_OS`, from `base`.
pub const FALCON_OS: usize = 0x080;

/// How far a boot got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Identify,
    Vbios,
    Layout,
    FwsecFrts,
    Wpr2,
    Radix3,
    WprMeta,
    GspFalcon,
    Booter,
    RiscvActive,
    Done,
}

impl Step {
    pub const fn name(self) -> &'static str {
        match self {
            Step::Identify => "identify",
            Step::Vbios => "vbios",
            Step::Layout => "layout",
            Step::FwsecFrts => "fwsec-frts",
            Step::Wpr2 => "wpr2",
            Step::Radix3 => "radix3",
            Step::WprMeta => "wpr-meta",
            Step::GspFalcon => "gsp-falcon",
            Step::Booter => "booter",
            Step::RiscvActive => "riscv-active",
            Step::Done => "done",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Probe(probe::Error),
    Vbios(vbios::Error),
    Layout(fb::Error),
    Fwsec(fwsec::Error),
    Falcon(falcon::Error),
    Booter(booter::Error),
    Radix3(radix3::Error),
    Firmware(firmware::Error),
    /// A chip this sequence is not written for.
    Unsupported,
    /// A buffer the caller gave is too small for what must go in it.
    BufferTooSmall,
    /// WPR2 exists already: FWSEC-FRTS cannot run until the GPU is reset.
    Wpr2AlreadySet,
    /// FWSEC left this in mailbox 0.
    FwsecFailed(u32),
    /// FWSEC-FRTS reported this error code.
    FrtsError(u16),
    /// No WPR2 after FWSEC-FRTS.
    Wpr2NotCreated,
    /// WPR2 is not where FRTS was asked to put it.
    Wpr2Misplaced { got: u64, want: u64 },
}

/// A failure, and the step it happened in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
    pub step: Step,
    pub error: Error,
}

/// The firmware files, as bytes.
#[derive(Clone, Copy, Debug)]
pub struct Files<'a> {
    pub booter_load: &'a [u8],
    pub bootloader: &'a [u8],
    pub gsp: &'a [u8],
}

/// Scratch space the boot fills: the VBIOS copy, FWSEC's patched ucode,
/// Booter's patched payload, and the radix3 tables. No heap is needed.
pub struct Buffers<'b> {
    pub rom: &'b mut [u8],
    pub fwsec: &'b mut [u8],
    pub booter: &'b mut [u8],
    pub radix3: &'b mut [u8],
}

/// Where in system memory each thing the card reads by DMA is, as bus
/// addresses. On a card these come from DMA allocations; in a dry run they
/// are made up, 256-byte aligned as the falcon's DMA needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub fwsec: u64,
    pub booter: u64,
    pub wpr_meta: u64,
    pub radix3: u64,
    pub gsp_image: u64,
    pub bootloader: u64,
    pub signatures: u64,
    pub libos: u64,
}

impl Placement {
    /// Addresses for a dry run, in a made-up 4 GiB window.
    pub const DRY_RUN: Placement = Placement {
        fwsec: 0x1_0000_0000,
        booter: 0x1_0010_0000,
        wpr_meta: 0x1_0020_0000,
        radix3: 0x1_0030_0000,
        bootloader: 0x1_0040_0000,
        signatures: 0x1_0050_0000,
        libos: 0x1_0060_0000,
        gsp_image: 0x1_1000_0000,
    };
}

/// What a boot found and built, step by step: as far as it got.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub reached: Option<Step>,
    pub chipset: Option<Chipset>,
    pub vbios_len: usize,
    pub layout: Option<FbLayout>,
    pub gsp_fuse: u32,
    pub fwsec_signature: Option<usize>,
    pub sec2_fuse: u32,
    pub radix3: Option<Shape>,
    pub wpr_meta: Option<GspFwWprMeta>,
    pub gsp_mailboxes: (u32, u32),
}

fn step<T, E: Into<Error>>(at: Step, result: Result<T, E>) -> Result<T, Failed> {
    result.map_err(|error| Failed {
        step: at,
        error: error.into(),
    })
}

macro_rules! into_error {
    ($($from:ty => $variant:ident),*) => {
        $(impl From<$from> for Error {
            fn from(error: $from) -> Error {
                Error::$variant(error)
            }
        })*
    };
}
into_error!(
    probe::Error => Probe, vbios::Error => Vbios, fb::Error => Layout,
    fwsec::Error => Fwsec, falcon::Error => Falcon, booter::Error => Booter,
    radix3::Error => Radix3, firmware::Error => Firmware
);

/// Boot the GSP, as far as it goes: see the module's comment for the steps.
/// `report` is filled in as it goes, so a failure still says what was found.
pub fn boot_gsp(
    bar: &mut impl BarWrite,
    clock: &impl Clock,
    files: &Files,
    buffers: Buffers,
    at: &Placement,
    report: &mut Report,
) -> Result<(), Failed> {
    // 1. Who is there, and its VBIOS.
    report.reached = Some(Step::Identify);
    let id = step(Step::Identify, probe::identify(bar))?;
    let chipset = step(Step::Identify, id.chipset.ok_or(Error::Unsupported))?;
    report.chipset = Some(chipset);
    report.reached = Some(Step::Vbios);
    let rom_len = step(Step::Vbios, probe::read_vbios(bar, buffers.rom))?;
    report.vbios_len = rom_len;
    let rom = &buffers.rom[..rom_len];
    let bios = step(Step::Vbios, Vbios::parse(rom))?;
    let found = step(Step::Vbios, bios.fwsec())?;

    // 2. The layout, for these firmware files.
    report.reached = Some(Step::Layout);
    let (bin, bootloader) = step(Step::Layout, RiscvDescriptor::parse(files.bootloader))?;
    let image = step(Step::Layout, firmware::elf_section(files.gsp, b".fwimage"))?;
    let signatures = step(
        Step::Layout,
        firmware::elf_section(files.gsp, b".fwsignature_ga10x"),
    )?;
    let (fb_size, vga) = step(Step::Layout, fb::read_inputs(bar, chipset))?;
    let layout = step(
        Step::Layout,
        FbLayout::new(chipset, fb_size, vga, u64::from(bin.data_size), image.len() as u64),
    )?;
    report.layout = Some(layout.clone());

    // 3. FWSEC-FRTS on the GSP falcon (`run_fwsec_frts`).
    report.reached = Some(Step::FwsecFrts);
    if bar.read32(PFB_PRI_MMU_WPR2_ADDR_HI) >> 4 != 0 {
        return step(Step::FwsecFrts, Err(Error::Wpr2AlreadySet));
    }
    let desc = found.desc;
    let ucode_len = desc.ucode_len();
    let ucode = step(
        Step::FwsecFrts,
        buffers.fwsec.get_mut(..ucode_len).ok_or(Error::BufferTooSmall),
    )?;
    step(
        Step::FwsecFrts,
        bios.fwsec_bytes(found.descriptor + desc.header_len, ucode),
    )?;
    step(
        Step::FwsecFrts,
        fwsec::patch_frts(ucode, &desc, layout.frts.start, layout.frts.end - layout.frts.start),
    )?;
    if desc.signature_count != 0 {
        let fuse = step(
            Step::FwsecFrts,
            falcon::signature_fuse_version(bar, desc.engine_id_mask, desc.ucode_id),
        )?;
        report.gsp_fuse = fuse;
        let index = step(Step::FwsecFrts, fwsec::signature_index(&desc, fuse))?;
        report.fwsec_signature = Some(index);
        let mut signature = [0u8; vbios::SIGNATURE_LEN];
        step(
            Step::FwsecFrts,
            bios.fwsec_bytes(found.descriptor + fwsec::signature_offset(index), &mut signature),
        )?;
        step(Step::FwsecFrts, fwsec::patch_signature(ucode, &desc, &signature))?;
    }
    let gsp = step(Step::FwsecFrts, Falcon::new(bar, GSP, false))?;
    let fwsec_image = LoadImage {
        dma_base: at.fwsec,
        size: ucode_len as u64,
        imem: LoadTarget {
            src_start: 0,
            dst_start: desc.imem_phys_base,
            len: desc.imem_load_size,
        },
        dmem: LoadTarget {
            src_start: desc.imem_load_size,
            dst_start: desc.dmem_phys_base,
            len: desc.dmem_load_size,
        },
        brom: BromParams {
            pkc_data_offset: desc.pkc_data_offset,
            engine_id_mask: desc.engine_id_mask,
            ucode_id: desc.ucode_id,
        },
        boot_addr: 0,
    };
    step(Step::FwsecFrts, gsp.reset(bar, clock))?;
    step(Step::FwsecFrts, gsp.dma_load(bar, clock, &fwsec_image))?;
    let (mailbox0, _) = step(Step::FwsecFrts, gsp.boot(bar, clock, Some(0), None))?;
    if mailbox0 != 0 {
        return step(Step::FwsecFrts, Err(Error::FwsecFailed(mailbox0)));
    }

    // ...and check what it did.
    report.reached = Some(Step::Wpr2);
    let frts_error = (bar.read32(PBUS_SW_SCRATCH_0E) >> 16) as u16;
    if frts_error != 0 {
        return step(Step::Wpr2, Err(Error::FrtsError(frts_error)));
    }
    let wpr2_lo = u64::from(bar.read32(PFB_PRI_MMU_WPR2_ADDR_LO) >> 4) << 12;
    let wpr2_hi = u64::from(bar.read32(PFB_PRI_MMU_WPR2_ADDR_HI) >> 4) << 12;
    if wpr2_hi == 0 {
        return step(Step::Wpr2, Err(Error::Wpr2NotCreated));
    }
    if wpr2_lo != layout.frts.start {
        return step(
            Step::Wpr2,
            Err(Error::Wpr2Misplaced {
                got: wpr2_lo,
                want: layout.frts.start,
            }),
        );
    }

    // 4. The tables over the GSP-RM image, and the meta that points at
    // everything.
    report.reached = Some(Step::Radix3);
    let shape = step(Step::Radix3, Shape::for_size(image.len() as u64))?;
    let tables = step(
        Step::Radix3,
        buffers
            .radix3
            .get_mut(..shape.table_len() as usize)
            .ok_or(Error::BufferTooSmall),
    )?;
    step(
        Step::Radix3,
        radix3::build(&shape, at.radix3, |i| at.gsp_image + i * radix3::PAGE, tables),
    )?;
    report.radix3 = Some(shape);

    report.reached = Some(Step::WprMeta);
    let meta = GspFwWprMeta::new(
        &layout,
        image.len() as u64,
        u64::from(bin.data_size),
        &bootloader,
        signatures.len() as u64,
        Sysmem {
            radix3_elf: at.radix3,
            bootloader: at.bootloader,
            signature: at.signatures,
        },
    );
    // On a card these 256 bytes go to `at.wpr_meta` for Booter to read.
    let _: [u8; wpr::SIZE] = meta.encode();
    report.wpr_meta = Some(meta);

    // 5. The GSP falcon, reset and booted with the LIBOS arguments.
    report.reached = Some(Step::GspFalcon);
    step(Step::GspFalcon, gsp.reset(bar, clock))?;
    report.gsp_mailboxes = step(
        Step::GspFalcon,
        gsp.boot(bar, clock, Some(at.libos as u32), Some((at.libos >> 32) as u32)),
    )?;

    // 6. Booter-load on SEC2, signed for SEC2's fuses.
    report.reached = Some(Step::Booter);
    let booter = step(Step::Booter, Booter::parse(files.booter_load))?;
    let fuse = step(Step::Booter, booter.fuse_version(bar))?;
    report.sec2_fuse = fuse;
    let payload_len = booter.hs.payload().len();
    let payload = step(
        Step::Booter,
        buffers.booter.get_mut(..payload_len).ok_or(Error::BufferTooSmall),
    )?;
    step(Step::Booter, booter.patch(fuse, payload))?;
    let sec2 = step(Step::Booter, Falcon::new(bar, SEC2, true))?;
    step(
        Step::Booter,
        booter.run(&sec2, bar, clock, at.booter, at.wpr_meta),
    )?;

    // 7. The bootloader's version, and the RISC-V core coming up.
    report.reached = Some(Step::RiscvActive);
    bar.write32(GSP.base + FALCON_OS, bootloader.app_version);
    let cpuctl = GSP.base2 + RISCV_CPUCTL;
    step(
        Step::RiscvActive,
        falcon::wait_on(clock, 5_000_000_000, "RISC-V active", || {
            bar.read32(cpuctl) & RISCV_CPUCTL_ACTIVE != 0
        }),
    )?;

    report.reached = Some(Step::Done);
    Ok(())
}
