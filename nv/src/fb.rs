//! Where everything goes in video memory for the GSP boot: `FbLayout`.
//!
//! Pure arithmetic, from the top of video memory down:
//!
//! ```text
//!   fb.end ──────────────────────────────────────────────
//!            VGA workspace       (the VBIOS's; 1 MiB or 128 KiB)
//!   ─────── aligned down to 128 KiB ─────────────  = gspFwWprEnd
//!            FRTS                1 MiB, FWSEC-FRTS fills it   ┐
//!            GSP bootloader      aligned down to 4 KiB        │
//!            GSP-RM ELF          aligned down to 64 KiB       │ WPR2
//!            WPR2 heap           GSP-RM's own, 1 MiB aligned  │
//!            GspFwWprMeta        in a 1 MiB slot              ┘
//!            non-WPR heap        1 MiB
//!   ─────────────────────────────────────────────────  = gspFwRsvdStart
//!            the rest: memory the driver may use
//!   0 ───────────────────────────────────────────────────
//! ```
//!
//! # Sources
//!
//! Nova's `fb.rs` (`FbLayout::new`) and `gsp/fw.rs` (`LibosParams`,
//! `GspFwHeapParams`). **Nova v6.18 computes only `fb`, `vga_workspace` and
//! `frts`**; the boot, ELF, WPR2-heap, WPR2 and non-WPR-heap regions are
//! from Nova v6.19, which reads the same `570.144` firmware files (its
//! `FIRMWARE_VERSION` is still `"570.144"`). The heap constants are OpenRM's
//! `gsp_fw_heap.h`, and the order and alignments agree with OpenRM's
//! `kgspCalculateFbLayout_TU102` (`kernel_gsp_tu102.c`), with the
//! differences below. Nothing here has met a card.
//!
//! # Where the references disagree
//!
//! * OpenRM ends WPR2 below the *lower* of the VGA workspace and an MMU
//!   range the VBIOS may have locked (`memmgrReadMmuLock_HAL`); Nova uses
//!   the VGA workspace alone. This follows Nova.
//! * OpenRM subtracts a recovery margin (`kgspGetWprEndMargin`) from the WPR
//!   end, but only when a registry key asks or after a failed boot; on a
//!   first boot it is zero and the two agree.
//! * OpenRM caps the WPR2 heap by a "pre-scrubbed" size when no scrubber
//!   ucode runs first, and otherwise takes no maximum from
//!   `GSP_FW_HEAP_SIZE_OVERRIDE_LIBOS3_BAREMETAL_MAX_MB`, which it applies
//!   only to a registry override; Nova clamps every computed size to below
//!   that maximum. With the numbers below (127 MiB for 8 GiB) neither cap is
//!   reached. This follows Nova.

use core::ops::Range;

use crate::bar::BarRead;
use crate::chip::{Architecture, Chipset};
use crate::regs;

const KIB: u64 = 1 << 10;
const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;

/// `NV_PRAMIN`'s size: the VGA workspace when nothing says otherwise.
const PRAMIN_SIZE: u64 = MIB;
/// The VBIOS's workspace when the register puts it too low.
const VBIOS_WORKSPACE_SIZE: u64 = 128 * KIB;
/// `kgspGetFrtsSize_TU102`: 1 MiB, on every chip that has FRTS.
pub const FRTS_SIZE: u64 = MIB;
/// `sizeof(GspFwWprMeta)`, which OpenRM asserts is 256.
pub const WPR_META_SIZE: u64 = 256;
/// `kgspGetNonWprHeapSize` for TU10x through AD10x.
pub const NON_WPR_HEAP_SIZE: u64 = MIB;

/// `gsp_fw_heap.h`.
pub const GSP_FW_HEAP_PARAM_OS_SIZE_LIBOS2: u64 = 0;
pub const GSP_FW_HEAP_PARAM_OS_SIZE_LIBOS3_BAREMETAL: u64 = 22 * MIB;
pub const GSP_FW_HEAP_PARAM_BASE_RM_SIZE_TU10X: u64 = 8 * MIB;
pub const GSP_FW_HEAP_PARAM_SIZE_PER_GB_FB: u64 = 96 * KIB;
pub const GSP_FW_HEAP_PARAM_CLIENT_ALLOC_SIZE: u64 = 48 * KIB * 2048;
pub const GSP_FW_HEAP_SIZE_OVERRIDE_LIBOS2_MIN_MB: u64 = 64;
pub const GSP_FW_HEAP_SIZE_OVERRIDE_LIBOS2_MAX_MB: u64 = 256;
pub const GSP_FW_HEAP_SIZE_OVERRIDE_LIBOS3_BAREMETAL_MIN_MB: u64 = 88;
pub const GSP_FW_HEAP_SIZE_OVERRIDE_LIBOS3_BAREMETAL_MAX_MB: u64 = 280;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The regions do not fit in the video memory there is: an address
    /// would go below zero.
    TooSmall,
    /// A firmware image of no bytes, or video memory of none.
    Empty,
    /// Not a chip this layout is written for (Hopper and later boot by
    /// other means).
    Unsupported,
}

/// What the VGA workspace register says, if display is there to ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VgaWorkspace {
    /// Display is fused off: the workspace is the top `NV_PRAMIN` megabyte.
    NoDisplay,
    /// The raw `NV_PDISP_VGA_WORKSPACE_BASE`.
    Register(u32),
}

impl VgaWorkspace {
    /// Where it starts in video memory of `fb_size` bytes
    /// (`FbLayout::new`'s `vga_base`).
    fn base(self, fb_size: u64) -> Result<u64, Error> {
        let pramin = fb_size.checked_sub(PRAMIN_SIZE).ok_or(Error::TooSmall)?;
        Ok(match self {
            VgaWorkspace::NoDisplay => pramin,
            // Bit 3 is `status_valid`; 31:8 the address divided by 0x10000.
            VgaWorkspace::Register(raw) if raw & (1 << 3) == 0 => pramin,
            VgaWorkspace::Register(raw) => {
                let addr = u64::from(raw >> 8) << 16;
                if addr < pramin {
                    fb_size
                        .checked_sub(VBIOS_WORKSPACE_SIZE)
                        .ok_or(Error::TooSmall)?
                } else {
                    addr
                }
            }
        })
    }
}

/// The video memory layout the GSP boot needs, every range `start..end` in
/// bytes from the bottom of video memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FbLayout {
    pub fb: Range<u64>,
    pub vga_workspace: Range<u64>,
    /// Where FWSEC-FRTS is told to put its data; the top of WPR2.
    pub frts: Range<u64>,
    /// The GSP bootloader (`bootBinOffset`).
    pub boot: Range<u64>,
    /// The GSP-RM ELF image (`gspFwOffset`).
    pub elf: Range<u64>,
    /// GSP-RM's heap inside WPR2 (`gspFwHeapOffset`, `gspFwHeapSize`).
    pub wpr2_heap: Range<u64>,
    /// All of WPR2, starting with the `GspFwWprMeta` (`gspFwWprStart`).
    pub wpr2: Range<u64>,
    /// The heap below WPR2 (`nonWprHeapOffset`, `nonWprHeapSize`).
    pub heap: Range<u64>,
    /// `gspFwHeapVfPartitionCount`: no virtual functions here.
    pub vf_partition_count: u8,
}

/// Whether `chipset` runs LIBOS version 3 (GA102 and later) rather than
/// version 2 (Turing and GA100): `LibosParams::from_chipset`.
pub const fn libos3(chipset: Chipset) -> bool {
    !matches!(chipset.architecture(), Architecture::Turing) && !matches!(chipset, Chipset::Ga100)
}

/// GSP-RM's heap in WPR2, for video memory of `fb_size` bytes:
/// `LibosParams::wpr_heap_size`. The LIBOS carveout, RM's boot working
/// memory, one client's allocations and 96 KiB per GiB of video memory, the
/// last two rounded up to MiB, clamped to what the firmware allows.
pub fn wpr2_heap_size(chipset: Chipset, fb_size: u64) -> u64 {
    let (carveout, min_mb, max_mb) = if libos3(chipset) {
        (
            GSP_FW_HEAP_PARAM_OS_SIZE_LIBOS3_BAREMETAL,
            GSP_FW_HEAP_SIZE_OVERRIDE_LIBOS3_BAREMETAL_MIN_MB,
            GSP_FW_HEAP_SIZE_OVERRIDE_LIBOS3_BAREMETAL_MAX_MB,
        )
    } else {
        (
            GSP_FW_HEAP_PARAM_OS_SIZE_LIBOS2,
            GSP_FW_HEAP_SIZE_OVERRIDE_LIBOS2_MIN_MB,
            GSP_FW_HEAP_SIZE_OVERRIDE_LIBOS2_MAX_MB,
        )
    };
    let fb_gib = fb_size.div_ceil(GIB);
    let management = align_up(GSP_FW_HEAP_PARAM_SIZE_PER_GB_FB.saturating_mul(fb_gib), MIB);
    let client = align_up(GSP_FW_HEAP_PARAM_CLIENT_ALLOC_SIZE, MIB);
    carveout
        .saturating_add(GSP_FW_HEAP_PARAM_BASE_RM_SIZE_TU10X)
        .saturating_add(client)
        .saturating_add(management)
        // Nova's `clamp(start, end - 1)`: below the maximum, not at it.
        .clamp(min_mb * MIB, max_mb * MIB - 1)
}

const fn align_down(value: u64, to: u64) -> u64 {
    value & !(to - 1)
}

/// Rounded up to `to`, or `u64::MAX` if that would not fit.
const fn align_up(value: u64, to: u64) -> u64 {
    match value.checked_add(to - 1) {
        Some(v) => v & !(to - 1),
        None => u64::MAX,
    }
}

impl FbLayout {
    /// The layout for `chipset` with `fb_size` bytes of video memory, the
    /// VGA workspace as `vga` says, a GSP bootloader of `bootloader_size`
    /// bytes and a GSP-RM image (`.fwimage`) of `elf_size` bytes.
    pub fn new(
        chipset: Chipset,
        fb_size: u64,
        vga: VgaWorkspace,
        bootloader_size: u64,
        elf_size: u64,
    ) -> Result<FbLayout, Error> {
        if !chipset.architecture().boots_by_booter() {
            return Err(Error::Unsupported);
        }
        if fb_size == 0 || bootloader_size == 0 || elf_size == 0 {
            return Err(Error::Empty);
        }
        let below = |a: u64, b: u64| a.checked_sub(b).ok_or(Error::TooSmall);

        let fb = 0..fb_size;
        let vga_workspace = vga.base(fb_size)?..fb_size;

        let frts_base = below(align_down(vga_workspace.start, 128 * KIB), FRTS_SIZE)?;
        let frts = frts_base..frts_base + FRTS_SIZE;

        let boot_base = align_down(below(frts.start, bootloader_size)?, 4 * KIB);
        let boot = boot_base..boot_base + bootloader_size;

        let elf_base = align_down(below(boot.start, elf_size)?, 64 * KIB);
        let elf = elf_base..elf_base + elf_size;

        let heap_size = wpr2_heap_size(chipset, fb_size);
        let wpr2_heap = align_down(below(elf.start, heap_size)?, MIB)..align_down(elf.start, MIB);

        let wpr2_base = align_down(below(wpr2_heap.start, WPR_META_SIZE)?, MIB);
        let wpr2 = wpr2_base..frts.end;

        let heap = below(wpr2.start, NON_WPR_HEAP_SIZE)?..wpr2.start;

        Ok(FbLayout {
            fb,
            vga_workspace,
            frts,
            boot,
            elf,
            wpr2_heap,
            wpr2,
            heap,
            vf_partition_count: 0,
        })
    }

    /// `gspFwWprEnd`: the VGA workspace's start, aligned down to 128 KiB,
    /// which is also where FRTS ends.
    pub fn wpr_end(&self) -> u64 {
        align_down(self.vga_workspace.start, 128 * KIB)
    }
}

/// Read what the layout needs from the card: video memory size in bytes
/// and the VGA workspace. Reads only: `USABLE_FB_SIZE_IN_MB`, the display
/// fuse, and the workspace register when display is there.
///
/// GA102 and later only (Nova's `fb/hal/ga102.rs`); Turing and GA100 size
/// video memory from another register, which is not written here.
pub fn read_inputs(bar: &impl BarRead, chipset: Chipset) -> Result<(u64, VgaWorkspace), Error> {
    if !libos3(chipset) || !chipset.architecture().boots_by_booter() {
        return Err(Error::Unsupported);
    }
    let fb_size = u64::from(bar.read32(regs::USABLE_FB_SIZE_IN_MB)) * MIB;
    let vga = if bar.read32(regs::FUSE_STATUS_OPT_DISPLAY_GA100) & 1 != 0 {
        VgaWorkspace::NoDisplay
    } else {
        VgaWorkspace::Register(bar.read32(regs::PDISP_VGA_WORKSPACE_BASE))
    };
    Ok((fb_size, vga))
}
