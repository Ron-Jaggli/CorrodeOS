//! Standard input and output of a Windows program, on Linux's.
//!
//! Thread-safe via `Mutex<Console>`, never holding the lock across blocking
//! `read(2)` on standard input so background threads reading stdin never
//! stall threads writing stdout/stderr.

use std::sync::{Mutex, OnceLock};

use crate::sys::{self, STDERR_FD, STDIN_FD, STDOUT_FD};

const BLOCK: usize = 64 * 1024;

struct Console {
    out: Vec<u8>,
    err: Vec<u8>,
    held_cr: [bool; 3],
    tty: [Option<bool>; 3],
    stdin_done: bool,
}

static CONSOLE: OnceLock<Mutex<Console>> = OnceLock::new();

fn console() -> &'static Mutex<Console> {
    CONSOLE.get_or_init(|| {
        Mutex::new(Console {
            out: Vec::new(),
            err: Vec::new(),
            held_cr: [false; 3],
            tty: [None; 3],
            stdin_done: false,
        })
    })
}

/// Whether descriptor `fd` is a terminal.
pub fn is_tty(fd: i32) -> bool {
    if !(0..=2).contains(&fd) {
        return false;
    }
    let mut c = console().lock().unwrap();
    *c.tty[fd as usize].get_or_insert_with(|| sys::is_tty(fd))
}

fn flush_out_locked(c: &mut Console) {
    if !c.out.is_empty() {
        sys::write_fd(STDOUT_FD, &c.out);
        c.out.clear();
    }
}

/// Write to standard output (1) or error (2).
pub fn write(fd: i32, bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    let tty_out = if fd == STDOUT_FD { is_tty(STDOUT_FD) } else { false };
    let mut c = console().lock().unwrap();
    let which = fd as usize;
    if fd == STDERR_FD {
        flush_out_locked(&mut c);
    }
    if !c.held_cr[which] && !bytes.contains(&b'\r') {
        if fd == STDERR_FD {
            sys::write_fd(STDERR_FD, bytes);
        } else if tty_out && c.out.is_empty() {
            sys::write_fd(STDOUT_FD, bytes);
        } else {
            c.out.extend_from_slice(bytes);
            if c.out.len() >= BLOCK || tty_out {
                flush_out_locked(&mut c);
            }
        }
        return;
    }
    let mut buf = if fd == STDERR_FD {
        std::mem::take(&mut c.err)
    } else {
        std::mem::take(&mut c.out)
    };
    buf.reserve(bytes.len() + 1);
    for &byte in bytes {
        match byte {
            b'\r' => {
                if c.held_cr[which] {
                    buf.push(b'\r');
                }
                c.held_cr[which] = true;
            }
            b'\n' => {
                c.held_cr[which] = false;
                buf.push(b'\n');
            }
            other => {
                if c.held_cr[which] {
                    buf.push(b'\r');
                    c.held_cr[which] = false;
                }
                buf.push(other);
            }
        }
    }
    if fd == STDERR_FD {
        sys::write_fd(STDERR_FD, &buf);
        buf.clear();
        c.err = buf;
    } else {
        c.out = buf;
        if c.out.len() >= BLOCK || tty_out {
            flush_out_locked(&mut c);
        }
    }
}

/// Send everything waiting: a lone `\r` too, which no `\n` is coming for.
pub fn flush() {
    let mut c = console().lock().unwrap();
    for fd in [STDOUT_FD, STDERR_FD] {
        if std::mem::take(&mut c.held_cr[fd as usize]) {
            if fd == STDOUT_FD {
                c.out.push(b'\r');
            } else {
                sys::write_fd(fd, b"\r");
            }
        }
    }
    flush_out_locked(&mut c);
}

/// Read from standard input: how many bytes, 0 at the end.
pub fn read(buf: &mut [u8]) -> Result<usize, u32> {
    flush();
    let tty = is_tty(STDIN_FD);
    {
        let c = console().lock().unwrap();
        if c.stdin_done && !tty {
            return Ok(0);
        }
    }
    match sys::read_fd(STDIN_FD, buf) {
        Ok(0) => {
            console().lock().unwrap().stdin_done = true;
            Ok(0)
        }
        Ok(got) => Ok(got),
        Err(error) => Err(crate::hostfs::code_of(&std::io::Error::from_raw_os_error(error))),
    }
}
