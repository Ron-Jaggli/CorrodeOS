//! What was last right-clicked, for the menu program to ask: the desktop,
//! or a dock icon and which program it starts.
//!
//! Four words, as the window server answers them: the kind (0 the
//! desktop, 1 a dock icon), the launcher's number for the program, whether
//! it is running, and its window title, 8 bytes.

use alloc::vec::Vec;

use crate::arch::x86_64::without_interrupts;
use crate::sync::SpinLock;

pub const DESKTOP: u64 = 0;
pub const DOCK: u64 = 1;

static CONTEXT: SpinLock<[u64; 4]> = SpinLock::new([0; 4]);

pub fn set(words: [u64; 4]) {
    without_interrupts(|| *CONTEXT.lock() = words);
}

pub fn get() -> [u64; 4] {
    without_interrupts(|| *CONTEXT.lock())
}

/// One window in the desktop menu's list.
#[derive(Clone, Copy)]
pub struct Listed {
    pub window: usize,
    pub front: bool,
    pub minimized: bool,
    /// Its dock tile's colour, 0xRRGGBB.
    pub color: u32,
}

/// The windows as the switcher ordered them when the desktop menu was
/// opened: what the menu lists, and the only ones it may raise.
static WINDOWS: SpinLock<Vec<Listed>> = SpinLock::new(Vec::new());

pub fn set_windows(list: Vec<Listed>) {
    without_interrupts(|| *WINDOWS.lock() = list);
}

/// How many are listed, and the `which`th.
pub fn listed(which: usize) -> (usize, Option<Listed>) {
    without_interrupts(|| {
        let list = WINDOWS.lock();
        (list.len(), list.get(which).copied())
    })
}

/// Whether `window` is one the menu was shown.
pub fn is_listed(window: usize) -> bool {
    without_interrupts(|| WINDOWS.lock().iter().any(|listed| listed.window == window))
}
