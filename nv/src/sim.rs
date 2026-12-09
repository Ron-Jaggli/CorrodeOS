//! A simulated GA104, for tests: the only thing in the tree that may be
//! written to.
//!
//! Built for host tests, and behind the `sim` feature for a ring-3 dry run;
//! the kernel image never enables it. It is a register file, not a GPU: it
//! answers reads with what was put in it, keeps what is written to it, and
//! records every access in order. A test that drives a sequence against it
//! proves the sequence does what **our reading of the references** says --
//! the registers, the values, the order -- and nothing about what a card
//! would do with them.
//!
//! What a GA104 shows a driver that only looks is set up by [`Sim::ga104`]:
//! its identity in `NV_PMC_BOOT_0` and `NV_PMC_BOOT_42`, boot firmware that
//! has finished, 8 GiB of video memory, and a VBIOS behind the PROM window
//! (by default the one [`build_vbios`] lays out by hand, the same one the
//! VBIOS tests walk).

use core::cell::{Cell, Ref, RefCell};

use crate::bar::{in_range, BarRead, BarWrite};
use crate::falcon::{self, reg, Clock, Engine};
use crate::regs;
use crate::vbios;

/// What a 3060 Ti answers in `NV_PMC_BOOT_0`: Ampere, implementation 4,
/// revision a1.
pub const GA104_BOOT_0: u32 = 0x1740_00a1;
/// ...and in `NV_PMC_BOOT_42`.
pub const GA104_BOOT_42: u32 = 0x174a_1000;
/// A 3060 Ti's video memory, in MiB.
pub const GA104_FB_MIB: u32 = 8192;
/// BAR0 on Ampere: 16 MiB of registers.
pub const BAR0_LEN: usize = 16 << 20;

/// One register access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Read { offset: usize, value: u32 },
    Write { offset: usize, value: u32 },
}

impl Access {
    pub const fn is_write(&self) -> bool {
        matches!(self, Access::Write { .. })
    }
}

/// Where the simulator puts its log of accesses.
pub trait Recorder {
    fn record(&mut self, access: Access);
}

/// A log that only counts: what a ring-3 dry run, with no heap, keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub reads: usize,
    pub writes: usize,
    pub last: Option<Access>,
}

impl Recorder for Tally {
    fn record(&mut self, access: Access) {
        if access.is_write() {
            self.writes += 1;
        } else {
            self.reads += 1;
        }
        self.last = Some(access);
    }
}

#[cfg(test)]
impl Recorder for Vec<Access> {
    fn record(&mut self, access: Access) {
        self.push(access);
    }
}

/// Registers the simulator can hold a value for at once.
pub const REGISTERS: usize = 512;

/// A falcon, modelled just enough to be driven: its reset finishes at
/// once, a DMA transfer is idle as soon as it is asked for, and a CPU that
/// is started halts and leaves `exit_mailbox0` and `exit_mailbox1`. Each
/// way it could fail to do those can be turned on, to test the deadlines.
/// None of this is how a falcon works inside; it is what a driver sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FalconModel {
    pub engine: Engine,
    pub exit_mailbox0: u32,
    pub exit_mailbox1: u32,
    /// Starting the CPU never halts it.
    pub never_halts: bool,
    /// Memory scrubbing never finishes.
    pub scrub_stuck: bool,
    /// DMA never goes idle.
    pub dma_stuck: bool,
    /// Switching the core to falcon never becomes valid.
    pub core_select_stuck: bool,
    /// DMA transfers asked for, to IMEM and to DMEM.
    pub imem_transfers: u32,
    pub dmem_transfers: u32,
    /// Times the CPU was started.
    pub starts: u32,
    /// What the card does when this falcon is started for the `n`th time:
    /// a scripted stand-in for what the program it ran would have done.
    pub script: [Option<Effect>; 4],
}

/// One scripted change: when a falcon is started for the `at_start`th time
/// (counting from 1), register `offset` becomes `value`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect {
    pub at_start: u32,
    pub offset: usize,
    pub value: u32,
}

impl FalconModel {
    pub const fn new(engine: Engine) -> FalconModel {
        FalconModel {
            engine,
            exit_mailbox0: 0,
            exit_mailbox1: 0,
            never_halts: false,
            scrub_stuck: false,
            dma_stuck: false,
            core_select_stuck: false,
            imem_transfers: 0,
            dmem_transfers: 0,
            starts: 0,
            script: [None; 4],
        }
    }
}

/// What `HWCFG1` reads on the simulated falcons: core revision 6, heavy
/// security. A value Nova accepts, not one read from a card.
pub const FALCON_HWCFG1: u32 = 0x36;

/// A clock that moves `step_ns` each time it is read, so a wait that never
/// ends on a card ends here, after a known number of polls.
pub struct SimClock {
    now: Cell<u64>,
    pub step_ns: u64,
}

impl SimClock {
    pub const fn new(step_ns: u64) -> SimClock {
        SimClock {
            now: Cell::new(0),
            step_ns,
        }
    }
}

impl Clock for SimClock {
    fn now_ns(&self) -> u64 {
        let now = self.now.get() + self.step_ns;
        self.now.set(now);
        now
    }
}

/// A simulated card's BAR0.
pub struct Sim<'a, R: Recorder> {
    registers: [(usize, u32); REGISTERS],
    used: usize,
    /// A write found the register file full. Tests check it stays false.
    pub overflowed: bool,
    rom: &'a [u8],
    recorder: RefCell<R>,
    /// The GSP's falcon and SEC2's, when modelled.
    pub falcons: [Option<FalconModel>; 2],
}

impl<'a, R: Recorder> Sim<'a, R> {
    /// An empty register file: every register reads zero, the PROM window
    /// reads `rom`.
    pub fn new(rom: &'a [u8], recorder: R) -> Sim<'a, R> {
        Sim {
            registers: [(0, 0); REGISTERS],
            used: 0,
            overflowed: false,
            rom,
            recorder: RefCell::new(recorder),
            falcons: [None, None],
        }
    }

    /// A GA104 whose own boot has finished, as a driver finds it.
    pub fn ga104(rom: &'a [u8], recorder: R) -> Sim<'a, R> {
        let mut sim = Sim::new(rom, recorder);
        sim.set(regs::PMC_BOOT_0, GA104_BOOT_0);
        sim.set(regs::PMC_BOOT_42, GA104_BOOT_42);
        sim.set(regs::GFW_BOOT_PRIV_LEVEL_MASK, 1);
        sim.set(regs::GFW_BOOT, 0xff);
        sim.set(regs::USABLE_FB_SIZE_IN_MB, GA104_FB_MIB);
        for (slot, engine) in [falcon::GSP, falcon::SEC2].into_iter().enumerate() {
            sim.set(engine.base + reg::HWCFG1, FALCON_HWCFG1);
            sim.set(
                engine.base + reg::HWCFG2,
                reg::HWCFG2_RESET_READY | reg::HWCFG2_RISCV,
            );
            sim.falcons[slot] = Some(FalconModel::new(engine));
        }
        sim
    }

    /// Script what a GA104 would do during [`crate::boot::boot_gsp`] when
    /// the programs it runs succeed -- written by hand, not emulated:
    ///
    /// * the GSP falcon's first run is FWSEC-FRTS: WPR2 appears over
    ///   `frts` and the FRTS error code is 0;
    /// * SEC2's first run is Booter-load: the GSP's RISC-V core becomes
    ///   active.
    ///
    /// Both falcons leave 0 in mailbox 0. The fuses read version 1 for
    /// ucode 3 on the GSP and on SEC2 (the hand-built VBIOS's FWSEC has a
    /// signature for it, as does the real `booter_load`).
    pub fn script_gsp_boot(&mut self, frts: core::ops::Range<u64>) {
        let field = |address: u64| ((address >> 12) as u32) << 4;
        self.set(falcon::FUSE_OPT_FPF_GSP_UCODE1_VERSION + 8, 1);
        self.set(falcon::FUSE_OPT_FPF_SEC2_UCODE1_VERSION + 8, 1);
        if let Some(gsp) = self.falcon(falcon::GSP) {
            gsp.script[0] = Some(Effect {
                at_start: 1,
                offset: crate::boot::PFB_PRI_MMU_WPR2_ADDR_LO,
                value: field(frts.start),
            });
            gsp.script[1] = Some(Effect {
                at_start: 1,
                offset: crate::boot::PFB_PRI_MMU_WPR2_ADDR_HI,
                value: field(frts.end),
            });
            gsp.script[2] = Some(Effect {
                at_start: 1,
                offset: crate::boot::PBUS_SW_SCRATCH_0E,
                value: 0,
            });
        }
        if let Some(sec2) = self.falcon(falcon::SEC2) {
            sec2.script[0] = Some(Effect {
                at_start: 1,
                offset: falcon::GSP.base2 + crate::boot::RISCV_CPUCTL,
                value: crate::boot::RISCV_CPUCTL_ACTIVE,
            });
        }
    }

    /// The model of the falcon at `engine`, to set it up or look at it.
    pub fn falcon(&mut self, engine: Engine) -> Option<&mut FalconModel> {
        self.falcons
            .iter_mut()
            .flatten()
            .find(|model| model.engine == engine)
    }

    /// What a falcon does when one of its registers is written.
    fn falcon_write(&mut self, offset: usize, value: u32) {
        let Some(slot) = self.falcons.iter().position(|model| {
            model.is_some_and(|m| (m.engine.base..m.engine.base + 0x2000).contains(&offset))
        }) else {
            return;
        };
        let Some(mut model) = self.falcons[slot] else {
            return;
        };
        let base = model.engine.base;
        match offset - base {
            reg::ENGINE if value & reg::ENGINE_RESET == 0 => {
                let hwcfg2 = self.peek(base + reg::HWCFG2);
                let scrubbing = if model.scrub_stuck {
                    reg::HWCFG2_MEM_SCRUBBING
                } else {
                    0
                };
                self.set(
                    base + reg::HWCFG2,
                    (hwcfg2 & !reg::HWCFG2_MEM_SCRUBBING) | scrubbing | reg::HWCFG2_RESET_READY,
                );
                self.set(base + reg::CPUCTL, 0);
            }
            reg::DMATRFCMD => {
                if value & reg::DMATRFCMD_IMEM != 0 {
                    model.imem_transfers += 1;
                } else {
                    model.dmem_transfers += 1;
                }
                let idle = if model.dma_stuck { 0 } else { reg::DMATRFCMD_IDLE };
                self.set(offset, value | idle);
            }
            reg::RISCV_BCR_CTRL => {
                let valid = if model.core_select_stuck {
                    0
                } else {
                    reg::BCR_CTRL_VALID
                };
                self.set(offset, value | valid);
            }
            reg::CPUCTL | reg::CPUCTL_ALIAS if value & reg::CPUCTL_STARTCPU != 0 => {
                model.starts += 1;
                for effect in model.script.iter().flatten() {
                    if effect.at_start == model.starts {
                        self.set(effect.offset, effect.value);
                    }
                }
                let cpuctl = self.peek(base + reg::CPUCTL) & reg::CPUCTL_ALIAS_EN;
                if model.never_halts {
                    self.set(base + reg::CPUCTL, cpuctl);
                } else {
                    self.set(base + reg::CPUCTL, cpuctl | reg::CPUCTL_HALTED);
                    self.set(base + reg::MAILBOX0, model.exit_mailbox0);
                    self.set(base + reg::MAILBOX1, model.exit_mailbox1);
                }
            }
            _ => {}
        }
        self.falcons[slot] = Some(model);
    }

    /// Set a register behind the driver's back: not logged. For setting a
    /// scene, or for what the card itself would change.
    pub fn set(&mut self, offset: usize, value: u32) {
        if let Some(slot) = self.registers[..self.used]
            .iter_mut()
            .find(|(at, _)| *at == offset)
        {
            slot.1 = value;
        } else if self.used < REGISTERS {
            self.registers[self.used] = (offset, value);
            self.used += 1;
        } else {
            self.overflowed = true;
        }
    }

    /// A register's value, not logged.
    pub fn peek(&self, offset: usize) -> u32 {
        if (regs::PROM..regs::PROM + regs::PROM_SCAN_MAX).contains(&offset) {
            let at = offset - regs::PROM;
            return crate::u32_at(self.rom, at).unwrap_or(0);
        }
        self.registers[..self.used]
            .iter()
            .find(|(at, _)| *at == offset)
            .map_or(0, |(_, value)| *value)
    }

    pub fn recorder(&self) -> Ref<'_, R> {
        self.recorder.borrow()
    }

    pub fn into_recorder(self) -> R {
        self.recorder.into_inner()
    }
}

impl<R: Recorder> BarRead for Sim<'_, R> {
    fn len(&self) -> usize {
        BAR0_LEN
    }

    fn read32(&self, offset: usize) -> u32 {
        let value = if in_range(offset, BAR0_LEN) {
            self.peek(offset)
        } else {
            regs::DEAD
        };
        self.recorder
            .borrow_mut()
            .record(Access::Read { offset, value });
        value
    }
}

impl<R: Recorder> BarWrite for Sim<'_, R> {
    fn write32(&mut self, offset: usize, value: u32) {
        self.recorder
            .borrow_mut()
            .record(Access::Write { offset, value });
        let rom = (regs::PROM..regs::PROM + regs::PROM_SCAN_MAX).contains(&offset);
        if in_range(offset, BAR0_LEN) && !rom {
            self.set(offset, value);
            self.falcon_write(offset, value);
        }
    }
}

// --- A VBIOS, by hand ------------------------------------------------------

/// The hand-built VBIOS's images: PCI-AT, EFI, FWSEC.
pub const VBIOS_PCI_AT_LEN: usize = 0x800;
pub const VBIOS_EFI_LEN: usize = 0x400;
pub const VBIOS_FWSEC_LEN: usize = 0x2000;
pub const VBIOS_LEN: usize = VBIOS_PCI_AT_LEN + VBIOS_EFI_LEN + VBIOS_FWSEC_LEN;
/// Where in the FWSEC data (images end to end, the EFI one skipped) the
/// falcon ucode descriptor is.
pub const VBIOS_DESCRIPTOR: usize = 0x200;
/// Where the PMU lookup table is in the FWSEC image.
const VBIOS_TABLE: usize = 0x100;
/// FWSEC's code and data, in bytes.
pub const VBIOS_FWSEC_CODE: usize = 0x300;
pub const VBIOS_FWSEC_DATA: usize = 0x200;

fn image_header(out: &mut [u8], code_type: u8, len: usize, last: bool) {
    out[0] = 0x55;
    out[1] = 0xaa;
    out[0x18..0x1a].copy_from_slice(&0x40u16.to_le_bytes());
    let pcir = &mut out[0x40..0x58];
    pcir[0..4].copy_from_slice(b"PCIR");
    pcir[4..6].copy_from_slice(&0x10deu16.to_le_bytes());
    pcir[6..8].copy_from_slice(&0x2489u16.to_le_bytes());
    pcir[0x0a..0x0c].copy_from_slice(&24u16.to_le_bytes());
    pcir[0x10..0x12].copy_from_slice(&((len / 512) as u16).to_le_bytes());
    pcir[0x14] = code_type;
    pcir[0x15] = if last { 0x80 } else { 0 };
}

/// Lay out a VBIOS as Nova's `vbios.rs` expects one: a PCI-AT image with a
/// BIT table, an EFI image to be skipped, and a FWSEC image holding the PMU
/// lookup table and a V3 descriptor with two signatures (fuse versions 1
/// and 3) and some ucode whose data names a DMEM mapper. Returns where in
/// the FWSEC data the ucode starts.
pub fn build_vbios(bytes: &mut [u8; VBIOS_LEN]) -> usize {
    bytes.fill(0);
    let (pci_at, rest) = bytes.split_at_mut(VBIOS_PCI_AT_LEN);
    let (efi, fwsec) = rest.split_at_mut(VBIOS_EFI_LEN);

    image_header(pci_at, vbios::IMAGE_PCI_AT, VBIOS_PCI_AT_LEN, false);
    // The BIT table, with two tokens: something else, then falcon data.
    let bit = 0x100;
    pci_at[bit..bit + 6].copy_from_slice(&[0xff, 0xb8, b'B', b'I', b'T', 0]);
    pci_at[bit + 6..bit + 8].copy_from_slice(&0x0100u16.to_le_bytes());
    pci_at[bit + 8] = 12;
    pci_at[bit + 9] = 6;
    pci_at[bit + 10] = 2;
    pci_at[bit + 12..bit + 18].copy_from_slice(&[0x32, 1, 4, 0, 0, 0]);
    let pointer_at: u16 = 0x200;
    pci_at[bit + 18..bit + 24].copy_from_slice(&[vbios::BIT_FALCON_DATA, 2, 4, 0, 0, 0]);
    pci_at[bit + 22..bit + 24].copy_from_slice(&pointer_at.to_le_bytes());

    image_header(efi, vbios::IMAGE_EFI, VBIOS_EFI_LEN, false);
    image_header(fwsec, vbios::IMAGE_FWSEC, VBIOS_FWSEC_LEN, true);

    // Pointers count from the start of the PCI-AT image, as if FWSEC came
    // straight after it.
    let table = VBIOS_TABLE;
    pci_at[pointer_at as usize..pointer_at as usize + 4]
        .copy_from_slice(&((VBIOS_PCI_AT_LEN + table) as u32).to_le_bytes());
    fwsec[table..table + 4].copy_from_slice(&[1, 4, 6, 2]);
    let descriptor = VBIOS_DESCRIPTOR;
    fwsec[table + 4..table + 10].copy_from_slice(&[0x05, 0, 0, 0, 0, 0]);
    fwsec[table + 10] = vbios::APPID_FWSEC_PROD;
    fwsec[table + 12..table + 16]
        .copy_from_slice(&((VBIOS_PCI_AT_LEN + descriptor) as u32).to_le_bytes());

    // The descriptor: version 3, header covering two signatures.
    let header_len = vbios::DESCRIPTOR_V3_LEN + 2 * vbios::SIGNATURE_LEN;
    let d = &mut fwsec[descriptor..];
    d[0..4].copy_from_slice(&(((header_len as u32) << 16) | 3 << 8 | 1).to_le_bytes());
    let words: [u32; 8] = [
        (VBIOS_FWSEC_CODE + VBIOS_FWSEC_DATA) as u32,
        0x80,
        0,
        0,
        VBIOS_FWSEC_CODE as u32,
        0,
        0,
        VBIOS_FWSEC_DATA as u32,
    ];
    for (i, word) in words.iter().enumerate() {
        d[4 + 4 * i..8 + 4 * i].copy_from_slice(&word.to_le_bytes());
    }
    d[36..38].copy_from_slice(&0x0400u16.to_le_bytes());
    d[38] = 3;
    d[39] = 2;
    // Signatures for fuse versions 1 and 3.
    d[40..42].copy_from_slice(&0b1010u16.to_le_bytes());
    for (index, fill) in [0xa1u8, 0xa3].iter().enumerate() {
        let at = crate::fwsec::signature_offset(index);
        d[at..at + vbios::SIGNATURE_LEN].fill(*fill);
    }

    // The ucode: code, then data whose application interface table names a
    // DMEM mapper.
    let ucode = descriptor + header_len;
    let code = VBIOS_FWSEC_CODE;
    let u = &mut fwsec[ucode..];
    // Interface table at the start of data (interface_offset 0).
    u[code..code + 4].copy_from_slice(&[1, 4, 8, 1]);
    u[code + 4..code + 8].copy_from_slice(&4u32.to_le_bytes());
    u[code + 8..code + 12].copy_from_slice(&0x10u32.to_le_bytes());
    // The mapper at data + 0x10, its command buffer at data + 0x80.
    u[code + 0x10..code + 0x14].copy_from_slice(b"DMAP");
    u[code + 0x18..code + 0x1c].copy_from_slice(&0x80u32.to_le_bytes());
    ucode
}
