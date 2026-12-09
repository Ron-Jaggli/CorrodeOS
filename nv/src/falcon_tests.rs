//! Falcon operations against the simulator's falcon model.
//!
//! The expected write sequences below are written out by hand from Nova
//! v6.18's `falcon.rs` and `falcon/hal/ga102.rs`, line by line, as a
//! register and a value. Matching them shows the code does what we read
//! there; it says nothing about what a falcon on a card does with them.

use crate::bar::BarRead;
use crate::falcon::{self, reg, BromParams, Clock, Error, Falcon, LoadImage, LoadTarget, GSP, SEC2};
use crate::sim::{self, Access, Sim, SimClock, Tally};

const B: usize = 0x11_0000;
const B2: usize = 0x11_1000;

fn writes(log: &[Access]) -> Vec<(usize, u32)> {
    log.iter()
        .filter_map(|a| match *a {
            Access::Write { offset, value } => Some((offset, value)),
            Access::Read { .. } => None,
        })
        .collect()
}

fn image() -> LoadImage {
    LoadImage {
        dma_base: 0x1_0000_0000,
        size: 0x500,
        imem: LoadTarget {
            src_start: 0,
            dst_start: 0,
            len: 0x300,
        },
        dmem: LoadTarget {
            src_start: 0x300,
            dst_start: 0,
            len: 0x200,
        },
        brom: BromParams {
            pkc_data_offset: 0x80,
            engine_id_mask: 0x0400,
            ucode_id: 3,
        },
        boot_addr: 0,
    }
}

fn rom() -> [u8; sim::VBIOS_LEN] {
    let mut rom = [0u8; sim::VBIOS_LEN];
    sim::build_vbios(&mut rom);
    rom
}

#[test]
fn reset_load_and_boot_write_exactly_what_nova_writes() {
    let rom = rom();
    let mut bar = Sim::ga104(&rom, Vec::new());
    bar.falcon(GSP).unwrap().exit_mailbox0 = 0;
    bar.falcon(GSP).unwrap().exit_mailbox1 = 0x1234;
    let clock = SimClock::new(1_000);

    let gsp = Falcon::new(&bar, GSP, false).unwrap();
    gsp.reset(&mut bar, &clock).unwrap();
    gsp.dma_load(&mut bar, &clock, &image()).unwrap();
    let mailboxes = gsp.boot(&mut bar, &clock, Some(0xcafe), None).unwrap();
    assert_eq!(mailboxes, (0, 0x1234));

    let model = *bar.falcon(GSP).unwrap();
    assert_eq!((model.imem_transfers, model.dmem_transfers, model.starts), (3, 2, 1));
    let expected = [
        // reset_eng: ENGINE.reset set, 10 us, cleared.
        (B + 0x3c0, 1),
        (B + 0x3c0, 0),
        // select_core_ga102 wrote nothing: the core was already falcon.
        // reset: RM = BOOT_0.
        (B + 0x084, sim::GA104_BOOT_0),
        // dma_load: FBIF_CTL.allow_phys_no_ctx, DMACTL = 0,
        // FBIF_TRANSCFG[0] = coherent sysmem, physical.
        (B + 0x624, 0x80),
        (B + 0x10c, 0),
        (B + 0x600, 0x5),
        // IMEM: base 0x1_0000_0000 >> 8, >> 40; three 256-byte transfers,
        // command size 6, sec 1, imem.
        (B + 0x110, 0x0100_0000),
        (B + 0x128, 0),
        (B + 0x114, 0x000),
        (B + 0x11c, 0x000),
        (B + 0x118, 0x614),
        (B + 0x114, 0x100),
        (B + 0x11c, 0x100),
        (B + 0x118, 0x614),
        (B + 0x114, 0x200),
        (B + 0x11c, 0x200),
        (B + 0x118, 0x614),
        // DMEM: base moved to its part (0x300), source from 0; two
        // transfers, no imem bit.
        (B + 0x110, 0x0100_0003),
        (B + 0x128, 0),
        (B + 0x114, 0x000),
        (B + 0x11c, 0x000),
        (B + 0x118, 0x604),
        (B + 0x114, 0x100),
        (B + 0x11c, 0x100),
        (B + 0x118, 0x604),
        // program_brom_ga102: PARAADDR[0], ENGIDMASK, CURR_UCODE_ID,
        // MOD_SEL = RSA-3K.
        (B2 + 0x210, 0x80),
        (B2 + 0x19c, 0x400),
        (B2 + 0x198, 3),
        (B2 + 0x180, 1),
        // BOOTVEC.
        (B + 0x104, 0),
        // boot: MAILBOX0 (MAILBOX1 was not given), CPUCTL.startcpu.
        (B + 0x040, 0xcafe),
        (B + 0x100, 0x2),
    ];
    assert_eq!(writes(&bar.into_recorder()), expected);
}

#[test]
fn a_riscv_core_is_switched_and_the_alias_is_used_when_enabled() {
    let rom = rom();
    let mut bar = Sim::ga104(&rom, Vec::new());
    let s = SEC2.base;
    bar.set(s + reg::RISCV_BCR_CTRL, reg::BCR_CTRL_CORE_SELECT_RISCV);
    bar.set(s + reg::CPUCTL, reg::CPUCTL_ALIAS_EN);
    let clock = SimClock::new(1_000);
    let sec2 = Falcon::new(&bar, SEC2, true).unwrap();
    sec2.reset(&mut bar, &clock).unwrap();
    // Reset leaves CPUCTL as the model sets it; turn the alias back on.
    bar.set(s + reg::CPUCTL, reg::CPUCTL_ALIAS_EN);
    sec2.boot(&mut bar, &clock, None, None).unwrap();
    assert_eq!(
        writes(&bar.into_recorder()),
        [
            (s + 0x3c0, 1),
            (s + 0x3c0, 0),
            // select_core_ga102: core_select back to falcon.
            (s + 0x1668, 0),
            (s + 0x084, sim::GA104_BOOT_0),
            // CPUCTL_ALIAS.startcpu.
            (s + 0x130, 0x2),
        ]
    );
}

#[test]
fn every_wait_ends_at_its_deadline() {
    let rom = rom();
    // A clock that moves 1 ms a read: Nova's deadlines are 20 ms for
    // scrubbing, 10 ms for core select, 2 s for DMA and for halt.
    let cases: [(&str, fn(&mut sim::FalconModel), u64); 4] = [
        ("memory scrubbing", |m| m.scrub_stuck = true, 20),
        ("core select", |m| m.core_select_stuck = true, 10),
        ("DMA transfer", |m| m.dma_stuck = true, 2000),
        ("halt", |m| m.never_halts = true, 2000),
    ];
    for (what, break_it, deadline_ms) in cases {
        let mut bar = Sim::ga104(&rom, Tally::default());
        break_it(bar.falcon(GSP).unwrap());
        bar.set(GSP.base + reg::RISCV_BCR_CTRL, reg::BCR_CTRL_CORE_SELECT_RISCV);
        let clock = SimClock::new(1_000_000);
        let gsp = Falcon::new(&bar, GSP, false).unwrap();
        let result = gsp
            .reset(&mut bar, &clock)
            .and_then(|()| gsp.dma_load(&mut bar, &clock, &image()))
            .and_then(|()| gsp.boot(&mut bar, &clock, None, None).map(|_| ()));
        assert_eq!(result, Err(Error::Timeout(what)), "{what}");
        // It gave up after about the deadline's worth of polls, no more.
        let polls = bar.recorder().reads as u64;
        assert!(polls < deadline_ms + 200, "{what}: {polls} reads");
        assert!(clock.now_ns() > deadline_ms * 1_000_000, "{what}");
    }
}

#[test]
fn a_reset_that_is_not_ready_in_time_goes_on() {
    // Nova does not fail when reset_ready never shows: it waits 150 us and
    // carries on.
    let rom = rom();
    let mut bar = Sim::ga104(&rom, Tally::default());
    bar.set(GSP.base + reg::HWCFG2, 0);
    let clock = SimClock::new(1_000);
    Falcon::new(&bar, GSP, false)
        .unwrap()
        .reset(&mut bar, &clock)
        .unwrap();
}

#[test]
fn a_falcon_nova_does_not_know_is_refused_by_reading_alone() {
    let rom = rom();
    for hwcfg1 in [0x00, 0x08, 0x0f, 0x16, 0x1f] {
        let mut bar = Sim::ga104(&rom, Tally::default());
        bar.set(GSP.base + reg::HWCFG1, hwcfg1);
        assert_eq!(
            Falcon::new(&bar, GSP, false),
            Err(Error::BadHwcfg(hwcfg1)),
            "{hwcfg1:#x}"
        );
        assert_eq!(bar.recorder().writes, 0);
    }
    let mut bar = Sim::ga104(&rom, Tally::default());
    bar.set(GSP.base + reg::HWCFG2, reg::HWCFG2_RESET_READY);
    assert_eq!(Falcon::new(&bar, GSP, true), Err(Error::NoRiscv));
    assert!(Falcon::new(&bar, GSP, false).is_ok());
    assert_eq!(bar.recorder().writes, 0);
}

#[test]
fn an_image_that_cannot_load_changes_nothing() {
    let rom = rom();
    let good = image();
    let bad = [
        (LoadImage { dma_base: 0x1_0000_0080, ..good }, Error::Unaligned),
        (
            LoadImage {
                dmem: LoadTarget {
                    src_start: 0x380,
                    ..good.dmem
                },
                ..good
            },
            Error::Unaligned,
        ),
        (LoadImage { size: 0x4ff, ..good }, Error::OutOfRange),
        (
            LoadImage {
                imem: LoadTarget {
                    len: u32::MAX,
                    ..good.imem
                },
                ..good
            },
            Error::OutOfRange,
        ),
        (
            LoadImage {
                imem: LoadTarget {
                    dst_start: 0xff_ff00,
                    ..good.imem
                },
                ..good
            },
            Error::OutOfRange,
        ),
        (LoadImage { dma_base: 1 << 49, ..good }, Error::OutOfRange),
        (LoadImage { dma_base: u64::MAX - 0xff, ..good }, Error::OutOfRange),
    ];
    for (image, error) in bad {
        let mut bar = Sim::ga104(&rom, Tally::default());
        let clock = SimClock::new(1_000);
        let gsp = Falcon::new(&bar, GSP, false).unwrap();
        assert_eq!(gsp.dma_load(&mut bar, &clock, &image), Err(error), "{image:x?}");
        assert_eq!(bar.recorder().writes, 0, "{image:x?}");
    }
}

#[test]
fn the_fuse_version_is_the_highest_bit_set_and_only_read() {
    let rom = rom();
    let mut bar = Sim::ga104(&rom, Tally::default());
    // SEC2, ucode 3: the third register from 0x824140.
    bar.set(0x82_4148, 0b0100);
    assert_eq!(falcon::signature_fuse_version(&bar, 0x0001, 3), Ok(3));
    bar.set(0x82_4148, 0xffff);
    assert_eq!(falcon::signature_fuse_version(&bar, 0x0001, 3), Ok(16));
    // Unfused.
    assert_eq!(falcon::signature_fuse_version(&bar, 0x0001, 4), Ok(0));
    // GSP and NVDEC have their own.
    bar.set(0x82_41c0, 1);
    assert_eq!(falcon::signature_fuse_version(&bar, 0x0400, 1), Ok(1));
    bar.set(0x82_413c, 0b10);
    assert_eq!(falcon::signature_fuse_version(&bar, 0x0004, 16), Ok(2));
    assert_eq!(
        falcon::signature_fuse_version(&bar, 0x0001, 0),
        Err(Error::BadUcodeId(0))
    );
    assert_eq!(
        falcon::signature_fuse_version(&bar, 0x0001, 17),
        Err(Error::BadUcodeId(17))
    );
    assert_eq!(
        falcon::signature_fuse_version(&bar, 0x0002, 1),
        Err(Error::BadEngineMask(2))
    );
    assert_eq!(bar.recorder().writes, 0);
    assert_eq!(bar.read32(0x82_4148), 0xffff);
}
