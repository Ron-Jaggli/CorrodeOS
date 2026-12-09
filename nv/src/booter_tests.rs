//! Booter: a file built by hand, the real `booter_load-570.144.bin`, the
//! signature choice, the patch, and a run on the simulator's SEC2.

use crate::booter::{Booter, Error};
use crate::falcon::{self, Falcon, SEC2};
use crate::sim::{self, Access, Sim, SimClock, Tally};

fn put(file: &mut [u8], at: usize, value: u32) {
    file[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// An `nvfw` file laid out as `HsFirmware` reads one: the bin header, the
/// HS v2 header at 0x20, its fields at 0x60.., two 16-byte signatures at
/// 0x80, the load header with one app at 0xa0, and 0x400 bytes of payload
/// at 0x100 -- 0x300 of code, 0x100 of data, the signature patched 0x40
/// into the data. File fuse version 2, SEC2 (mask 1), ucode 3.
pub(crate) fn file(signatures: u32) -> Vec<u8> {
    let mut f = vec![0u8; 0x500];
    for (at, value) in [(0, 0x10de), (4, 1), (12, 0x20), (16, 0x100), (20, 0x400)] {
        put(&mut f, at, value);
    }
    let hs = [0x80, 16 * signatures, 0x60, 0x64, 0x68, 12, 0x74, 0xa0, 0x1c];
    for (i, value) in hs.iter().enumerate() {
        put(&mut f, 0x20 + 4 * i, *value);
    }
    for (at, value) in [(0x60, 0x340), (0x64, 0), (0x68, 2), (0x6c, 1), (0x70, 3), (0x74, signatures)] {
        put(&mut f, at, value);
    }
    f[0x80..0x90].fill(0x11);
    f[0x90..0xa0].fill(0x22);
    for (i, value) in [0, 0x300, 0x300, 0x100, 1, 0, 0x300].iter().enumerate() {
        put(&mut f, 0xa0 + 4 * i, *value);
    }
    for (i, byte) in f[0x100..0x500].iter_mut().enumerate() {
        *byte = i as u8;
    }
    f
}

#[test]
fn a_hand_built_booter_gives_nova_s_load_plan() {
    let f = file(2);
    let booter = Booter::parse(&f).unwrap();
    assert_eq!(
        (booter.imem.src_start, booter.imem.dst_start, booter.imem.len),
        (0, 0, 0x300)
    );
    assert_eq!(
        (booter.dmem.src_start, booter.dmem.dst_start, booter.dmem.len),
        (0x300, 0, 0x100)
    );
    assert_eq!(
        (booter.brom.pkc_data_offset, booter.brom.engine_id_mask, booter.brom.ucode_id),
        (0x40, 1, 3)
    );
    let image = booter.load_image(0x2_0000_0000);
    assert_eq!((image.size, image.boot_addr, image.dma_base), (0x400, 0, 0x2_0000_0000));
}

#[test]
fn the_signature_is_chosen_by_fuse_version_and_patched_in() {
    let f = file(2);
    let booter = Booter::parse(&f).unwrap();
    // Fuses read 0: the last. Otherwise the file's version (2) minus the
    // chip's is the index.
    assert_eq!(booter.signature(0), Ok(Some(&[0x22u8; 16][..])));
    assert_eq!(booter.signature(2), Ok(Some(&[0x11u8; 16][..])));
    assert_eq!(booter.signature(1), Ok(Some(&[0x22u8; 16][..])));
    assert_eq!(booter.signature(3), Err(Error::NoSignature));
    assert_eq!(booter.signature(u32::MAX), Err(Error::NoSignature));

    let mut out = vec![0u8; 0x400];
    booter.patch(2, &mut out).unwrap();
    assert_eq!(&out[0x340..0x350], &[0x11; 16]);
    // Everything else is the payload as it was.
    assert_eq!(&out[..0x340], &f[0x100..0x440]);
    assert_eq!(&out[0x350..], &f[0x450..0x500]);
    assert_eq!(booter.patch(2, &mut [0u8; 0x3ff]), Err(Error::WrongBuffer));
    assert_eq!(booter.patch(3, &mut out), Err(Error::NoSignature));

    // An unsigned file is copied as it is.
    let unsigned = file(0);
    let booter = Booter::parse(&unsigned).unwrap();
    assert_eq!(booter.signature(0), Ok(None));
    booter.patch(0, &mut out).unwrap();
    assert_eq!(&out[..], &unsigned[0x100..]);
}

#[test]
fn the_fuse_version_comes_from_sec2_s_fuse_by_reading() {
    let f = file(2);
    let booter = Booter::parse(&f).unwrap();
    let mut rom = [0u8; sim::VBIOS_LEN];
    sim::build_vbios(&mut rom);
    let mut bar = Sim::ga104(&rom, Tally::default());
    // SEC2's fuse for ucode 3.
    bar.set(falcon::FUSE_OPT_FPF_SEC2_UCODE1_VERSION + 8, 0b10);
    assert_eq!(booter.fuse_version(&bar), Ok(2));
    assert_eq!(bar.recorder().writes, 0);
}

#[test]
fn booter_runs_on_sec2_with_the_meta_address_in_its_mailboxes() {
    let f = file(2);
    let booter = Booter::parse(&f).unwrap();
    let mut rom = [0u8; sim::VBIOS_LEN];
    sim::build_vbios(&mut rom);
    let mut bar = Sim::ga104(&rom, Vec::new());
    let clock = SimClock::new(1_000);
    let sec2 = Falcon::new(&bar, SEC2, true).unwrap();
    booter
        .run(&sec2, &mut bar, &clock, 0x2_0000_0000, 0x1_2345_6000)
        .unwrap();
    let model = *bar.falcon(SEC2).unwrap();
    assert_eq!((model.imem_transfers, model.dmem_transfers, model.starts), (3, 1, 1));
    let s = SEC2.base;
    let s2 = SEC2.base2;
    let writes: Vec<(usize, u32)> = bar
        .into_recorder()
        .iter()
        .filter_map(|a| match *a {
            Access::Write { offset, value } => Some((offset, value)),
            _ => None,
        })
        .collect();
    // Only SEC2's registers were written.
    assert!(writes.iter().all(|(at, _)| (s..s + 0x2000).contains(at)));
    assert_eq!(&writes[..3], &[(s + 0x3c0, 1), (s + 0x3c0, 0), (s + 0x84, sim::GA104_BOOT_0)]);
    // DMEM's base is the payload's plus the data offset.
    assert!(writes.contains(&(s + 0x110, (0x2_0000_0300u64 >> 8) as u32)));
    assert!(writes.contains(&(s2 + 0x210, 0x40)));
    assert!(writes.contains(&(s2 + 0x19c, 1)));
    assert!(writes.contains(&(s2 + 0x198, 3)));
    let tail = &writes[writes.len() - 4..];
    assert_eq!(
        tail,
        &[(s + 0x104, 0), (s + 0x40, 0x2345_6000), (s + 0x44, 0x1), (s + 0x100, 0x2)]
    );

    // A Booter that refuses says so in mailbox 0.
    let mut bar = Sim::ga104(&rom, Tally::default());
    bar.falcon(SEC2).unwrap().exit_mailbox0 = 0xbad;
    assert_eq!(
        booter.run(&sec2, &mut bar, &clock, 0x2_0000_0000, 0x1_2345_6000),
        Err(Error::Refused(0xbad))
    );
}

#[test]
fn broken_files_are_errors_not_panics() {
    let good = file(2);
    for at in 0..0x100 {
        for value in [0u8, 1, 0x7f, 0x80, 0xff] {
            let mut f = good.clone();
            f[at] = value;
            if let Ok(booter) = Booter::parse(&f) {
                let mut out = vec![0u8; booter.hs.payload().len()];
                for fuse in [0, 1, 2, 3, 16] {
                    let _ = booter.patch(fuse, &mut out);
                }
            }
        }
    }
    for cut in 0..good.len() {
        assert!(Booter::parse(&good[..cut]).is_err());
    }
    // Offsets near the top of u32. `HsFirmware::parse` adds to them; the
    // sums are checked now, though each base is read before it is added to
    // and so already had to lie inside the file -- this keeps it so
    // whatever order the reads are written in.
    for (at, value) in [(12, 0xffff_fffc), (0x20 + 16, 0xffff_fffe), (0x20 + 28, 0xffff_fff0)] {
        let mut f = good.clone();
        put(&mut f, at, value);
        assert!(Booter::parse(&f).is_err(), "{at:#x}");
    }
}

#[test]
fn the_real_booter_load() {
    let Some(f) = crate::tests::real("booter_load") else {
        return;
    };
    let booter = Booter::parse(&f).unwrap();
    let payload = booter.hs.payload();
    eprintln!(
        "booter_load: payload {:#x} bytes; IMEM {:#x}+{:#x}, DMEM {:#x}+{:#x}; pkc data at {:#x}, engines {:#x}, ucode {}, file fuse version {}, {} signature(s) of {:?} bytes",
        payload.len(),
        booter.imem.src_start,
        booter.imem.len,
        booter.dmem.src_start,
        booter.dmem.len,
        booter.brom.pkc_data_offset,
        booter.brom.engine_id_mask,
        booter.brom.ucode_id,
        booter.hs.fuse_version,
        booter.hs.signature_count,
        booter.hs.signature_len()
    );
    // It is for SEC2.
    assert_eq!(booter.brom.engine_id_mask & 1, 1);
    let len = booter.hs.signature_len().unwrap();
    assert_eq!(len, 384);
    // Every fuse version the file has a signature for, and 0, patches.
    let mut out = vec![0u8; payload.len()];
    for fuse in 0..=booter.hs.fuse_version {
        match booter.signature(fuse) {
            Ok(Some(signature)) => {
                booter.patch(fuse, &mut out).unwrap();
                let at = booter.hs.patch_location as usize;
                assert_eq!(&out[at..at + len], signature);
            }
            Ok(None) => unreachable!("the real Booter is signed"),
            Err(Error::NoSignature) => {}
            Err(other) => panic!("{other:?}"),
        }
    }
    // And the plan loads on the simulator's SEC2.
    let mut rom = [0u8; sim::VBIOS_LEN];
    sim::build_vbios(&mut rom);
    let mut bar = Sim::ga104(&rom, Tally::default());
    let clock = SimClock::new(1_000);
    let sec2 = Falcon::new(&bar, SEC2, true).unwrap();
    booter
        .run(&sec2, &mut bar, &clock, 0x2_0000_0000, 0x1_0000_0000)
        .unwrap();
    let model = *bar.falcon(SEC2).unwrap();
    assert_eq!(model.imem_transfers, booter.imem.len.div_ceil(256));
    assert_eq!(model.dmem_transfers, booter.dmem.len.div_ceil(256));
    eprintln!(
        "booter_load on the simulated SEC2: {} IMEM and {} DMEM transfers, {} register writes",
        model.imem_transfers,
        model.dmem_transfers,
        bar.recorder().writes
    );
}
