//! The register traits, the simulated GA104, and stage one's probe run
//! against it. What these show is that the code does what our reading of
//! Nova and OpenRM says, against a register file; not what a card does.

use crate::bar::{BarRead, BarWrite};
use crate::chip::Chipset;
use crate::probe::{self, Error};
use crate::regs;
use crate::sim::{self, Access, Sim, Tally};
use crate::vbios::Vbios;

fn vbios() -> [u8; sim::VBIOS_LEN] {
    let mut rom = [0u8; sim::VBIOS_LEN];
    sim::build_vbios(&mut rom);
    rom
}

#[test]
fn probing_the_simulator_finds_a_ga104_and_writes_nothing() {
    let rom = vbios();
    let bar = Sim::ga104(&rom, Vec::new());

    let id = probe::identify(&bar).unwrap();
    assert_eq!(id.chipset, Some(Chipset::Ga104));
    assert_eq!(id.boot42.code(), 0x174);
    assert_eq!((id.boot0.major, id.boot0.minor), (0xa, 1));
    assert_eq!(id.gfw_progress, Some(0xff));
    assert_eq!(id.fb_mib, 8192);

    let mut out = vec![0u8; regs::PROM_SCAN_MAX];
    let len = probe::read_vbios(&bar, &mut out).unwrap();
    assert_eq!(len, sim::VBIOS_LEN);
    assert_eq!(&out[..len], &rom[..]);
    let found = Vbios::parse(&out[..len]).unwrap().fwsec().unwrap();
    assert_eq!(found.descriptor, sim::VBIOS_DESCRIPTOR);
    assert_eq!(found.desc.imem_load_size as usize, sim::VBIOS_FWSEC_CODE);
    assert_eq!(found.desc.signature_count, 2);

    let log = bar.into_recorder();
    assert!(log.len() > 5);
    assert_eq!(log.iter().filter(|a| a.is_write()).count(), 0);
    // Every read is one of the five identity registers or the PROM window.
    let identity = [
        regs::PMC_BOOT_0,
        regs::PMC_BOOT_42,
        regs::GFW_BOOT_PRIV_LEVEL_MASK,
        regs::GFW_BOOT,
        regs::USABLE_FB_SIZE_IN_MB,
    ];
    for access in &log {
        let Access::Read { offset, .. } = *access else {
            unreachable!()
        };
        assert!(
            identity.contains(&offset)
                || (regs::PROM..regs::PROM + regs::PROM_SCAN_MAX).contains(&offset),
            "read of {offset:#x}"
        );
    }
    // The first five are the identity, in Nova's order.
    let first: Vec<usize> = log[..5]
        .iter()
        .map(|a| match a {
            Access::Read { offset, .. } => *offset,
            Access::Write { offset, .. } => *offset,
        })
        .collect();
    assert_eq!(first, identity);
}

#[test]
fn a_card_that_answers_all_ones_is_left_alone() {
    let rom = vbios();
    let mut bar = Sim::ga104(&rom, Tally::default());
    bar.set(regs::PMC_BOOT_0, regs::DEAD);
    assert_eq!(probe::identify(&bar), Err(Error::NotAnswering));
    let tally = bar.into_recorder();
    assert_eq!((tally.reads, tally.writes), (1, 0));
}

#[test]
fn boot_progress_stays_hidden_until_fwsec_lowers_its_protection() {
    let rom = vbios();
    let mut bar = Sim::ga104(&rom, Tally::default());
    bar.set(regs::GFW_BOOT_PRIV_LEVEL_MASK, 0);
    let id = probe::identify(&bar).unwrap();
    assert_eq!(id.gfw_progress, None);
    // GFW_BOOT itself was not read.
    assert_eq!(bar.recorder().reads, 4);
}

#[test]
fn a_vbios_that_is_not_there_is_an_error() {
    let blank = [0u8; 64];
    let bar = Sim::ga104(&blank, Tally::default());
    let mut out = vec![0u8; 1 << 16];
    assert!(matches!(
        probe::read_vbios(&bar, &mut out),
        Err(Error::Vbios(_))
    ));
    // A buffer too small for even the headers.
    let rom = vbios();
    let bar = Sim::ga104(&rom, Tally::default());
    assert!(probe::read_vbios(&bar, &mut [0u8; 16]).is_err());
    assert_eq!(bar.recorder().writes, 0);
}

#[test]
fn the_simulator_keeps_writes_and_refuses_what_a_bus_would() {
    let rom = vbios();
    let mut bar = Sim::new(&rom, Vec::new());
    bar.write32(0x1000, 0x1234_5678);
    assert_eq!(bar.read32(0x1000), 0x1234_5678);
    bar.update32(0x1000, 0xff00, 0xabcd);
    assert_eq!(bar.read32(0x1000), 0x1234_ab78);
    // Unaligned and out of range: dead reads, dropped writes, no panic.
    assert_eq!(bar.read32(0x1002), regs::DEAD);
    assert_eq!(bar.read32(sim::BAR0_LEN), regs::DEAD);
    assert_eq!(bar.read32(usize::MAX - 1), regs::DEAD);
    bar.write32(usize::MAX, 1);
    bar.write32(0x1001, 1);
    // The PROM window is a ROM.
    let before = bar.read32(regs::PROM);
    bar.write32(regs::PROM, 0);
    assert_eq!(bar.read32(regs::PROM), before);
    assert_eq!(before, u32::from_le_bytes(rom[0..4].try_into().unwrap()));
    // A register never written reads zero.
    assert_eq!(bar.read32(0x2000), 0);
    assert!(!bar.overflowed);

    let log = bar.into_recorder();
    assert_eq!(log.iter().filter(|a| a.is_write()).count(), 5);
    assert_eq!(
        log[0],
        Access::Write {
            offset: 0x1000,
            value: 0x1234_5678
        }
    );
}

#[test]
fn a_full_register_file_says_so() {
    let mut bar = Sim::new(&[], Tally::default());
    for i in 0..sim::REGISTERS + 1 {
        bar.write32(i * 4, 1);
    }
    assert!(bar.overflowed);
}

/// The read/write split holds across the tree: the simulator is the only
/// implementation of `BarWrite`, and the program that holds a real BAR0
/// writes no register of it directly.
#[test]
fn only_the_simulator_can_be_written() {
    use std::path::{Path, PathBuf};
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                if !matches!(
                    &*name,
                    "target" | "build" | ".git" | "firmware" | "ref-ogkm" | "node_modules"
                ) {
                    walk(&path, out);
                }
            } else if name.ends_with(".rs") {
                out.push(path);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    walk(&root, &mut files);
    assert!(files.len() > 50, "the walk found {} files", files.len());

    let mut implementors = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        for line in text.lines() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            // Spelled in two halves so this line is not a match itself.
            if code.contains("impl") && code.contains(concat!("BarWrite", " for")) {
                implementors.push(file.strip_prefix(&root).unwrap().to_path_buf());
            }
        }
    }
    assert_eq!(implementors, [PathBuf::from("nv/src/sim.rs")]);

    let driver = root.join("user/nvidia/src");
    let mut driver_files = Vec::new();
    walk(&driver, &mut driver_files);
    assert!(!driver_files.is_empty());
    for file in driver_files {
        let text = std::fs::read_to_string(&file).unwrap();
        for (n, line) in text.lines().enumerate() {
            for write in [".write8(", ".write16(", ".write32(", ".write64(", "BarWrite"] {
                assert!(
                    !line.contains(write),
                    "{}:{}: {}",
                    file.display(),
                    n + 1,
                    line.trim()
                );
            }
        }
    }
}
