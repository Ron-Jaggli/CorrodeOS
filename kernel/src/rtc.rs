//! The wall clock: the CMOS real-time clock, read once at boot.
//!
//! Every PC has one, behind ports 0x70 and 0x71, keeping the date while the
//! machine is off. It is read once, paired with the monotonic clock at that
//! instant, and the wall time after that is the pair plus how far the
//! monotonic clock has run. Nothing re-reads the slow chip.
//!
//! QEMU sets it to the host's UTC. On real hardware it may be local time;
//! `timezone` in `/etc/desktop.conf` is how a person says which.

use core::sync::atomic::{AtomicI64, AtomicU64, Ordering};

use crate::arch::x86_64::port::{inb, outb};

/// Seconds since 1970 at [`AT_NS`], or `i64::MIN` before it was read.
static UNIX: AtomicI64 = AtomicI64::new(i64::MIN);
static AT_NS: AtomicU64 = AtomicU64::new(0);

fn register(index: u8) -> u8 {
    // SAFETY: 0x70 selects a CMOS register and 0x71 reads it; both ports
    // belong to the RTC on every PC, and nothing else in the kernel touches
    // them. Bit 7 of the index is left clear, keeping NMIs enabled.
    unsafe {
        outb(0x70, index & 0x7f);
        inb(0x71)
    }
}

/// Every register the date needs, read in one go.
fn snapshot() -> [u8; 7] {
    [0x00, 0x02, 0x04, 0x07, 0x08, 0x09, 0x32].map(register)
}

/// Read the clock and remember it against the monotonic clock. Call once,
/// at boot.
pub fn init() {
    // Wait out an update in progress, then read until two readings agree:
    // the chip ticks over between reads otherwise.
    let mut spins = 0;
    while register(0x0a) & 0x80 != 0 && spins < 100_000 {
        spins += 1;
    }
    let mut reading = snapshot();
    for _ in 0..5 {
        let again = snapshot();
        if again == reading {
            break;
        }
        reading = again;
    }
    let status_b = register(0x0b);
    // BCD or binary, 12 or 24 hour, as status register B says: decoded in
    // corrode_theme::clock, where the host tests check every mode.
    let Some(unix) = corrode_theme::clock::rtc_unix(reading, status_b) else {
        crate::println!("rtc        : the clock reads nonsense -- no wall time");
        return;
    };
    AT_NS.store(crate::time::now_ns(), Ordering::Relaxed);
    UNIX.store(unix, Ordering::Release);
    let (year, month, day) = corrode_theme::clock::civil(unix.div_euclid(86_400));
    let second_of_day = unix.rem_euclid(86_400);
    crate::println!(
        "rtc        : {year}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC ({} register B {status_b:#04x})",
        second_of_day / 3600,
        second_of_day / 60 % 60,
        second_of_day % 60,
        if status_b & 0x04 == 0 { "BCD" } else { "binary" },
    );
}

/// The wall clock as seconds since 1970 and the monotonic nanosecond it was
/// read at: enough for anyone to tell the time from then on.
pub fn anchor() -> Option<(i64, u64)> {
    let unix = UNIX.load(Ordering::Acquire);
    (unix != i64::MIN).then(|| (unix, AT_NS.load(Ordering::Relaxed)))
}
