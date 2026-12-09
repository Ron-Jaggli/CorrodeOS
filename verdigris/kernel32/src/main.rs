//! Verdigris's kernel32: the smallest part of it a console program needs.
//!
//! `GetStdHandle`, `WriteFile` and `ExitProcess`, called by Windows code
//! with the Windows calling convention, in the Windows program's own task.
//! Standard output and error are the log endpoint, the program's first
//! capability (`corrode_abi::verdigris::LOG`): what a program writes comes
//! out as log lines under its name.
//!
//! Files: `CreateFileW`, `ReadFile`, `GetFileSize`, `CloseHandle`, and the
//! search calls `FindFirstFileW`, `FindNextFileW` and `FindClose`, and the
//! current directory and full paths (`GetCurrentDirectoryW`,
//! `SetCurrentDirectoryW`, `GetFullPathNameW`, always `C:\` paths), through
//! the program's view (`verdigris::VIEW`), when it was given one. Paths go
//! to the view's service in the page the two share (`verdigris::PAGE`),
//! and what is read comes back in it; the service decides what the program
//! may see, and this file never does. Failures set `GetLastError`'s
//! number, as on Windows. Nothing here holds or asks for more.
//!
//! `GetCommandLineW`: the kernel leaves the command line at the start of
//! the shared page before the program starts, and the first use of the
//! page takes it from there.
//!
//! This is not a PE DLL yet (see `verdigris/DESIGN.md`, section 2): it is a
//! CorrodeOS program linked at `KERNEL32_BASE` by `kernel32.ld`, carrying
//! its export table at that address, which the kernel reads to bind a
//! program's imports. It never runs on its own; its entry point exists only
//! because a program has to have one.

#![no_std]
#![no_main]

extern crate alloc;

mod format;
mod gdi;
mod libc;
mod msvcrt;
mod process;
mod stdio;
mod system;
mod text;
mod user;

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use corrode_pe::exports::{DLL_LEN, ENTRY, MAGIC, NAME_LEN};
use corrode_rt::abi::log::{CAPACITY, LINE, TEXT};
use corrode_rt::abi::verdigris::{LOG, PAGE, VIEW};
use corrode_rt::abi::view;
use corrode_rt::{call, map, send, Message};

corrode_rt::entry!(main);

/// Never called: the kernel starts a Windows program at its own entry.
fn main() {}

/// What `GetStdHandle` hands out: not capabilities, just numbers this
/// kernel32 recognises.
const STDIN: isize = 0x10;
const STDOUT: isize = 0x11;
const STDERR: isize = 0x12;
const INVALID_HANDLE_VALUE: isize = -1;
/// A file's handle is this plus the view's number for it.
const FILE_HANDLES: isize = 0x100;
/// A search's handle is this plus the view's number for it.
const SEARCH_HANDLES: isize = 0x200;

/// `GetLastError`'s numbers that this file gives itself.
const ERROR_FILE_NOT_FOUND: u32 = 2;
const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_INVALID_HANDLE: u32 = 6;
const ERROR_FILENAME_EXCED_RANGE: u32 = 206;
const ERROR_INVALID_PARAMETER: u32 = 87;

/// Rights to change a file, any of which makes an open a write.
const WRITE_RIGHTS: u32 = 0x4000_0000 // GENERIC_WRITE
    | 0x1000_0000 // GENERIC_ALL
    | 0x0001_0000 // DELETE
    | 0x0000_0100 // FILE_WRITE_ATTRIBUTES
    | 0x0000_0010 // FILE_WRITE_EA
    | 0x0000_0004 // FILE_APPEND_DATA
    | 0x0000_0002; // FILE_WRITE_DATA

/// A value only the program's one thread touches (CorrodeOS has no ring 3
/// threads yet), so it needs no lock. Each use is short and keeps no
/// reference past its call.
pub(crate) struct One<T>(UnsafeCell<T>);

// SAFETY: one thread, as above.
unsafe impl<T> Sync for One<T> {}

impl<T> One<T> {
    pub(crate) const fn new(value: T) -> Self {
        One(UnsafeCell::new(value))
    }

    /// # Safety
    /// No other reference to the value is alive.
    #[allow(clippy::mut_from_ref)]
    pub(crate) unsafe fn get(&self) -> &mut T {
        // SAFETY: the caller's promise.
        unsafe { &mut *self.0.get() }
    }

    pub(crate) fn as_ptr(&self) -> *mut T {
        self.0.get()
    }
}

/// `GetLastError`'s number: one thread, so one number.
static LAST_ERROR: AtomicU32 = AtomicU32::new(0);

extern "win64" fn get_last_error() -> u32 {
    LAST_ERROR.load(Ordering::Relaxed)
}

pub(crate) extern "win64" fn set_last_error(code: u32) {
    LAST_ERROR.store(code, Ordering::Relaxed);
}

/// Where the shared page is mapped, once it is: 0 until then.
static PAGE_AT: AtomicUsize = AtomicUsize::new(0);

/// The command line: UTF-16, ending in a zero.
struct CommandLine(UnsafeCell<[u16; 2048]>);
struct CommandLineA(UnsafeCell<[u8; 2048]>);

// SAFETY: one thread (see `Pending`).
unsafe impl Sync for CommandLine {}
unsafe impl Sync for CommandLineA {}

static COMMAND_LINE: CommandLine = CommandLine(UnsafeCell::new([0; 2048]));
static COMMAND_LINE_A: CommandLineA = CommandLineA(UnsafeCell::new([0; 2048]));

/// The page shared with the view, mapped the first time it is needed. Its
/// first use takes the command line out of it, before anything is written.
fn page() -> Option<&'static mut [u8; 4096]> {
    let mut at = PAGE_AT.load(Ordering::Relaxed);
    if at == 0 {
        let mapping = map(PAGE).ok().filter(|mapping| mapping.len >= 4096)?;
        at = mapping.address as usize;
        PAGE_AT.store(at, Ordering::Relaxed);
        // SAFETY: as below, and nothing else holds the command line now.
        let (shared, line) = unsafe { (&*(at as *const [u8; 4096]), &mut *COMMAND_LINE.0.get()) };
        // The last unit stays zero, whatever the page holds.
        for (unit, bytes) in line[..2047].iter_mut().zip(shared.as_chunks::<2>().0) {
            *unit = u16::from_le_bytes(*bytes);
        }
    }
    // SAFETY: the kernel mapped at least a page here, writable, for the life
    // of this task; one thread, and no reference to it outlives a call.
    Some(unsafe { &mut *(at as *mut [u8; 4096]) })
}

/// Ask the view. `Err` is a Windows error number: the view's, or "not
/// found" for a program that was given no view (it has no files at all).
fn ask(label: u64, words: [u64; 4]) -> Result<u64, u32> {
    match call(VIEW, Message::new(label, words), None) {
        Ok(answer) if answer.message.words[0] == 0 => Ok(answer.message.words[1]),
        Ok(answer) => Err(answer.message.words[0] as u32),
        Err(_) => Err(ERROR_FILE_NOT_FOUND),
    }
}

/// The view's number for a handle in the range from `first`, if it is one.
fn in_range(handle: isize, first: isize) -> Option<u64> {
    (first..first + view::HANDLES as isize)
        .contains(&handle)
        .then(|| (handle - first) as u64)
}

/// The view's number for a file handle, if it is one.
fn file_of(handle: isize) -> Option<u64> {
    in_range(handle, FILE_HANDLES)
}

/// The view's number for a search handle, if it is one.
fn search_of(handle: isize) -> Option<u64> {
    in_range(handle, SEARCH_HANDLES)
}

/// A zero-ended UTF-16 path, as UTF-8 in the shared page: its length, or
/// the Windows error. An unpaired surrogate is U+FFFD.
///
/// # Safety
/// `name` is null or points at a zero-ended UTF-16 string.
unsafe fn path_to_page(name: *const u16) -> Result<usize, u32> {
    if name.is_null() {
        return Err(ERROR_FILE_NOT_FOUND);
    }
    let page = page().ok_or(ERROR_FILE_NOT_FOUND)?;
    let units = (0..).map(|i| {
        // SAFETY: the caller's promise; read only up to the zero.
        unsafe { name.add(i).read_unaligned() }
    });
    let mut len = 0;
    for character in char::decode_utf16(units.take_while(|unit| *unit != 0)) {
        let character = character.unwrap_or(char::REPLACEMENT_CHARACTER);
        if len + character.len_utf8() > view::MOST_PATH {
            return Err(ERROR_FILENAME_EXCED_RANGE);
        }
        len += character.encode_utf8(&mut page[len..]).len();
    }
    Ok(len)
}

/// Open a file for reading through the view, its name UTF-8 (the C
/// runtime's code page): a file handle, or the Windows error.
pub(crate) fn open_for_reading(name: &[u8]) -> Result<isize, u32> {
    let page = page().ok_or(ERROR_FILE_NOT_FOUND)?;
    if name.len() > view::MOST_PATH {
        return Err(ERROR_FILENAME_EXCED_RANGE);
    }
    page[..name.len()].copy_from_slice(name);
    // `OPEN_EXISTING`: reading never makes a file.
    ask(view::OPEN, [name.len() as u64, 0, 3, 0]).map(|file| FILE_HANDLES + file as isize)
}

/// Read into `buffer` from a handle `open_for_reading` gave: how many
/// bytes came, 0 at the end, or the Windows error.
pub(crate) fn read_some(handle: isize, buffer: &mut [u8]) -> Result<usize, u32> {
    let mut got = 0u32;
    // SAFETY: `buffer` has room for its length, `got` is writable.
    let ok = unsafe { read_file(handle, buffer.as_mut_ptr(), buffer.len() as u32, &mut got, core::ptr::null_mut()) };
    if ok == 0 {
        Err(get_last_error())
    } else {
        Ok(got as usize)
    }
}

/// Close a handle `open_for_reading` gave.
pub(crate) fn close(handle: isize) {
    close_handle(handle);
}

/// Fail with `code`, as a Windows call does: the number for
/// `GetLastError`, and `value` returned.
pub(crate) fn fail<T>(code: u32, value: T) -> T {
    set_last_error(code);
    value
}

/// Open a file through the view. The name is UTF-16, ended by a zero.
///
/// # Safety
/// `name` points at a zero-ended UTF-16 string, as the Windows contract
/// says. A program that lies faults in its own task.
unsafe extern "win64" fn create_file_w(
    name: *const u16,
    access: u32,
    _share: u32,
    _security: *mut (),
    disposition: u32,
    _flags: u32,
    _template: isize,
) -> isize {
    // SAFETY: the caller's promise.
    let len = match unsafe { path_to_page(name) } {
        Ok(len) => len,
        Err(code) => return fail(code, INVALID_HANDLE_VALUE),
    };
    let write = u64::from(access & WRITE_RIGHTS != 0);
    match ask(view::OPEN, [len as u64, write, disposition as u64, 0]) {
        Ok(file) => {
            set_last_error(0);
            FILE_HANDLES + file as isize
        }
        Err(code) => fail(code, INVALID_HANDLE_VALUE),
    }
}

/// Read up to `len` bytes of an open file into `buffer`, a page at a time
/// through the view. Reading standard input is not done yet.
///
/// # Safety
/// `buffer` has room for `len` bytes and `read` is null or writable, as
/// the Windows contract says.
unsafe extern "win64" fn read_file(
    handle: isize,
    buffer: *mut u8,
    len: u32,
    read: *mut u32,
    _overlapped: *mut (),
) -> i32 {
    if !read.is_null() {
        // SAFETY: the caller's promise.
        unsafe { read.write_unaligned(0) };
    }
    let (Some(file), Some(page)) = (file_of(handle), page()) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let mut done = 0usize;
    while done < len as usize {
        let want = (len as usize - done).min(page.len());
        let got = match ask(view::READ, [file, want as u64, 0, 0]) {
            Ok(got) => (got as usize).min(want),
            Err(code) => return fail(code, 0),
        };
        // SAFETY: the caller's promise; `done + got <= len`.
        unsafe { core::ptr::copy_nonoverlapping(page.as_ptr(), buffer.add(done), got) };
        done += got;
        if got < want {
            break;
        }
    }
    if !read.is_null() {
        // SAFETY: the caller's promise.
        unsafe { read.write_unaligned(done as u32) };
    }
    1
}

/// `INVALID_FILE_SIZE`, which is also a size: `GetLastError` tells which.
const INVALID_FILE_SIZE: u32 = u32::MAX;

/// An open file's size: the low 32 bits returned, the high ones in `high`.
///
/// # Safety
/// `high` is null or writable.
unsafe extern "win64" fn get_file_size(handle: isize, high: *mut u32) -> u32 {
    let Some(file) = file_of(handle) else {
        return fail(ERROR_INVALID_HANDLE, INVALID_FILE_SIZE);
    };
    match ask(view::SIZE, [file, 0, 0, 0]) {
        Ok(size) => {
            if !high.is_null() {
                // SAFETY: the caller's promise.
                unsafe { high.write_unaligned((size >> 32) as u32) };
            }
            set_last_error(0);
            size as u32
        }
        Err(code) => fail(code, INVALID_FILE_SIZE),
    }
}

/// A `C:\` path the view put in the page, `len` bytes of UTF-8, into a
/// program's buffer of `room` UTF-16 units, as Windows' string calls do:
/// the units written, without the zero; or, if it does not fit with its
/// zero, the room it needs, zero included, and nothing written. With it,
/// the unit after the last `\`, for `GetFullPathNameW`'s file part.
///
/// # Safety
/// `buffer` is null or has room for `room` units.
unsafe fn page_to_buffer(len: u64, room: u32, buffer: *mut u16) -> (u32, Option<usize>) {
    let Some(page) = page() else {
        return (0, None);
    };
    let text = core::str::from_utf8(&page[..(len as usize).min(page.len())]).unwrap_or("");
    let units = text.encode_utf16().count();
    if buffer.is_null() || units + 1 > room as usize {
        return (units as u32 + 1, None);
    }
    let mut after_slash = None;
    for (at, unit) in text.encode_utf16().enumerate() {
        // SAFETY: the caller's promise; `at < units < room`.
        unsafe { buffer.add(at).write_unaligned(unit) };
        if unit == u16::from(b'\\') {
            after_slash = Some(at + 1);
        }
    }
    // SAFETY: as above; `units < room`.
    unsafe { buffer.add(units).write_unaligned(0) };
    (units as u32, after_slash.filter(|at| *at < units))
}

/// The current directory, a `C:\` path, into `buffer` (see
/// [`page_to_buffer`] for what is returned). 0 if it cannot be had.
///
/// # Safety
/// `buffer` is null or has room for `room` units.
unsafe extern "win64" fn get_current_directory_w(room: u32, buffer: *mut u16) -> u32 {
    match ask(view::GET_DIR, [0; 4]) {
        // SAFETY: the caller's promise.
        Ok(len) => unsafe { page_to_buffer(len, room, buffer) }.0,
        Err(code) => fail(code, 0),
    }
}

/// Make `path` the current directory. Only a directory the view shows.
///
/// # Safety
/// `path` is a zero-ended UTF-16 string.
unsafe extern "win64" fn set_current_directory_w(path: *const u16) -> i32 {
    // SAFETY: the caller's promise.
    let len = match unsafe { path_to_page(path) } {
        Ok(len) => len,
        Err(code) => return fail(code, 0),
    };
    match ask(view::SET_DIR, [len as u64, 0, 0, 0]) {
        Ok(_) => 1,
        Err(code) => fail(code, 0),
    }
}

/// `name` made absolute and clean, a `C:\` path, into `buffer`; and, if
/// `file_part` is not null, where in it the last name starts (null if it
/// ends with `\`). Nothing is asked of the files.
///
/// # Safety
/// `name` is a zero-ended UTF-16 string, `buffer` null or with room for
/// `room` units, `file_part` null or writable.
unsafe extern "win64" fn get_full_path_name_w(
    name: *const u16,
    room: u32,
    buffer: *mut u16,
    file_part: *mut *mut u16,
) -> u32 {
    // SAFETY: the caller's promise.
    let len = match unsafe { path_to_page(name) } {
        Ok(len) => len,
        Err(code) => return fail(code, 0),
    };
    let full = match ask(view::FULL_PATH, [len as u64, 0, 0, 0]) {
        Ok(full) => full,
        Err(code) => return fail(code, 0),
    };
    // SAFETY: the caller's promise.
    let (count, last) = unsafe { page_to_buffer(full, room, buffer) };
    if !file_part.is_null() {
        let part = match last {
            // SAFETY: inside what was just written.
            Some(at) if count < room => unsafe { buffer.add(at) },
            _ => core::ptr::null_mut(),
        };
        // SAFETY: the caller's promise.
        unsafe { file_part.write_unaligned(part) };
    }
    count
}

/// `WIN32_FIND_DATAW`'s fields, by byte offset.
const FIND_ATTRIBUTES: usize = 0;
const FIND_SIZE_HIGH: usize = 28;
const FIND_SIZE_LOW: usize = 32;
const FIND_NAME: usize = 44;
const FIND_NAME_UNITS: usize = 260;
const FIND_DATA_LEN: usize = 592;
const FILE_ATTRIBUTE_READONLY: u32 = 0x01;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;

/// The next entry of a search, into `data`: false, with the error set, if
/// there is none.
///
/// # Safety
/// `data` is a writable `WIN32_FIND_DATAW`.
unsafe fn next_found(search: u64, data: *mut u8) -> bool {
    let Some(page) = page() else {
        return fail(ERROR_INVALID_HANDLE, false);
    };
    let answer = match call(VIEW, Message::new(view::NEXT, [search, 0, 0, 0]), None) {
        Ok(answer) if answer.message.words[0] == 0 => answer.message.words,
        Ok(answer) => return fail(answer.message.words[0] as u32, false),
        Err(_) => return fail(ERROR_INVALID_HANDLE, false),
    };
    let [_, len, size, dir] = answer;
    let mut record = [0u8; FIND_DATA_LEN];
    // Nothing in the view can be written: files say so.
    let attributes = if dir == 1 { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_READONLY };
    record[FIND_ATTRIBUTES..FIND_ATTRIBUTES + 4].copy_from_slice(&attributes.to_le_bytes());
    record[FIND_SIZE_HIGH..FIND_SIZE_HIGH + 4].copy_from_slice(&((size >> 32) as u32).to_le_bytes());
    record[FIND_SIZE_LOW..FIND_SIZE_LOW + 4].copy_from_slice(&(size as u32).to_le_bytes());
    // The name, UTF-8 to UTF-16, cut to fit with its zero.
    let name = core::str::from_utf8(&page[..(len as usize).min(page.len())]).unwrap_or("?");
    let mut at = FIND_NAME;
    for unit in name.encode_utf16().take(FIND_NAME_UNITS - 1) {
        record[at..at + 2].copy_from_slice(&unit.to_le_bytes());
        at += 2;
    }
    // SAFETY: the caller's promise.
    unsafe { core::ptr::copy_nonoverlapping(record.as_ptr(), data, FIND_DATA_LEN) };
    true
}

/// Search a directory: the last name of `name` is the pattern. The first
/// entry goes into `data`, and the handle gives the rest.
///
/// # Safety
/// `name` is a zero-ended UTF-16 string and `data` a writable
/// `WIN32_FIND_DATAW`, as the Windows contract says.
unsafe extern "win64" fn find_first_file_w(name: *const u16, data: *mut u8) -> isize {
    if data.is_null() {
        return fail(ERROR_INVALID_PARAMETER, INVALID_HANDLE_VALUE);
    }
    // SAFETY: the caller's promise.
    let len = match unsafe { path_to_page(name) } {
        Ok(len) => len,
        Err(code) => return fail(code, INVALID_HANDLE_VALUE),
    };
    let search = match ask(view::SEARCH, [len as u64, 0, 0, 0]) {
        Ok(search) => search,
        Err(code) => return fail(code, INVALID_HANDLE_VALUE),
    };
    // SAFETY: the caller's promise. A search finds at least one entry.
    if !unsafe { next_found(search, data) } {
        let _ = ask(view::CLOSE, [search, 0, 0, 0]);
        return INVALID_HANDLE_VALUE;
    }
    set_last_error(0);
    SEARCH_HANDLES + search as isize
}

/// The next entry of a search. False with `ERROR_NO_MORE_FILES` after the
/// last.
///
/// # Safety
/// `data` is a writable `WIN32_FIND_DATAW`.
unsafe extern "win64" fn find_next_file_w(handle: isize, data: *mut u8) -> i32 {
    let Some(search) = search_of(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    if data.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: the caller's promise.
    i32::from(unsafe { next_found(search, data) })
}

/// End a search.
extern "win64" fn find_close(handle: isize) -> i32 {
    let Some(search) = search_of(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    match ask(view::CLOSE, [search, 0, 0, 0]) {
        Ok(_) => 1,
        Err(code) => fail(code, 0),
    }
}

/// Close a handle. Standard handles close as nothing.
extern "win64" fn close_handle(handle: isize) -> i32 {
    if matches!(handle, STDIN | STDOUT | STDERR) {
        return 1;
    }
    if let Some(closed) = process::close_semaphore(handle) {
        return closed;
    }
    if let Some(closed) = process::close_event(handle) {
        return closed;
    }
    let Some(file) = file_of(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    match ask(view::CLOSE, [file, 0, 0, 0]) {
        Ok(_) => 1,
        Err(code) => fail(code, 0),
    }
}

/// `STD_INPUT_HANDLE` and the rest, as the `u32` they arrive as.
const STD_INPUT_HANDLE: u32 = -10i32 as u32;
const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
const STD_ERROR_HANDLE: u32 = -12i32 as u32;

/// The command line, as the program was started with it. Empty for a
/// program given no view.
pub(crate) extern "win64" fn get_command_line_w() -> *const u16 {
    let _ = page();
    COMMAND_LINE.0.get().cast::<u16>()
}

extern "win64" fn get_command_line_a() -> *const u8 {
    let _ = page();
    // SAFETY: one thread; fills `COMMAND_LINE_A` from UTF-16 `COMMAND_LINE`.
    unsafe {
        let wide = &*COMMAND_LINE.0.get();
        let out = &mut *COMMAND_LINE_A.0.get();
        let len = wide.iter().position(|u| *u == 0).unwrap_or(wide.len());
        let mut at = 0usize;
        for ch in char::decode_utf16(wide[..len].iter().copied()) {
            let c = ch.unwrap_or('?');
            let mut buf = [0u8; 4];
            let s = c.encode_utf8(&mut buf).as_bytes();
            if at + s.len() >= out.len() {
                break;
            }
            out[at..at + s.len()].copy_from_slice(s);
            at += s.len();
        }
        out[at] = 0;
        out.as_ptr()
    }
}

/// The handle for standard input, output or error.
extern "win64" fn get_std_handle(which: u32) -> isize {
    match which {
        STD_INPUT_HANDLE => STDIN,
        STD_OUTPUT_HANDLE => STDOUT,
        STD_ERROR_HANDLE => STDERR,
        _ => INVALID_HANDLE_VALUE,
    }
}

/// The part of a line written so far, waiting for its end.
struct Pending {
    bytes: UnsafeCell<[u8; CAPACITY]>,
    len: UnsafeCell<usize>,
}

// SAFETY: a Windows program has one thread here (CorrodeOS has no ring 3
// threads), so nothing ever reaches this from two places at once.
unsafe impl Sync for Pending {}

static PENDING: Pending = Pending {
    bytes: UnsafeCell::new([0; CAPACITY]),
    len: UnsafeCell::new(0),
};

impl Pending {
    /// Send what is waiting, as more of the line or as its end.
    fn flush(&self, label: u64) {
        // SAFETY: one thread (see above), and no reference outlives this.
        let (bytes, len) = unsafe { (&mut *self.bytes.get(), &mut *self.len.get()) };
        let mut words = [0u64; 4];
        for (i, byte) in bytes[..*len].iter().enumerate() {
            words[i / 8] |= (*byte as u64) << ((i % 8) * 8);
        }
        // A log that refuses the line is not worth failing the write for.
        let _ = send(LOG, Message::new(label, words));
        *len = 0;
    }

    /// Take one byte of output. A line feed ends a line; a carriage return,
    /// half of Windows' line ending, is dropped; zero would end a message's
    /// text early, so it is shown as a space.
    fn push(&self, byte: u8) {
        if byte == b'\n' {
            self.flush(LINE);
            return;
        }
        if byte == b'\r' {
            return;
        }
        // SAFETY: as in `flush`.
        let full = unsafe { *self.len.get() == CAPACITY };
        if full {
            self.flush(TEXT);
        }
        // SAFETY: as in `flush`; `len` is below CAPACITY here.
        unsafe {
            let len = &mut *self.len.get();
            (*self.bytes.get())[*len] = if byte == 0 { b' ' } else { byte };
            *len += 1;
        }
    }

    fn waiting(&self) -> bool {
        // SAFETY: as in `flush`.
        unsafe { *self.len.get() != 0 }
    }
}

/// Write `len` bytes from `buffer` to `handle`. Only standard output and
/// error can be written; anything else fails (`FALSE`). Overlapped writes
/// are not done: the last argument is ignored, and the write is complete
/// when this returns.
///
/// # Safety
/// `buffer` holds `len` bytes and `written` is null or writable, as the
/// Windows contract says. A program that lies faults in its own task.
unsafe extern "win64" fn write_file(
    handle: isize,
    buffer: *const u8,
    len: u32,
    written: *mut u32,
    _overlapped: *mut (),
) -> i32 {
    if file_of(handle).is_some() {
        // Files are opened for reading: the view is read-only today.
        return fail(ERROR_ACCESS_DENIED, 0);
    }
    if handle != STDOUT && handle != STDERR {
        return fail(ERROR_INVALID_HANDLE, 0);
    }
    if len > 0 {
        // SAFETY: the caller's promise, above.
        let bytes = unsafe { core::slice::from_raw_parts(buffer, len as usize) };
        for byte in bytes {
            PENDING.push(*byte);
        }
    }
    if !written.is_null() {
        // SAFETY: the caller's promise, above.
        unsafe { written.write_unaligned(len) };
    }
    1
}

/// Standard output (1) or error (2): the C runtime's streams write here,
/// as `WriteFile` does.
pub(crate) fn write_out(_which: i32, bytes: &[u8]) {
    for byte in bytes {
        PENDING.push(*byte);
    }
}

/// End the program. A line still waiting for its end goes out first, and
/// the view, if it has one, is told it can end too.
pub(crate) extern "win64" fn exit_process(code: u32) -> ! {
    if PENDING.waiting() {
        PENDING.flush(LINE);
    }
    let _ = send(VIEW, Message::new(view::DONE, [0; 4]));
    corrode_rt::exit_with(code)
}

/// One entry of the export table, laid out as `corrode_pe::exports` reads it.
#[repr(C)]
struct Export {
    dll: [u8; DLL_LEN],
    name: [u8; NAME_LEN],
    function: *const (),
}

#[repr(C)]
struct Table<const N: usize> {
    magic: [u8; 8],
    count: u32,
    size: u32,
    entries: [Export; N],
}

// SAFETY: read-only, and the pointers in it are only ever addresses.
unsafe impl<const N: usize> Sync for Table<N> {}

const _: () = assert!(core::mem::size_of::<Export>() == ENTRY);

/// A name in a fixed, zero-padded field.
const fn field<const N: usize>(text: &[u8]) -> [u8; N] {
    let mut out = [0; N];
    let mut i = 0;
    while i < text.len() {
        out[i] = text[i];
        i += 1;
    }
    out
}

const fn export_from(dll: &[u8], name: &[u8], function: *const ()) -> Export {
    Export {
        dll: field(dll),
        name: field(name),
        function,
    }
}

const fn export(name: &[u8], function: *const ()) -> Export {
    export_from(b"kernel32.dll", name, function)
}

const fn crt(name: &[u8], function: *const ()) -> Export {
    export_from(b"msvcrt.dll", name, function)
}

const fn user(name: &[u8], function: *const ()) -> Export {
    export_from(b"user32.dll", name, function)
}

const fn gdi32(name: &[u8], function: *const ()) -> Export {
    export_from(b"gdi32.dll", name, function)
}

const EXPORT_COUNT: usize = 303;

/// What Verdigris's DLLs offer, at `KERNEL32_BASE` (see `kernel32.ld`):
/// kernel32's functions, msvcrt's functions and variables, and the start
/// routine every Windows program begins in.
#[used]
#[link_section = ".verdigris.exports"]
static EXPORTS: Table<EXPORT_COUNT> = Table {
    magic: MAGIC,
    count: EXPORT_COUNT as u32,
    size: ENTRY as u32,
    entries: [
        export_from(b"verdigris", b"start", process::start as *const ()),
        export(b"GetStdHandle", get_std_handle as *const ()),
        export(b"WriteFile", write_file as *const ()),
        export(b"ExitProcess", exit_process as *const ()),
        export(b"CreateFileW", create_file_w as *const ()),
        export(b"ReadFile", read_file as *const ()),
        export(b"GetFileSize", get_file_size as *const ()),
        export(b"CloseHandle", close_handle as *const ()),
        export(b"GetLastError", get_last_error as *const ()),
        export(b"SetLastError", set_last_error as *const ()),
        export(b"FindFirstFileW", find_first_file_w as *const ()),
        export(b"FindNextFileW", find_next_file_w as *const ()),
        export(b"FindClose", find_close as *const ()),
        export(b"GetCurrentDirectoryW", get_current_directory_w as *const ()),
        export(b"SetCurrentDirectoryW", set_current_directory_w as *const ()),
        export(b"GetFullPathNameW", get_full_path_name_w as *const ()),
        export(b"GetCommandLineW", get_command_line_w as *const ()),
        export(b"GetCommandLineA", get_command_line_a as *const ()),
        export(b"CreateEventW", process::create_event_w as *const ()),
        export(b"CreateEventA", process::create_event_a as *const ()),
        export(b"SetEvent", process::set_event as *const ()),
        export(b"ResetEvent", process::reset_event as *const ()),
        export(b"GetProcessHeap", process::get_process_heap as *const ()),
        export(b"HeapAlloc", process::heap_alloc as *const ()),
        export(b"HeapFree", process::heap_free as *const ()),
        export(b"HeapReAlloc", process::heap_re_alloc as *const ()),
        export(b"TlsAlloc", process::tls_alloc as *const ()),
        export(b"TlsGetValue", process::tls_get_value as *const ()),
        export(b"TlsSetValue", process::tls_set_value as *const ()),
        export(b"TlsFree", process::tls_free as *const ()),
        export(b"InitializeCriticalSection", process::initialize_critical_section as *const ()),
        export(b"EnterCriticalSection", process::enter_critical_section as *const ()),
        export(b"LeaveCriticalSection", process::leave_critical_section as *const ()),
        export(b"DeleteCriticalSection", process::delete_critical_section as *const ()),
        export(b"GetStartupInfoA", process::get_startup_info_a as *const ()),
        export(b"SetUnhandledExceptionFilter", process::set_unhandled_exception_filter as *const ()),
        export(b"VirtualQuery", process::virtual_query as *const ()),
        export(b"VirtualProtect", process::virtual_protect as *const ()),
        export(b"Sleep", process::sleep as *const ()),
        export(b"QueryPerformanceCounter", process::query_performance_counter as *const ()),
        export(b"CreateSemaphoreW", process::create_semaphore_w as *const ()),
        export(b"ReleaseSemaphore", process::release_semaphore as *const ()),
        export(b"WaitForSingleObject", process::wait_for_single_object as *const ()),
        export(b"QueryPerformanceFrequency", process::query_performance_frequency as *const ()),
        export(b"GetACP", process::get_acp as *const ()),
        export(b"IsDBCSLeadByteEx", process::is_dbcs_lead_byte_ex as *const ()),
        export(b"MultiByteToWideChar", process::multi_byte_to_wide_char as *const ()),
        export(b"WideCharToMultiByte", process::wide_char_to_multi_byte as *const ()),
        crt(b"_fmode", &raw const msvcrt::MSVCRT_FMODE as *const ()),
        crt(b"_commode", &raw const msvcrt::MSVCRT_COMMODE as *const ()),
        crt(b"__initenv", &raw const msvcrt::MSVCRT_INITENV as *const ()),
        crt(b"_acmdln", &raw const msvcrt::MSVCRT_ACMDLN as *const ()),
        crt(b"__getmainargs", msvcrt::getmainargs as *const ()),
        crt(b"_initterm", msvcrt::initterm as *const ()),
        crt(b"_onexit", msvcrt::onexit as *const ()),
        crt(b"atexit", msvcrt::atexit as *const ()),
        crt(b"exit", msvcrt::exit as *const ()),
        crt(b"_exit", msvcrt::exit_now as *const ()),
        crt(b"_cexit", msvcrt::cexit as *const ()),
        crt(b"_amsg_exit", msvcrt::amsg_exit as *const ()),
        crt(b"abort", msvcrt::abort as *const ()),
        crt(b"_errno", msvcrt::errno as *const ()),
        crt(b"_lock", msvcrt::lock as *const ()),
        crt(b"_unlock", msvcrt::lock as *const ()),
        crt(b"__set_app_type", msvcrt::set_app_type as *const ()),
        crt(b"__setusermatherr", msvcrt::setusermatherr as *const ()),
        crt(b"__C_specific_handler", msvcrt::c_specific_handler as *const ()),
        crt(b"signal", msvcrt::signal as *const ()),
        crt(b"___lc_codepage_func", msvcrt::lc_codepage as *const ()),
        crt(b"___mb_cur_max_func", msvcrt::mb_cur_max as *const ()),
        crt(b"localeconv", msvcrt::localeconv as *const ()),
        crt(b"strerror", msvcrt::strerror as *const ()),
        crt(b"__iob_func", msvcrt::iob_func as *const ()),
        crt(b"fputc", msvcrt::fputc as *const ()),
        crt(b"putc", msvcrt::fputc as *const ()),
        crt(b"putchar", msvcrt::putchar as *const ()),
        crt(b"fwrite", msvcrt::fwrite as *const ()),
        crt(b"fputs", msvcrt::fputs as *const ()),
        crt(b"puts", msvcrt::puts as *const ()),
        crt(b"fopen", stdio::fopen as *const ()),
        crt(b"fclose", stdio::fclose as *const ()),
        crt(b"fgetc", stdio::fgetc as *const ()),
        crt(b"fgets", stdio::fgets as *const ()),
        crt(b"fread", stdio::fread as *const ()),
        crt(b"feof", stdio::feof as *const ()),
        crt(b"ferror", stdio::ferror as *const ()),
        crt(b"fflush", msvcrt::fflush as *const ()),
        crt(b"printf", msvcrt::printf as *const ()),
        crt(b"fprintf", msvcrt::fprintf as *const ()),
        crt(b"sprintf", msvcrt::sprintf as *const ()),
        crt(b"_snprintf", msvcrt::snprintf as *const ()),
        crt(b"vprintf", msvcrt::vprintf as *const ()),
        crt(b"vfprintf", msvcrt::vfprintf as *const ()),
        crt(b"vsprintf", msvcrt::vsprintf as *const ()),
        crt(b"_vsnprintf", msvcrt::vsnprintf as *const ()),
        crt(b"malloc", msvcrt::malloc as *const ()),
        crt(b"calloc", msvcrt::calloc as *const ()),
        crt(b"realloc", msvcrt::realloc as *const ()),
        crt(b"free", msvcrt::free as *const ()),
        crt(b"memcpy", msvcrt::memcpy as *const ()),
        crt(b"memmove", msvcrt::memmove as *const ()),
        crt(b"memset", msvcrt::memset as *const ()),
        crt(b"memcmp", msvcrt::memcmp as *const ()),
        crt(b"strlen", msvcrt::strlen as *const ()),
        crt(b"wcslen", msvcrt::wcslen as *const ()),
        crt(b"strncmp", msvcrt::strncmp as *const ()),
        crt(b"strcmp", msvcrt::strcmp as *const ()),
        crt(b"strcpy", msvcrt::strcpy as *const ()),
        crt(b"strcat", libc::strcat as *const ()),
        crt(b"strncpy", libc::strncpy as *const ()),
        crt(b"strchr", libc::strchr as *const ()),
        crt(b"strrchr", libc::strrchr as *const ()),
        crt(b"strstr", libc::strstr as *const ()),
        crt(b"memchr", libc::memchr as *const ()),
        crt(b"strtol", libc::strtol as *const ()),
        crt(b"strtoul", libc::strtoul as *const ()),
        crt(b"atoi", libc::atoi as *const ()),
        crt(b"qsort", libc::qsort as *const ()),
        crt(b"bsearch", libc::bsearch as *const ()),
        crt(b"getenv", libc::getenv as *const ()),
        crt(b"srand", libc::srand as *const ()),
        crt(b"rand", libc::rand as *const ()),
        crt(b"_vscprintf", libc::vscprintf as *const ()),
        crt(b"isalnum", libc::isalnum as *const ()),
        crt(b"isalpha", libc::isalpha as *const ()),
        crt(b"isdigit", libc::isdigit as *const ()),
        crt(b"islower", libc::islower as *const ()),
        crt(b"isupper", libc::isupper as *const ()),
        crt(b"isxdigit", libc::isxdigit as *const ()),
        crt(b"ispunct", libc::ispunct as *const ()),
        crt(b"isspace", libc::isspace as *const ()),
        crt(b"toupper", libc::toupper as *const ()),
        crt(b"tolower", libc::tolower as *const ()),
        crt(b"_time64", libc::time64 as *const ()),
        crt(b"clock", libc::clock as *const ()),
        export(b"GetModuleHandleW", system::get_module_handle as *const ()),
        export(b"GetModuleHandleA", system::get_module_handle as *const ()),
        export(b"GetModuleFileNameW", system::get_module_file_name_w as *const ()),
        export(b"GetEnvironmentVariableW", system::get_environment_variable_w as *const ()),
        export(b"GetFileType", system::get_file_type as *const ()),
        export(b"GetSystemTimeAsFileTime", system::get_system_time_as_file_time as *const ()),
        user(b"RegisterClassW", user::register_class_w as *const ()),
        user(b"RegisterClassA", user::register_class_a as *const ()),
        user(b"RegisterClassExW", user::register_class_ex_w as *const ()),
        user(b"RegisterClassExA", user::register_class_ex_a as *const ()),
        user(b"UnregisterClassW", user::unregister_class_w as *const ()),
        user(b"CreateWindowExW", user::create_window_ex_w as *const ()),
        user(b"CreateWindowExA", user::create_window_ex_a as *const ()),
        user(b"ShowWindow", user::show_window as *const ()),
        user(b"DestroyWindow", user::destroy_window as *const ()),
        user(b"GetMessageW", user::get_message_w as *const ()),
        user(b"GetMessageA", user::get_message_w as *const ()),
        user(b"PeekMessageW", user::peek_message_w as *const ()),
        user(b"PeekMessageA", user::peek_message_w as *const ()),
        user(b"TranslateMessage", user::translate_message as *const ()),
        user(b"DispatchMessageW", user::dispatch_message_w as *const ()),
        user(b"DispatchMessageA", user::dispatch_message_w as *const ()),
        user(b"PostMessageW", user::post_message_w as *const ()),
        user(b"PostMessageA", user::post_message_w as *const ()),
        user(b"SendMessageW", user::send_message_w as *const ()),
        user(b"SendMessageA", user::send_message_w as *const ()),
        user(b"PostQuitMessage", user::post_quit_message as *const ()),
        user(b"CallWindowProcW", user::call_window_proc_w as *const ()),
        user(b"CallWindowProcA", user::call_window_proc_w as *const ()),
        user(b"DefWindowProcW", user::def_window_proc_w as *const ()),
        user(b"DefWindowProcA", user::def_window_proc_a as *const ()),
        user(b"BeginPaint", user::begin_paint as *const ()),
        user(b"EndPaint", user::end_paint as *const ()),
        user(b"GetDC", user::get_dc as *const ()),
        user(b"GetWindowDC", user::get_dc as *const ()),
        user(b"ReleaseDC", user::release_dc as *const ()),
        user(b"InvalidateRect", user::invalidate_rect as *const ()),
        user(b"ValidateRect", user::validate_rect as *const ()),
        user(b"UpdateWindow", user::update_window as *const ()),
        user(b"RedrawWindow", user::redraw_window as *const ()),
        user(b"GetUpdateRect", user::get_update_rect as *const ()),
        user(b"FillRect", user::fill_rect as *const ()),
        user(b"FrameRect", user::frame_rect as *const ()),
        user(b"DrawTextW", user::draw_text_w as *const ()),
        user(b"DrawTextA", user::draw_text_a as *const ()),
        user(b"GetClientRect", user::get_client_rect as *const ()),
        user(b"GetWindowRect", user::get_window_rect as *const ()),
        user(b"MoveWindow", user::move_window as *const ()),
        user(b"SetWindowPos", user::set_window_pos as *const ()),
        user(b"IsWindow", user::is_window as *const ()),
        user(b"IsWindowVisible", user::is_window_visible as *const ()),
        user(b"IsWindowEnabled", user::is_window_enabled as *const ()),
        user(b"EnableWindow", user::enable_window as *const ()),
        user(b"GetParent", user::get_parent as *const ()),
        user(b"GetDesktopWindow", user::get_desktop_window as *const ()),
        user(b"IsIconic", user::zero as *const ()),
        user(b"IsZoomed", user::zero as *const ()),
        user(b"GetFocus", user::get_focus as *const ()),
        user(b"SetFocus", user::set_focus as *const ()),
        user(b"GetActiveWindow", user::get_active_window as *const ()),
        user(b"SetActiveWindow", user::set_active_window as *const ()),
        user(b"GetForegroundWindow", user::get_active_window as *const ()),
        user(b"SetForegroundWindow", user::set_foreground_window as *const ()),
        user(b"SetCapture", user::set_capture as *const ()),
        user(b"ReleaseCapture", user::release_capture as *const ()),
        user(b"GetCapture", user::get_capture as *const ()),
        user(b"SetWindowTextW", user::set_window_text_w as *const ()),
        user(b"SetWindowTextA", user::set_window_text_a as *const ()),
        user(b"GetWindowTextW", user::get_window_text_w as *const ()),
        user(b"GetWindowTextLengthW", user::get_window_text_length_w as *const ()),
        user(b"GetWindowLongPtrW", user::get_window_long_ptr as *const ()),
        user(b"GetWindowLongPtrA", user::get_window_long_ptr as *const ()),
        user(b"GetWindowLongW", user::get_window_long as *const ()),
        user(b"GetWindowLongA", user::get_window_long as *const ()),
        user(b"SetWindowLongPtrW", user::set_window_long_ptr as *const ()),
        user(b"SetWindowLongPtrA", user::set_window_long_ptr as *const ()),
        user(b"SetWindowLongW", user::set_window_long as *const ()),
        user(b"SetWindowLongA", user::set_window_long as *const ()),
        user(b"SetTimer", user::set_timer as *const ()),
        user(b"KillTimer", user::kill_timer as *const ()),
        user(b"GetKeyState", user::get_key_state as *const ()),
        user(b"GetAsyncKeyState", user::get_key_state as *const ()),
        user(b"GetCursorPos", user::get_cursor_pos as *const ()),
        user(b"ScreenToClient", user::convert_point as *const ()),
        user(b"ClientToScreen", user::convert_point as *const ()),
        user(b"GetMessageTime", user::get_message_time as *const ()),
        user(b"GetMessagePos", user::get_message_pos as *const ()),
        user(b"GetDoubleClickTime", user::get_double_click_time as *const ()),
        user(b"LoadCursorW", user::some_handle as *const ()),
        user(b"LoadCursorA", user::some_handle as *const ()),
        user(b"LoadIconW", user::some_handle as *const ()),
        user(b"LoadIconA", user::some_handle as *const ()),
        user(b"SetCursor", user::set_cursor as *const ()),
        user(b"ShowCursor", user::show_cursor as *const ()),
        user(b"GetSystemMetrics", user::get_system_metrics as *const ()),
        user(b"GetSysColor", user::get_sys_color as *const ()),
        user(b"GetSysColorBrush", user::get_sys_color_brush as *const ()),
        user(b"AdjustWindowRect", user::adjust_window_rect as *const ()),
        user(b"AdjustWindowRectEx", user::adjust_window_rect_ex as *const ()),
        user(b"MessageBoxW", user::message_box_w as *const ()),
        user(b"MessageBoxA", user::message_box_a as *const ()),
        user(b"SetRect", user::set_rect as *const ()),
        user(b"SetRectEmpty", user::set_rect_empty as *const ()),
        user(b"CopyRect", user::copy_rect as *const ()),
        user(b"OffsetRect", user::offset_rect as *const ()),
        user(b"InflateRect", user::inflate_rect as *const ()),
        user(b"PtInRect", user::pt_in_rect as *const ()),
        user(b"IsRectEmpty", user::is_rect_empty as *const ()),
        user(b"EqualRect", user::equal_rect as *const ()),
        user(b"IntersectRect", user::intersect_rect as *const ()),
        user(b"UnionRect", user::union_rect as *const ()),
        gdi32(b"GetStockObject", gdi::get_stock_object as *const ()),
        gdi32(b"CreateSolidBrush", gdi::create_solid_brush as *const ()),
        gdi32(b"CreatePen", gdi::create_pen as *const ()),
        gdi32(b"CreateFontW", gdi::create_font_w as *const ()),
        gdi32(b"CreateFontA", gdi::create_font_a as *const ()),
        gdi32(b"CreateFontIndirectW", gdi::create_font_indirect_w as *const ()),
        gdi32(b"CreateFontIndirectA", gdi::create_font_indirect_a as *const ()),
        gdi32(b"CreateCompatibleDC", gdi::create_compatible_dc as *const ()),
        gdi32(b"CreateCompatibleBitmap", gdi::create_compatible_bitmap as *const ()),
        gdi32(b"CreateDIBSection", gdi::create_dib_section as *const ()),
        gdi32(b"SelectObject", gdi::select_object as *const ()),
        gdi32(b"DeleteObject", gdi::delete_object as *const ()),
        gdi32(b"DeleteDC", gdi::delete_dc as *const ()),
        gdi32(b"SetTextColor", gdi::set_text_color as *const ()),
        gdi32(b"GetTextColor", gdi::get_text_color as *const ()),
        gdi32(b"SetBkColor", gdi::set_bk_color as *const ()),
        gdi32(b"GetBkColor", gdi::get_bk_color as *const ()),
        gdi32(b"SetBkMode", gdi::set_bk_mode as *const ()),
        gdi32(b"GetBkMode", gdi::get_bk_mode as *const ()),
        gdi32(b"SetTextAlign", gdi::set_text_align as *const ()),
        gdi32(b"GetTextAlign", gdi::get_text_align as *const ()),
        gdi32(b"SetROP2", gdi::set_rop2 as *const ()),
        gdi32(b"TextOutW", gdi::text_out_w as *const ()),
        gdi32(b"TextOutA", gdi::text_out_a as *const ()),
        gdi32(b"ExtTextOutW", gdi::ext_text_out_w as *const ()),
        gdi32(b"ExtTextOutA", gdi::ext_text_out_a as *const ()),
        gdi32(b"GetTextExtentPoint32W", gdi::get_text_extent_point32_w as *const ()),
        gdi32(b"GetTextExtentPoint32A", gdi::get_text_extent_point32_a as *const ()),
        gdi32(b"GetTextMetricsW", gdi::get_text_metrics_w as *const ()),
        gdi32(b"GetTextMetricsA", gdi::get_text_metrics_a as *const ()),
        gdi32(b"MoveToEx", gdi::move_to_ex as *const ()),
        gdi32(b"LineTo", gdi::line_to as *const ()),
        gdi32(b"Rectangle", gdi::rectangle as *const ()),
        gdi32(b"RoundRect", gdi::round_rect as *const ()),
        gdi32(b"Ellipse", gdi::ellipse as *const ()),
        gdi32(b"Polygon", gdi::polygon as *const ()),
        gdi32(b"Polyline", gdi::polyline as *const ()),
        gdi32(b"SetPixel", gdi::set_pixel as *const ()),
        gdi32(b"SetPixelV", gdi::set_pixel_v as *const ()),
        gdi32(b"GetPixel", gdi::get_pixel as *const ()),
        gdi32(b"PatBlt", gdi::pat_blt as *const ()),
        gdi32(b"BitBlt", gdi::bit_blt as *const ()),
        gdi32(b"StretchBlt", gdi::stretch_blt as *const ()),
        gdi32(b"StretchDIBits", gdi::stretch_di_bits as *const ()),
        gdi32(b"SetDIBitsToDevice", gdi::set_di_bits_to_device as *const ()),
        gdi32(b"GetDeviceCaps", gdi::get_device_caps as *const ()),
        gdi32(b"SaveDC", gdi::save_dc as *const ()),
        gdi32(b"RestoreDC", gdi::restore_dc as *const ()),
        gdi32(b"IntersectClipRect", gdi::intersect_clip_rect as *const ()),
        gdi32(b"GetClipBox", gdi::get_clip_box as *const ()),
        gdi32(b"SetMapMode", gdi::set_map_mode as *const ()),
        gdi32(b"SetStretchBltMode", gdi::set_map_mode as *const ()),
        gdi32(b"GdiFlush", gdi::one as *const ()),
        gdi32(b"SetBrushOrgEx", gdi::one as *const ()),
        gdi32(b"SetPolyFillMode", gdi::set_map_mode as *const ()),
        export(b"GetTickCount", user::get_tick_count as *const ()),
        export(b"GetTickCount64", user::get_tick_count64 as *const ()),
    ],
};
