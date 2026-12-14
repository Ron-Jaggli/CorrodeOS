//! Verdigris's kernel32 on Linux: files, pipes, mappings, searches,
//! console, environment, command line, modules (`LoadLibrary`/`GetProcAddress`),
//! and handle management. Thread-safe via `Mutex` + thread-local `LAST_ERROR`.

use std::cell::Cell;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::hostfs::{self, Found, HostView};
use crate::pe_image::ImportSymbol;
use crate::process::SyncObj;
use crate::sys::{self, PROT_READ, PROT_WRITE};
use crate::{console, modules, translate};

pub const STDIN: isize = 0x10;
pub const STDOUT: isize = 0x11;
pub const STDERR: isize = 0x12;
pub const INVALID_HANDLE_VALUE: isize = -1;
const OBJECT_HANDLES: isize = 0x100;

const ERROR_FILE_NOT_FOUND: u32 = 2;
const ERROR_INVALID_HANDLE: u32 = 6;
const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;
const ERROR_NO_MORE_FILES: u32 = 18;
const ERROR_INVALID_PARAMETER: u32 = 87;
const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_MOD_NOT_FOUND: u32 = 126;
const ERROR_PROC_NOT_FOUND: u32 = 127;
const ERROR_BAD_PATHNAME: u32 = 161;
const ERROR_ALREADY_EXISTS: u32 = 183;
const ERROR_ENVVAR_NOT_FOUND: u32 = 203;
const ERROR_FILENAME_EXCED_RANGE: u32 = 206;

const WRITE_RIGHTS: u32 = 0x4000_0000
    | 0x1000_0000
    | 0x0001_0000
    | 0x0000_0100
    | 0x0000_0010
    | 0x0000_0004
    | 0x0000_0002;
const READ_RIGHTS: u32 = 0x8000_0000 | 0x1000_0000 | 0x0000_0001;
const FILE_APPEND_DATA: u32 = 0x4;
const FILE_WRITE_DATA: u32 = 0x2;
const GENERIC_WRITE: u32 = 0x4000_0000;
const GENERIC_ALL: u32 = 0x1000_0000;

#[derive(Clone)]
pub struct SearchState {
    entries: Vec<Found>,
    at: usize,
}

#[derive(Clone)]
pub struct FileMapping {
    len: usize,
    writable: bool,
    executable: bool,
    backing: Option<Arc<Mutex<File>>>,
}

#[derive(Clone)]
pub enum Object {
    File(Arc<Mutex<File>>),
    PipeRead(Arc<Mutex<File>>),
    PipeWrite(Arc<Mutex<File>>),
    Search(Arc<Mutex<SearchState>>),
    Sync(Arc<SyncObj>),
    Mapping(Arc<FileMapping>),
    Process,
}

#[allow(dead_code)]
pub struct World {
    pub view: HostView,
    pub cwd: String,
    pub objects: Vec<Option<Object>>,
    pub program: PathBuf,
    pub env: Vec<(String, String)>,
    pub image_base: u64,
    pub mapped_views: Vec<(usize, usize)>,
}

static WORLD: OnceLock<Mutex<World>> = OnceLock::new();
static CMD_LINE_W: OnceLock<Vec<u16>> = OnceLock::new();
static CMD_LINE_A: OnceLock<Vec<u8>> = OnceLock::new();

pub struct WorldInit {
    pub view: HostView,
    pub cwd: String,
    pub command_line: Vec<u16>,
    pub command_line_utf8: Vec<u8>,
    pub program: PathBuf,
    pub env: Vec<(String, String)>,
    pub image_base: u64,
}

pub fn install(init: WorldInit) {
    let _ = CMD_LINE_W.set(init.command_line);
    let _ = CMD_LINE_A.set(init.command_line_utf8);
    let _ = WORLD.set(Mutex::new(World {
        view: init.view,
        cwd: init.cwd,
        objects: Vec::new(),
        program: init.program,
        env: init.env,
        image_base: init.image_base,
        mapped_views: Vec::new(),
    }));
}

pub fn world_lock() -> std::sync::MutexGuard<'static, World> {
    WORLD
        .get()
        .expect("installed before the program starts")
        .lock()
        .unwrap()
}

thread_local! {
    static LAST_ERROR: Cell<u32> = const { Cell::new(0) };
}

pub extern "win64" fn get_last_error() -> u32 {
    LAST_ERROR.with(|c| c.get())
}

pub extern "win64" fn set_last_error(code: u32) {
    LAST_ERROR.with(|c| c.set(code));
}

pub fn fail<T>(code: u32, value: T) -> T {
    set_last_error(code);
    value
}

// ---------------------------------------------------------------- objects

pub fn new_object(object: Object) -> isize {
    let mut w = world_lock();
    let slot = match w.objects.iter().position(Option::is_none) {
        Some(slot) => {
            w.objects[slot] = Some(object);
            slot
        }
        None => {
            w.objects.push(Some(object));
            w.objects.len() - 1
        }
    };
    OBJECT_HANDLES + 4 * slot as isize
}

fn get_object(handle: isize) -> Option<Object> {
    let slot = handle.checked_sub(OBJECT_HANDLES)?;
    if slot < 0 || slot % 4 != 0 {
        return None;
    }
    let w = world_lock();
    w.objects.get((slot / 4) as usize)?.clone()
}

pub fn sync_object(handle: isize) -> Option<Arc<SyncObj>> {
    match get_object(handle)? {
        Object::Sync(obj) => Some(obj),
        _ => None,
    }
}

pub extern "win64" fn close_handle(handle: isize) -> i32 {
    if matches!(handle, STDIN | STDOUT | STDERR) {
        return 1;
    }
    let Some(slot) = handle.checked_sub(OBJECT_HANDLES).filter(|s| *s >= 0 && s % 4 == 0) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let taken = {
        let mut w = world_lock();
        w.objects.get_mut((slot / 4) as usize).and_then(Option::take)
    };
    match taken {
        Some(_) => 1,
        None => fail(ERROR_INVALID_HANDLE, 0),
    }
}

pub extern "win64" fn duplicate_handle(
    _src_proc: isize,
    src_handle: isize,
    _dst_proc: isize,
    dst_handle: *mut isize,
    _access: u32,
    _inherit: i32,
    _options: u32,
) -> i32 {
    if dst_handle.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    if matches!(src_handle, STDIN | STDOUT | STDERR) {
        // SAFETY: caller's promise.
        unsafe { dst_handle.write_unaligned(src_handle) };
        return 1;
    }
    if src_handle == -2 {
        // GetCurrentThread() pseudo-handle -> real duplicable SyncObj::Thread handle.
        let dup = new_object(Object::Sync(crate::process::current_thread_sync()));
        // SAFETY: caller's promise.
        unsafe { dst_handle.write_unaligned(dup) };
        return 1;
    }
    if src_handle == -1 {
        // GetCurrentProcess() pseudo-handle -> duplicable handle.
        let dup = new_object(Object::Process);
        // SAFETY: caller's promise.
        unsafe { dst_handle.write_unaligned(dup) };
        return 1;
    }
    let Some(obj) = get_object(src_handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let dup = new_object(obj);
    // SAFETY: caller's promise.
    unsafe { dst_handle.write_unaligned(dup) };
    1
}

// ---------------------------------------------------------------- text

/// # Safety
/// `text` is null or points at a zero-ended UTF-16 string.
pub unsafe fn utf16_to_string(text: *const u16) -> Option<String> {
    if text.is_null() {
        return None;
    }
    let units = (0..).map(|i| {
        // SAFETY: caller's promise; reads only up to zero.
        unsafe { text.add(i).read_unaligned() }
    });
    Some(
        char::decode_utf16(units.take_while(|u| *u != 0))
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect(),
    )
}

/// # Safety
/// `text` is null or points at a zero-ended ANSI/UTF-8 C string.
pub unsafe fn cstr_to_string(text: *const u8) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: caller's promise.
    let bytes = unsafe { std::ffi::CStr::from_ptr(text.cast()) }.to_bytes();
    Some(String::from_utf8_lossy(bytes).into_owned())
}

/// # Safety
/// `buffer` is null or has room for `room` UTF-16 units.
pub unsafe fn put_utf16(text: &str, room: u32, buffer: *mut u16) -> (u32, Option<usize>) {
    let units: Vec<u16> = text.encode_utf16().collect();
    if buffer.is_null() || units.len() + 1 > room as usize {
        return (units.len() as u32 + 1, None);
    }
    // SAFETY: caller's promise; `units.len() < room`.
    unsafe {
        std::ptr::copy_nonoverlapping(units.as_ptr(), buffer, units.len());
        buffer.add(units.len()).write_unaligned(0);
    }
    let after_slash = units.iter().rposition(|u| *u == u16::from(b'\\')).map(|at| at + 1);
    (units.len() as u32, after_slash.filter(|at| *at < units.len()))
}

/// # Safety
/// `buffer` is null or has room for `room` bytes.
pub unsafe fn put_ansi(text: &str, room: u32, buffer: *mut u8) -> (u32, Option<usize>) {
    let bytes = text.as_bytes();
    if buffer.is_null() || bytes.len() + 1 > room as usize {
        return (bytes.len() as u32 + 1, None);
    }
    // SAFETY: caller's promise; `bytes.len() < room`.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer, bytes.len());
        buffer.add(bytes.len()).write_unaligned(0);
    }
    let after_slash = bytes.iter().rposition(|b| *b == b'\\').map(|at| at + 1);
    (bytes.len() as u32, after_slash.filter(|at| *at < bytes.len()))
}

// ---------------------------------------------------------------- files

pub fn open_file(path: &str, write: bool, read: bool, disposition: u32, append: bool) -> Result<isize, u32> {
    let opened = {
        let w = world_lock();
        w.view.open(&w.cwd, path, write, disposition)?
    };
    let mut options = OpenOptions::new();
    options.read(read || !write);
    match disposition {
        corrode_view::CREATE_NEW => options.write(true).create_new(true),
        corrode_view::CREATE_ALWAYS => options.write(true).create(true).truncate(true),
        corrode_view::OPEN_ALWAYS => options.write(true).create(true),
        corrode_view::TRUNCATE_EXISTING => options.write(true).truncate(true),
        _ => options.write(write),
    };
    if append {
        options.append(true);
    }
    let file = options.open(&opened.real).map_err(|e| hostfs::code_of(&e))?;
    if file.metadata().map(|m| m.is_dir()).unwrap_or(false) {
        return Err(hostfs::ERROR_ACCESS_DENIED);
    }
    let handle = new_object(Object::File(Arc::new(Mutex::new(file))));
    if opened.existed && matches!(disposition, corrode_view::CREATE_ALWAYS | corrode_view::OPEN_ALWAYS) {
        set_last_error(ERROR_ALREADY_EXISTS);
    } else {
        set_last_error(0);
    }
    Ok(handle)
}

fn create_file_common(path: &str, access: u32, disposition: u32) -> isize {
    match path.to_ascii_uppercase().trim_start_matches(r"\\.\") {
        "CONIN$" => return STDIN,
        "CONOUT$" => return STDOUT,
        "NUL" => {
            return match File::options().read(true).write(true).open("/dev/null") {
                Ok(file) => new_object(Object::File(Arc::new(Mutex::new(file)))),
                Err(error) => fail(hostfs::code_of(&error), INVALID_HANDLE_VALUE),
            };
        }
        _ => {}
    }
    let write = access & WRITE_RIGHTS != 0;
    let read = access & READ_RIGHTS != 0;
    let append =
        access & FILE_APPEND_DATA != 0 && access & (FILE_WRITE_DATA | GENERIC_WRITE | GENERIC_ALL) == 0;
    match open_file(path, write, read, disposition, append) {
        Ok(handle) => handle,
        Err(code) => fail(code, INVALID_HANDLE_VALUE),
    }
}

/// # Safety
/// `name` is a zero-ended UTF-16 string.
pub unsafe extern "win64" fn create_file_w(
    name: *const u16,
    access: u32,
    _share: u32,
    _security: *mut (),
    disposition: u32,
    _flags: u32,
    _template: isize,
) -> isize {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { utf16_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, INVALID_HANDLE_VALUE);
    };
    create_file_common(&path, access, disposition)
}

/// # Safety
/// `name` is a zero-ended C string.
pub unsafe extern "win64" fn create_file_a(
    name: *const u8,
    access: u32,
    _share: u32,
    _security: *mut (),
    disposition: u32,
    _flags: u32,
    _template: isize,
) -> isize {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { cstr_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, INVALID_HANDLE_VALUE);
    };
    create_file_common(&path, access, disposition)
}

pub fn read_handle(handle: isize, buffer: &mut [u8]) -> Result<usize, u32> {
    match handle {
        STDIN => console::read(buffer),
        STDOUT | STDERR => Err(5),
        _ => match get_object(handle) {
            Some(Object::File(f)) | Some(Object::PipeRead(f)) => {
                let mut file = f.lock().unwrap();
                loop {
                    match file.read(buffer) {
                        Ok(got) => return Ok(got),
                        Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                        Err(error) => return Err(hostfs::code_of(&error)),
                    }
                }
            }
            _ => Err(ERROR_INVALID_HANDLE),
        },
    }
}

pub fn write_handle(handle: isize, bytes: &[u8]) -> Result<usize, u32> {
    match handle {
        STDOUT => {
            console::write(1, bytes);
            Ok(bytes.len())
        }
        STDERR => {
            console::write(2, bytes);
            Ok(bytes.len())
        }
        STDIN => Err(5),
        _ => match get_object(handle) {
            Some(Object::File(f)) | Some(Object::PipeWrite(f)) => {
                let mut file = f.lock().unwrap();
                file.write_all(bytes).map_err(|error| hostfs::code_of(&error))?;
                Ok(bytes.len())
            }
            _ => Err(ERROR_INVALID_HANDLE),
        },
    }
}

pub fn seek_handle(handle: isize, to: SeekFrom) -> Result<u64, u32> {
    match get_object(handle) {
        Some(Object::File(f)) => f.lock().unwrap().seek(to).map_err(|error| hostfs::code_of(&error)),
        _ if matches!(handle, STDIN | STDOUT | STDERR) => Err(132),
        _ => Err(ERROR_INVALID_HANDLE),
    }
}

pub fn close(handle: isize) {
    close_handle(handle);
}

/// # Safety
/// `buffer` has room for `len` bytes; `read` is null or writable.
pub unsafe extern "win64" fn read_file(
    handle: isize,
    buffer: *mut u8,
    len: u32,
    read: *mut u32,
    overlapped: *mut (),
) -> i32 {
    if !read.is_null() {
        // SAFETY: caller's promise.
        unsafe { read.write_unaligned(0) };
    }
    let into = if len == 0 {
        &mut [][..]
    } else {
        // SAFETY: caller's promise.
        unsafe { std::slice::from_raw_parts_mut(buffer, len as usize) }
    };
    let res = if !overlapped.is_null() {
        let ov = overlapped as *mut u8;
        let lo = unsafe { (ov.add(16) as *const u32).read_unaligned() } as u64;
        let hi = unsafe { (ov.add(20) as *const u32).read_unaligned() } as u64;
        let r = pread_handle(handle, lo | (hi << 32), into);
        if let Ok(got) = r {
            unsafe {
                (ov.add(0) as *mut usize).write_unaligned(0);
                (ov.add(8) as *mut usize).write_unaligned(got);
                let hev = (ov.add(24) as *const isize).read_unaligned();
                if hev != 0 && hev != -1 {
                    crate::process::set_event(hev);
                }
            }
        }
        r
    } else {
        read_handle(handle, into)
    };
    match res {
        Ok(got) => {
            if !read.is_null() {
                // SAFETY: caller's promise.
                unsafe { read.write_unaligned(got as u32) };
            }
            set_last_error(0);
            1
        }
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `buffer` holds `len` bytes; `written` is null or writable.
pub unsafe extern "win64" fn write_file(
    handle: isize,
    buffer: *const u8,
    len: u32,
    written: *mut u32,
    _overlapped: *mut (),
) -> i32 {
    let bytes = if len == 0 {
        &[][..]
    } else {
        // SAFETY: caller's promise.
        unsafe { std::slice::from_raw_parts(buffer, len as usize) }
    };
    match write_handle(handle, bytes) {
        Ok(put) => {
            if !written.is_null() {
                // SAFETY: caller's promise.
                unsafe { written.write_unaligned(put as u32) };
            }
            set_last_error(0);
            1
        }
        Err(code) => {
            if !written.is_null() {
                // SAFETY: caller's promise.
                unsafe { written.write_unaligned(0) };
            }
            fail(code, 0)
        }
    }
}

pub extern "win64" fn flush_file_buffers(handle: isize) -> i32 {
    match handle {
        STDOUT | STDERR => {
            console::flush();
            1
        }
        _ => match get_object(handle) {
            Some(Object::File(f)) | Some(Object::PipeWrite(f)) => i32::from(f.lock().unwrap().flush().is_ok()),
            _ => fail(ERROR_INVALID_HANDLE, 0),
        },
    }
}

pub extern "win64" fn set_end_of_file(handle: isize) -> i32 {
    let Some(Object::File(f)) = get_object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let mut file = f.lock().unwrap();
    let Ok(pos) = file.stream_position() else {
        return fail(ERROR_INVALID_PARAMETER, 0);
    };
    match file.set_len(pos) {
        Ok(()) => 1,
        Err(e) => fail(hostfs::code_of(&e), 0),
    }
}

const INVALID_FILE_SIZE: u32 = u32::MAX;

fn size_of_handle(handle: isize) -> Result<u64, u32> {
    match get_object(handle) {
        Some(Object::File(f)) => f
            .lock()
            .unwrap()
            .metadata()
            .map(|m| m.len())
            .map_err(|e| hostfs::code_of(&e)),
        _ => Err(ERROR_INVALID_HANDLE),
    }
}

/// # Safety
/// `high` is null or writable.
pub unsafe extern "win64" fn get_file_size(handle: isize, high: *mut u32) -> u32 {
    match size_of_handle(handle) {
        Ok(size) => {
            if !high.is_null() {
                // SAFETY: caller's promise.
                unsafe { high.write_unaligned((size >> 32) as u32) };
            }
            set_last_error(0);
            size as u32
        }
        Err(code) => fail(code, INVALID_FILE_SIZE),
    }
}

/// # Safety
/// `size` is writable.
pub unsafe extern "win64" fn get_file_size_ex(handle: isize, size: *mut i64) -> i32 {
    match size_of_handle(handle) {
        Ok(got) => {
            // SAFETY: caller's promise.
            unsafe { size.write_unaligned(got as i64) };
            1
        }
        Err(code) => fail(code, 0),
    }
}

const FILE_BEGIN: u32 = 0;
const FILE_CURRENT: u32 = 1;
const FILE_END: u32 = 2;

fn seek_from(distance: i64, method: u32) -> Option<SeekFrom> {
    Some(match method {
        FILE_BEGIN => SeekFrom::Start(u64::try_from(distance).ok()?),
        FILE_CURRENT => SeekFrom::Current(distance),
        FILE_END => SeekFrom::End(distance),
        _ => return None,
    })
}

/// # Safety
/// `new` is null or writable.
pub unsafe extern "win64" fn set_file_pointer_ex(handle: isize, distance: i64, new: *mut i64, method: u32) -> i32 {
    let Some(to) = seek_from(distance, method) else {
        return fail(ERROR_INVALID_PARAMETER, 0);
    };
    match seek_handle(handle, to) {
        Ok(at) => {
            if !new.is_null() {
                // SAFETY: caller's promise.
                unsafe { new.write_unaligned(at as i64) };
            }
            1
        }
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `high` is null or writable.
pub unsafe extern "win64" fn set_file_pointer(handle: isize, low: i32, high: *mut i32, method: u32) -> u32 {
    let distance = if high.is_null() {
        i64::from(low)
    } else {
        // SAFETY: caller's promise.
        (i64::from(unsafe { high.read_unaligned() }) << 32) | i64::from(low as u32)
    };
    let Some(to) = seek_from(distance, method) else {
        return fail(ERROR_INVALID_PARAMETER, u32::MAX);
    };
    match seek_handle(handle, to) {
        Ok(at) => {
            if !high.is_null() {
                // SAFETY: caller's promise.
                unsafe { high.write_unaligned((at >> 32) as i32) };
            }
            set_last_error(0);
            at as u32
        }
        Err(code) => fail(code, u32::MAX),
    }
}

pub extern "win64" fn get_file_type(handle: isize) -> u32 {
    const UNKNOWN: u32 = 0;
    const DISK: u32 = 1;
    const CHAR: u32 = 2;
    const PIPE: u32 = 3;
    let fd = match handle {
        STDIN => 0,
        STDOUT => 1,
        STDERR => 2,
        _ => {
            return match get_object(handle) {
                Some(Object::File(_)) => {
                    set_last_error(0);
                    DISK
                }
                Some(Object::PipeRead(_)) | Some(Object::PipeWrite(_)) => {
                    set_last_error(0);
                    PIPE
                }
                _ => fail(ERROR_INVALID_HANDLE, UNKNOWN),
            };
        }
    };
    set_last_error(0);
    match std::fs::metadata(format!("/proc/self/fd/{fd}")) {
        Ok(meta) => {
            let kind = meta.file_type();
            if kind.is_char_device() {
                CHAR
            } else if kind.is_fifo() || kind.is_socket() {
                PIPE
            } else if kind.is_file() || kind.is_block_device() {
                DISK
            } else {
                UNKNOWN
            }
        }
        Err(_) => CHAR,
    }
}

fn system_time_to_filetime(t: std::time::SystemTime) -> u64 {
    const FILETIME_1970: u64 = 116_444_736_000_000_000;
    let dur = t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    FILETIME_1970 + (dur.as_nanos() / 100) as u64
}

/// # Safety
/// Output pointers are null or writable `u64`s.
pub unsafe extern "win64" fn get_file_time(
    handle: isize,
    created: *mut u64,
    accessed: *mut u64,
    written: *mut u64,
) -> i32 {
    let Some(Object::File(f)) = get_object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let Ok(meta) = f.lock().unwrap().metadata() else {
        return fail(ERROR_INVALID_PARAMETER, 0);
    };
    let c = meta.created().ok().map_or(0, system_time_to_filetime);
    let a = meta.accessed().ok().map_or(0, system_time_to_filetime);
    let m = meta.modified().ok().map_or(0, system_time_to_filetime);
    // SAFETY: caller's promise.
    unsafe {
        if !created.is_null() {
            created.write_unaligned(c);
        }
        if !accessed.is_null() {
            accessed.write_unaligned(a);
        }
        if !written.is_null() {
            written.write_unaligned(m);
        }
    }
    1
}

/// # Safety
/// `info` points at `BY_HANDLE_FILE_INFORMATION` (52 bytes).
pub unsafe extern "win64" fn get_file_information_by_handle(handle: isize, info: *mut u8) -> i32 {
    if info.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let Some(Object::File(f)) = get_object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let Ok(meta) = f.lock().unwrap().metadata() else {
        return fail(ERROR_INVALID_PARAMETER, 0);
    };
    let mut buf = [0u8; 52];
    let attrs: u32 = if meta.is_dir() { 0x10 } else { 0x80 };
    let len = meta.len();
    buf[0..4].copy_from_slice(&attrs.to_le_bytes());
    buf[32..36].copy_from_slice(&((len >> 32) as u32).to_le_bytes());
    buf[36..40].copy_from_slice(&(len as u32).to_le_bytes());
    buf[40..44].copy_from_slice(&1u32.to_le_bytes());
    // SAFETY: caller's promise.
    unsafe { std::ptr::copy_nonoverlapping(buf.as_ptr(), info, 52) };
    1
}

// ---------------------------------------------------------------- pipes & file mappings

/// # Safety
/// `read_pipe` and `write_pipe` are writable.
pub unsafe extern "win64" fn create_pipe(
    read_pipe: *mut isize,
    write_pipe: *mut isize,
    _attrs: usize,
    _size: u32,
) -> i32 {
    if read_pipe.is_null() || write_pipe.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let Ok((reader, writer)) = std::io::pipe() else {
        return fail(ERROR_NOT_ENOUGH_MEMORY, 0);
    };
    let r_fd: OwnedFd = reader.into();
    let w_fd: OwnedFd = writer.into();
    let r_file = File::from(r_fd);
    let w_file = File::from(w_fd);
    let rh = new_object(Object::PipeRead(Arc::new(Mutex::new(r_file))));
    let wh = new_object(Object::PipeWrite(Arc::new(Mutex::new(w_file))));
    // SAFETY: caller's promise.
    unsafe {
        read_pipe.write_unaligned(rh);
        write_pipe.write_unaligned(wh);
    }
    1
}

const PAGE_READWRITE: u32 = 0x04;
const PAGE_WRITECOPY: u32 = 0x08;
const PAGE_EXECUTE: u32 = 0x10;
const PAGE_EXECUTE_READ: u32 = 0x20;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const PAGE_EXECUTE_WRITECOPY: u32 = 0x80;
const FILE_MAP_WRITE: u32 = 0x02;
const FILE_MAP_EXECUTE: u32 = 0x20;
const FILE_MAP_ALL_ACCESS: u32 = 0xF001F;

pub extern "win64" fn create_file_mapping_w(
    file: isize,
    _attrs: usize,
    protect: u32,
    max_high: u32,
    max_low: u32,
    _name: *const u16,
) -> isize {
    let mut size = ((max_high as usize) << 32) | (max_low as usize);
    let base_prot = protect & 0xff;
    let writable = matches!(
        base_prot,
        PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY
    );
    let executable = matches!(
        base_prot,
        PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY
    );
    if executable && !modules::allow_jit() {
        return fail(5 /* ERROR_ACCESS_DENIED */, 0);
    }
    let backing = if file == INVALID_HANDLE_VALUE {
        if size == 0 {
            return fail(ERROR_INVALID_PARAMETER, 0);
        }
        None
    } else {
        let Some(Object::File(f)) = get_object(file) else {
            return fail(ERROR_INVALID_HANDLE, 0);
        };
        if size == 0 {
            size = f.lock().unwrap().metadata().map_or(0, |m| m.len() as usize);
        }
        Some(f)
    };
    if size == 0 {
        size = 4096;
    }
    new_object(Object::Mapping(Arc::new(FileMapping {
        len: size,
        writable,
        executable,
        backing,
    })))
}

pub extern "win64" fn create_file_mapping_a(
    file: isize,
    attrs: usize,
    protect: u32,
    max_high: u32,
    max_low: u32,
    _name: *const u8,
) -> isize {
    create_file_mapping_w(file, attrs, protect, max_high, max_low, std::ptr::null())
}

pub extern "win64" fn map_view_of_file(
    mapping_handle: isize,
    access: u32,
    off_high: u32,
    off_low: u32,
    bytes_to_map: usize,
) -> usize {
    map_view_of_file_ex(mapping_handle, access, off_high, off_low, bytes_to_map, 0)
}

pub extern "win64" fn map_view_of_file_ex(
    mapping_handle: isize,
    access: u32,
    off_high: u32,
    off_low: u32,
    bytes_to_map: usize,
    base_addr: usize,
) -> usize {
    let Some(Object::Mapping(m)) = get_object(mapping_handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let offset = ((off_high as u64) << 32) | (off_low as u64);
    let len = if bytes_to_map == 0 {
        m.len.saturating_sub(offset as usize)
    } else {
        bytes_to_map
    };
    let want_write = (access & FILE_MAP_WRITE) != 0 || access == FILE_MAP_ALL_ACCESS;
    let want_exec = (access & FILE_MAP_EXECUTE) != 0;
    let prot = PROT_READ
        | if m.writable && want_write { PROT_WRITE } else { 0 }
        | if m.executable && want_exec { sys::PROT_EXEC } else { 0 };
    let map_len = len.max(1).div_ceil(4096) * 4096;

    let addr = if let Some(ref backing) = m.backing {
        let guard = backing.lock().unwrap();
        let flags = (if m.writable && want_write { 1 } else { sys::MAP_PRIVATE })
            | if base_addr != 0 { 0x10 } else { 0 }; // MAP_FIXED when base_addr requested
        // SAFETY: fd is valid for the open File; MAP_SHARED = 1 maps file pages.
        let p = unsafe {
            sys::mmap(
                base_addr as *mut std::ffi::c_void,
                map_len,
                prot,
                flags,
                guard.as_raw_fd(),
                offset as i64,
            )
        };
        if p as isize == -1 {
            return fail(ERROR_NOT_ENOUGH_MEMORY, 0);
        }
        p as usize
    } else {
        match sys::map(base_addr as u64, map_len, prot) {
            Some(a) => a as usize,
            None => return fail(ERROR_NOT_ENOUGH_MEMORY, 0),
        }
    };
    world_lock().mapped_views.push((addr, map_len));
    addr
}

pub extern "win64" fn unmap_view_of_file(addr: usize) -> i32 {
    let found = {
        let mut w = world_lock();
        w.mapped_views
            .iter()
            .position(|(a, _)| *a == addr)
            .map(|i| w.mapped_views.swap_remove(i))
    };
    match found {
        Some((a, len)) => {
            sys::unmap(a as u64, len);
            1
        }
        None => fail(ERROR_INVALID_PARAMETER, 0),
    }
}

// ---------------------------------------------------------------- console

fn std_fd(handle: isize) -> Option<i32> {
    match handle {
        STDIN => Some(0),
        STDOUT => Some(1),
        STDERR => Some(2),
        _ => None,
    }
}

/// # Safety
/// `mode` is writable.
pub unsafe extern "win64" fn get_console_mode(handle: isize, mode: *mut u32) -> i32 {
    match std_fd(handle) {
        Some(fd) if console::is_tty(fd) => {
            if !mode.is_null() {
                // SAFETY: caller's promise.
                unsafe { mode.write_unaligned(0x0007) };
            }
            1
        }
        _ => fail(ERROR_INVALID_HANDLE, 0),
    }
}

pub extern "win64" fn set_console_mode(handle: isize, _mode: u32) -> i32 {
    match std_fd(handle) {
        Some(fd) if console::is_tty(fd) => 1,
        _ => fail(ERROR_INVALID_HANDLE, 0),
    }
}

/// # Safety
/// `text` holds `len` UTF-16 units; `written` is null or writable.
pub unsafe extern "win64" fn write_console_w(
    handle: isize,
    text: *const u16,
    len: u32,
    written: *mut u32,
    _reserved: *mut (),
) -> i32 {
    let Some(fd @ (1 | 2)) = std_fd(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    // SAFETY: caller's promise.
    let units = unsafe { std::slice::from_raw_parts(text, len as usize) };
    let string: String = char::decode_utf16(units.iter().copied())
        .map(|c| c.unwrap_or('\u{fffd}'))
        .collect();
    console::write(fd, string.as_bytes());
    if !written.is_null() {
        // SAFETY: caller's promise.
        unsafe { written.write_unaligned(len) };
    }
    1
}

/// # Safety
/// `text` holds `len` bytes; `written` is null or writable.
pub unsafe extern "win64" fn write_console_a(
    handle: isize,
    text: *const u8,
    len: u32,
    written: *mut u32,
    _reserved: *mut (),
) -> i32 {
    let Some(fd @ (1 | 2)) = std_fd(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    // SAFETY: caller's promise.
    let bytes = unsafe { std::slice::from_raw_parts(text, len as usize) };
    console::write(fd, bytes);
    if !written.is_null() {
        // SAFETY: caller's promise.
        unsafe { written.write_unaligned(len) };
    }
    1
}

/// # Safety
/// `buffer` holds `len` UTF-16 units; `read` is null or writable.
pub unsafe extern "win64" fn read_console_w(
    handle: isize,
    buffer: *mut u16,
    len: u32,
    read: *mut u32,
    _ctrl: usize,
) -> i32 {
    if handle != STDIN {
        return fail(ERROR_INVALID_HANDLE, 0);
    }
    let mut raw = vec![0u8; (len as usize).min(4096)];
    match console::read(&mut raw) {
        Ok(got) => {
            let s = String::from_utf8_lossy(&raw[..got]);
            let units: Vec<u16> = s.encode_utf16().take(len as usize).collect();
            // SAFETY: caller's promise.
            unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), buffer, units.len()) };
            if !read.is_null() {
                // SAFETY: caller's promise.
                unsafe { read.write_unaligned(units.len() as u32) };
            }
            1
        }
        Err(c) => fail(c, 0),
    }
}

/// # Safety
/// `buffer` holds `len` bytes; `read` is null or writable.
pub unsafe extern "win64" fn read_console_a(
    handle: isize,
    buffer: *mut u8,
    len: u32,
    read: *mut u32,
    _ctrl: usize,
) -> i32 {
    if handle != STDIN {
        return fail(ERROR_INVALID_HANDLE, 0);
    }
    // SAFETY: caller's promise.
    let slice = unsafe { std::slice::from_raw_parts_mut(buffer, len as usize) };
    match console::read(slice) {
        Ok(got) => {
            if !read.is_null() {
                // SAFETY: caller's promise.
                unsafe { read.write_unaligned(got as u32) };
            }
            1
        }
        Err(c) => fail(c, 0),
    }
}

/// # Safety
/// `info` points at `CONSOLE_SCREEN_BUFFER_INFO` (22 bytes).
pub unsafe extern "win64" fn get_console_screen_buffer_info(handle: isize, info: *mut u8) -> i32 {
    if !matches!(handle, STDOUT | STDERR) || info.is_null() {
        return fail(ERROR_INVALID_HANDLE, 0);
    }
    let mut buf = [0u8; 22];
    buf[0..2].copy_from_slice(&80i16.to_le_bytes()); // dwSize.X
    buf[2..4].copy_from_slice(&25i16.to_le_bytes()); // dwSize.Y
    buf[8..10].copy_from_slice(&7u16.to_le_bytes()); // wAttributes
    buf[14..16].copy_from_slice(&79i16.to_le_bytes()); // srWindow.Right
    buf[16..18].copy_from_slice(&24i16.to_le_bytes()); // srWindow.Bottom
    buf[18..20].copy_from_slice(&80i16.to_le_bytes());
    buf[20..22].copy_from_slice(&25i16.to_le_bytes());
    // SAFETY: caller's promise.
    unsafe { std::ptr::copy_nonoverlapping(buf.as_ptr(), info, 22) };
    1
}

pub extern "win64" fn set_console_text_attribute(_handle: isize, _attrs: u16) -> i32 {
    1
}

pub extern "win64" fn set_console_title_w(_title: *const u16) -> i32 {
    1
}

pub extern "win64" fn set_console_title_a(_title: *const u8) -> i32 {
    1
}

pub extern "win64" fn alloc_console() -> i32 {
    1
}

pub extern "win64" fn free_console() -> i32 {
    1
}

const STD_INPUT_HANDLE: u32 = -10i32 as u32;
const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
const STD_ERROR_HANDLE: u32 = -12i32 as u32;

pub extern "win64" fn get_std_handle(which: u32) -> isize {
    match which {
        STD_INPUT_HANDLE => STDIN,
        STD_OUTPUT_HANDLE => STDOUT,
        STD_ERROR_HANDLE => STDERR,
        _ => INVALID_HANDLE_VALUE,
    }
}

// ---------------------------------------------------------------- paths

pub fn windows_path_for(real: &Path) -> String {
    let w = world_lock();
    real.to_str()
        .map_or_else(|| String::from("C:\\program.exe"), |s| w.view.windows_path(s))
}

pub fn view_exists(path: &str) -> bool {
    let w = world_lock();
    w.view.find(&w.cwd, path).is_ok()
}

/// # Safety
/// `buffer` is null or has room for `room` units.
pub unsafe extern "win64" fn get_current_directory_w(room: u32, buffer: *mut u16) -> u32 {
    let path = {
        let w = world_lock();
        w.view.windows_path(&w.cwd)
    };
    // SAFETY: caller's promise.
    unsafe { put_utf16(&path, room, buffer) }.0
}

/// # Safety
/// `buffer` is null or has room for `room` bytes.
pub unsafe extern "win64" fn get_current_directory_a(room: u32, buffer: *mut u8) -> u32 {
    let path = {
        let w = world_lock();
        w.view.windows_path(&w.cwd)
    };
    // SAFETY: caller's promise.
    unsafe { put_ansi(&path, room, buffer) }.0
}

/// # Safety
/// `path` is a zero-ended UTF-16 string.
pub unsafe extern "win64" fn set_current_directory_w(path: *const u16) -> i32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { utf16_to_string(path) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let mut w = world_lock();
    match w.view.change_dir(&w.cwd, &path) {
        Ok(real) => {
            w.cwd = real;
            1
        }
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `path` is a zero-ended C string.
pub unsafe extern "win64" fn set_current_directory_a(path: *const u8) -> i32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { cstr_to_string(path) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let mut w = world_lock();
    match w.view.change_dir(&w.cwd, &path) {
        Ok(real) => {
            w.cwd = real;
            1
        }
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// Same contract as Windows `GetFullPathNameW`.
pub unsafe extern "win64" fn get_full_path_name_w(
    name: *const u16,
    room: u32,
    buffer: *mut u16,
    file_part: *mut *mut u16,
) -> u32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { utf16_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    if path.len() > 32_000 {
        return fail(ERROR_FILENAME_EXCED_RANGE, 0);
    }
    let full = {
        let w = world_lock();
        match w.view.full_path(&w.cwd, &path) {
            Ok(full) => full,
            Err(_) => return fail(ERROR_BAD_PATHNAME, 0),
        }
    };
    // SAFETY: caller's promise.
    let (count, last) = unsafe { put_utf16(&full, room, buffer) };
    if !file_part.is_null() {
        let part = match last {
            // SAFETY: inside buffer written above.
            Some(at) if count < room => unsafe { buffer.add(at) },
            _ => std::ptr::null_mut(),
        };
        // SAFETY: caller's promise.
        unsafe { file_part.write_unaligned(part) };
    }
    count
}

/// # Safety
/// Same contract as Windows `GetFullPathNameA`.
pub unsafe extern "win64" fn get_full_path_name_a(
    name: *const u8,
    room: u32,
    buffer: *mut u8,
    file_part: *mut *mut u8,
) -> u32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { cstr_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let full = {
        let w = world_lock();
        match w.view.full_path(&w.cwd, &path) {
            Ok(full) => full,
            Err(_) => return fail(ERROR_BAD_PATHNAME, 0),
        }
    };
    // SAFETY: caller's promise.
    let (count, last) = unsafe { put_ansi(&full, room, buffer) };
    if !file_part.is_null() {
        let part = match last {
            // SAFETY: inside buffer written above.
            Some(at) if count < room => unsafe { buffer.add(at) },
            _ => std::ptr::null_mut(),
        };
        // SAFETY: caller's promise.
        unsafe { file_part.write_unaligned(part) };
    }
    count
}

const INVALID_FILE_ATTRIBUTES: u32 = u32::MAX;

/// # Safety
/// `name` is a zero-ended UTF-16 string.
pub unsafe extern "win64" fn get_file_attributes_w(name: *const u16) -> u32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { utf16_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, INVALID_FILE_ATTRIBUTES);
    };
    let w = world_lock();
    match w.view.attributes(&w.cwd, &path) {
        Ok(bits) => {
            set_last_error(0);
            bits
        }
        Err(code) => fail(code, INVALID_FILE_ATTRIBUTES),
    }
}

/// # Safety
/// `name` is a zero-ended C string.
pub unsafe extern "win64" fn get_file_attributes_a(name: *const u8) -> u32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { cstr_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, INVALID_FILE_ATTRIBUTES);
    };
    let w = world_lock();
    match w.view.attributes(&w.cwd, &path) {
        Ok(bits) => {
            set_last_error(0);
            bits
        }
        Err(code) => fail(code, INVALID_FILE_ATTRIBUTES),
    }
}

/// # Safety
/// `name` is a zero-ended UTF-16 string.
pub unsafe extern "win64" fn set_file_attributes_w(name: *const u16, _attrs: u32) -> i32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { utf16_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let w = world_lock();
    match w.view.attributes(&w.cwd, &path) {
        Ok(_) => {
            set_last_error(0);
            1
        }
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `name` is a zero-ended C string.
pub unsafe extern "win64" fn set_file_attributes_a(name: *const u8, _attrs: u32) -> i32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { cstr_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let w = world_lock();
    match w.view.attributes(&w.cwd, &path) {
        Ok(_) => {
            set_last_error(0);
            1
        }
        Err(code) => fail(code, 0),
    }
}

fn fill_file_attr_data(path: &str, out: *mut u8) -> i32 {
    if out.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let w = world_lock();
    let Ok(node) = w.view.find(&w.cwd, path) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let attrs = w.view.attributes(&w.cwd, path).unwrap_or(0x80);
    drop(w);
    let mut data = [0u8; 36];
    data[0..4].copy_from_slice(&attrs.to_le_bytes());
    data[28..32].copy_from_slice(&((node.size >> 32) as u32).to_le_bytes());
    data[32..36].copy_from_slice(&(node.size as u32).to_le_bytes());
    // SAFETY: caller's promise; `WIN32_FILE_ATTRIBUTE_DATA` is 36 bytes.
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), out, 36) };
    1
}

/// # Safety
/// `name` is zero-ended UTF-16; `out` is writable 36 bytes.
pub unsafe extern "win64" fn get_file_attributes_ex_w(name: *const u16, _level: u32, out: *mut u8) -> i32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { utf16_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    fill_file_attr_data(&path, out)
}

/// # Safety
/// `name` is zero-ended ANSI; `out` is writable 36 bytes.
pub unsafe extern "win64" fn get_file_attributes_ex_a(name: *const u8, _level: u32, out: *mut u8) -> i32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { cstr_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    fill_file_attr_data(&path, out)
}

/// # Safety
/// `name` is a zero-ended UTF-16 string.
pub unsafe extern "win64" fn delete_file_w(name: *const u16) -> i32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { utf16_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let w = world_lock();
    match w.view.delete_file(&w.cwd, &path) {
        Ok(()) => 1,
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `name` is a zero-ended C string.
pub unsafe extern "win64" fn delete_file_a(name: *const u8) -> i32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { cstr_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let w = world_lock();
    match w.view.delete_file(&w.cwd, &path) {
        Ok(()) => 1,
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `name` is a zero-ended UTF-16 string.
pub unsafe extern "win64" fn create_directory_w(name: *const u16, _security: *mut ()) -> i32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { utf16_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let w = world_lock();
    match w.view.create_dir(&w.cwd, &path) {
        Ok(()) => 1,
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `name` is a zero-ended C string.
pub unsafe extern "win64" fn create_directory_a(name: *const u8, _security: *mut ()) -> i32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { cstr_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let w = world_lock();
    match w.view.create_dir(&w.cwd, &path) {
        Ok(()) => 1,
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `name` is a zero-ended UTF-16 string.
pub unsafe extern "win64" fn remove_directory_w(name: *const u16) -> i32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { utf16_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let w = world_lock();
    match w.view.remove_dir(&w.cwd, &path) {
        Ok(()) => 1,
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `name` is a zero-ended C string.
pub unsafe extern "win64" fn remove_directory_a(name: *const u8) -> i32 {
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { cstr_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let w = world_lock();
    match w.view.remove_dir(&w.cwd, &path) {
        Ok(()) => 1,
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `from` and `to` are zero-ended UTF-16 strings.
pub unsafe extern "win64" fn move_file_ex_w(from: *const u16, to: *const u16, flags: u32) -> i32 {
    // SAFETY: caller's promise.
    let (Some(src), Some(dst)) = (unsafe { utf16_to_string(from) }, unsafe { utf16_to_string(to) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let replace = flags & 1 != 0; // MOVEFILE_REPLACE_EXISTING
    let w = world_lock();
    match w.view.move_file(&w.cwd, &src, &dst, replace) {
        Ok(()) => 1,
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `from` and `to` are zero-ended UTF-16 strings.
pub unsafe extern "win64" fn move_file_w(from: *const u16, to: *const u16) -> i32 {
    // SAFETY: caller's promise.
    unsafe { move_file_ex_w(from, to, 0) }
}

/// # Safety
/// `from` and `to` are zero-ended C strings.
pub unsafe extern "win64" fn move_file_ex_a(from: *const u8, to: *const u8, flags: u32) -> i32 {
    // SAFETY: caller's promise.
    let (Some(src), Some(dst)) = (unsafe { cstr_to_string(from) }, unsafe { cstr_to_string(to) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let replace = flags & 1 != 0;
    let w = world_lock();
    match w.view.move_file(&w.cwd, &src, &dst, replace) {
        Ok(()) => 1,
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `from` and `to` are zero-ended C strings.
pub unsafe extern "win64" fn move_file_a(from: *const u8, to: *const u8) -> i32 {
    // SAFETY: caller's promise.
    unsafe { move_file_ex_a(from, to, 0) }
}

/// # Safety
/// `from` and `to` are zero-ended UTF-16 strings.
pub unsafe extern "win64" fn copy_file_w(from: *const u16, to: *const u16, fail_if_exists: i32) -> i32 {
    // SAFETY: caller's promise.
    let (Some(src), Some(dst)) = (unsafe { utf16_to_string(from) }, unsafe { utf16_to_string(to) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let w = world_lock();
    match w.view.copy_file(&w.cwd, &src, &dst, fail_if_exists != 0) {
        Ok(()) => 1,
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `from` and `to` are zero-ended C strings.
pub unsafe extern "win64" fn copy_file_a(from: *const u8, to: *const u8, fail_if_exists: i32) -> i32 {
    // SAFETY: caller's promise.
    let (Some(src), Some(dst)) = (unsafe { cstr_to_string(from) }, unsafe { cstr_to_string(to) }) else {
        return fail(ERROR_FILE_NOT_FOUND, 0);
    };
    let w = world_lock();
    match w.view.copy_file(&w.cwd, &src, &dst, fail_if_exists != 0) {
        Ok(()) => 1,
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `buf` holds `room` UTF-16 units.
pub unsafe extern "win64" fn get_temp_path_w(room: u32, buf: *mut u16) -> u32 {
    let temp = {
        let w = world_lock();
        w.view.windows_path(&w.cwd)
    };
    let with_slash = if temp.ends_with('\\') {
        temp
    } else {
        format!("{temp}\\")
    };
    // SAFETY: caller's promise.
    unsafe { put_utf16(&with_slash, room, buf) }.0
}

/// # Safety
/// `buf` holds `room` bytes.
pub unsafe extern "win64" fn get_temp_path_a(room: u32, buf: *mut u8) -> u32 {
    let temp = {
        let w = world_lock();
        w.view.windows_path(&w.cwd)
    };
    let with_slash = if temp.ends_with('\\') {
        temp
    } else {
        format!("{temp}\\")
    };
    // SAFETY: caller's promise.
    unsafe { put_ansi(&with_slash, room, buf) }.0
}

// ---------------------------------------------------------------- searches

const FIND_ATTRIBUTES: usize = 0;
const FIND_SIZE_HIGH: usize = 28;
const FIND_SIZE_LOW: usize = 32;
const FIND_NAME: usize = 44;
const FIND_NAME_UNITS: usize = 260;
const FIND_DATA_LEN_W: usize = 592;
const FIND_DATA_LEN_A: usize = 320;

unsafe fn put_found_w(found: &Found, data: *mut u8) {
    let mut record = [0u8; FIND_DATA_LEN_W];
    let attributes: u32 = match (found.dir, found.read_only) {
        (true, false) => 0x10,
        (true, true) => 0x11,
        (false, false) => 0x80,
        (false, true) => 0x01,
    };
    record[FIND_ATTRIBUTES..FIND_ATTRIBUTES + 4].copy_from_slice(&attributes.to_le_bytes());
    record[FIND_SIZE_HIGH..FIND_SIZE_HIGH + 4].copy_from_slice(&((found.size >> 32) as u32).to_le_bytes());
    record[FIND_SIZE_LOW..FIND_SIZE_LOW + 4].copy_from_slice(&(found.size as u32).to_le_bytes());
    let mut at = FIND_NAME;
    for unit in found.name.encode_utf16().take(FIND_NAME_UNITS - 1) {
        record[at..at + 2].copy_from_slice(&unit.to_le_bytes());
        at += 2;
    }
    // SAFETY: caller's promise.
    unsafe { std::ptr::copy_nonoverlapping(record.as_ptr(), data, FIND_DATA_LEN_W) };
}

unsafe fn put_found_a(found: &Found, data: *mut u8) {
    let mut record = [0u8; FIND_DATA_LEN_A];
    let attributes: u32 = match (found.dir, found.read_only) {
        (true, false) => 0x10,
        (true, true) => 0x11,
        (false, false) => 0x80,
        (false, true) => 0x01,
    };
    record[FIND_ATTRIBUTES..FIND_ATTRIBUTES + 4].copy_from_slice(&attributes.to_le_bytes());
    record[FIND_SIZE_HIGH..FIND_SIZE_HIGH + 4].copy_from_slice(&((found.size >> 32) as u32).to_le_bytes());
    record[FIND_SIZE_LOW..FIND_SIZE_LOW + 4].copy_from_slice(&(found.size as u32).to_le_bytes());
    let bytes = found.name.as_bytes();
    let n = bytes.len().min(FIND_NAME_UNITS - 1);
    record[FIND_NAME..FIND_NAME + n].copy_from_slice(&bytes[..n]);
    // SAFETY: caller's promise.
    unsafe { std::ptr::copy_nonoverlapping(record.as_ptr(), data, FIND_DATA_LEN_A) };
}

/// # Safety
/// `name` is zero-ended UTF-16; `data` is writable `WIN32_FIND_DATAW`.
pub unsafe extern "win64" fn find_first_file_w(name: *const u16, data: *mut u8) -> isize {
    if data.is_null() {
        return fail(ERROR_INVALID_PARAMETER, INVALID_HANDLE_VALUE);
    }
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { utf16_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, INVALID_HANDLE_VALUE);
    };
    let res = {
        let w = world_lock();
        w.view.search(&w.cwd, &path)
    };
    match res {
        Ok(entries) => {
            // SAFETY: caller's promise.
            unsafe { put_found_w(&entries[0], data) };
            set_last_error(0);
            new_object(Object::Search(Arc::new(Mutex::new(SearchState { entries, at: 1 }))))
        }
        Err(code) => fail(code, INVALID_HANDLE_VALUE),
    }
}

/// # Safety
/// `name` is zero-ended C string; `data` is writable `WIN32_FIND_DATAA`.
pub unsafe extern "win64" fn find_first_file_a(name: *const u8, data: *mut u8) -> isize {
    if data.is_null() {
        return fail(ERROR_INVALID_PARAMETER, INVALID_HANDLE_VALUE);
    }
    // SAFETY: caller's promise.
    let Some(path) = (unsafe { cstr_to_string(name) }) else {
        return fail(ERROR_FILE_NOT_FOUND, INVALID_HANDLE_VALUE);
    };
    let res = {
        let w = world_lock();
        w.view.search(&w.cwd, &path)
    };
    match res {
        Ok(entries) => {
            // SAFETY: caller's promise.
            unsafe { put_found_a(&entries[0], data) };
            set_last_error(0);
            new_object(Object::Search(Arc::new(Mutex::new(SearchState { entries, at: 1 }))))
        }
        Err(code) => fail(code, INVALID_HANDLE_VALUE),
    }
}

/// # Safety
/// `name` is zero-ended UTF-16; `data` is writable `WIN32_FIND_DATAW`.
#[allow(clippy::too_many_arguments)]
pub unsafe extern "win64" fn find_first_file_ex_w(
    name: *const u16,
    _info_level: u32,
    data: *mut u8,
    _search_op: u32,
    _search_filter: usize,
    _additional_flags: u32,
) -> isize {
    // SAFETY: caller's promise.
    unsafe { find_first_file_w(name, data) }
}

/// # Safety
/// `data` is writable `WIN32_FIND_DATAW`.
pub unsafe extern "win64" fn find_next_file_w(handle: isize, data: *mut u8) -> i32 {
    let Some(Object::Search(s)) = get_object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    if data.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let mut state = s.lock().unwrap();
    let idx = state.at;
    match state.entries.get(idx).cloned() {
        Some(found) => {
            state.at += 1;
            // SAFETY: caller's promise.
            unsafe { put_found_w(&found, data) };
            1
        }
        None => fail(ERROR_NO_MORE_FILES, 0),
    }
}

/// # Safety
/// `data` is writable `WIN32_FIND_DATAA`.
pub unsafe extern "win64" fn find_next_file_a(handle: isize, data: *mut u8) -> i32 {
    let Some(Object::Search(s)) = get_object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    if data.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let mut state = s.lock().unwrap();
    let idx = state.at;
    match state.entries.get(idx).cloned() {
        Some(found) => {
            state.at += 1;
            // SAFETY: caller's promise.
            unsafe { put_found_a(&found, data) };
            1
        }
        None => fail(ERROR_NO_MORE_FILES, 0),
    }
}

pub extern "win64" fn find_close(handle: isize) -> i32 {
    match get_object(handle) {
        Some(Object::Search(_)) => close_handle(handle),
        _ => fail(ERROR_INVALID_HANDLE, 0),
    }
}

// ---------------------------------------------------------------- program & modules

pub extern "win64" fn get_command_line_w() -> *const u16 {
    CMD_LINE_W
        .get()
        .map_or(std::ptr::null(), |v| v.as_ptr())
}

pub extern "win64" fn get_command_line_a() -> *const u8 {
    CMD_LINE_A
        .get()
        .map_or(std::ptr::null(), |v| v.as_ptr())
}

/// # Safety
/// `name` is null or a zero-ended UTF-16 string.
pub unsafe extern "win64" fn get_module_handle_w(name: *const u16) -> usize {
    // SAFETY: caller's promise.
    let name_opt = unsafe { utf16_to_string(name) };
    match modules::get_module_handle_by_name(name_opt.as_deref()) {
        Some(h) => h,
        None => fail(ERROR_MOD_NOT_FOUND, 0),
    }
}

/// # Safety
/// `name` is null or a zero-ended C string.
pub unsafe extern "win64" fn get_module_handle_a(name: *const u8) -> usize {
    // SAFETY: caller's promise.
    let name_opt = unsafe { cstr_to_string(name) };
    match modules::get_module_handle_by_name(name_opt.as_deref()) {
        Some(h) => h,
        None => fail(ERROR_MOD_NOT_FOUND, 0),
    }
}

/// # Safety
/// `out` is writable; `name` matches `flags`.
pub unsafe extern "win64" fn get_module_handle_ex_w(flags: u32, name: usize, out: *mut usize) -> i32 {
    if out.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    const FROM_ADDRESS: u32 = 4;
    const UNCHANGED_REFCOUNT: u32 = 2;
    let found = if flags & FROM_ADDRESS != 0 {
        modules::get_module_handle_from_address(name)
    } else {
        // SAFETY: caller's promise.
        let s = unsafe { utf16_to_string(name as *const u16) };
        modules::get_module_handle_by_name(s.as_deref())
    };
    let Some(h) = found else {
        // SAFETY: caller's promise.
        unsafe { out.write_unaligned(0) };
        return fail(ERROR_MOD_NOT_FOUND, 0);
    };
    if flags & UNCHANGED_REFCOUNT == 0 {
        modules::increment_module_refcount(h);
    }
    // SAFETY: caller's promise.
    unsafe { out.write_unaligned(h) };
    1
}

/// # Safety
/// `out` is writable; `name` matches `flags`.
pub unsafe extern "win64" fn get_module_handle_ex_a(flags: u32, name: usize, out: *mut usize) -> i32 {
    if out.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    const FROM_ADDRESS: u32 = 4;
    const UNCHANGED_REFCOUNT: u32 = 2;
    let found = if flags & FROM_ADDRESS != 0 {
        modules::get_module_handle_from_address(name)
    } else {
        // SAFETY: caller's promise.
        let s = unsafe { cstr_to_string(name as *const u8) };
        modules::get_module_handle_by_name(s.as_deref())
    };
    let Some(h) = found else {
        // SAFETY: caller's promise.
        unsafe { out.write_unaligned(0) };
        return fail(ERROR_MOD_NOT_FOUND, 0);
    };
    if flags & UNCHANGED_REFCOUNT == 0 {
        modules::increment_module_refcount(h);
    }
    // SAFETY: caller's promise.
    unsafe { out.write_unaligned(h) };
    1
}

/// # Safety
/// `name` is a zero-ended UTF-16 string.
pub unsafe extern "win64" fn load_library_w(name: *const u16) -> usize {
    // SAFETY: caller's promise.
    let Some(dll) = (unsafe { utf16_to_string(name) }) else {
        return fail(ERROR_INVALID_PARAMETER, 0);
    };
    match modules::load_library(&dll) {
        Ok(h) => {
            set_last_error(0);
            h
        }
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `name` is a zero-ended C string.
pub unsafe extern "win64" fn load_library_a(name: *const u8) -> usize {
    // SAFETY: caller's promise.
    let Some(dll) = (unsafe { cstr_to_string(name) }) else {
        return fail(ERROR_INVALID_PARAMETER, 0);
    };
    match modules::load_library(&dll) {
        Ok(h) => {
            set_last_error(0);
            h
        }
        Err(code) => fail(code, 0),
    }
}

/// # Safety
/// `name` is a zero-ended UTF-16 string.
pub unsafe extern "win64" fn load_library_ex_w(name: *const u16, _file: isize, _flags: u32) -> usize {
    // SAFETY: caller's promise.
    unsafe { load_library_w(name) }
}

/// # Safety
/// `name` is a zero-ended C string.
pub unsafe extern "win64" fn load_library_ex_a(name: *const u8, _file: isize, _flags: u32) -> usize {
    // SAFETY: caller's promise.
    unsafe { load_library_a(name) }
}

pub extern "win64" fn free_library(module: usize) -> i32 {
    if modules::free_library(module) {
        1
    } else {
        fail(ERROR_MOD_NOT_FOUND, 0)
    }
}

/// # Safety
/// `proc_name` is either an ordinal (`<= 0xffff`) or a zero-ended C string.
pub unsafe extern "win64" fn get_proc_address(module: usize, proc_name: *const u8) -> usize {
    let raw = proc_name as usize;
    if raw == 0 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let sym = if raw <= 0xFFFF {
        ImportSymbol::Ordinal(raw as u16)
    } else {
        // SAFETY: caller's promise.
        let Some(name) = (unsafe { cstr_to_string(proc_name) }) else {
            return fail(ERROR_INVALID_PARAMETER, 0);
        };
        ImportSymbol::Name(name)
    };
    match modules::resolve_export(module, &sym) {
        Some(addr) => {
            set_last_error(0);
            addr as usize
        }
        None => fail(ERROR_PROC_NOT_FOUND, 0),
    }
}

#[allow(dead_code)]
pub fn module_file_name() -> String {
    let w = world_lock();
    w.program
        .to_str()
        .map_or_else(|| String::from("C:\\program.exe"), |s| w.view.windows_path(s))
}

fn resolve_module_win_path(module: usize) -> Option<String> {
    match modules::module_path_or_name(module)? {
        Ok(real_path) => Some(windows_path_for(&real_path)),
        Err(virtual_path) => Some(virtual_path),
    }
}

/// # Safety
/// `buffer` holds `size` UTF-16 units.
pub unsafe extern "win64" fn get_module_file_name_w(module: usize, buffer: *mut u16, size: u32) -> u32 {
    let Some(path) = resolve_module_win_path(module) else {
        return fail(ERROR_MOD_NOT_FOUND, 0);
    };
    if size == 0 || buffer.is_null() {
        return fail(ERROR_INSUFFICIENT_BUFFER, 0);
    }
    let units: Vec<u16> = path.encode_utf16().collect();
    let room = size as usize - 1;
    let len = units.len().min(room);
    // SAFETY: caller's promise; `len < size`.
    unsafe {
        std::ptr::copy_nonoverlapping(units.as_ptr(), buffer, len);
        buffer.add(len).write(0);
    }
    if units.len() > room {
        set_last_error(ERROR_INSUFFICIENT_BUFFER);
        return size;
    }
    set_last_error(0);
    len as u32
}

/// # Safety
/// `buffer` holds `size` bytes.
pub unsafe extern "win64" fn get_module_file_name_a(module: usize, buffer: *mut u8, size: u32) -> u32 {
    let Some(path) = resolve_module_win_path(module) else {
        return fail(ERROR_MOD_NOT_FOUND, 0);
    };
    if size == 0 || buffer.is_null() {
        return fail(ERROR_INSUFFICIENT_BUFFER, 0);
    }
    let bytes = path.as_bytes();
    let room = size as usize - 1;
    let len = bytes.len().min(room);
    // SAFETY: caller's promise; `len < size`.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer, len);
        buffer.add(len).write(0);
    }
    if bytes.len() > room {
        set_last_error(ERROR_INSUFFICIENT_BUFFER);
        return size;
    }
    set_last_error(0);
    len as u32
}

// ---------------------------------------------------------------- environment

pub fn env_get(name: &str) -> Option<String> {
    let w = world_lock();
    w.env
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.clone())
}

pub fn env_snapshot() -> Vec<(String, String)> {
    world_lock().env.clone()
}

/// # Safety
/// `name` is zero-ended UTF-16; `buffer` holds `size` units.
pub unsafe extern "win64" fn get_environment_variable_w(name: *const u16, buffer: *mut u16, size: u32) -> u32 {
    // SAFETY: caller's promise.
    let Some(name) = (unsafe { utf16_to_string(name) }) else {
        return fail(ERROR_ENVVAR_NOT_FOUND, 0);
    };
    let Some(value) = env_get(&name) else {
        return fail(ERROR_ENVVAR_NOT_FOUND, 0);
    };
    // SAFETY: caller's promise.
    let (count, _) = unsafe { put_utf16(&value, size, buffer) };
    if !buffer.is_null() && count < size {
        set_last_error(0);
    }
    count
}

/// # Safety
/// `name` is zero-ended C string; `buffer` holds `size` bytes.
pub unsafe extern "win64" fn get_environment_variable_a(name: *const u8, buffer: *mut u8, size: u32) -> u32 {
    // SAFETY: caller's promise.
    let Some(name) = (unsafe { cstr_to_string(name) }) else {
        return fail(ERROR_ENVVAR_NOT_FOUND, 0);
    };
    let Some(value) = env_get(&name) else {
        return fail(ERROR_ENVVAR_NOT_FOUND, 0);
    };
    // SAFETY: caller's promise.
    let (count, _) = unsafe { put_ansi(&value, size, buffer) };
    if !buffer.is_null() && count < size {
        set_last_error(0);
    }
    count
}

/// # Safety
/// `name` and `value` are null or zero-ended UTF-16 strings.
pub unsafe extern "win64" fn set_environment_variable_w(name: *const u16, value: *const u16) -> i32 {
    // SAFETY: caller's promise.
    let (Some(name), value) = (unsafe { utf16_to_string(name) }, unsafe { utf16_to_string(value) }) else {
        return fail(ERROR_INVALID_PARAMETER, 0);
    };
    if name.is_empty() || name.contains('=') {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let mut w = world_lock();
    w.env.retain(|(key, _)| !key.eq_ignore_ascii_case(&name));
    if let Some(value) = value {
        w.env.push((name, value));
    }
    1
}

/// # Safety
/// `name` and `value` are null or zero-ended C strings.
pub unsafe extern "win64" fn set_environment_variable_a(name: *const u8, value: *const u8) -> i32 {
    // SAFETY: caller's promise.
    let (Some(name), value) = (unsafe { cstr_to_string(name) }, unsafe { cstr_to_string(value) }) else {
        return fail(ERROR_INVALID_PARAMETER, 0);
    };
    if name.is_empty() || name.contains('=') {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let mut w = world_lock();
    w.env.retain(|(key, _)| !key.eq_ignore_ascii_case(&name));
    if let Some(value) = value {
        w.env.push((name, value));
    }
    1
}

pub extern "win64" fn get_environment_strings_w() -> *mut u16 {
    let mut units = Vec::new();
    for (k, v) in env_snapshot() {
        units.extend(format!("{k}={v}").encode_utf16());
        units.push(0);
    }
    units.push(0);
    let ptr = crate::process::allocate(units.len() * 2, false) as *mut u16;
    if !ptr.is_null() {
        // SAFETY: freshly allocated for `units.len() * 2` bytes.
        unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), ptr, units.len()) };
    }
    ptr
}

pub extern "win64" fn get_environment_strings_a() -> *mut u8 {
    let mut bytes = Vec::new();
    for (k, v) in env_snapshot() {
        bytes.extend_from_slice(format!("{k}={v}").as_bytes());
        bytes.push(0);
    }
    bytes.push(0);
    let ptr = crate::process::allocate(bytes.len(), false);
    if !ptr.is_null() {
        // SAFETY: freshly allocated for `bytes.len()` bytes.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len()) };
    }
    ptr
}

/// # Safety
/// `block` came from `get_environment_strings_w`.
pub unsafe extern "win64" fn free_environment_strings_w(block: *mut u16) -> i32 {
    // SAFETY: caller's promise.
    unsafe { crate::process::release(block.cast()) };
    1
}

/// # Safety
/// `block` came from `get_environment_strings_a`.
pub unsafe extern "win64" fn free_environment_strings_a(block: *mut u8) -> i32 {
    // SAFETY: caller's promise.
    unsafe { crate::process::release(block) };
    1
}

// ---------------------------------------------------------------- misc & ending

/// # Safety
/// `buffer` holds `size` units (or `*buffer` if `FORMAT_MESSAGE_ALLOCATE_BUFFER`).
pub unsafe extern "win64" fn format_message_w(
    flags: u32,
    _source: usize,
    msg_id: u32,
    _lang_id: u32,
    buffer: *mut u16,
    size: u32,
    _args: usize,
) -> u32 {
    const ALLOC_BUF: u32 = 0x0100;
    let msg = format!("Windows error {msg_id}\0");
    let units: Vec<u16> = msg.encode_utf16().collect();
    if buffer.is_null() {
        return 0;
    }
    if flags & ALLOC_BUF != 0 {
        let ptr = crate::process::allocate(units.len() * 2, false) as *mut u16;
        if ptr.is_null() {
            return 0;
        }
        // SAFETY: freshly allocated buffer.
        unsafe {
            std::ptr::copy_nonoverlapping(units.as_ptr(), ptr, units.len());
            (buffer as *mut *mut u16).write_unaligned(ptr);
        }
        (units.len() - 1) as u32
    } else if size > 0 {
        let n = (units.len() - 1).min(size as usize - 1);
        // SAFETY: caller's promise.
        unsafe {
            std::ptr::copy_nonoverlapping(units.as_ptr(), buffer, n);
            buffer.add(n).write_unaligned(0);
        }
        n as u32
    } else {
        0
    }
}

/// # Safety
/// `buffer` holds `size` bytes (or `*buffer` if `FORMAT_MESSAGE_ALLOCATE_BUFFER`).
pub unsafe extern "win64" fn format_message_a(
    flags: u32,
    _source: usize,
    msg_id: u32,
    _lang_id: u32,
    buffer: *mut u8,
    size: u32,
    _args: usize,
) -> u32 {
    const ALLOC_BUF: u32 = 0x0100;
    let msg = format!("Windows error {msg_id}\0");
    let bytes = msg.as_bytes();
    if buffer.is_null() {
        return 0;
    }
    if flags & ALLOC_BUF != 0 {
        let ptr = crate::process::allocate(bytes.len(), false);
        if ptr.is_null() {
            return 0;
        }
        // SAFETY: freshly allocated buffer.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
            (buffer as *mut *mut u8).write_unaligned(ptr);
        }
        (bytes.len() - 1) as u32
    } else if size > 0 {
        let n = (bytes.len() - 1).min(size as usize - 1);
        // SAFETY: caller's promise.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer, n);
            buffer.add(n).write_unaligned(0);
        }
        n as u32
    } else {
        0
    }
}

const FILETIME_1970: u64 = 116_444_736_000_000_000;

/// # Safety
/// `out` points at 8 writable bytes.
pub unsafe extern "win64" fn get_system_time_as_file_time(out: *mut u64) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let filetime = FILETIME_1970 + (now.as_nanos() / 100) as u64;
    // SAFETY: caller's promise.
    unsafe { out.write_unaligned(filetime) };
}

pub fn terminate(code: u32) -> ! {
    crate::stdio::flush_all();
    console::flush();
    crate::display::flush_screenshot();
    crate::display::print_metrics_summary();
    translate::registry().read().unwrap().shutdown_all();
    // SAFETY: ends the process immediately.
    unsafe { crate::sys::_exit((code & 0xff) as i32) }
}

pub extern "win64" fn exit_process(code: u32) -> ! {
    terminate(code)
}

pub extern "win64" fn terminate_process(_process: isize, code: u32) -> i32 {
    terminate(code)
}

pub extern "win64" fn get_current_process() -> isize {
    -1
}

pub extern "win64" fn open_process(_access: u32, _inherit: i32, pid: u32) -> isize {
    if pid == std::process::id() {
        -1
    } else {
        fail(5, 0) // ERROR_ACCESS_DENIED
    }
}

pub unsafe extern "win64" fn get_exit_code_process(_proc: isize, code: *mut u32) -> i32 {
    if !code.is_null() {
        unsafe { code.write_unaligned(259) }; // STILL_ACTIVE
    }
    1
}

pub unsafe extern "win64" fn get_handle_information(handle: isize, flags: *mut u32) -> i32 {
    if flags.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    if matches!(handle, STDIN | STDOUT | STDERR | -1 | -2) || get_object(handle).is_some() {
        unsafe { flags.write_unaligned(0) };
        1
    } else {
        fail(ERROR_INVALID_HANDLE, 0)
    }
}

pub extern "win64" fn set_handle_information(handle: isize, _mask: u32, _flags: u32) -> i32 {
    if matches!(handle, STDIN | STDOUT | STDERR | -1 | -2) || get_object(handle).is_some() {
        1
    } else {
        fail(ERROR_INVALID_HANDLE, 0)
    }
}

pub extern "win64" fn set_thread_description(_thread: isize, _desc: *const u16) -> i32 {
    0 // S_OK
}

pub extern "win64" fn set_std_handle(_which: u32, _handle: isize) -> i32 {
    1
}

pub extern "win64" fn disable_thread_library_calls(_module: usize) -> i32 {
    1
}

pub unsafe extern "win64" fn get_disk_free_space_ex_w(
    _dir: *const u16,
    avail: *mut u64,
    total: *mut u64,
    free: *mut u64,
) -> i32 {
    const GIB_100: u64 = 100 * 1024 * 1024 * 1024;
    const GIB_500: u64 = 500 * 1024 * 1024 * 1024;
    unsafe {
        if !avail.is_null() { avail.write_unaligned(GIB_100); }
        if !total.is_null() { total.write_unaligned(GIB_500); }
        if !free.is_null() { free.write_unaligned(GIB_100); }
    }
    1
}

pub extern "win64" fn create_hard_link_w(
    _new_file: *const u16,
    _existing_file: *const u16,
    _sec: usize,
) -> i32 {
    fail(5, 0) // ERROR_ACCESS_DENIED
}

/// Positional read (`pread`) on a Win32 file handle without mutating the seek pointer.
pub fn pread_handle(handle: isize, offset: u64, into: &mut [u8]) -> Result<usize, u32> {
    use std::os::unix::fs::FileExt;
    match get_object(handle) {
        Some(Object::File(f)) => {
            let file = f.lock().unwrap();
            let mut total = 0usize;
            while total < into.len() {
                match file.read_at(&mut into[total..], offset + total as u64) {
                    Ok(0) => break,
                    Ok(n) => total += n,
                    Err(e) => {
                        if total > 0 {
                            break;
                        }
                        return Err(e.raw_os_error().unwrap_or(5) as u32);
                    }
                }
            }
            Ok(total)
        }
        _ => Err(ERROR_INVALID_HANDLE),
    }
}

/// Positional write (`pwrite`) on a Win32 file handle without mutating the seek pointer.
pub fn pwrite_handle(handle: isize, offset: u64, bytes: &[u8]) -> Result<usize, u32> {
    use std::os::unix::fs::FileExt;
    match get_object(handle) {
        Some(Object::File(f)) => {
            let file = f.lock().unwrap();
            let mut total = 0usize;
            while total < bytes.len() {
                match file.write_at(&bytes[total..], offset + total as u64) {
                    Ok(0) => break,
                    Ok(n) => total += n,
                    Err(e) => {
                        if total > 0 {
                            break;
                        }
                        return Err(e.raw_os_error().unwrap_or(5) as u32);
                    }
                }
            }
            Ok(total)
        }
        _ => Err(ERROR_INVALID_HANDLE),
    }
}
