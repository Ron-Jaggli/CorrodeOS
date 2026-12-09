//! tool.exe: a Windows program for testing Verdigris on Linux, built by
//! rustc for x86_64-pc-windows-msvc (see `build-tool.sh`). One command a
//! run, named by its first argument:
//!
//!   cat                  copy standard input to standard output
//!   env NAME             print the environment variable, or "(unset)"
//!   cwd                  print the current directory
//!   write PATH TEXT      write TEXT to PATH, read it back, print it
//!   append PATH TEXT     append TEXT to PATH
//!   delete PATH          delete PATH
//!   mkdir PATH           make a directory
//!   exit N               end with exit code N
//!
//! Words are split at spaces. Each outcome is one line: a number is a Windows
//! error (`err N`), so a test can check what a program is told.

#![no_std]
#![no_main]

use core::ffi::c_void;
use core::ptr::null_mut;

type Handle = isize;

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetStdHandle(which: u32) -> Handle;
    fn WriteFile(file: Handle, bytes: *const u8, len: u32, written: *mut u32, overlapped: *mut c_void) -> i32;
    fn ReadFile(file: Handle, bytes: *mut u8, len: u32, read: *mut u32, overlapped: *mut c_void) -> i32;
    fn ExitProcess(code: u32) -> !;
    fn GetCommandLineW() -> *const u16;
    fn CreateFileW(name: *const u16, access: u32, share: u32, sec: *mut c_void, disp: u32, flags: u32, template: Handle) -> Handle;
    fn CloseHandle(handle: Handle) -> i32;
    fn GetEnvironmentVariableW(name: *const u16, buffer: *mut u16, size: u32) -> u32;
    fn GetCurrentDirectoryW(size: u32, buffer: *mut u16) -> u32;
    fn GetLastError() -> u32;
    fn DeleteFileW(name: *const u16) -> i32;
    fn CreateDirectoryW(name: *const u16, sec: *mut c_void) -> i32;
}

const STD_INPUT_HANDLE: u32 = -10i32 as u32;
const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
const INVALID_HANDLE_VALUE: Handle = -1;
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_APPEND_DATA: u32 = 4;
const CREATE_ALWAYS: u32 = 2;
const OPEN_EXISTING: u32 = 3;
const OPEN_ALWAYS: u32 = 4;

fn out(bytes: &[u8]) {
    let mut written = 0;
    // SAFETY: a live buffer; the handle is standard output.
    unsafe { WriteFile(GetStdHandle(STD_OUTPUT_HANDLE), bytes.as_ptr(), bytes.len() as u32, &mut written, null_mut()) };
}

fn number(mut value: u32) {
    let mut digits = [0u8; 10];
    let mut at = digits.len();
    loop {
        at -= 1;
        digits[at] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    out(&digits[at..]);
}

fn error() {
    // Read before anything else is called: a successful WriteFile clears it.
    // SAFETY: no arguments.
    let code = unsafe { GetLastError() };
    out(b"err ");
    number(code);
    out(b"\n");
}

fn wide(units: &[u16]) {
    for unit in units {
        out(&[if *unit < 0x80 { *unit as u8 } else { b'?' }]);
    }
}

/// The nth word of the command line (0 is the program), as units and a zero.
fn word(n: usize, into: &mut [u16; 256]) -> usize {
    let mut line = [0u16; 1024];
    let mut len = 0;
    // SAFETY: the command line ends in a zero.
    while len < line.len() - 1 && unsafe { *GetCommandLineW().add(len) } != 0 {
        line[len] = unsafe { *GetCommandLineW().add(len) };
        len += 1;
    }
    let (mut at, mut index) = (0, 0);
    loop {
        while at < len && line[at] == b' ' as u16 {
            at += 1;
        }
        let quoted = at < len && line[at] == b'"' as u16;
        if quoted {
            at += 1;
        }
        let start = at;
        while at < len && if quoted { line[at] != b'"' as u16 } else { line[at] != b' ' as u16 } {
            at += 1;
        }
        if index == n {
            let count = (at - start).min(255);
            into[..count].copy_from_slice(&line[start..start + count]);
            into[count] = 0;
            return count;
        }
        if at >= len {
            into[0] = 0;
            return 0;
        }
        at += usize::from(quoted);
        index += 1;
    }
}

/// Everything from word `n` on, to the end of the line.
fn rest(n: usize, into: &mut [u8; 256]) -> usize {
    let mut line = [0u16; 1024];
    let mut len = 0;
    // SAFETY: the command line ends in a zero.
    while len < line.len() - 1 && unsafe { *GetCommandLineW().add(len) } != 0 {
        line[len] = unsafe { *GetCommandLineW().add(len) };
        len += 1;
    }
    let mut at = 0;
    for _ in 0..n {
        while at < len && line[at] == b' ' as u16 {
            at += 1;
        }
        while at < len && line[at] != b' ' as u16 {
            at += 1;
        }
    }
    while at < len && line[at] == b' ' as u16 {
        at += 1;
    }
    let mut count = 0;
    while at < len && count < 255 {
        into[count] = line[at] as u8;
        count += 1;
        at += 1;
    }
    count
}

fn read_all(file: Handle) {
    let mut buffer = [0u8; 512];
    loop {
        let mut got = 0;
        // SAFETY: a live buffer.
        let ok = unsafe { ReadFile(file, buffer.as_mut_ptr(), buffer.len() as u32, &mut got, null_mut()) };
        if ok == 0 || got == 0 {
            break;
        }
        out(&buffer[..got as usize]);
    }
}

#[no_mangle]
extern "C" fn start() -> ! {
    let mut command = [0u16; 256];
    let mut arg = [0u16; 256];
    let n = word(1, &mut command);
    let name = &command[..n];
    let is = |text: &[u8]| name.len() == text.len() && name.iter().zip(text).all(|(a, b)| *a == *b as u16);
    word(2, &mut arg);

    if is(b"cat") {
        // SAFETY: standard input.
        read_all(unsafe { GetStdHandle(STD_INPUT_HANDLE) });
    } else if is(b"env") {
        let mut value = [0u16; 256];
        // SAFETY: `arg` ends in a zero; `value` has room for 256 units.
        let len = unsafe { GetEnvironmentVariableW(arg.as_ptr(), value.as_mut_ptr(), 256) };
        if len == 0 {
            out(b"(unset)");
        } else {
            wide(&value[..len as usize]);
        }
        out(b"\n");
    } else if is(b"cwd") {
        let mut dir = [0u16; 256];
        // SAFETY: room for 256 units.
        let len = unsafe { GetCurrentDirectoryW(256, dir.as_mut_ptr()) };
        wide(&dir[..len as usize]);
        out(b"\n");
    } else if is(b"write") || is(b"append") {
        let mut text = [0u8; 256];
        let len = rest(3, &mut text);
        let (access, disp) = if is(b"write") { (GENERIC_READ | GENERIC_WRITE, CREATE_ALWAYS) } else { (FILE_APPEND_DATA, OPEN_ALWAYS) };
        // SAFETY: `arg` ends in a zero.
        let file = unsafe { CreateFileW(arg.as_ptr(), access, 0, null_mut(), disp, 0, 0) };
        if file == INVALID_HANDLE_VALUE {
            error();
        } else {
            let mut written = 0;
            // SAFETY: a live buffer; an open file.
            unsafe { WriteFile(file, text.as_ptr(), len as u32, &mut written, null_mut()) };
            // SAFETY: the file is open.
            unsafe { CloseHandle(file) };
            // SAFETY: `arg` ends in a zero.
            let again = unsafe { CreateFileW(arg.as_ptr(), GENERIC_READ, 0, null_mut(), OPEN_EXISTING, 0, 0) };
            if again == INVALID_HANDLE_VALUE {
                error();
            } else {
                read_all(again);
                out(b"\n");
                // SAFETY: the file is open.
                unsafe { CloseHandle(again) };
            }
        }
    } else if is(b"delete") {
        // SAFETY: `arg` ends in a zero.
        if unsafe { DeleteFileW(arg.as_ptr()) } == 0 {
            error();
        } else {
            out(b"deleted\n");
        }
    } else if is(b"mkdir") {
        // SAFETY: `arg` ends in a zero.
        if unsafe { CreateDirectoryW(arg.as_ptr(), null_mut()) } == 0 {
            error();
        } else {
            out(b"made\n");
        }
    } else if is(b"exit") {
        let mut code = 0u32;
        for unit in arg.iter().take_while(|unit| **unit != 0) {
            code = code * 10 + u32::from(*unit - b'0' as u16);
        }
        // SAFETY: ends the program.
        unsafe { ExitProcess(code) }
    } else {
        out(b"tool.exe: unknown command\n");
        // SAFETY: ends the program.
        unsafe { ExitProcess(2) }
    }
    // SAFETY: ends the program.
    unsafe { ExitProcess(0) }
}

#[no_mangle]
#[used]
static _fltused: i32 = 0;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // SAFETY: ends the program.
    unsafe { ExitProcess(99) }
}
