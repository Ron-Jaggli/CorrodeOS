//! Reports: what the kernel knows, as text, for a task that was allowed to
//! ask.
//!
//! A Report capability ([`cap::Object::Report`]) names one of three
//! things -- the running tasks, the PCI functions, the kernel's log -- and
//! has only READ. Mapping it (`SYS_MAP`) makes the kernel write the report
//! afresh into a page run of its own, and maps that run into the caller
//! read-only and never executable. The run is the same for every holder and
//! rewritten under a lock on each map, so a report is as new as the call
//! that asked for it and no holder can change what another reads.
//!
//! Nothing in a report is a number a task could use to reach anything: task
//! ids are names, not authority, and a PCI function listed is not a PCI
//! capability. What a report does give is knowledge -- what is running, what
//! hardware there is, what the kernel said -- and that is why only the
//! grants service hands one out, after the person has said yes.

use core::fmt::Write;

use alloc::vec::Vec;
use corrode_abi::report;

use crate::arch::x86_64::{self, without_interrupts};
use crate::cap::{self, CapError, CapPtr};
use crate::memory;
use crate::mm::paging;
use crate::sync::SpinLock;
use crate::task::{self, State};

const PAGE: u64 = 4096;
/// Where reports go in a task: four terabytes up, a gigabyte apart.
pub const USER_BASE: u64 = 0x0000_0400_0000_0000;
const SPAN: u64 = 1 << 30;

/// Pages of each: tasks, PCI functions, log. The log's cover the ring.
const PAGES: [usize; 3] = [4, 4, 17];

/// The memory object behind each report, made on first use, and held
/// while the report is written so two maps do not interleave.
static OBJECTS: SpinLock<[Option<usize>; 3]> = SpinLock::new([None; 3]);

/// Where a report is in the task that asked, and how many bytes it is.
pub struct Mapped {
    pub address: u64,
    pub len: u64,
}

/// Writes into a slice and stops, quietly, at its end.
struct Cursor<'a> {
    bytes: &'a mut [u8],
    at: usize,
}

impl Write for Cursor<'_> {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let room = self.bytes.len() - self.at;
        let take = text.len().min(room);
        self.bytes[self.at..self.at + take].copy_from_slice(&text.as_bytes()[..take]);
        self.at += take;
        Ok(())
    }
}

/// The state a task is in, in a word.
pub fn state_word(state: State) -> &'static str {
    match state {
        State::New => "new",
        State::Ready => "ready",
        State::Running => "running",
        State::Blocked => "waiting",
        State::Finished => "finished",
    }
}

/// What a PCI class code is, in words: the ones a machine like this has.
pub fn class_word(class: u8, subclass: u8) -> &'static str {
    match (class, subclass) {
        (0x01, 0x08) => "non-volatile memory controller",
        (0x01, _) => "storage controller",
        (0x02, _) => "network controller",
        (0x03, _) => "display controller",
        (0x04, 0x01) | (0x04, 0x03) => "audio device",
        (0x04, _) => "multimedia controller",
        (0x06, 0x00) => "host bridge",
        (0x06, 0x01) => "ISA bridge",
        (0x06, 0x04) => "PCI bridge",
        (0x06, _) => "bridge",
        (0x0c, 0x03) => "USB controller",
        (0x0c, _) => "serial bus controller",
        _ => "device",
    }
}

fn write_tasks(out: &mut Cursor) {
    let mut tasks = alloc::vec![task::TaskInfo::default(); 256];
    let count = task::snapshot(&mut tasks);
    let _ = writeln!(out, "ID  NAME  STATE  KIND  CPU  SWITCHES");
    for info in &tasks[..count] {
        if info.state == State::Finished {
            continue;
        }
        let _ = writeln!(
            out,
            "{}  {}  {}  {}  {}  {}",
            info.id,
            info.name,
            state_word(info.state),
            if info.user { "user" } else { "kernel" },
            info.cpu,
            info.switches
        );
    }
}

fn write_pci(out: &mut Cursor) {
    let mut index = 0;
    while let Some(device) = crate::pci::device(index) {
        let (address, header) = (device.address, device.header);
        let _ = writeln!(
            out,
            "{:02x}:{:02x}.{}  {:04x}:{:04x}  {}",
            address.bus,
            address.device,
            address.function,
            header.vendor,
            header.device,
            class_word(header.class, header.subclass)
        );
        index += 1;
    }
}

fn write_log(out: &mut Cursor) {
    let n = crate::serial::log_tail(&mut out.bytes[..]);
    out.at = n;
}

/// Write report `which` into `bytes`, and say how long it is.
pub fn fill(which: u8, bytes: &mut [u8]) -> usize {
    let mut out = Cursor { bytes, at: 0 };
    match which {
        report::TASKS => write_tasks(&mut out),
        report::PCI => write_pci(&mut out),
        report::LOG => write_log(&mut out),
        _ => {}
    }
    out.at
}

/// Map the report in `slot` into the calling task, freshly written.
/// Requires READ. Read-only, never executable.
pub fn map(slot: CapPtr) -> Result<Mapped, CapError> {
    let which = cap::report_of(slot)?;
    if !(report::TASKS..=report::LOG).contains(&which) {
        return Err(CapError::Invalid);
    }
    let place = which as usize - 1;
    let current = task::current_id().ok_or(CapError::NoSuchTask)?;
    let mut space = task::space_of(current).ok_or(CapError::NoSpace)?;

    // The frames are written under the lock; the mapping, which only
    // reads them, is done after.
    let (object, len) = without_interrupts(|| {
        let mut objects = OBJECTS.lock();
        let object = match objects[place] {
            Some(object) => object,
            None => {
                let made = memory::create(PAGES[place], true).ok_or(CapError::NoSpace)?;
                objects[place] = Some(made);
                made
            }
        };
        let (pointer, size) = memory::in_kernel(object).ok_or(CapError::Stale)?;
        // SAFETY: the kernel's own writable view of memory it made for
        // this; the lock is held, so nobody else writes it, and the only
        // other users map it read-only.
        let bytes = unsafe { core::slice::from_raw_parts_mut(pointer, size) };
        let len = fill(which, bytes);
        // What an earlier, longer report left past the end is not there.
        bytes[len..].fill(0);
        Ok::<_, CapError>((object, len))
    })?;

    let address = USER_BASE + place as u64 * SPAN;
    let pages = (len as u64).div_ceil(PAGE).max(1);
    for page in 0..pages {
        let va = address + page * PAGE;
        let frame = memory::frame_of(object, page as usize).ok_or(CapError::Stale)?;
        if !space.map_4k(va, frame, paging::USER | paging::NO_EXECUTE) {
            return Err(CapError::NoSpace);
        }
        x86_64::flush_page(va);
    }
    Ok(Mapped {
        address,
        len: len as u64,
    })
}

/// A report as text, for the kernel's own checks.
pub fn text(which: u8) -> Vec<u8> {
    let mut bytes = alloc::vec![0u8; PAGES[which as usize - 1] * PAGE as usize];
    let len = fill(which, &mut bytes);
    bytes.truncate(len);
    bytes
}
