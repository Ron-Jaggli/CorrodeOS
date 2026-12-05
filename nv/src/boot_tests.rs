//! The whole GSP boot against the simulator: with firmware files built by
//! hand (always), with the real `570.144` files (when present, writing a
//! transcript of every register access to `build/nvidia-dry-run.log`), and
//! failing at each step it can fail at.
//!
//! The simulated card's side -- WPR2 appearing after FWSEC, the RISC-V core
//! coming up after Booter -- is scripted (`Sim::script_gsp_boot`), not
//! emulated. Passing shows the driver's half follows the references.

use crate::boot::{self, boot_gsp, Buffers, Error, Failed, Files, Placement, Report, Step};
use crate::chip::Chipset;
use crate::falcon::{self, reg, GSP, SEC2};
use crate::fb::{FbLayout, VgaWorkspace};
use crate::firmware::{self, RiscvDescriptor};
use crate::sim::{self, Access, Recorder, Sim, SimClock, Tally};
use crate::{booter, regs};

const GIB: u64 = 1 << 30;

fn put(file: &mut [u8], at: usize, value: u32) {
    file[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// A GSP bootloader file: `nvfw` header, `RM_RISCV_UCODE_DESC` at 0x20,
/// 0x2000 bytes of payload at 0x100.
pub(crate) fn tiny_bootloader() -> Vec<u8> {
    let mut f = vec![0u8; 0x2100];
    for (at, value) in [(0, 0x10de), (4, 1), (12, 0x20), (16, 0x100), (20, 0x2000)] {
        put(&mut f, at, value);
    }
    let desc = [(0, 1), (7, 0x5701_44), (8, 0), (9, 0x100), (10, 0x800), (11, 0x800), (12, 0x1000), (13, 0x1000)];
    for (n, value) in desc {
        put(&mut f, 0x20 + 4 * n, value);
    }
    f
}

/// A GSP-RM file: ELF64 with `.fwimage` (`image` bytes) and
/// `.fwsignature_ga10x` (4096 bytes) sections and a section-name table.
pub(crate) fn tiny_gsp(image: usize) -> Vec<u8> {
    let names = b"\0.fwimage\0.fwsignature_ga10x\0.shstrtab\0";
    let image_at = 0x200;
    let sig_at = image_at + image;
    let mut f = vec![0u8; sig_at + 4096];
    f[0..4].copy_from_slice(b"\x7fELF");
    f[4] = 2;
    f[0x28..0x30].copy_from_slice(&0x40u64.to_le_bytes());
    f[0x3a..0x3c].copy_from_slice(&64u16.to_le_bytes());
    f[0x3c..0x3e].copy_from_slice(&4u16.to_le_bytes());
    f[0x3e..0x40].copy_from_slice(&3u16.to_le_bytes());
    let sections = [(0u32, 0u64, 0u64), (1, image_at as u64, image as u64), (10, sig_at as u64, 4096), (29, 0x140, names.len() as u64)];
    for (i, (name, offset, size)) in sections.iter().enumerate() {
        let h = 0x40 + 64 * i;
        put(&mut f, h, *name);
        f[h + 0x18..h + 0x20].copy_from_slice(&offset.to_le_bytes());
        f[h + 0x20..h + 0x28].copy_from_slice(&size.to_le_bytes());
    }
    f[0x140..0x140 + names.len()].copy_from_slice(names);
    for (i, byte) in f[image_at..sig_at].iter_mut().enumerate() {
        *byte = (i / 4096) as u8;
    }
    f
}

struct Scratch {
    rom: Vec<u8>,
    fwsec: Vec<u8>,
    booter: Vec<u8>,
    radix3: Vec<u8>,
}

impl Scratch {
    fn new() -> Scratch {
        Scratch {
            rom: vec![0; regs::PROM_SCAN_MAX],
            fwsec: vec![0; 1 << 20],
            booter: vec![0; 1 << 20],
            radix3: vec![0; 1 << 20],
        }
    }

    fn buffers(&mut self) -> Buffers<'_> {
        Buffers {
            rom: &mut self.rom,
            fwsec: &mut self.fwsec,
            booter: &mut self.booter,
            radix3: &mut self.radix3,
        }
    }
}

fn vbios() -> [u8; sim::VBIOS_LEN] {
    let mut rom = [0u8; sim::VBIOS_LEN];
    sim::build_vbios(&mut rom);
    rom
}

/// Where FRTS goes for these files on the simulated 8 GiB GA104, worked
/// out separately from the boot.
fn frts(files: &Files) -> core::ops::Range<u64> {
    let (bin, _) = RiscvDescriptor::parse(files.bootloader).unwrap();
    let image = firmware::elf_section(files.gsp, b".fwimage").unwrap();
    FbLayout::new(
        Chipset::Ga104,
        8 * GIB,
        VgaWorkspace::Register(0),
        u64::from(bin.data_size),
        image.len() as u64,
    )
    .unwrap()
    .frts
}

/// Boot a scripted GA104 with `files`, after `tweak` has had its way with
/// the simulator.
fn run<R: Recorder>(
    files: &Files,
    recorder: R,
    tweak: impl FnOnce(&mut Sim<'_, R>),
) -> (Result<(), Failed>, Report, Sim<'static, R>) {
    let rom: &'static [u8] = Box::leak(Box::new(vbios()));
    let mut bar = Sim::ga104(rom, recorder);
    bar.script_gsp_boot(frts(files));
    tweak(&mut bar);
    let clock = SimClock::new(1_000);
    let mut scratch = Scratch::new();
    let mut report = Report::default();
    let result = boot_gsp(
        &mut bar,
        &clock,
        files,
        scratch.buffers(),
        &Placement::DRY_RUN,
        &mut report,
    );
    (result, report, bar)
}

/// What the sequence must do, in order, picked out of its writes.
fn milestones(log: &[Access], app_version: u32, placement: &Placement) -> Vec<&'static str> {
    let g = GSP.base;
    let s = SEC2.base;
    let mut seen = Vec::new();
    for access in log {
        let Access::Write { offset, value } = *access else {
            continue;
        };
        let name = match (offset, value) {
            (o, 1) if o == g + reg::ENGINE => "gsp reset",
            (o, 0x2) if o == g + reg::CPUCTL => "gsp start",
            (o, v) if o == g + reg::MAILBOX0 && v == placement.libos as u32 => "gsp mailbox0 = libos",
            (o, 1) if o == s + reg::ENGINE => "sec2 reset",
            (o, v) if o == s + reg::MAILBOX0 && v == placement.wpr_meta as u32 => "sec2 mailbox0 = wpr meta",
            (o, v) if o == s + reg::MAILBOX1 && v == (placement.wpr_meta >> 32) as u32 => "sec2 mailbox1 = wpr meta",
            (o, 0x2) if o == s + reg::CPUCTL => "sec2 start",
            (o, v) if o == g + boot::FALCON_OS && v == app_version => "gsp os version",
            _ => continue,
        };
        seen.push(name);
    }
    seen
}

const ORDER: [&str; 10] = [
    // FWSEC-FRTS on the GSP falcon.
    "gsp reset",
    "gsp start",
    // The GSP falcon, booted with the LIBOS arguments.
    "gsp reset",
    "gsp mailbox0 = libos",
    "gsp start",
    // Booter-load on SEC2.
    "sec2 reset",
    "sec2 mailbox0 = wpr meta",
    "sec2 mailbox1 = wpr meta",
    "sec2 start",
    // The bootloader's version.
    "gsp os version",
];

/// Every write lands in the GSP's or SEC2's falcon registers: the boot
/// never writes the chip's identity, the PROM, WPR2's bounds or a fuse.
fn only_falcons_written(log: &[Access]) {
    for access in log {
        if let Access::Write { offset, .. } = *access {
            let falcon = [GSP, SEC2]
                .iter()
                .any(|e| (e.base..e.base + 0x2000).contains(&offset));
            assert!(falcon, "a write to {offset:#x}");
        }
    }
}

#[test]
fn the_boot_runs_end_to_end_with_files_built_by_hand() {
    let (booter, bootloader, gsp) = (crate::booter_tests::file(2), tiny_bootloader(), tiny_gsp(3 * 4096 + 5));
    let files = Files {
        booter_load: &booter,
        bootloader: &bootloader,
        gsp: &gsp,
    };
    let (result, report, bar) = run(&files, Vec::new(), |_| {});
    assert_eq!(result, Ok(()));
    assert_eq!(report.reached, Some(Step::Done));
    assert_eq!(report.chipset, Some(Chipset::Ga104));
    assert_eq!(report.vbios_len, sim::VBIOS_LEN);
    assert_eq!((report.gsp_fuse, report.fwsec_signature, report.sec2_fuse), (1, Some(0), 1));
    let shape = report.radix3.unwrap();
    assert_eq!((shape.data_pages, shape.table_pages()), (4, 3));
    let meta = report.wpr_meta.unwrap();
    assert_eq!(meta.sysmem_addr_of_radix3_elf, Placement::DRY_RUN.radix3);
    assert_eq!(meta.frts_offset, report.layout.as_ref().unwrap().frts.start);
    assert_eq!(meta.size_of_bootloader, 0x2000);
    assert_eq!(meta.bootloader_code_offset, 0x1000);

    let gsp_model = bar.falcons[0].unwrap();
    let sec2_model = bar.falcons[1].unwrap();
    assert_eq!((gsp_model.starts, sec2_model.starts), (2, 1));
    // FWSEC: 0x300 of code and 0x200 of data; Booter: 0x300 and 0x100.
    assert_eq!((gsp_model.imem_transfers, gsp_model.dmem_transfers), (3, 2));
    assert_eq!((sec2_model.imem_transfers, sec2_model.dmem_transfers), (3, 1));
    let log = bar.into_recorder();
    assert_eq!(milestones(&log, 0x5701_44, &Placement::DRY_RUN), ORDER);
    only_falcons_written(&log);
}

#[test]
fn the_boot_runs_end_to_end_with_the_real_files_and_writes_a_transcript() {
    let (Some(booter), Some(bootloader), Some(gsp)) = (
        crate::tests::real("booter_load"),
        crate::tests::real("bootloader"),
        crate::tests::real("gsp"),
    ) else {
        return;
    };
    let files = Files {
        booter_load: &booter,
        bootloader: &bootloader,
        gsp: &gsp,
    };
    let (result, report, bar) = run(&files, Vec::new(), |_| {});
    assert_eq!(result, Ok(()), "{report:#x?}");
    assert_eq!(report.reached, Some(Step::Done));
    let (_, desc) = RiscvDescriptor::parse(&bootloader).unwrap();
    let shape = report.radix3.unwrap();
    assert_eq!((shape.data_pages, shape.table_pages()), (15513, 33));
    let log = bar.into_recorder();
    assert_eq!(milestones(&log, desc.app_version, &Placement::DRY_RUN), ORDER);
    only_falcons_written(&log);

    let writes = log.iter().filter(|a| a.is_write()).count();
    let reads = log.len() - writes;
    let transcript = transcript(&log);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../build/nvidia-dry-run.log");
    let _ = std::fs::create_dir_all(concat!(env!("CARGO_MANIFEST_DIR"), "/../build"));
    std::fs::write(path, &transcript).unwrap();
    eprintln!(
        "dry run with the real 570.144 files: {} register accesses ({} reads, {} writes), last step {}; transcript in build/nvidia-dry-run.log",
        log.len(),
        reads,
        writes,
        report.reached.unwrap().name()
    );
    eprintln!("layout {:#x?}", report.layout.unwrap());
}

/// One line per access, named where the name is known. PROM reads -- the
/// VBIOS copy -- are folded into a line per run of them.
fn transcript(log: &[Access]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let mut prom_run = 0usize;
    for access in log {
        let (rw, offset, value) = match *access {
            Access::Read { offset, value } => ("R", offset, value),
            Access::Write { offset, value } => ("W", offset, value),
        };
        if rw == "R" && (regs::PROM..regs::PROM + regs::PROM_SCAN_MAX).contains(&offset) {
            prom_run += 1;
            continue;
        }
        if prom_run > 0 {
            let _ = writeln!(out, "R PROM window x {prom_run} (the VBIOS, word by word)");
            prom_run = 0;
        }
        let _ = writeln!(out, "{rw} {offset:#08x} {value:#010x}  {}", name(offset));
    }
    out
}

fn name(offset: usize) -> String {
    let fixed = [
        (regs::PMC_BOOT_0, "NV_PMC_BOOT_0"),
        (regs::PMC_BOOT_42, "NV_PMC_BOOT_42"),
        (regs::GFW_BOOT_PRIV_LEVEL_MASK, "GFW_BOOT_PRIV_LEVEL_MASK"),
        (regs::GFW_BOOT, "GFW_BOOT"),
        (regs::USABLE_FB_SIZE_IN_MB, "USABLE_FB_SIZE_IN_MB"),
        (regs::FUSE_STATUS_OPT_DISPLAY_GA100, "NV_FUSE_STATUS_OPT_DISPLAY"),
        (regs::PDISP_VGA_WORKSPACE_BASE, "NV_PDISP_VGA_WORKSPACE_BASE"),
        (boot::PFB_PRI_MMU_WPR2_ADDR_LO, "NV_PFB_PRI_MMU_WPR2_ADDR_LO"),
        (boot::PFB_PRI_MMU_WPR2_ADDR_HI, "NV_PFB_PRI_MMU_WPR2_ADDR_HI"),
        (boot::PBUS_SW_SCRATCH_0E, "NV_PBUS_SW_SCRATCH(0xe)"),
    ];
    if let Some((_, name)) = fixed.iter().find(|(at, _)| *at == offset) {
        return name.to_string();
    }
    for (base, fuse) in [
        (falcon::FUSE_OPT_FPF_SEC2_UCODE1_VERSION, "SEC2"),
        (falcon::FUSE_OPT_FPF_GSP_UCODE1_VERSION, "GSP"),
        (falcon::FUSE_OPT_FPF_NVDEC_UCODE1_VERSION, "NVDEC"),
    ] {
        if (base..base + 64).contains(&offset) {
            return format!("NV_FUSE_OPT_FPF_{fuse}_UCODE{}_VERSION", (offset - base) / 4 + 1);
        }
    }
    let regs1 = [
        (reg::MAILBOX0, "MAILBOX0"),
        (reg::MAILBOX1, "MAILBOX1"),
        (boot::FALCON_OS, "OS"),
        (reg::RM, "RM"),
        (reg::HWCFG2, "HWCFG2"),
        (reg::CPUCTL, "CPUCTL"),
        (reg::BOOTVEC, "BOOTVEC"),
        (reg::DMACTL, "DMACTL"),
        (reg::DMATRFBASE, "DMATRFBASE"),
        (reg::DMATRFMOFFS, "DMATRFMOFFS"),
        (reg::DMATRFCMD, "DMATRFCMD"),
        (reg::DMATRFFBOFFS, "DMATRFFBOFFS"),
        (reg::DMATRFBASE1, "DMATRFBASE1"),
        (reg::HWCFG1, "HWCFG1"),
        (reg::CPUCTL_ALIAS, "CPUCTL_ALIAS"),
        (reg::ENGINE, "ENGINE"),
        (reg::FBIF_TRANSCFG, "FBIF_TRANSCFG(0)"),
        (reg::FBIF_CTL, "FBIF_CTL"),
        (reg::RISCV_BCR_CTRL, "RISCV_BCR_CTRL"),
    ];
    let regs2 = [
        (reg::MOD_SEL, "FALCON2 MOD_SEL"),
        (reg::BROM_CURR_UCODE_ID, "FALCON2 BROM_CURR_UCODE_ID"),
        (reg::BROM_ENGIDMASK, "FALCON2 BROM_ENGIDMASK"),
        (reg::BROM_PARAADDR, "FALCON2 BROM_PARAADDR(0)"),
        (boot::RISCV_CPUCTL, "RISCV_CPUCTL"),
    ];
    for engine in [GSP, SEC2] {
        for (at, name) in regs1 {
            if offset == engine.base + at {
                return format!("{} {name}", engine.name);
            }
        }
        for (at, name) in regs2 {
            if offset == engine.base2 + at {
                return format!("{} {name}", engine.name);
            }
        }
    }
    String::from("?")
}

#[test]
fn each_step_fails_where_it_should_and_stops_there() {
    let (booter, bootloader, gsp) = (crate::booter_tests::file(2), tiny_bootloader(), tiny_gsp(3 * 4096 + 5));
    let files = Files {
        booter_load: &booter,
        bootloader: &bootloader,
        gsp: &gsp,
    };
    type Tweak = fn(&mut Sim<'_, Tally>);
    let cases: [(Tweak, Step, Error); 9] = [
        (|s| s.set(regs::PMC_BOOT_0, regs::DEAD), Step::Identify, Error::Probe(crate::probe::Error::NotAnswering)),
        (|s| s.set(boot::PFB_PRI_MMU_WPR2_ADDR_HI, 0x10), Step::FwsecFrts, Error::Wpr2AlreadySet),
        (|s| s.set(falcon::FUSE_OPT_FPF_GSP_UCODE1_VERSION + 8, 0), Step::FwsecFrts, Error::Fwsec(crate::fwsec::Error::NoSignature)),
        (|s| s.falcon(GSP).unwrap().exit_mailbox0 = 5, Step::FwsecFrts, Error::FwsecFailed(5)),
        (|s| s.falcon(GSP).unwrap().script[2] = Some(sim::Effect { at_start: 1, offset: boot::PBUS_SW_SCRATCH_0E, value: 0x0003_0000 }), Step::Wpr2, Error::FrtsError(3)),
        (|s| s.falcon(GSP).unwrap().script = [None; 4], Step::Wpr2, Error::Wpr2NotCreated),
        (|s| s.falcon(SEC2).unwrap().exit_mailbox0 = 0xbad, Step::Booter, Error::Booter(booter::Error::Refused(0xbad))),
        (|s| s.falcon(SEC2).unwrap().script = [None; 4], Step::RiscvActive, Error::Falcon(falcon::Error::Timeout("RISC-V active"))),
        (|s| s.falcon(SEC2).unwrap().never_halts = true, Step::Booter, Error::Booter(booter::Error::Falcon(falcon::Error::Timeout("halt")))),
    ];
    for (tweak, at, error) in cases {
        let (result, report, bar) = run(&files, Tally::default(), tweak);
        assert_eq!(result, Err(Failed { step: at, error }), "{at:?}");
        assert_eq!(report.reached, Some(at));
        // Where WPR2 was already there, or the card did not answer, nothing
        // was written at all.
        if matches!(error, Error::Wpr2AlreadySet | Error::Probe(_)) {
            assert_eq!(bar.recorder().writes, 0, "{at:?}");
        }
    }

    // WPR2 somewhere other than asked.
    let (result, _, _) = run(&files, Tally::default(), |s| {
        s.falcon(GSP).unwrap().script[0] = Some(sim::Effect {
            at_start: 1,
            offset: boot::PFB_PRI_MMU_WPR2_ADDR_LO,
            value: 0x10,
        })
    });
    assert!(matches!(
        result,
        Err(Failed {
            step: Step::Wpr2,
            error: Error::Wpr2Misplaced { got: 0x1000, .. }
        })
    ));
}

#[test]
fn buffers_too_small_and_broken_files_are_errors_not_panics() {
    let (booter, bootloader, gsp) = (crate::booter_tests::file(2), tiny_bootloader(), tiny_gsp(3 * 4096 + 5));
    let rom = vbios();
    let boot_with = |files: &Files, sizes: [usize; 4]| {
        let mut bar = Sim::ga104(&rom, Tally::default());
        bar.script_gsp_boot(0..0);
        let (mut a, mut b, mut c, mut d) = (vec![0; sizes[0]], vec![0; sizes[1]], vec![0; sizes[2]], vec![0; sizes[3]]);
        let mut report = Report::default();
        boot_gsp(
            &mut bar,
            &SimClock::new(1_000),
            files,
            Buffers { rom: &mut a, fwsec: &mut b, booter: &mut c, radix3: &mut d },
            &Placement::DRY_RUN,
            &mut report,
        )
    };
    let files = Files { booter_load: &booter, bootloader: &bootloader, gsp: &gsp };
    let big = 1 << 20;
    let step_of = |r: Result<(), Failed>| r.err().map(|f| (f.step, f.error));
    assert_eq!(step_of(boot_with(&files, [16, big, big, big])).map(|s| s.0), Some(Step::Vbios));
    assert_eq!(step_of(boot_with(&files, [big, 0x4ff, big, big])), Some((Step::FwsecFrts, Error::BufferTooSmall)));
    // (WPR2 is scripted over 0..0, so the boot stops at the WPR2 check
    // before it needs the other buffers; with the right script it gets
    // to them.)
    for cut in (0..gsp.len()).step_by(97) {
        let files = Files { gsp: &gsp[..cut], ..files };
        assert!(boot_with(&files, [big; 4]).is_err());
    }
    for cut in (0..bootloader.len()).step_by(53) {
        let files = Files { bootloader: &bootloader[..cut], ..files };
        assert!(boot_with(&files, [big; 4]).is_err());
    }
    let buffers_small = |sizes: [usize; 4], want: Step| {
        let (result, ..) = {
            let rom: &'static [u8] = Box::leak(Box::new(vbios()));
            let mut bar = Sim::ga104(rom, Tally::default());
            bar.script_gsp_boot(frts(&files));
            let (mut a, mut b, mut c, mut d) = (vec![0; sizes[0]], vec![0; sizes[1]], vec![0; sizes[2]], vec![0; sizes[3]]);
            let mut report = Report::default();
            let r = boot_gsp(
                &mut bar,
                &SimClock::new(1_000),
                &files,
                Buffers { rom: &mut a, fwsec: &mut b, booter: &mut c, radix3: &mut d },
                &Placement::DRY_RUN,
                &mut report,
            );
            (r, report)
        };
        assert_eq!(result, Err(Failed { step: want, error: Error::BufferTooSmall }));
    };
    buffers_small([big, big, big, 3 * 4096 - 1], Step::Radix3);
    buffers_small([big, big, 0x3ff, big], Step::Booter);
}
