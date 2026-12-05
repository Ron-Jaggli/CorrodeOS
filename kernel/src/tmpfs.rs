//! `/tmp`: one blob the kernel keeps in memory for every program with a
//! window, a ustar archive of at most [`window::TMP_MOST`] bytes, gone at
//! reboot.
//!
//! The kernel does not read it. `corrode_shell::tmp` is what makes it a
//! tree, in each program, and only takes what lies under `/tmp` from it.
//! Here it is bytes and a version: read at a version ([`window::TMP_GET`]),
//! staged a part at a time by one task ([`window::TMP_PUT`]), and put in
//! place only if it is still at the version the change was made to
//! ([`window::TMP_COMMIT`]), so a program that lost a race reads again and
//! retries rather than undoing another's write.

use alloc::vec::Vec;

use corrode_abi::window;

use crate::arch::x86_64::without_interrupts;
use crate::sync::SpinLock;

struct Blob {
    version: u32,
    bytes: Vec<u8>,
    /// A new copy being put, and the task putting it.
    staged: Vec<u8>,
    stager: usize,
}

static TMP: SpinLock<Blob> = SpinLock::new(Blob {
    version: 0,
    bytes: Vec::new(),
    staged: Vec::new(),
    stager: usize::MAX,
});

/// The version, the length, and up to 24 bytes from `offset`.
pub fn get(offset: usize) -> (u32, usize, [u8; 24]) {
    without_interrupts(|| {
        let tmp = TMP.lock();
        let mut part = [0u8; 24];
        if offset < tmp.bytes.len() {
            let end = (offset + 24).min(tmp.bytes.len());
            part[..end - offset].copy_from_slice(&tmp.bytes[offset..end]);
        }
        (tmp.version, tmp.bytes.len(), part)
    })
}

/// Stage `bytes` at `offset` of a new copy, for `task`. Offset 0 starts
/// one (and takes it from any task that had one going); any other must
/// follow on from the same task's last part.
pub fn put(task: usize, offset: usize, bytes: &[u8]) -> bool {
    without_interrupts(|| {
        let mut tmp = TMP.lock();
        if offset == 0 {
            tmp.staged.clear();
            tmp.stager = task;
        } else if tmp.stager != task || offset != tmp.staged.len() {
            return false;
        }
        if tmp.staged.len() + bytes.len() > window::TMP_MOST || tmp.staged.try_reserve(bytes.len()).is_err() {
            return false;
        }
        tmp.staged.extend_from_slice(bytes);
        true
    })
}

/// Put `task`'s staged copy, `len` bytes, in place if `/tmp` is still at
/// `version`. Whether it was, and the version now.
pub fn commit(task: usize, version: u32, len: usize) -> (bool, u32) {
    without_interrupts(|| {
        let mut tmp = TMP.lock();
        let ok = tmp.stager == task && tmp.staged.len() == len && tmp.version == version;
        if ok {
            let staged = core::mem::take(&mut tmp.staged);
            tmp.bytes = staged;
            tmp.version = tmp.version.wrapping_add(1);
        }
        if tmp.stager == task {
            tmp.stager = usize::MAX;
            tmp.staged = Vec::new();
        }
        (ok, tmp.version)
    })
}
