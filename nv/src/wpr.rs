//! `GspFwWprMeta`: the 256 bytes that tell Booter and the GSP bootloader
//! where everything is.
//!
//! The driver fills it in from the framebuffer layout ([`crate::fb`]) and
//! the firmware files, and puts it in system memory; Booter copies it to
//! the bottom of WPR2, checks it, and locks it there. Layout from OpenRM's
//! `src/nvidia/arch/nvalloc/common/inc/gsp/gsp_fw_wpr_meta.h` (`570.144`);
//! the values each field takes from Nova v6.19's `gsp/fw.rs`
//! (`GspFwWprMeta::new`) -- Nova v6.18 does not build one yet -- checked
//! against OpenRM's `kgspCalculateFbLayout_TU102`.
//!
//! Field offsets are written out below and a host test checks every one,
//! and the size, against the header itself (`c_layout`), when `ref-ogkm/`
//! is there. Encoding writes every byte, padding included, so the result
//! does not depend on what was in the buffer.

use crate::fb::FbLayout;
use crate::firmware::RiscvDescriptor;
use crate::u64_at;

/// `sizeof(GspFwWprMeta)`.
pub const SIZE: usize = 256;
/// `GSP_FW_WPR_META_MAGIC`.
pub const MAGIC: u64 = 0xdc3a_ae21_371a_60b3;
/// `GSP_FW_WPR_META_REVISION`.
pub const REVISION: u64 = 1;
/// `GSP_FW_WPR_META_VERIFIED`: what Booter writes into `verified`.
pub const VERIFIED: u64 = 0xa0a0_a0a0_a0a0_a0a0;

/// Byte offsets of the fields, in the header's order.
pub mod offset {
    pub const MAGIC: usize = 0;
    pub const REVISION: usize = 8;
    pub const SYSMEM_ADDR_OF_RADIX3_ELF: usize = 16;
    pub const SIZE_OF_RADIX3_ELF: usize = 24;
    pub const SYSMEM_ADDR_OF_BOOTLOADER: usize = 32;
    pub const SIZE_OF_BOOTLOADER: usize = 40;
    pub const BOOTLOADER_CODE_OFFSET: usize = 48;
    pub const BOOTLOADER_DATA_OFFSET: usize = 56;
    pub const BOOTLOADER_MANIFEST_OFFSET: usize = 64;
    /// In a union with `gspFwHeapFreeListWprOffset` (suspend/resume only).
    pub const SYSMEM_ADDR_OF_SIGNATURE: usize = 72;
    pub const SIZE_OF_SIGNATURE: usize = 80;
    pub const GSP_FW_RSVD_START: usize = 88;
    pub const NON_WPR_HEAP_OFFSET: usize = 96;
    pub const NON_WPR_HEAP_SIZE: usize = 104;
    pub const GSP_FW_WPR_START: usize = 112;
    pub const GSP_FW_HEAP_OFFSET: usize = 120;
    pub const GSP_FW_HEAP_SIZE: usize = 128;
    pub const GSP_FW_OFFSET: usize = 136;
    pub const BOOT_BIN_OFFSET: usize = 144;
    pub const FRTS_OFFSET: usize = 152;
    pub const FRTS_SIZE: usize = 160;
    pub const GSP_FW_WPR_END: usize = 168;
    pub const FB_SIZE: usize = 176;
    pub const VGA_WORKSPACE_OFFSET: usize = 184;
    pub const VGA_WORKSPACE_SIZE: usize = 192;
    pub const BOOT_COUNT: usize = 200;
    /// The partition-RPC / CrashCat union: 32 bytes, left zero here.
    pub const PARTITION_RPC_ADDR: usize = 208;
    pub const SYSMEM_ADDR_OF_CRASH_REPORT_QUEUE: usize = 224;
    pub const SIZE_OF_CRASH_REPORT_QUEUE: usize = 232;
    pub const GSP_FW_HEAP_VF_PARTITION_COUNT: usize = 240;
    pub const FLAGS: usize = 241;
    pub const PADDING: usize = 242;
    pub const PMU_RESERVED_SIZE: usize = 244;
    pub const VERIFIED: usize = 248;
}

/// Where the driver put the three things Booter reads from system memory.
/// Bus addresses as the card would see them; in a dry run, made up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sysmem {
    /// The level-0 page of the radix3 table over the GSP-RM image.
    pub radix3_elf: u64,
    /// The GSP bootloader's payload.
    pub bootloader: u64,
    /// The chip's signatures from the GSP-RM file (`.fwsignature_ga10x`).
    pub signature: u64,
}

/// The fields this driver sets; everything else is zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GspFwWprMeta {
    pub magic: u64,
    pub revision: u64,
    pub sysmem_addr_of_radix3_elf: u64,
    pub size_of_radix3_elf: u64,
    pub sysmem_addr_of_bootloader: u64,
    pub size_of_bootloader: u64,
    pub bootloader_code_offset: u64,
    pub bootloader_data_offset: u64,
    pub bootloader_manifest_offset: u64,
    pub sysmem_addr_of_signature: u64,
    pub size_of_signature: u64,
    pub gsp_fw_rsvd_start: u64,
    pub non_wpr_heap_offset: u64,
    pub non_wpr_heap_size: u64,
    pub gsp_fw_wpr_start: u64,
    pub gsp_fw_heap_offset: u64,
    pub gsp_fw_heap_size: u64,
    pub gsp_fw_offset: u64,
    pub boot_bin_offset: u64,
    pub frts_offset: u64,
    pub frts_size: u64,
    pub gsp_fw_wpr_end: u64,
    pub fb_size: u64,
    pub vga_workspace_offset: u64,
    pub vga_workspace_size: u64,
    pub boot_count: u64,
    pub gsp_fw_heap_vf_partition_count: u8,
    pub flags: u8,
    pub pmu_reserved_size: u32,
    pub verified: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Fewer than 256 bytes.
    Short,
    /// Not `GSP_FW_WPR_META_MAGIC`.
    BadMagic,
    /// A revision this does not know.
    BadRevision,
}

impl GspFwWprMeta {
    /// Filled in as Nova's `GspFwWprMeta::new` does: the layout, the sizes
    /// of the images, the bootloader's offsets from its RISC-V descriptor,
    /// and where in system memory each piece was put.
    pub fn new(
        layout: &FbLayout,
        elf_size: u64,
        bootloader_size: u64,
        bootloader: &RiscvDescriptor,
        signature_size: u64,
        sysmem: Sysmem,
    ) -> GspFwWprMeta {
        let len = |r: &core::ops::Range<u64>| r.end - r.start;
        GspFwWprMeta {
            magic: MAGIC,
            revision: REVISION,
            sysmem_addr_of_radix3_elf: sysmem.radix3_elf,
            size_of_radix3_elf: elf_size,
            sysmem_addr_of_bootloader: sysmem.bootloader,
            size_of_bootloader: bootloader_size,
            bootloader_code_offset: u64::from(bootloader.monitor_code_offset),
            bootloader_data_offset: u64::from(bootloader.monitor_data_offset),
            bootloader_manifest_offset: u64::from(bootloader.manifest_offset),
            sysmem_addr_of_signature: sysmem.signature,
            size_of_signature: signature_size,
            gsp_fw_rsvd_start: layout.heap.start,
            non_wpr_heap_offset: layout.heap.start,
            non_wpr_heap_size: len(&layout.heap),
            gsp_fw_wpr_start: layout.wpr2.start,
            gsp_fw_heap_offset: layout.wpr2_heap.start,
            gsp_fw_heap_size: len(&layout.wpr2_heap),
            gsp_fw_offset: layout.elf.start,
            boot_bin_offset: layout.boot.start,
            frts_offset: layout.frts.start,
            frts_size: len(&layout.frts),
            gsp_fw_wpr_end: layout.wpr_end(),
            fb_size: len(&layout.fb),
            vga_workspace_offset: layout.vga_workspace.start,
            vga_workspace_size: len(&layout.vga_workspace),
            gsp_fw_heap_vf_partition_count: layout.vf_partition_count,
            ..GspFwWprMeta::default()
        }
    }

    /// The 64-bit fields, by offset, in the header's order.
    fn words(&self) -> [(usize, u64); 27] {
        use offset::*;
        [
            (MAGIC, self.magic),
            (REVISION, self.revision),
            (SYSMEM_ADDR_OF_RADIX3_ELF, self.sysmem_addr_of_radix3_elf),
            (SIZE_OF_RADIX3_ELF, self.size_of_radix3_elf),
            (SYSMEM_ADDR_OF_BOOTLOADER, self.sysmem_addr_of_bootloader),
            (SIZE_OF_BOOTLOADER, self.size_of_bootloader),
            (BOOTLOADER_CODE_OFFSET, self.bootloader_code_offset),
            (BOOTLOADER_DATA_OFFSET, self.bootloader_data_offset),
            (BOOTLOADER_MANIFEST_OFFSET, self.bootloader_manifest_offset),
            (SYSMEM_ADDR_OF_SIGNATURE, self.sysmem_addr_of_signature),
            (SIZE_OF_SIGNATURE, self.size_of_signature),
            (GSP_FW_RSVD_START, self.gsp_fw_rsvd_start),
            (NON_WPR_HEAP_OFFSET, self.non_wpr_heap_offset),
            (NON_WPR_HEAP_SIZE, self.non_wpr_heap_size),
            (GSP_FW_WPR_START, self.gsp_fw_wpr_start),
            (GSP_FW_HEAP_OFFSET, self.gsp_fw_heap_offset),
            (GSP_FW_HEAP_SIZE, self.gsp_fw_heap_size),
            (GSP_FW_OFFSET, self.gsp_fw_offset),
            (BOOT_BIN_OFFSET, self.boot_bin_offset),
            (FRTS_OFFSET, self.frts_offset),
            (FRTS_SIZE, self.frts_size),
            (GSP_FW_WPR_END, self.gsp_fw_wpr_end),
            (FB_SIZE, self.fb_size),
            (VGA_WORKSPACE_OFFSET, self.vga_workspace_offset),
            (VGA_WORKSPACE_SIZE, self.vga_workspace_size),
            (BOOT_COUNT, self.boot_count),
            (offset::VERIFIED, self.verified),
        ]
    }

    /// The 256 bytes, little-endian, padding and unused unions zero.
    pub fn encode(&self) -> [u8; SIZE] {
        let mut out = [0u8; SIZE];
        for (at, value) in self.words() {
            out[at..at + 8].copy_from_slice(&value.to_le_bytes());
        }
        out[offset::GSP_FW_HEAP_VF_PARTITION_COUNT] = self.gsp_fw_heap_vf_partition_count;
        out[offset::FLAGS] = self.flags;
        out[offset::PMU_RESERVED_SIZE..offset::PMU_RESERVED_SIZE + 4]
            .copy_from_slice(&self.pmu_reserved_size.to_le_bytes());
        out
    }

    /// Read one back: what a simulated Booter checks. Refuses short input,
    /// the wrong magic and an unknown revision; never panics.
    pub fn decode(bytes: &[u8]) -> Result<GspFwWprMeta, Error> {
        if bytes.len() < SIZE {
            return Err(Error::Short);
        }
        let word = |at| u64_at(bytes, at).unwrap_or(0);
        if word(offset::MAGIC) != MAGIC {
            return Err(Error::BadMagic);
        }
        if word(offset::REVISION) != REVISION {
            return Err(Error::BadRevision);
        }
        let mut meta = GspFwWprMeta::default();
        let fields: [&mut u64; 27] = [
            &mut meta.magic,
            &mut meta.revision,
            &mut meta.sysmem_addr_of_radix3_elf,
            &mut meta.size_of_radix3_elf,
            &mut meta.sysmem_addr_of_bootloader,
            &mut meta.size_of_bootloader,
            &mut meta.bootloader_code_offset,
            &mut meta.bootloader_data_offset,
            &mut meta.bootloader_manifest_offset,
            &mut meta.sysmem_addr_of_signature,
            &mut meta.size_of_signature,
            &mut meta.gsp_fw_rsvd_start,
            &mut meta.non_wpr_heap_offset,
            &mut meta.non_wpr_heap_size,
            &mut meta.gsp_fw_wpr_start,
            &mut meta.gsp_fw_heap_offset,
            &mut meta.gsp_fw_heap_size,
            &mut meta.gsp_fw_offset,
            &mut meta.boot_bin_offset,
            &mut meta.frts_offset,
            &mut meta.frts_size,
            &mut meta.gsp_fw_wpr_end,
            &mut meta.fb_size,
            &mut meta.vga_workspace_offset,
            &mut meta.vga_workspace_size,
            &mut meta.boot_count,
            &mut meta.verified,
        ];
        let offsets = GspFwWprMeta::default().words().map(|(at, _)| at);
        for (field, at) in fields.into_iter().zip(offsets) {
            *field = word(at);
        }
        meta.gsp_fw_heap_vf_partition_count = bytes[offset::GSP_FW_HEAP_VF_PARTITION_COUNT];
        meta.flags = bytes[offset::FLAGS];
        meta.pmu_reserved_size = crate::u32_at(bytes, offset::PMU_RESERVED_SIZE).unwrap_or(0);
        Ok(meta)
    }
}
