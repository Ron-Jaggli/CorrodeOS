//! `GspFwWprMeta`: its size and every field's offset against OpenRM's
//! header, its values from the 8 GiB layout, and reading it back.

use crate::c_layout;
use crate::chip::Chipset;
use crate::fb::{FbLayout, VgaWorkspace};
use crate::firmware::{self, RiscvDescriptor};
use crate::wpr::{self, offset, Error, GspFwWprMeta, Sysmem};

const GIB: u64 = 1 << 30;

fn layout() -> FbLayout {
    FbLayout::new(Chipset::Ga104, 8 * GIB, VgaWorkspace::Register(0), 0x6000, 0x3c9_9000).unwrap()
}

fn descriptor() -> RiscvDescriptor {
    RiscvDescriptor {
        version: 1,
        manifest_offset: 0,
        manifest_size: 0x400,
        app_version: 0,
        monitor_data_offset: 0x800,
        monitor_data_size: 0x1000,
        monitor_code_offset: 0x1800,
        monitor_code_size: 0x2900,
    }
}

fn sysmem() -> Sysmem {
    Sysmem {
        radix3_elf: 0x1_0000_0000,
        bootloader: 0x1_2000_0000,
        signature: 0x1_3000_0000,
    }
}

#[test]
fn every_offset_and_the_size_match_openrm() {
    let Some(header) = c_layout::ref_ogkm("src/nvidia/arch/nvalloc/common/inc/gsp/gsp_fw_wpr_meta.h")
    else {
        return;
    };
    let all = c_layout::typedefs(&header).unwrap();
    let meta = &all["GspFwWprMeta"];
    assert_eq!(meta.size, wpr::SIZE);
    let ours = [
        ("magic", offset::MAGIC),
        ("revision", offset::REVISION),
        ("sysmemAddrOfRadix3Elf", offset::SYSMEM_ADDR_OF_RADIX3_ELF),
        ("sizeOfRadix3Elf", offset::SIZE_OF_RADIX3_ELF),
        ("sysmemAddrOfBootloader", offset::SYSMEM_ADDR_OF_BOOTLOADER),
        ("sizeOfBootloader", offset::SIZE_OF_BOOTLOADER),
        ("bootloaderCodeOffset", offset::BOOTLOADER_CODE_OFFSET),
        ("bootloaderDataOffset", offset::BOOTLOADER_DATA_OFFSET),
        ("bootloaderManifestOffset", offset::BOOTLOADER_MANIFEST_OFFSET),
        ("sysmemAddrOfSignature", offset::SYSMEM_ADDR_OF_SIGNATURE),
        ("sizeOfSignature", offset::SIZE_OF_SIGNATURE),
        ("gspFwRsvdStart", offset::GSP_FW_RSVD_START),
        ("nonWprHeapOffset", offset::NON_WPR_HEAP_OFFSET),
        ("nonWprHeapSize", offset::NON_WPR_HEAP_SIZE),
        ("gspFwWprStart", offset::GSP_FW_WPR_START),
        ("gspFwHeapOffset", offset::GSP_FW_HEAP_OFFSET),
        ("gspFwHeapSize", offset::GSP_FW_HEAP_SIZE),
        ("gspFwOffset", offset::GSP_FW_OFFSET),
        ("bootBinOffset", offset::BOOT_BIN_OFFSET),
        ("frtsOffset", offset::FRTS_OFFSET),
        ("frtsSize", offset::FRTS_SIZE),
        ("gspFwWprEnd", offset::GSP_FW_WPR_END),
        ("fbSize", offset::FB_SIZE),
        ("vgaWorkspaceOffset", offset::VGA_WORKSPACE_OFFSET),
        ("vgaWorkspaceSize", offset::VGA_WORKSPACE_SIZE),
        ("bootCount", offset::BOOT_COUNT),
        ("partitionRpcAddr", offset::PARTITION_RPC_ADDR),
        ("sysmemAddrOfCrashReportQueue", offset::SYSMEM_ADDR_OF_CRASH_REPORT_QUEUE),
        ("sizeOfCrashReportQueue", offset::SIZE_OF_CRASH_REPORT_QUEUE),
        ("gspFwHeapVfPartitionCount", offset::GSP_FW_HEAP_VF_PARTITION_COUNT),
        ("flags", offset::FLAGS),
        ("padding", offset::PADDING),
        ("pmuReservedSize", offset::PMU_RESERVED_SIZE),
        ("verified", offset::VERIFIED),
    ];
    for (name, at) in ours {
        assert_eq!(meta.offset(name), Some(at), "{name}");
    }
    // The other half of the first union is where we say it is.
    assert_eq!(meta.offset("gspFwHeapFreeListWprOffset"), Some(offset::SYSMEM_ADDR_OF_SIGNATURE));
    eprintln!(
        "GspFwWprMeta: {} bytes, {} fields, all at the offsets ref-ogkm's header gives",
        meta.size,
        ours.len()
    );
}

#[test]
fn the_8_gib_layout_encodes_as_nova_fills_it() {
    let layout = layout();
    let meta = GspFwWprMeta::new(&layout, 0x3c9_9000, 0x6000, &descriptor(), 4096, sysmem());
    let bytes = meta.encode();
    let word = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());

    assert_eq!(word(offset::MAGIC), 0xdc3a_ae21_371a_60b3);
    assert_eq!(word(offset::REVISION), 1);
    assert_eq!(word(offset::SYSMEM_ADDR_OF_RADIX3_ELF), 0x1_0000_0000);
    assert_eq!(word(offset::SIZE_OF_RADIX3_ELF), 0x3c9_9000);
    assert_eq!(word(offset::SIZE_OF_BOOTLOADER), 0x6000);
    assert_eq!(word(offset::BOOTLOADER_CODE_OFFSET), 0x1800);
    assert_eq!(word(offset::BOOTLOADER_DATA_OFFSET), 0x800);
    assert_eq!(word(offset::BOOTLOADER_MANIFEST_OFFSET), 0);
    assert_eq!(word(offset::SIZE_OF_SIGNATURE), 4096);
    // The hand-worked layout of fb_tests, field by field.
    assert_eq!(word(offset::GSP_FW_RSVD_START), 0x1_f400_0000);
    assert_eq!(word(offset::NON_WPR_HEAP_OFFSET), 0x1_f400_0000);
    assert_eq!(word(offset::NON_WPR_HEAP_SIZE), 0x10_0000);
    assert_eq!(word(offset::GSP_FW_WPR_START), 0x1_f410_0000);
    assert_eq!(word(offset::GSP_FW_HEAP_OFFSET), 0x1_f420_0000);
    assert_eq!(word(offset::GSP_FW_HEAP_SIZE), 0x7f0_0000);
    assert_eq!(word(offset::GSP_FW_OFFSET), 0x1_fc16_0000);
    assert_eq!(word(offset::BOOT_BIN_OFFSET), 0x1_ffdf_a000);
    assert_eq!(word(offset::FRTS_OFFSET), 0x1_ffe0_0000);
    assert_eq!(word(offset::FRTS_SIZE), 0x10_0000);
    assert_eq!(word(offset::GSP_FW_WPR_END), 0x1_fff0_0000);
    assert_eq!(word(offset::FB_SIZE), 0x2_0000_0000);
    assert_eq!(word(offset::VGA_WORKSPACE_OFFSET), 0x1_fff0_0000);
    assert_eq!(word(offset::VGA_WORKSPACE_SIZE), 0x10_0000);
    // Not set by a first boot: zero, including the unions and padding.
    assert_eq!(word(offset::BOOT_COUNT), 0);
    assert_eq!(word(offset::VERIFIED), 0);
    assert!(bytes[offset::PARTITION_RPC_ADDR..offset::GSP_FW_HEAP_VF_PARTITION_COUNT]
        .iter()
        .all(|b| *b == 0));
    assert_eq!(&bytes[offset::GSP_FW_HEAP_VF_PARTITION_COUNT..offset::VERIFIED], &[0; 8]);

    assert_eq!(GspFwWprMeta::decode(&bytes), Ok(meta));
}

#[test]
fn reading_one_back_refuses_what_is_not_one() {
    let meta = GspFwWprMeta::new(&layout(), 0x3c9_9000, 0x6000, &descriptor(), 4096, sysmem());
    let good = meta.encode();
    assert_eq!(GspFwWprMeta::decode(&[]), Err(Error::Short));
    for cut in 0..wpr::SIZE {
        assert_eq!(GspFwWprMeta::decode(&good[..cut]), Err(Error::Short));
    }
    let mut bad = good;
    bad[0] ^= 1;
    assert_eq!(GspFwWprMeta::decode(&bad), Err(Error::BadMagic));
    let mut bad = good;
    bad[offset::REVISION] = 2;
    assert_eq!(GspFwWprMeta::decode(&bad), Err(Error::BadRevision));
    // Every single-byte change either is refused or reads back that change.
    for at in 0..wpr::SIZE {
        for value in [0u8, 1, 0x7f, 0x80, 0xff] {
            let mut bytes = good;
            bytes[at] = value;
            if let Ok(read) = GspFwWprMeta::decode(&bytes) {
                let again = read.encode();
                // Padding is not kept; everything else is.
                if !(offset::PADDING..offset::PADDING + 2).contains(&at)
                    && !(offset::PARTITION_RPC_ADDR..offset::GSP_FW_HEAP_VF_PARTITION_COUNT)
                        .contains(&at)
                {
                    assert_eq!(again, bytes, "byte {at:#x} = {value:#x}");
                }
            }
        }
    }
    // A longer buffer is fine: the first 256 bytes are read.
    let mut long = good.to_vec();
    long.extend_from_slice(&[0xee; 64]);
    assert_eq!(GspFwWprMeta::decode(&long), Ok(meta));
}

#[test]
fn the_meta_for_the_real_firmware_files() {
    let (Some(boot), Some(gsp)) = (crate::tests::real("bootloader"), crate::tests::real("gsp")) else {
        return;
    };
    let (bin, desc) = RiscvDescriptor::parse(&boot).unwrap();
    let image = firmware::elf_section(&gsp, b".fwimage").unwrap();
    let signatures = firmware::elf_section(&gsp, b".fwsignature_ga10x").unwrap();
    let meta = GspFwWprMeta::new(
        &layout(),
        image.len() as u64,
        u64::from(bin.data_size),
        &desc,
        signatures.len() as u64,
        sysmem(),
    );
    eprintln!("GspFwWprMeta for the real 570.144 files on an 8 GiB GA104: {meta:#x?}");
    assert_eq!(meta.size_of_radix3_elf, 0x3c9_9000);
    assert_eq!(meta.size_of_bootloader, 0x6000);
    assert_eq!(meta.bootloader_code_offset, u64::from(desc.monitor_code_offset));
    assert_eq!(meta.size_of_signature, 4096);
    assert_eq!(GspFwWprMeta::decode(&meta.encode()), Ok(meta));
}
