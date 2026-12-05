//! `FbLayout`: the 8 GiB case worked by hand, the edges, and the layout for
//! the real firmware files. Arithmetic only; no card has been asked.

use crate::chip::Chipset;
use crate::fb::{self, Error, FbLayout, VgaWorkspace};
use crate::sim::{self, Sim, Tally};
use crate::{firmware, regs};

const KIB: u64 = 1 << 10;
const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;

/// The GSP bootloader's payload (24 KiB) and a GSP-RM image of 62052 KiB
/// plus 0 bytes -- the sizes of the `570.144` files, as stage one reads them.
const BOOTLOADER: u64 = 0x6000;
const ELF: u64 = 0x3c9_9000;

/// A 3060 Ti: GA104, 8 GiB, display fused on, and a VGA workspace register
/// that says nothing (`status_valid` clear), so the workspace is the top
/// `NV_PRAMIN` megabyte. Worked by hand, top down:
///
/// ```text
///   fb             = 8192 MiB                       = 0x2_0000_0000
///   vga_workspace  = fb - 1 MiB                     = 0x1_fff0_0000 .. fb
///   frts.start     = align_down(vga, 128K) - 1 MiB  = 0x1_ffe0_0000
///   frts.end                                         = 0x1_fff0_0000
///   boot.start     = align_down(frts - 0x6000, 4K)  = 0x1_ffdf_a000
///   boot.end                                         = 0x1_ffe0_0000
///   elf.start      = align_down(boot - 0x3c9_9000, 64K)
///                  = align_down(0x1_fc16_1000, 64K) = 0x1_fc16_0000
///   elf.end        = elf.start + 0x3c9_9000         = 0x1_ffdf_9000
///   heap size      = 22 MiB carveout (LIBOS3) + 8 MiB base RM
///                  + 96 MiB (48K x 2048 channels) + align_up(96K x 8, 1 MiB)
///                  = 22 + 8 + 96 + 1                = 127 MiB = 0x7f0_0000
///                    (inside 88 MiB .. 280 MiB)
///   wpr2_heap      = align_down(elf - 127 MiB, 1 MiB)
///                  = align_down(0x1_f426_0000, 1M)  = 0x1_f420_0000
///                  .. align_down(elf, 1 MiB)        = 0x1_fc10_0000
///   wpr2.start     = align_down(heap - 256, 1 MiB)  = 0x1_f410_0000
///   wpr2.end       = frts.end                       = 0x1_fff0_0000
///   heap (non-WPR) = wpr2 - 1 MiB                   = 0x1_f400_0000 .. 0x1_f410_0000
/// ```
#[test]
fn an_8_gib_ga104_worked_by_hand() {
    let layout = FbLayout::new(
        Chipset::Ga104,
        8 * GIB,
        VgaWorkspace::Register(0),
        BOOTLOADER,
        ELF,
    )
    .unwrap();
    assert_eq!(layout.fb, 0..0x2_0000_0000);
    assert_eq!(layout.vga_workspace, 0x1_fff0_0000..0x2_0000_0000);
    assert_eq!(layout.frts, 0x1_ffe0_0000..0x1_fff0_0000);
    assert_eq!(layout.boot, 0x1_ffdf_a000..0x1_ffe0_0000);
    assert_eq!(layout.elf, 0x1_fc16_0000..0x1_ffdf_9000);
    assert_eq!(layout.wpr2_heap, 0x1_f420_0000..0x1_fc10_0000);
    assert_eq!(layout.wpr2, 0x1_f410_0000..0x1_fff0_0000);
    assert_eq!(layout.heap, 0x1_f400_0000..0x1_f410_0000);
    assert_eq!(layout.wpr_end(), layout.frts.end);
    assert_eq!(layout.vf_partition_count, 0);
    assert_eq!(fb::wpr2_heap_size(Chipset::Ga104, 8 * GIB), 127 * MIB);
    // WPR2 holds the meta, the heap, the image, the bootloader and FRTS.
    assert_eq!(layout.wpr2.end - layout.wpr2.start, 0xbe0_0000);
}

#[test]
fn the_vga_workspace_register_moves_the_top() {
    let fb = 8 * GIB;
    let at = |vga| {
        FbLayout::new(Chipset::Ga104, fb, vga, BOOTLOADER, ELF)
            .unwrap()
            .vga_workspace
            .start
    };
    // Display fused off: the top megabyte.
    assert_eq!(at(VgaWorkspace::NoDisplay), fb - MIB);
    // Valid and above the PRAMIN megabyte: taken as it is.
    let high = fb - 512 * KIB;
    assert_eq!(at(VgaWorkspace::Register(((high >> 16) as u32) << 8 | 1 << 3)), high);
    // Valid but too low: the VBIOS's 128 KiB at the very top instead.
    let low = fb - 64 * MIB;
    assert_eq!(
        at(VgaWorkspace::Register(((low >> 16) as u32) << 8 | 1 << 3)),
        fb - 128 * KIB
    );
    // An address but no valid bit: as if there were none.
    assert_eq!(
        at(VgaWorkspace::Register(((high >> 16) as u32) << 8)),
        fb - MIB
    );
    // A workspace 128 KiB from the top: FRTS ends exactly there.
    let top = FbLayout::new(
        Chipset::Ga104,
        fb,
        VgaWorkspace::Register((((fb - 128 * KIB) >> 16) as u32) << 8 | 1 << 3),
        BOOTLOADER,
        ELF,
    )
    .unwrap();
    assert_eq!(top.frts.end, fb - 128 * KIB);
}

#[test]
fn the_heap_grows_with_memory_and_is_clamped() {
    // Turing runs LIBOS2: no carveout, 64..256 MiB.
    assert!(!fb::libos3(Chipset::Tu104));
    assert!(!fb::libos3(Chipset::Ga100));
    assert!(fb::libos3(Chipset::Ga102) && fb::libos3(Chipset::Ad102));
    assert_eq!(fb::wpr2_heap_size(Chipset::Tu104, 8 * GIB), 105 * MIB);
    // 96 KiB a GiB, rounded up to a MiB: 12 GiB is 1152 KiB, so 2 MiB.
    assert_eq!(fb::wpr2_heap_size(Chipset::Ga104, 12 * GIB), 128 * MIB);
    // A part of a GiB counts as a GiB.
    assert_eq!(fb::wpr2_heap_size(Chipset::Ga104, 8 * GIB + 1), 127 * MIB);
    // Very large memory reaches the maximum, which Nova keeps just below.
    assert_eq!(
        fb::wpr2_heap_size(Chipset::Ga104, 4096 * GIB),
        280 * MIB - 1
    );
    assert_eq!(
        fb::wpr2_heap_size(Chipset::Tu104, 4096 * GIB),
        256 * MIB - 1
    );
    // And it never overflows.
    assert_eq!(fb::wpr2_heap_size(Chipset::Ga104, u64::MAX), 280 * MIB - 1);
}

#[test]
fn too_little_memory_is_an_error() {
    let new = |fb, boot, elf| FbLayout::new(Chipset::Ga104, fb, VgaWorkspace::NoDisplay, boot, elf);
    assert_eq!(new(0, BOOTLOADER, ELF), Err(Error::Empty));
    assert_eq!(new(8 * GIB, 0, ELF), Err(Error::Empty));
    assert_eq!(new(8 * GIB, BOOTLOADER, 0), Err(Error::Empty));
    // Less than the VGA workspace.
    assert_eq!(new(512 * KIB, BOOTLOADER, ELF), Err(Error::TooSmall));
    // Room for the workspace and FRTS, not the bootloader.
    assert_eq!(new(2 * MIB, BOOTLOADER, ELF), Err(Error::TooSmall));
    // Room for everything but the heap.
    assert_eq!(new(128 * MIB, BOOTLOADER, ELF), Err(Error::TooSmall));
    // Images as large as an address.
    assert_eq!(new(8 * GIB, u64::MAX, ELF), Err(Error::TooSmall));
    assert_eq!(new(8 * GIB, BOOTLOADER, u64::MAX), Err(Error::TooSmall));
    // Just enough: 1 MiB workspace + 1 MiB FRTS + 24 KiB rounded + the
    // image rounded to 64 KiB + a 127 MiB heap + 1 MiB meta + 1 MiB heap.
    let smallest = (1..512u64)
        .map(|mib| mib * MIB)
        .find(|fb| new(*fb, BOOTLOADER, 64 * KIB).is_ok())
        .unwrap();
    assert_eq!(smallest, 132 * MIB);
    assert_eq!(new(smallest, BOOTLOADER, 64 * KIB).unwrap().heap.start, 0);
}

#[test]
fn every_layout_is_ordered_aligned_and_inside_memory() {
    let mut checked = 0;
    for fb_mib in (0..20_000u64).step_by(97) {
        for (boot, elf) in [(1, 1), (BOOTLOADER, ELF), (0x5001, 0x10_0001), (4 * KIB, 64 * MIB)] {
            for vga in [
                VgaWorkspace::NoDisplay,
                VgaWorkspace::Register(0x0000_0008),
                VgaWorkspace::Register(0xffff_ff08),
                VgaWorkspace::Register(0x1fff_f008),
            ] {
                let fb = fb_mib * MIB;
                let Ok(l) = FbLayout::new(Chipset::Ga104, fb, vga, boot, elf) else {
                    continue;
                };
                checked += 1;
                let order = [
                    &l.heap,
                    &(l.wpr2.start..l.wpr2_heap.start),
                    &l.wpr2_heap,
                    &l.elf,
                    &l.boot,
                    &l.frts,
                    &l.vga_workspace,
                ];
                for pair in order.windows(2) {
                    assert!(pair[0].end <= pair[1].start, "{l:#x?}");
                }
                assert!(l.vga_workspace.end == fb && l.wpr2.end == l.frts.end);
                assert_eq!(l.frts.end % (128 * KIB), 0);
                assert_eq!(l.boot.start % (4 * KIB), 0);
                assert_eq!(l.elf.start % (64 * KIB), 0);
                assert_eq!(l.wpr2_heap.start % MIB, 0);
                assert_eq!(l.wpr2.start % MIB, 0);
                assert!(l.wpr2_heap.start - l.wpr2.start >= fb::WPR_META_SIZE);
                assert_eq!(l.heap.end - l.heap.start, fb::NON_WPR_HEAP_SIZE);
            }
        }
    }
    assert!(checked > 500, "only {checked} layouts fit");
}

#[test]
fn the_inputs_are_read_and_nothing_is_written() {
    let mut rom = [0u8; sim::VBIOS_LEN];
    sim::build_vbios(&mut rom);
    let mut bar = Sim::ga104(&rom, Tally::default());
    bar.set(regs::PDISP_VGA_WORKSPACE_BASE, 0x1fff_f008);
    assert_eq!(
        fb::read_inputs(&bar, Chipset::Ga104),
        Ok((8 * GIB, VgaWorkspace::Register(0x1fff_f008)))
    );
    // Display fused off: the workspace register is not read.
    bar.set(regs::FUSE_STATUS_OPT_DISPLAY_GA100, 1);
    assert_eq!(
        fb::read_inputs(&bar, Chipset::Ga104),
        Ok((8 * GIB, VgaWorkspace::NoDisplay))
    );
    assert_eq!(
        fb::read_inputs(&bar, Chipset::Tu104),
        Err(Error::Unsupported)
    );
    let tally = bar.into_recorder();
    assert_eq!((tally.reads, tally.writes), (5, 0));
}

#[test]
fn the_layout_for_the_real_firmware_files() {
    let (Some(boot), Some(gsp)) = (crate::tests::real("bootloader"), crate::tests::real("gsp")) else {
        return;
    };
    let (bin, _) = firmware::RiscvDescriptor::parse(&boot).unwrap();
    let image = firmware::elf_section(&gsp, b".fwimage").unwrap();
    let layout = FbLayout::new(
        Chipset::Ga104,
        8 * GIB,
        VgaWorkspace::Register(0),
        bin.data_size as u64,
        image.len() as u64,
    )
    .unwrap();
    eprintln!("real 570.144 files on an 8 GiB GA104: {layout:#x?}");
    assert_eq!(bin.data_size as u64, BOOTLOADER);
    assert_eq!(image.len() as u64, ELF);
    // So the hand-worked layout above is the one for these files.
    assert_eq!(layout.elf, 0x1_fc16_0000..0x1_ffdf_9000);
}
