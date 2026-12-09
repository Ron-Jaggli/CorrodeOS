//! The clipboard: one piece of text, held by the kernel for whichever
//! program puts it there, up to [`window::CLIP_MOST`] bytes.
//!
//! Alt+C and Alt+V do not copy anything themselves: the desk tells the
//! window with the keyboard ([`window::COPY`], [`window::PASTE`]) and the
//! program decides what that means -- the terminal its input line, Settings
//! nothing from a passcode field. A program puts text with
//! [`window::CLIP_PUT`] and takes it with [`window::CLIP_GET`], 24 bytes a
//! call, on the window server's endpoint that every window's program has.
//! What it holds is never written to the log; only how many bytes.

use alloc::vec::Vec;

use corrode_abi::window;

use crate::arch::x86_64::without_interrupts;
use crate::sync::SpinLock;

/// The text, and the task putting it while a put is under way.
static CLIP: SpinLock<(Vec<u8>, usize)> = SpinLock::new((Vec::new(), usize::MAX));

/// One part of a put from `task`: `bytes` at `offset`. Offset 0 starts a
/// new piece of text; any other must follow on from the same task's last
/// part. Whether it was taken, and how long the text is now.
pub fn put(task: usize, offset: usize, bytes: &[u8]) -> (bool, usize) {
    without_interrupts(|| {
        let mut clip = CLIP.lock();
        let (text, putter) = &mut *clip;
        if offset == 0 {
            text.clear();
            *putter = task;
        } else if *putter != task || offset != text.len() {
            return (false, text.len());
        }
        if text.len() + bytes.len() > window::CLIP_MOST {
            return (false, text.len());
        }
        if text.try_reserve(bytes.len()).is_err() {
            return (false, text.len());
        }
        text.extend_from_slice(bytes);
        (true, text.len())
    })
}

/// How long the text is, and up to 24 bytes of it from `offset`.
pub fn get(offset: usize) -> (usize, [u8; 24]) {
    without_interrupts(|| {
        let clip = CLIP.lock();
        let text = &clip.0;
        let mut part = [0u8; 24];
        if offset < text.len() {
            let end = (offset + 24).min(text.len());
            part[..end - offset].copy_from_slice(&text[offset..end]);
        }
        (text.len(), part)
    })
}
