//! Stage one's look at a card, over [`BarRead`]: what it is, how far its
//! own boot got, how much memory it found, and its VBIOS.
//!
//! The same sequence Nova's probe does (`gpu.rs`, `vbios.rs`, Linux v6.18),
//! every access a read. It takes a [`BarRead`] and nothing more, so it
//! cannot write; run against the simulator, its log is the proof.

use crate::bar::BarRead;
use crate::chip::{Boot0, Boot42, Chipset};
use crate::{regs, vbios};

/// What a card says about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub boot0: Boot0,
    pub boot42: Boot42,
    /// `None` for a chip this crate has no name for.
    pub chipset: Option<Chipset>,
    /// How far the card's own boot firmware got (0xff is done), when FWSEC
    /// has lowered the protection that hides it; `None` while hidden.
    pub gfw_progress: Option<u32>,
    /// Video memory the boot firmware found usable, in MiB.
    pub fb_mib: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// `NV_PMC_BOOT_0` reads all ones: the card is not answering.
    NotAnswering,
    Vbios(vbios::Error),
}

/// Who is there, read from BAR0.
pub fn identify(bar: &impl BarRead) -> Result<Identity, Error> {
    let raw0 = bar.read32(regs::PMC_BOOT_0);
    if raw0 == regs::DEAD {
        return Err(Error::NotAnswering);
    }
    let boot42 = Boot42::decode(bar.read32(regs::PMC_BOOT_42));
    let gfw_progress = if bar.read32(regs::GFW_BOOT_PRIV_LEVEL_MASK) & 1 != 0 {
        Some(bar.read32(regs::GFW_BOOT) & 0xff)
    } else {
        None
    };
    Ok(Identity {
        boot0: Boot0::decode(raw0),
        boot42,
        chipset: boot42.chipset(),
        gfw_progress,
        fb_mib: bar.read32(regs::USABLE_FB_SIZE_IN_MB),
    })
}

/// Copy the VBIOS out through the PROM window into `out`; returns its
/// length. Reads past the window, or past the end of BAR0, read zero.
pub fn read_vbios(bar: &impl BarRead, out: &mut [u8]) -> Result<usize, Error> {
    let window = regs::PROM_SCAN_MAX.min(bar.len().saturating_sub(regs::PROM));
    let mut read = |offset: usize| {
        if offset.checked_add(4).is_none_or(|end| end > window) {
            return 0;
        }
        bar.read32(regs::PROM + offset)
    };
    vbios::read_rom(&mut read, out).map_err(Error::Vbios)
}
