//! Running a Windows program from the files (`window::RUN`), as the
//! terminal's `win` and Files both do: the text sent ahead of `RUN`, then
//! the program's output read line by line until the kernel says it ended.
//!
//! The window server takes `RUN` on its runner's endpoint alone
//! (`app::RUNNER`, which the terminal and Files are given with the files),
//! starts the program seeing its own folder, and hands back the endpoint
//! its output goes to. That lands in `app::PROGRAM`, deleted again at the
//! end.

use crate::abi::{app, log, window};
use crate::{Error, Message};

/// How a program that started came to the end of its output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// It exited, with this exit code.
    Exited(u32),
    /// It faulted, on this exception vector, and was stopped.
    Faulted(u8),
    /// It was still running when no more of it was shown.
    StillRunning,
    /// It ran 10 seconds and was stopped.
    Stopped,
    /// It opened a window and is running there; nothing more of it comes
    /// back here.
    Windowed,
    /// The output endpoint failed before the end was said.
    Lost,
}

/// Why a program did not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotStarted {
    /// The text would pass `window::RUN_TEXT_MOST`.
    TooLong,
    /// The window server would not take the text.
    NotTaken,
    /// The call to the window server failed.
    NoAnswer(Error),
    /// The window server said no, with a Windows error number: 2, no such
    /// file; 5, the caller holds no runner endpoint; 193, not a program.
    Refused(u64),
}

impl NotStarted {
    /// Why, as `win` says it.
    pub fn why(&self) -> &'static str {
        match self {
            NotStarted::TooLong => "the command line is too long",
            NotStarted::NotTaken => "the desktop would not take the command line",
            NotStarted::NoAnswer(crate::Error::TimedOut) => "the desktop did not answer in time",
            NotStarted::NoAnswer(_) => "the desktop did not answer",
            NotStarted::Refused(2) => "no such file",
            NotStarted::Refused(5) => "this program may not run one",
            NotStarted::Refused(193) => "not a program Verdigris runs",
            NotStarted::Refused(_) => "not started",
        }
    }
}

/// How long the runner has to take a program: loading one is milliseconds.
const RUNNER_WAIT_NS: u64 = 5_000_000_000;

/// Run what `text` says -- the program's absolute path, a line feed, and
/// its arguments quoted as on Windows -- and give `each` its output: each
/// piece of text, and whether it ends a line. `note` gets the kernel's
/// lines about the program (where it faulted), likewise in pieces; they
/// are not the program's.
pub fn run(
    text: &str,
    mut each: impl FnMut(&str, bool),
    mut note: impl FnMut(&str, bool),
) -> Result<Ended, NotStarted> {
    // The runner is the window server's: if it ever stopped answering, the
    // program asking (Files, a terminal) must not stop with it.
    let deadline = crate::now_ns().saturating_add(RUNNER_WAIT_NS);
    stage(text, deadline)?;
    let _ = crate::delete(app::PROGRAM);
    let answer = crate::call_until(app::RUNNER, Message::new(window::RUN, [0; 4]), Some(app::PROGRAM), deadline)
        .map_err(NotStarted::NoAnswer)?
        .message
        .words;
    if answer[0] != 1 {
        return Err(NotStarted::Refused(answer[1]));
    }
    let ended = loop {
        let Ok(received) = crate::recv(app::PROGRAM, None, None) else {
            break Ended::Lost;
        };
        let words = received.message.words;
        let mut bytes = [0u8; 32];
        for (chunk, word) in bytes.as_chunks_mut::<8>().0.iter_mut().zip(words) {
            *chunk = word.to_le_bytes();
        }
        let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
        let piece = core::str::from_utf8(&bytes[..end]).unwrap_or("?");
        match received.message.label {
            log::TEXT => each(piece, false),
            log::LINE => each(piece, true),
            log::NOTE_TEXT => note(piece, false),
            log::NOTE => note(piece, true),
            log::END => {
                break match words[0] {
                    log::END_RUNNING => Ended::StillRunning,
                    log::END_STOPPED => Ended::Stopped,
                    log::END_WINDOWED => Ended::Windowed,
                    log::END_FAULTED => Ended::Faulted(words[1] as u8),
                    _ => Ended::Exited(words[1] as u32),
                };
            }
            _ => {}
        }
    };
    let _ = crate::delete(app::PROGRAM);
    Ok(ended)
}

/// Send `text` ahead of a `RUN` (or a `WIN_MISSING`).
fn stage(text: &str, deadline: u64) -> Result<(), NotStarted> {
    if text.len() > window::RUN_TEXT_MOST {
        return Err(NotStarted::TooLong);
    }
    for chunk in text.as_bytes().chunks(32) {
        let mut bytes = [0u8; 32];
        bytes[..chunk.len()].copy_from_slice(chunk);
        let taken = crate::call_until(app::RUNNER, Message::new(window::RUN_TEXT, words_of(&bytes)), None, deadline);
        if !taken.is_ok_and(|answer| answer.message.words[0] == 1) {
            return Err(NotStarted::NotTaken);
        }
    }
    Ok(())
}

/// Every function Verdigris offers, to `each` as DLL and name: read from
/// the table the loader binds imports from (`window::WIN_EXPORTS`), for
/// `win --list`.
pub fn each_export(each: impl FnMut(&str, &str)) -> Result<(), NotStarted> {
    let deadline = crate::now_ns().saturating_add(RUNNER_WAIT_NS);
    listing(window::WIN_EXPORTS, deadline, each)
}

/// Every import of the program at `path` that Verdigris does not have, to
/// `each` as DLL and name, without running it (`window::WIN_MISSING`): why
/// `win` would refuse it, for `win --why`.
pub fn each_missing(path: &str, each: impl FnMut(&str, &str)) -> Result<(), NotStarted> {
    let deadline = crate::now_ns().saturating_add(RUNNER_WAIT_NS);
    stage(path, deadline)?;
    listing(window::WIN_MISSING, deadline, each)
}

/// Read `WIN_EXPORTS` or `WIN_MISSING` entry by entry.
fn listing(label: u64, deadline: u64, mut each: impl FnMut(&str, &str)) -> Result<(), NotStarted> {
    let ask = |which: u64, part: u64| {
        crate::call_until(app::RUNNER, Message::new(label, [which << 1 | part, 0, 0, 0]), None, deadline)
            .map(|answer| answer.message.words)
            .map_err(NotStarted::NoAnswer)
    };
    let mut which = 0;
    loop {
        let head = ask(which, 0)?;
        if head[0] == u64::MAX {
            return Err(NotStarted::Refused(head[1]));
        }
        if which >= head[0] {
            return Ok(());
        }
        let rest = ask(which, 1)?;
        let mut dll = [0u8; 16];
        dll[..8].copy_from_slice(&head[1].to_le_bytes());
        dll[8..].copy_from_slice(&head[2].to_le_bytes());
        let mut name = [0u8; 40];
        name[..8].copy_from_slice(&head[3].to_le_bytes());
        for (chunk, word) in name[8..].chunks_mut(8).zip(rest) {
            chunk.copy_from_slice(&word.to_le_bytes());
        }
        let text = |bytes: &[u8]| -> usize { bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len()) };
        let (dll, name) = (&dll[..text(&dll)], &name[..text(&name)]);
        each(core::str::from_utf8(dll).unwrap_or("?"), core::str::from_utf8(name).unwrap_or("?"));
        which += 1;
    }
}

/// A fault as Windows names the exception, and the exception code, which
/// is also the exit code Windows gives a program it ended for one.
pub fn exception(vector: u8) -> (&'static str, u32) {
    match vector {
        0 => ("integer divide by zero", 0xc000_0094),
        3 => ("breakpoint", 0x8000_0003),
        6 => ("illegal instruction", 0xc000_001d),
        13 | 14 => ("access violation", 0xc000_0005),
        17 => ("misaligned data", 0x8000_0002),
        _ => ("unknown exception", 0xc000_0001),
    }
}

/// 32 bytes as four little-endian words.
fn words_of(bytes: &[u8; 32]) -> [u64; 4] {
    let mut words = [0u64; 4];
    for (word, chunk) in words.iter_mut().zip(bytes.as_chunks::<8>().0) {
        *word = u64::from_le_bytes(*chunk);
    }
    words
}
