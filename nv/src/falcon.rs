//! Falcons: the small controllers a GSP boot drives -- the GSP's own (which
//! runs FWSEC) and SEC2's (which runs Booter).
//!
//! **Written, never run on a card.** Every sequence that changes a falcon
//! takes a [`BarWrite`], which only the simulator implements, so none of
//! this can be handed the real BAR0. What reads alone ([`Falcon::new`],
//! [`signature_fuse_version`], [`Falcon::mailboxes`]) takes a [`BarRead`].
//!
//! Sources: Nova v6.18 `falcon.rs` (`Falcon::new`, `reset_eng`, `reset`,
//! `dma_wr`, `dma_load`, `boot`), `falcon/hal/ga102.rs`
//! (`select_core_ga102`, `signature_reg_fuse_version_ga102`,
//! `program_brom_ga102`), `falcon/gsp.rs` and `falcon/sec2.rs` for the
//! engine bases, and `regs.rs` for every register and field, which keep
//! OpenRM's names. The waits and their deadlines are Nova's.
//!
//! Every wait asks a [`Clock`] and gives up at its deadline with
//! [`Error::Timeout`]: nothing here spins forever.

use crate::bar::{BarRead, BarWrite};
use crate::regs;

/// Time, for deadlines. A card driver reads a real clock; the simulator's
/// advances a fixed step each time it is asked.
pub trait Clock {
    fn now_ns(&self) -> u64;
}

const US: u64 = 1_000;
const MS: u64 = 1_000_000;
const S: u64 = 1_000_000_000;

/// A falcon engine: where its two register windows are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Engine {
    pub name: &'static str,
    /// `PFalconBase`.
    pub base: usize,
    /// `PFalcon2Base`.
    pub base2: usize,
}

pub const GSP: Engine = Engine {
    name: "gsp",
    base: 0x0011_0000,
    base2: 0x0011_1000,
};
pub const SEC2: Engine = Engine {
    name: "sec2",
    base: 0x0084_0000,
    base2: 0x0084_1000,
};

/// Register offsets from [`Engine::base`] (`NV_PFALCON_*`), from
/// [`Engine::base2`] (`NV_PFALCON2_*`), and fields.
pub mod reg {
    pub const IRQSCLR: usize = 0x004;
    pub const MAILBOX0: usize = 0x040;
    pub const MAILBOX1: usize = 0x044;
    pub const RM: usize = 0x084;
    pub const HWCFG2: usize = 0x0f4;
    pub const CPUCTL: usize = 0x100;
    pub const BOOTVEC: usize = 0x104;
    pub const DMACTL: usize = 0x10c;
    pub const DMATRFBASE: usize = 0x110;
    pub const DMATRFMOFFS: usize = 0x114;
    pub const DMATRFCMD: usize = 0x118;
    pub const DMATRFFBOFFS: usize = 0x11c;
    pub const DMATRFBASE1: usize = 0x128;
    pub const HWCFG1: usize = 0x12c;
    pub const CPUCTL_ALIAS: usize = 0x130;
    pub const ENGINE: usize = 0x3c0;
    /// `NV_PFALCON_FBIF_TRANSCFG`, the first of eight.
    pub const FBIF_TRANSCFG: usize = 0x600;
    pub const FBIF_CTL: usize = 0x624;
    pub const RISCV_BCR_CTRL: usize = 0x1668;

    /// From `base2`.
    pub const MOD_SEL: usize = 0x180;
    pub const BROM_CURR_UCODE_ID: usize = 0x198;
    pub const BROM_ENGIDMASK: usize = 0x19c;
    pub const BROM_PARAADDR: usize = 0x210;

    pub const HWCFG2_RISCV: u32 = 1 << 10;
    /// Set while memory is being scrubbed; clear when done.
    pub const HWCFG2_MEM_SCRUBBING: u32 = 1 << 12;
    /// GA102 and later: reset has completed.
    pub const HWCFG2_RESET_READY: u32 = 1 << 31;
    pub const CPUCTL_STARTCPU: u32 = 1 << 1;
    pub const CPUCTL_HALTED: u32 = 1 << 4;
    pub const CPUCTL_ALIAS_EN: u32 = 1 << 6;
    pub const DMATRFCMD_IDLE: u32 = 1 << 1;
    /// `sec` (3:2) = 1, `imem` (4), `size` (10:8) = 6, 256 bytes.
    pub const DMATRFCMD_SEC: u32 = 1 << 2;
    pub const DMATRFCMD_IMEM: u32 = 1 << 4;
    pub const DMATRFCMD_SIZE_256B: u32 = 6 << 8;
    pub const ENGINE_RESET: u32 = 1;
    /// `target` (1:0) coherent system memory, `mem_type` (2) physical.
    pub const FBIF_TRANSCFG_TARGET_MASK: u32 = 0b11;
    pub const FBIF_TRANSCFG_COHERENT_SYSMEM: u32 = 1;
    pub const FBIF_TRANSCFG_PHYSICAL: u32 = 1 << 2;
    pub const FBIF_CTL_ALLOW_PHYS_NO_CTX: u32 = 1 << 7;
    pub const BCR_CTRL_VALID: u32 = 1 << 0;
    pub const BCR_CTRL_CORE_SELECT_RISCV: u32 = 1 << 4;
    pub const MOD_SEL_RSA3K: u32 = 1;
    pub const IRQSCLR_SWGEN0: u32 = 1 << 6;
}

/// `NV_FUSE_OPT_FPF_*_UCODE1_VERSION`, 16 of each, a word apart.
pub const FUSE_OPT_FPF_NVDEC_UCODE1_VERSION: usize = 0x0082_4100;
pub const FUSE_OPT_FPF_SEC2_UCODE1_VERSION: usize = 0x0082_4140;
pub const FUSE_OPT_FPF_GSP_UCODE1_VERSION: usize = 0x0082_41c0;
pub const FUSE_OPT_FPF_SIZE: u8 = 16;

/// DMA moves 256 bytes at a time.
pub const DMA_LEN: u32 = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// A wait passed its deadline: what was being waited for.
    Timeout(&'static str),
    /// `HWCFG1` names a core revision or security model Nova does not.
    BadHwcfg(u32),
    /// RISC-V was asked for and `HWCFG2` says there is none.
    NoRiscv,
    /// A DMA source not on a 256-byte boundary.
    Unaligned,
    /// A transfer that runs past the image, or an offset too wide for its
    /// register field.
    OutOfRange,
    /// A ucode id outside 1..=16.
    BadUcodeId(u8),
    /// An engine mask naming none of SEC2, NVDEC and GSP.
    BadEngineMask(u16),
}

/// Wait until `done` says so, or `timeout_ns` passes: Nova's `wait_on`.
pub fn wait_on(
    clock: &impl Clock,
    timeout_ns: u64,
    what: &'static str,
    mut done: impl FnMut() -> bool,
) -> Result<(), Error> {
    let start = clock.now_ns();
    loop {
        if done() {
            return Ok(());
        }
        if clock.now_ns().saturating_sub(start) > timeout_ns {
            return Err(Error::Timeout(what));
        }
    }
}

/// Wait `ns` with nothing to wait for.
pub fn delay(clock: &impl Clock, ns: u64) {
    let start = clock.now_ns();
    while clock.now_ns().saturating_sub(start) < ns {}
}

/// Where one part of an image goes: `FalconLoadTarget`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadTarget {
    /// Offset in the image.
    pub src_start: u32,
    /// Offset in IMEM or DMEM.
    pub dst_start: u32,
    pub len: u32,
}

/// The boot ROM's parameters for a heavy-secure image: `FalconBromParams`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BromParams {
    pub pkc_data_offset: u32,
    pub engine_id_mask: u16,
    pub ucode_id: u8,
}

/// An image to load, in memory the falcon reaches by DMA at `dma_base`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadImage {
    pub dma_base: u64,
    /// Bytes of image there.
    pub size: u64,
    pub imem: LoadTarget,
    pub dmem: LoadTarget,
    pub brom: BromParams,
    pub boot_addr: u32,
}

/// A falcon, identified and checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Falcon {
    pub engine: Engine,
}

impl Falcon {
    /// Check the engine is a falcon Nova knows: `HWCFG1`'s core revision
    /// (1..=7) and security model (none, light or heavy), and RISC-V if it
    /// will be needed. Reads only.
    pub fn new(bar: &impl BarRead, engine: Engine, need_riscv: bool) -> Result<Falcon, Error> {
        let hwcfg1 = bar.read32(engine.base + reg::HWCFG1);
        let core_rev = hwcfg1 & 0xf;
        let security = (hwcfg1 >> 4) & 0b11;
        if !(1..=7).contains(&core_rev) || security == 1 {
            return Err(Error::BadHwcfg(hwcfg1));
        }
        if need_riscv && bar.read32(engine.base + reg::HWCFG2) & reg::HWCFG2_RISCV == 0 {
            return Err(Error::NoRiscv);
        }
        Ok(Falcon { engine })
    }

    fn at(&self, offset: usize) -> usize {
        self.engine.base + offset
    }

    fn at2(&self, offset: usize) -> usize {
        self.engine.base2 + offset
    }

    fn scrubbed(&self, bar: &mut impl BarWrite, clock: &impl Clock) -> Result<(), Error> {
        let at = self.at(reg::HWCFG2);
        wait_on(clock, 20 * MS, "memory scrubbing", || {
            bar.read32(at) & reg::HWCFG2_MEM_SCRUBBING == 0
        })
    }

    /// `reset_eng`: wait (up to 150 us, not fatal) for reset to be ready,
    /// pulse `ENGINE.reset` for 10 us, and wait for memory to be scrubbed.
    fn reset_engine(&self, bar: &mut impl BarWrite, clock: &impl Clock) -> Result<(), Error> {
        let hwcfg2 = self.at(reg::HWCFG2);
        let _ = bar.read32(hwcfg2);
        let _ = wait_on(clock, 150 * US, "reset ready", || {
            bar.read32(hwcfg2) & reg::HWCFG2_RESET_READY != 0
        });
        bar.update32(self.at(reg::ENGINE), reg::ENGINE_RESET, reg::ENGINE_RESET);
        delay(clock, 10 * US);
        bar.update32(self.at(reg::ENGINE), reg::ENGINE_RESET, 0);
        self.scrubbed(bar, clock)
    }

    /// `select_core_ga102`: if the engine's peregrine core is set to
    /// RISC-V, switch it to falcon and wait (10 ms) for that to take.
    fn select_falcon_core(&self, bar: &mut impl BarWrite, clock: &impl Clock) -> Result<(), Error> {
        let bcr = self.at(reg::RISCV_BCR_CTRL);
        if bar.read32(bcr) & reg::BCR_CTRL_CORE_SELECT_RISCV != 0 {
            bar.write32(bcr, 0);
            wait_on(clock, 10 * MS, "core select", || {
                bar.read32(bcr) & reg::BCR_CTRL_VALID != 0
            })?;
        }
        Ok(())
    }

    /// `Falcon::reset`: reset the engine, select the falcon core, wait for
    /// scrubbing, and tell it the chip's `BOOT_0` through `RM`.
    pub fn reset(&self, bar: &mut impl BarWrite, clock: &impl Clock) -> Result<(), Error> {
        self.reset_engine(bar, clock)?;
        self.select_falcon_core(bar, clock)?;
        self.scrubbed(bar, clock)?;
        let boot0 = bar.read32(regs::PMC_BOOT_0);
        bar.write32(self.at(reg::RM), boot0);
        Ok(())
    }

    /// `dma_wr`'s checks, for one part of the image: where the DMA base
    /// goes, what offset the source counts from, and how many transfers.
    /// IMEM counts its source from the image's start; DMEM moves the base
    /// to its part and counts from zero.
    fn dma_plan(image: &LoadImage, imem: bool) -> Result<(u64, u32, u32), Error> {
        let target = if imem { image.imem } else { image.dmem };
        let (src_start, dma_start) = if imem {
            (target.src_start, image.dma_base)
        } else {
            (
                0,
                image
                    .dma_base
                    .checked_add(u64::from(target.src_start))
                    .ok_or(Error::OutOfRange)?,
            )
        };
        if dma_start % u64::from(DMA_LEN) != 0 {
            return Err(Error::Unaligned);
        }
        let transfers = target.len.div_ceil(DMA_LEN);
        let end = transfers
            .checked_mul(DMA_LEN)
            .and_then(|n| n.checked_add(target.src_start))
            .ok_or(Error::OutOfRange)?;
        if u64::from(end) > image.size {
            return Err(Error::OutOfRange);
        }
        // DMATRFBASE1 holds bits 48:40 of the address; DMATRFMOFFS is 24
        // bits wide. Refuse what would not fit rather than cut it.
        if dma_start >> 49 != 0
            || u64::from(target.dst_start) + u64::from(transfers) * u64::from(DMA_LEN) > 1 << 24
        {
            return Err(Error::OutOfRange);
        }
        Ok((dma_start, src_start, transfers))
    }

    /// `dma_wr`: copy one part of the image into IMEM or DMEM, 256 bytes a
    /// transfer, each waited on (2 s).
    fn dma_write(
        &self,
        bar: &mut impl BarWrite,
        clock: &impl Clock,
        image: &LoadImage,
        imem: bool,
    ) -> Result<(), Error> {
        let target = if imem { image.imem } else { image.dmem };
        let (dma_start, src_start, transfers) = Self::dma_plan(image, imem)?;
        bar.write32(self.at(reg::DMATRFBASE), (dma_start >> 8) as u32);
        bar.write32(self.at(reg::DMATRFBASE1), ((dma_start >> 40) & 0x1ff) as u32);
        let cmd = reg::DMATRFCMD_SIZE_256B
            | reg::DMATRFCMD_SEC
            | if imem { reg::DMATRFCMD_IMEM } else { 0 };
        for pos in (0..transfers).map(|i| i * DMA_LEN) {
            bar.write32(self.at(reg::DMATRFMOFFS), target.dst_start + pos);
            bar.write32(self.at(reg::DMATRFFBOFFS), src_start + pos);
            bar.write32(self.at(reg::DMATRFCMD), cmd);
            let at = self.at(reg::DMATRFCMD);
            wait_on(clock, 2 * S, "DMA transfer", || {
                bar.read32(at) & reg::DMATRFCMD_IDLE != 0
            })?;
        }
        Ok(())
    }

    /// `program_brom_ga102`: where the signature is in DMEM, which engine
    /// and ucode it is for, and RSA-3K.
    fn program_brom(&self, bar: &mut impl BarWrite, brom: &BromParams) {
        bar.write32(self.at2(reg::BROM_PARAADDR), brom.pkc_data_offset);
        bar.write32(self.at2(reg::BROM_ENGIDMASK), u32::from(brom.engine_id_mask));
        bar.write32(self.at2(reg::BROM_CURR_UCODE_ID), u32::from(brom.ucode_id));
        bar.write32(self.at2(reg::MOD_SEL), reg::MOD_SEL_RSA3K);
    }

    /// `dma_load`: let the falcon DMA from physical system memory, load
    /// IMEM then DMEM, program the boot ROM, and set the boot vector.
    pub fn dma_load(
        &self,
        bar: &mut impl BarWrite,
        clock: &impl Clock,
        image: &LoadImage,
    ) -> Result<(), Error> {
        // Nova checks each part as it loads it; both are checked here
        // first, so an image that cannot load changes nothing.
        Self::dma_plan(image, true)?;
        Self::dma_plan(image, false)?;
        bar.update32(
            self.at(reg::FBIF_CTL),
            reg::FBIF_CTL_ALLOW_PHYS_NO_CTX,
            reg::FBIF_CTL_ALLOW_PHYS_NO_CTX,
        );
        bar.write32(self.at(reg::DMACTL), 0);
        bar.update32(
            self.at(reg::FBIF_TRANSCFG),
            reg::FBIF_TRANSCFG_TARGET_MASK | reg::FBIF_TRANSCFG_PHYSICAL,
            reg::FBIF_TRANSCFG_COHERENT_SYSMEM | reg::FBIF_TRANSCFG_PHYSICAL,
        );
        self.dma_write(bar, clock, image, true)?;
        self.dma_write(bar, clock, image, false)?;
        self.program_brom(bar, &image.brom);
        bar.write32(self.at(reg::BOOTVEC), image.boot_addr);
        Ok(())
    }

    /// `Falcon::boot`: set the mailboxes asked for, start the CPU (through
    /// the alias register when `CPUCTL` says it is enabled), wait (2 s) for
    /// it to halt, and return the mailboxes it left.
    pub fn boot(
        &self,
        bar: &mut impl BarWrite,
        clock: &impl Clock,
        mailbox0: Option<u32>,
        mailbox1: Option<u32>,
    ) -> Result<(u32, u32), Error> {
        if let Some(value) = mailbox0 {
            bar.write32(self.at(reg::MAILBOX0), value);
        }
        if let Some(value) = mailbox1 {
            bar.write32(self.at(reg::MAILBOX1), value);
        }
        let cpuctl = self.at(reg::CPUCTL);
        if bar.read32(cpuctl) & reg::CPUCTL_ALIAS_EN != 0 {
            bar.write32(self.at(reg::CPUCTL_ALIAS), reg::CPUCTL_STARTCPU);
        } else {
            bar.write32(cpuctl, reg::CPUCTL_STARTCPU);
        }
        wait_on(clock, 2 * S, "halt", || {
            bar.read32(cpuctl) & reg::CPUCTL_HALTED != 0
        })?;
        Ok(self.mailboxes(bar))
    }

    /// The two mailboxes. Reads only.
    pub fn mailboxes(&self, bar: &impl BarRead) -> (u32, u32) {
        (
            bar.read32(self.at(reg::MAILBOX0)),
            bar.read32(self.at(reg::MAILBOX1)),
        )
    }
}

/// `signature_reg_fuse_version_ga102`: which signature version the chip's
/// fuses accept for this engine and ucode -- the index of the highest set
/// bit of the 16-bit fuse register, so 0 for an unfused part. Reads only.
pub fn signature_fuse_version(
    bar: &impl BarRead,
    engine_id_mask: u16,
    ucode_id: u8,
) -> Result<u32, Error> {
    if !(1..=FUSE_OPT_FPF_SIZE).contains(&ucode_id) {
        return Err(Error::BadUcodeId(ucode_id));
    }
    let index = usize::from(ucode_id - 1) * 4;
    let base = if engine_id_mask & 0x0001 != 0 {
        FUSE_OPT_FPF_SEC2_UCODE1_VERSION
    } else if engine_id_mask & 0x0004 != 0 {
        FUSE_OPT_FPF_NVDEC_UCODE1_VERSION
    } else if engine_id_mask & 0x0400 != 0 {
        FUSE_OPT_FPF_GSP_UCODE1_VERSION
    } else {
        return Err(Error::BadEngineMask(engine_id_mask));
    };
    let fuse = bar.read32(base + index) as u16;
    Ok(u16::BITS - fuse.leading_zeros())
}
