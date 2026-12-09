//! msvcrt's streams: thread-safe `fopen`, buffered reading/writing, seeking,
//! and POSIX-like filesystem helpers (`rename`, `_access`, `_getcwd`, `_chdir`,
//! `_mkdir`, `_rmdir`, `_unlink`, `_stat64`).

use std::collections::HashMap;
use std::ffi::c_void;
use std::io::SeekFrom;
use std::sync::{Arc, Mutex, OnceLock};

use crate::k32::{self, STDERR, STDIN, STDOUT};
use crate::msvcrt::{set_errno, stream, File, EBADF, EINVAL, EOF};

const ENOENT: i32 = 2;
const EACCES: i32 = 13;
const EEXIST: i32 = 17;
const EMFILE: i32 = 24;
const ENOSPC: i32 = 28;
const ENAMETOOLONG: i32 = 38;
const BUFFER: usize = 4096;
const MOST_STREAMS: usize = 512;

struct StreamInner {
    handle: isize,
    readable: bool,
    writable: bool,
    text: bool,
    read: Vec<u8>,
    at: usize,
    end: bool,
    eof: bool,
    error: bool,
    pushed: Option<u8>,
    write: Vec<u8>,
    through: bool,
}

#[repr(C)]
pub struct Stream {
    file: File,
    inner: Mutex<StreamInner>,
}

// SAFETY: `File` raw pointers inside `Stream` are unused placeholders only kept
// for struct layout compatibility; all mutable state is guarded by `inner`.
unsafe impl Send for Stream {}
// SAFETY: same as above.
unsafe impl Sync for Stream {}

impl Stream {
    fn new(file: File, handle: isize, readable: bool, writable: bool, text: bool, through: bool) -> Arc<Stream> {
        Arc::new(Stream {
            file,
            inner: Mutex::new(StreamInner {
                handle,
                readable,
                writable,
                text,
                read: Vec::new(),
                at: 0,
                end: false,
                eof: false,
                error: false,
                pushed: None,
                write: Vec::new(),
                through,
            }),
        })
    }
}

struct StdioTable {
    standard: [Option<Arc<Stream>>; 3],
    open: HashMap<usize, Arc<Stream>>,
}

static STDIO: OnceLock<Mutex<StdioTable>> = OnceLock::new();

fn stdio_table() -> &'static Mutex<StdioTable> {
    STDIO.get_or_init(|| {
        Mutex::new(StdioTable {
            standard: [None, None, None],
            open: HashMap::new(),
        })
    })
}

fn stream_of(file: *mut File) -> Option<Arc<Stream>> {
    if let Some(which) = crate::msvcrt::standard_index(file) {
        let mut tbl = stdio_table().lock().unwrap();
        let entry = tbl.standard[which].get_or_insert_with(|| {
            let (handle, readable) = match which {
                0 => (STDIN, true),
                1 => (STDOUT, false),
                _ => (STDERR, false),
            };
            Stream::new(stream(which as i32), handle, readable, !readable, false, which != 0)
        });
        return Some(entry.clone());
    }
    let tbl = stdio_table().lock().unwrap();
    tbl.open.get(&(file as usize)).cloned()
}

fn errno_of(code: u32) -> i32 {
    match code {
        2 | 3 => ENOENT,
        5 | 19 => EACCES,
        4 => EMFILE,
        80 | 183 => EEXIST,
        112 => ENOSPC,
        206 => ENAMETOOLONG,
        _ => EINVAL,
    }
}

impl StreamInner {
    fn flush(&mut self) -> bool {
        if self.write.is_empty() {
            return true;
        }
        let ok = match k32::write_handle(self.handle, &self.write) {
            Ok(_) => true,
            Err(code) => {
                set_errno(errno_of(code));
                self.error = true;
                false
            }
        };
        self.write.clear();
        ok
    }

    fn put(&mut self, bytes: &[u8]) -> bool {
        if !self.writable {
            set_errno(EBADF);
            return false;
        }
        if !self.read.is_empty() || self.pushed.is_some() {
            self.drop_read_ahead();
        }
        if self.through {
            return k32::write_handle(self.handle, bytes).is_ok();
        }
        if self.write.len() + bytes.len() >= BUFFER {
            if !self.flush() {
                return false;
            }
            if bytes.len() >= BUFFER {
                return match k32::write_handle(self.handle, bytes) {
                    Ok(_) => true,
                    Err(code) => {
                        set_errno(errno_of(code));
                        self.error = true;
                        false
                    }
                };
            }
        }
        self.write.extend_from_slice(bytes);
        true
    }

    fn drop_read_ahead(&mut self) {
        let ahead = self.read.len() - self.at + usize::from(self.pushed.is_some());
        if ahead > 0 && !matches!(self.handle, STDIN) {
            let _ = k32::seek_handle(self.handle, SeekFrom::Current(-(ahead as i64)));
        }
        self.read.clear();
        self.at = 0;
        self.pushed = None;
        self.end = false;
    }

    fn raw(&mut self) -> Option<u8> {
        if let Some(byte) = self.pushed.take() {
            return Some(byte);
        }
        if self.at == self.read.len() {
            if self.end || self.error || !self.readable {
                return None;
            }
            if !self.write.is_empty() {
                self.flush();
            }
            self.read.resize(BUFFER, 0);
            match k32::read_handle(self.handle, &mut self.read) {
                Ok(0) => {
                    self.read.clear();
                    self.at = 0;
                    self.end = true;
                    return None;
                }
                Ok(got) => {
                    self.read.truncate(got);
                    self.at = 0;
                }
                Err(_) => {
                    self.read.clear();
                    self.at = 0;
                    self.error = true;
                    return None;
                }
            }
        }
        self.at += 1;
        Some(self.read[self.at - 1])
    }

    fn next(&mut self) -> Option<u8> {
        let Some(byte) = self.raw() else {
            self.eof = true;
            return None;
        };
        if self.text && byte == b'\r' {
            match self.raw() {
                Some(b'\n') => return Some(b'\n'),
                Some(after) => self.pushed = Some(after),
                None => {}
            }
        }
        Some(byte)
    }

    fn position(&mut self) -> Option<u64> {
        let here = k32::seek_handle(self.handle, SeekFrom::Current(0)).ok()?;
        let ahead = (self.read.len() - self.at + usize::from(self.pushed.is_some())) as u64;
        Some(here - ahead + self.write.len() as u64)
    }
}

pub fn write_to(file: *mut File, bytes: &[u8]) -> Option<bool> {
    let s = stream_of(file)?;
    let mut inner = s.inner.lock().unwrap();
    Some(inner.put(bytes))
}

pub fn flush_all() {
    let streams: Vec<Arc<Stream>> = {
        let tbl = stdio_table().lock().unwrap();
        let mut all: Vec<Arc<Stream>> = tbl.open.values().cloned().collect();
        for s in tbl.standard.iter().flatten() {
            all.push(s.clone());
        }
        all
    };
    for s in streams {
        s.inner.lock().unwrap().flush();
    }
}

pub extern "win64" fn fflush(file: *mut File) -> i32 {
    if file.is_null() {
        flush_all();
        return 0;
    }
    match stream_of(file) {
        Some(s) => {
            let mut inner = s.inner.lock().unwrap();
            let ok = inner.flush();
            if inner.handle == STDOUT {
                crate::console::flush();
            }
            if ok { 0 } else { EOF }
        }
        None => {
            set_errno(EBADF);
            EOF
        }
    }
}

fn parse_mode(mode: &[u8]) -> Option<(bool, bool, u32, bool, bool)> {
    let plus = mode.contains(&b'+');
    let text = !mode.contains(&b'b');
    match mode.first()? {
        b'r' => Some((plus, true, corrode_view::OPEN_EXISTING, false, text)),
        b'w' => Some((true, plus, corrode_view::CREATE_ALWAYS, false, text)),
        b'a' => Some((true, plus, corrode_view::OPEN_ALWAYS, true, text)),
        _ => None,
    }
}

/// # Safety
/// `name` and `mode` are zero-ended C strings.
pub unsafe extern "win64" fn fopen(name: *const u8, mode: *const u8) -> *mut File {
    if name.is_null() || mode.is_null() {
        set_errno(EINVAL);
        return std::ptr::null_mut();
    }
    // SAFETY: caller's promise.
    let (name, mode) = unsafe {
        (
            std::ffi::CStr::from_ptr(name.cast()).to_bytes(),
            std::ffi::CStr::from_ptr(mode.cast()).to_bytes(),
        )
    };
    let Some((write, read, disposition, append, text)) = parse_mode(mode) else {
        set_errno(EINVAL);
        return std::ptr::null_mut();
    };
    {
        let tbl = stdio_table().lock().unwrap();
        if tbl.open.len() >= MOST_STREAMS {
            set_errno(EMFILE);
            return std::ptr::null_mut();
        }
    }
    let path = String::from_utf8_lossy(name);
    let handle = match k32::open_file(&path, write, read || !write, disposition, append) {
        Ok(handle) => handle,
        Err(code) => {
            set_errno(errno_of(code));
            return std::ptr::null_mut();
        }
    };
    let opened = Stream::new(stream(handle as i32), handle, read || !write, write, text, false);
    let file_ptr = (&raw const opened.file).cast_mut();
    let mut tbl = stdio_table().lock().unwrap();
    tbl.open.insert(file_ptr as usize, opened);
    file_ptr
}

pub extern "win64" fn fclose(file: *mut File) -> i32 {
    if crate::msvcrt::is_standard(file) {
        return 0;
    }
    let removed = stdio_table().lock().unwrap().open.remove(&(file as usize));
    match removed {
        Some(s) => {
            let (ok, handle) = {
                let mut inner = s.inner.lock().unwrap();
                (inner.flush(), inner.handle)
            };
            k32::close(handle);
            if ok { 0 } else { EOF }
        }
        None if crate::msvcrt::is_standard(file) => 0,
        None => {
            set_errno(EBADF);
            EOF
        }
    }
}

pub extern "win64" fn setvbuf(_file: *mut File, _buf: *mut u8, _mode: i32, _size: usize) -> i32 {
    0
}

pub extern "win64" fn fgetc(file: *mut File) -> i32 {
    let Some(s) = stream_of(file) else {
        set_errno(EBADF);
        return EOF;
    };
    let mut inner = s.inner.lock().unwrap();
    if !inner.readable {
        set_errno(EBADF);
        return EOF;
    }
    inner.next().map_or(EOF, i32::from)
}

pub extern "win64" fn getchar() -> i32 {
    fgetc(crate::msvcrt::iob_func())
}

/// # Safety
/// `file` is a valid stream.
pub unsafe extern "win64" fn ungetc(character: i32, file: *mut File) -> i32 {
    let Some(s) = stream_of(file) else {
        return EOF;
    };
    let mut inner = s.inner.lock().unwrap();
    if character != EOF && inner.pushed.is_none() && inner.readable {
        inner.pushed = Some(character as u8);
        inner.eof = false;
        character & 0xff
    } else {
        EOF
    }
}

/// # Safety
/// `into` has room for `len` bytes.
pub unsafe extern "win64" fn fgets(into: *mut u8, len: i32, file: *mut File) -> *mut u8 {
    let Some(s) = stream_of(file) else {
        set_errno(EBADF);
        return std::ptr::null_mut();
    };
    let mut inner = s.inner.lock().unwrap();
    if !inner.readable {
        set_errno(EBADF);
        return std::ptr::null_mut();
    }
    if into.is_null() || len <= 0 {
        set_errno(EINVAL);
        return std::ptr::null_mut();
    }
    let mut count = 0usize;
    while count + 1 < len as usize {
        let Some(byte) = inner.next() else { break };
        // SAFETY: `count < len - 1`.
        unsafe { into.add(count).write(byte) };
        count += 1;
        if byte == b'\n' {
            break;
        }
    }
    if count == 0 && len > 1 {
        return std::ptr::null_mut();
    }
    // SAFETY: `count < len`.
    unsafe { into.add(count).write(0) };
    into
}

/// # Safety
/// `into` has room for `size * count` bytes.
pub unsafe extern "win64" fn fread(into: *mut u8, size: usize, count: usize, file: *mut File) -> usize {
    let Some(s) = stream_of(file) else {
        set_errno(EBADF);
        return 0;
    };
    let mut stream = s.inner.lock().unwrap();
    if !stream.readable {
        set_errno(EBADF);
        return 0;
    }
    let Some(want) = size.checked_mul(count) else {
        set_errno(EINVAL);
        return 0;
    };
    if want == 0 {
        return 0;
    }
    let mut got = 0;
    if !stream.text {
        if let Some(byte) = stream.pushed.take() {
            // SAFETY: `want > 0`.
            unsafe { into.write(byte) };
            got += 1;
        }
        while got < want {
            let avail = stream.read.len() - stream.at;
            if avail > 0 {
                let take = avail.min(want - got);
                // SAFETY: valid slice bounds.
                unsafe { std::ptr::copy_nonoverlapping(stream.read.as_ptr().add(stream.at), into.add(got), take) };
                stream.at += take;
                got += take;
                continue;
            }
            if stream.end || stream.error {
                stream.eof = true;
                break;
            }
            if !stream.write.is_empty() {
                stream.flush();
            }
            if want - got >= BUFFER {
                // SAFETY: `got < want`.
                let dst = unsafe { std::slice::from_raw_parts_mut(into.add(got), want - got) };
                match k32::read_handle(stream.handle, dst) {
                    Ok(0) => {
                        stream.end = true;
                        stream.eof = true;
                        break;
                    }
                    Ok(n) => got += n,
                    Err(_) => {
                        stream.error = true;
                        break;
                    }
                }
            } else if stream.raw().is_none() {
                stream.eof = true;
                break;
            } else {
                let byte = stream.read[stream.at - 1];
                // SAFETY: `got < want`.
                unsafe { into.add(got).write(byte) };
                got += 1;
            }
        }
    } else {
        while got < want {
            if stream.pushed.is_none() && stream.at < stream.read.len() {
                let chunk = &stream.read[stream.at..];
                let limit = chunk.len().min(want - got);
                let plain = chunk[..limit].iter().position(|&b| b == b'\r').unwrap_or(limit);
                if plain > 0 {
                    // SAFETY: valid bounds.
                    unsafe { std::ptr::copy_nonoverlapping(chunk.as_ptr(), into.add(got), plain) };
                    stream.at += plain;
                    got += plain;
                    continue;
                }
            }
            let Some(byte) = stream.next() else { break };
            // SAFETY: `got < want`.
            unsafe { into.add(got).write(byte) };
            got += 1;
        }
    }
    got / size
}

/// # Safety
/// `data` holds `size * count` bytes.
pub unsafe extern "win64" fn fwrite(data: *const u8, size: usize, count: usize, file: *mut File) -> usize {
    let Some(s) = stream_of(file) else {
        set_errno(EBADF);
        return 0;
    };
    if size == 0 || count == 0 {
        return 0;
    }
    let Some(len) = size.checked_mul(count) else {
        set_errno(EINVAL);
        return 0;
    };
    let mut inner = s.inner.lock().unwrap();
    // SAFETY: caller's promise.
    if inner.put(unsafe { std::slice::from_raw_parts(data, len) }) {
        count
    } else {
        0
    }
}

/// # Safety
/// `file` is a valid stream.
pub unsafe extern "win64" fn fputc(character: i32, file: *mut File) -> i32 {
    match write_to(file, &[character as u8]) {
        Some(true) => character & 0xff,
        Some(false) => EOF,
        None => {
            set_errno(EBADF);
            EOF
        }
    }
}

pub extern "win64" fn putchar(character: i32) -> i32 {
    // SAFETY: stdout is element 1.
    unsafe { fputc(character, crate::msvcrt::iob_func().add(1)) }
}

/// # Safety
/// `text` is zero-ended.
pub unsafe extern "win64" fn fputs(text: *const u8, file: *mut File) -> i32 {
    // SAFETY: caller's promise.
    match write_to(file, unsafe { std::ffi::CStr::from_ptr(text.cast()) }.to_bytes()) {
        Some(true) => 0,
        Some(false) => EOF,
        None => {
            set_errno(EBADF);
            EOF
        }
    }
}

/// # Safety
/// `text` is zero-ended.
pub unsafe extern "win64" fn puts(text: *const u8) -> i32 {
    // SAFETY: stdout is element 1; caller's promise.
    unsafe {
        let out = crate::msvcrt::iob_func().add(1);
        let bytes = std::ffi::CStr::from_ptr(text.cast()).to_bytes();
        let Some(s) = stream_of(out) else { return EOF };
        let mut inner = s.inner.lock().unwrap();
        if inner.put(bytes) && inner.put(b"\n") {
            0
        } else {
            EOF
        }
    }
}

pub extern "win64" fn feof(file: *mut File) -> i32 {
    stream_of(file).map_or(0, |s| i32::from(s.inner.lock().unwrap().eof))
}

pub extern "win64" fn ferror(file: *mut File) -> i32 {
    stream_of(file).map_or(0, |s| i32::from(s.inner.lock().unwrap().error))
}

pub extern "win64" fn clearerr(file: *mut File) {
    if let Some(s) = stream_of(file) {
        let mut inner = s.inner.lock().unwrap();
        inner.error = false;
        inner.eof = false;
    }
}

const SEEK_SET: i32 = 0;
const SEEK_CUR: i32 = 1;
const SEEK_END: i32 = 2;

pub extern "win64" fn ftelli64(file: *mut File) -> i64 {
    let Some(s) = stream_of(file) else {
        set_errno(EBADF);
        return -1;
    };
    let mut inner = s.inner.lock().unwrap();
    match inner.position() {
        Some(at) => at as i64,
        None => {
            set_errno(EINVAL);
            -1
        }
    }
}

pub extern "win64" fn ftell(file: *mut File) -> i32 {
    ftelli64(file) as i32
}

pub extern "win64" fn fseeki64(file: *mut File, offset: i64, origin: i32) -> i32 {
    let Some(s) = stream_of(file) else {
        set_errno(EBADF);
        return -1;
    };
    let mut inner = s.inner.lock().unwrap();
    inner.flush();
    let to = match origin {
        SEEK_SET => match u64::try_from(offset) {
            Ok(at) => SeekFrom::Start(at),
            Err(_) => {
                set_errno(EINVAL);
                return -1;
            }
        },
        SEEK_CUR => {
            inner.drop_read_ahead();
            SeekFrom::Current(offset)
        }
        SEEK_END => SeekFrom::End(offset),
        _ => {
            set_errno(EINVAL);
            return -1;
        }
    };
    if origin != SEEK_CUR {
        inner.read.clear();
        inner.at = 0;
        inner.pushed = None;
    }
    inner.end = false;
    inner.eof = false;
    match k32::seek_handle(inner.handle, to) {
        Ok(_) => 0,
        Err(_) => {
            set_errno(EINVAL);
            -1
        }
    }
}

pub extern "win64" fn fseek(file: *mut File, offset: i32, origin: i32) -> i32 {
    fseeki64(file, i64::from(offset), origin)
}

pub extern "win64" fn rewind(file: *mut File) {
    fseek(file, 0, SEEK_SET);
    clearerr(file);
}

/// # Safety
/// `name` is zero-ended.
pub unsafe extern "win64" fn remove(name: *const u8) -> i32 {
    // SAFETY: caller's promise.
    let path = String::from_utf8_lossy(unsafe { std::ffi::CStr::from_ptr(name.cast()) }.to_bytes()).into_owned();
    let w = k32::world_lock();
    let removed = match w.view.find(&w.cwd, &path) {
        Ok(node) if node.dir => w.view.remove_dir(&w.cwd, &path),
        Ok(_) => w.view.delete_file(&w.cwd, &path),
        Err(code) => Err(code),
    };
    match removed {
        Ok(()) => 0,
        Err(code) => {
            set_errno(errno_of(code));
            -1
        }
    }
}

/// # Safety
/// `from` and `to` are zero-ended C strings.
pub unsafe extern "win64" fn rename(from: *const u8, to: *const u8) -> i32 {
    if from.is_null() || to.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    // SAFETY: caller's promise.
    let src = String::from_utf8_lossy(unsafe { std::ffi::CStr::from_ptr(from.cast()) }.to_bytes()).into_owned();
    // SAFETY: caller's promise.
    let dst = String::from_utf8_lossy(unsafe { std::ffi::CStr::from_ptr(to.cast()) }.to_bytes()).into_owned();
    let w = k32::world_lock();
    match w.view.move_file(&w.cwd, &src, &dst, true) {
        Ok(()) => 0,
        Err(code) => {
            set_errno(errno_of(code));
            -1
        }
    }
}

/// # Safety
/// `path` is zero-ended C string.
pub unsafe extern "win64" fn access(path: *const u8, mode: i32) -> i32 {
    if path.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    // SAFETY: caller's promise.
    let p = String::from_utf8_lossy(unsafe { std::ffi::CStr::from_ptr(path.cast()) }.to_bytes()).into_owned();
    let w = k32::world_lock();
    let Ok(attrs) = w.view.attributes(&w.cwd, &p) else {
        set_errno(ENOENT);
        return -1;
    };
    if (mode & 2) != 0 && (attrs & 1) != 0 {
        set_errno(EACCES);
        return -1;
    }
    0
}

/// # Safety
/// `buf` holds `size` bytes (or null to allocate).
pub unsafe extern "win64" fn getcwd(buf: *mut u8, size: i32) -> *mut u8 {
    let path = {
        let w = k32::world_lock();
        w.view.windows_path(&w.cwd)
    };
    let bytes = path.as_bytes();
    let dst = if buf.is_null() {
        let len = (size.max(0) as usize).max(bytes.len() + 1);
        let p = crate::process::allocate(len, false);
        if p.is_null() {
            return std::ptr::null_mut();
        }
        p
    } else {
        if bytes.len() + 1 > size.max(0) as usize {
            set_errno(34);
            return std::ptr::null_mut();
        }
        buf
    };
    // SAFETY: `dst` has room.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
        dst.add(bytes.len()).write(0);
    }
    dst
}

/// # Safety
/// `path` is zero-ended C string.
pub unsafe extern "win64" fn chdir(path: *const u8) -> i32 {
    // SAFETY: caller's promise.
    if unsafe { k32::set_current_directory_a(path) } != 0 {
        0
    } else {
        set_errno(ENOENT);
        -1
    }
}

/// # Safety
/// `path` is zero-ended C string.
pub unsafe extern "win64" fn mkdir(path: *const u8) -> i32 {
    // SAFETY: caller's promise.
    if unsafe { k32::create_directory_a(path, std::ptr::null_mut()) } != 0 {
        0
    } else {
        set_errno(EACCES);
        -1
    }
}

/// # Safety
/// `path` is zero-ended C string.
pub unsafe extern "win64" fn rmdir(path: *const u8) -> i32 {
    // SAFETY: caller's promise.
    if unsafe { k32::remove_directory_a(path) } != 0 {
        0
    } else {
        set_errno(EACCES);
        -1
    }
}

/// # Safety
/// `path` is zero-ended C string.
pub unsafe extern "win64" fn unlink(path: *const u8) -> i32 {
    // SAFETY: caller's promise.
    unsafe { remove(path) }
}

/// # Safety
/// `path` is zero-ended C string; `buf` points at `_stat64` (48 bytes).
pub unsafe extern "win64" fn stat64(path: *const u8, buf: *mut u8) -> i32 {
    if path.is_null() || buf.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    // SAFETY: caller's promise.
    let p = String::from_utf8_lossy(unsafe { std::ffi::CStr::from_ptr(path.cast()) }.to_bytes()).into_owned();
    let w = k32::world_lock();
    let Ok(node) = w.view.find(&w.cwd, &p) else {
        set_errno(ENOENT);
        return -1;
    };
    let mut rec = [0u8; 56];
    let mode: u16 = if node.dir { 0o040755 } else { 0o100644 };
    rec[6..8].copy_from_slice(&mode.to_le_bytes());
    rec[8..10].copy_from_slice(&1i16.to_le_bytes());
    rec[24..32].copy_from_slice(&(node.size as i64).to_le_bytes());
    // SAFETY: caller's promise.
    unsafe { std::ptr::copy_nonoverlapping(rec.as_ptr(), buf, 56) };
    0
}

/// UCRT `_get_stream_buffer_pointers(FILE*, char*** base, char*** ptr, int** count)`.
/// # Safety
/// `file` is valid `FILE*`; output pointers are valid when non-null.
pub unsafe extern "win64" fn get_stream_buffer_pointers(
    file: *mut File,
    base_out: *mut *mut *mut u8,
    ptr_out: *mut *mut *mut u8,
    cnt_out: *mut *mut i32,
) -> i32 {
    if file.is_null() {
        set_errno(EINVAL);
        return EINVAL;
    }
    // SAFETY: `file` points to `File` at offset 0 of a pinned `Stream` or `IOB`.
    unsafe {
        if !base_out.is_null() {
            base_out.write_unaligned(&raw mut (*file).base);
        }
        if !ptr_out.is_null() {
            ptr_out.write_unaligned(&raw mut (*file).ptr);
        }
        if !cnt_out.is_null() {
            cnt_out.write_unaligned(&raw mut (*file).count);
        }
    }
    0
}

pub extern "win64" fn lock_file(_file: *mut File) {}
pub extern "win64" fn unlock_file(_file: *mut File) {}

/// # Safety
/// `name` and `mode` are zero-ended UTF-16 strings.
pub unsafe extern "win64" fn wfopen(name: *const u16, mode: *const u16) -> *mut File {
    let (Some(n), Some(m)) = (
        unsafe { k32::utf16_to_string(name) },
        unsafe { k32::utf16_to_string(mode) },
    ) else {
        set_errno(EINVAL);
        return std::ptr::null_mut();
    };
    let mut n_b = n.into_bytes();
    n_b.push(0);
    let mut m_b = m.into_bytes();
    m_b.push(0);
    unsafe { fopen(n_b.as_ptr(), m_b.as_ptr()) }
}

/// # Safety
/// `pfile` is writable; `name` and `mode` are zero-ended C strings.
pub unsafe extern "win64" fn fopen_s(pfile: *mut *mut File, name: *const u8, mode: *const u8) -> i32 {
    if pfile.is_null() {
        set_errno(EINVAL);
        return EINVAL;
    }
    let f = unsafe { fopen(name, mode) };
    unsafe { pfile.write_unaligned(f) };
    if f.is_null() { EINVAL } else { 0 }
}

/// # Safety
/// `pos` is writable `fpos_t` (`i64`).
pub unsafe extern "win64" fn fgetpos(file: *mut File, pos: *mut i64) -> i32 {
    if pos.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    let p = ftelli64(file);
    if p < 0 {
        return -1;
    }
    unsafe { pos.write_unaligned(p) };
    0
}

/// # Safety
/// `pos` points to `i64`.
pub unsafe extern "win64" fn fsetpos(file: *mut File, pos: *const i64) -> i32 {
    if pos.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    let p = unsafe { pos.read_unaligned() };
    fseeki64(file, p, SEEK_SET)
}

fn handle_for_fd(fd: i32) -> Option<isize> {
    match fd {
        0 => Some(STDIN),
        1 => Some(STDOUT),
        2 => Some(STDERR),
        f if f > 2 => Some((f as isize) * 4),
        _ => None,
    }
}

pub extern "win64" fn get_osfhandle(fd: i32) -> isize {
    handle_for_fd(fd).unwrap_or(-1)
}

pub unsafe extern "win64" fn posix_write(fd: i32, buf: *const u8, count: u32) -> i32 {
    let Some(h) = handle_for_fd(fd) else {
        set_errno(EBADF);
        return -1;
    };
    if buf.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    let slice = unsafe { std::slice::from_raw_parts(buf, count as usize) };
    match k32::write_handle(h, slice) {
        Ok(n) => n as i32,
        Err(c) => {
            set_errno(errno_of(c));
            -1
        }
    }
}

pub unsafe extern "win64" fn posix_read(fd: i32, buf: *mut u8, count: u32) -> i32 {
    let Some(h) = handle_for_fd(fd) else {
        set_errno(EBADF);
        return -1;
    };
    if buf.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    let slice = unsafe { std::slice::from_raw_parts_mut(buf, count as usize) };
    match k32::read_handle(h, slice) {
        Ok(n) => n as i32,
        Err(c) => {
            set_errno(errno_of(c));
            -1
        }
    }
}

pub extern "win64" fn posix_close(fd: i32) -> i32 {
    if (0..=2).contains(&fd) {
        return 0;
    }
    let Some(h) = handle_for_fd(fd) else {
        set_errno(EBADF);
        return -1;
    };
    k32::close(h);
    0
}

pub extern "win64" fn lseeki64(fd: i32, offset: i64, origin: i32) -> i64 {
    let Some(h) = handle_for_fd(fd) else {
        set_errno(EBADF);
        return -1;
    };
    let to = match origin {
        SEEK_SET => match u64::try_from(offset) {
            Ok(a) => SeekFrom::Start(a),
            Err(_) => return -1,
        },
        SEEK_CUR => SeekFrom::Current(offset),
        SEEK_END => SeekFrom::End(offset),
        _ => {
            set_errno(EINVAL);
            return -1;
        }
    };
    match k32::seek_handle(h, to) {
        Ok(p) => p as i64,
        Err(c) => {
            set_errno(errno_of(c));
            -1
        }
    }
}

pub extern "win64" fn telli64(fd: i32) -> i64 {
    lseeki64(fd, 0, SEEK_CUR)
}

pub extern "win64" fn filelengthi64(fd: i32) -> i64 {
    let Some(h) = handle_for_fd(fd) else {
        set_errno(EBADF);
        return -1;
    };
    let Ok(cur) = k32::seek_handle(h, SeekFrom::Current(0)) else {
        set_errno(EBADF);
        return -1;
    };
    let Ok(end) = k32::seek_handle(h, SeekFrom::End(0)) else {
        return -1;
    };
    let _ = k32::seek_handle(h, SeekFrom::Start(cur));
    end as i64
}

pub unsafe extern "win64" fn fstat64(fd: i32, buf: *mut u8) -> i32 {
    if buf.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    let len = filelengthi64(fd);
    if len < 0 {
        return -1;
    }
    let mut rec = [0u8; 56];
    let mode: u16 = if (0..=2).contains(&fd) { 0o020000 } else { 0o100644 };
    rec[6..8].copy_from_slice(&mode.to_le_bytes());
    rec[8..10].copy_from_slice(&1i16.to_le_bytes());
    rec[24..32].copy_from_slice(&len.to_le_bytes());
    unsafe { std::ptr::copy_nonoverlapping(rec.as_ptr(), buf, 56) };
    0
}

pub unsafe extern "win64" fn wstat64(path: *const u16, buf: *mut u8) -> i32 {
    let Some(p) = (unsafe { k32::utf16_to_string(path) }) else {
        set_errno(EINVAL);
        return -1;
    };
    let mut b = p.into_bytes();
    b.push(0);
    unsafe { stat64(b.as_ptr(), buf) }
}

pub unsafe extern "win64" fn wopen(path: *const u16, oflag: i32, _pmode: i32) -> i32 {
    let Some(p) = (unsafe { k32::utf16_to_string(path) }) else {
        set_errno(EINVAL);
        return -1;
    };
    let access = oflag & 0x3; // 0=RD, 1=WR, 2=RDWR
    let write = access == 1 || access == 2;
    let read = access == 0 || access == 2;
    let creat = oflag & 0x0100 != 0;
    let trunc = oflag & 0x0200 != 0;
    let excl = oflag & 0x0400 != 0;
    let append = oflag & 0x0008 != 0;
    let disposition = match (creat, excl, trunc) {
        (true, true, _) => corrode_view::CREATE_NEW,
        (true, false, true) => corrode_view::CREATE_ALWAYS,
        (true, false, false) => corrode_view::OPEN_ALWAYS,
        (false, _, true) => corrode_view::TRUNCATE_EXISTING,
        (false, _, false) => corrode_view::OPEN_EXISTING,
    };
    match k32::open_file(&p, write, read, disposition, append) {
        Ok(h) => (h / 4) as i32,
        Err(c) => {
            set_errno(errno_of(c));
            -1
        }
    }
}

pub unsafe extern "win64" fn fdopen(fd: i32, mode: *const u8) -> *mut File {
    let Some(h) = handle_for_fd(fd) else {
        set_errno(EBADF);
        return std::ptr::null_mut();
    };
    let m = if mode.is_null() {
        &b"r"[..]
    } else {
        unsafe { std::ffi::CStr::from_ptr(mode.cast()) }.to_bytes()
    };
    let (write, read, _, _, text) = parse_mode(m).unwrap_or((false, true, 0, false, false));
    let opened = Stream::new(stream(h as i32), h, read || !write, write, text, false);
    let ptr = (&raw const opened.file).cast_mut();
    stdio_table().lock().unwrap().open.insert(ptr as usize, opened);
    ptr
}

pub unsafe extern "win64" fn wchdir(path: *const u16) -> i32 {
    if unsafe { k32::set_current_directory_w(path) } != 0 {
        0
    } else {
        set_errno(ENOENT);
        -1
    }
}

pub unsafe extern "win64" fn wmkdir(path: *const u16) -> i32 {
    if unsafe { k32::create_directory_w(path, std::ptr::null_mut()) } != 0 {
        0
    } else {
        set_errno(EACCES);
        -1
    }
}

pub unsafe extern "win64" fn wchmod(_path: *const u16, _mode: i32) -> i32 {
    0
}

pub unsafe extern "win64" fn wutime64(_path: *const u16, _times: *const c_void) -> i32 {
    0
}

pub unsafe extern "win64" fn wgetcwd(buf: *mut u16, maxlen: i32) -> *mut u16 {
    let path = {
        let w = k32::world_lock();
        w.view.windows_path(&w.cwd)
    };
    let units: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let dst = if buf.is_null() {
        let cap = (maxlen.max(0) as usize).max(units.len());
        let p = crate::process::allocate(cap * 2, false) as *mut u16;
        if p.is_null() {
            return std::ptr::null_mut();
        }
        p
    } else {
        if units.len() > maxlen.max(0) as usize {
            set_errno(34);
            return std::ptr::null_mut();
        }
        buf
    };
    unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), dst, units.len()) };
    dst
}

pub unsafe extern "win64" fn wfullpath(abs: *mut u16, rel: *const u16, max_len: usize) -> *mut u16 {
    let Some(r) = (unsafe { k32::utf16_to_string(rel) }) else {
        set_errno(EINVAL);
        return std::ptr::null_mut();
    };
    let full = {
        let w = k32::world_lock();
        let node = w.view.find(&w.cwd, &r);
        match node {
            Ok(n) => w.view.windows_path(&n.real),
            Err(_) => {
                if r.contains(':') || r.starts_with('\\') || r.starts_with('/') {
                    r
                } else {
                    format!("{}\\{}", w.view.windows_path(&w.cwd), r)
                }
            }
        }
    };
    let units: Vec<u16> = full.encode_utf16().chain(std::iter::once(0)).collect();
    let dst = if abs.is_null() {
        let cap = max_len.max(units.len());
        let p = crate::process::allocate(cap * 2, false) as *mut u16;
        if p.is_null() {
            return std::ptr::null_mut();
        }
        p
    } else {
        if units.len() > max_len {
            set_errno(34);
            return std::ptr::null_mut();
        }
        abs
    };
    unsafe { std::ptr::copy_nonoverlapping(units.as_ptr(), dst, units.len()) };
    dst
}

pub unsafe extern "win64" fn wfindfirst(filespec: *const u16, fileinfo: *mut u8) -> isize {
    if filespec.is_null() || fileinfo.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    let mut win_data = [0u8; 592];
    let h = unsafe { k32::find_first_file_w(filespec, win_data.as_mut_ptr()) };
    if h == -1 {
        set_errno(ENOENT);
        return -1;
    }
    unsafe { copy_win_find_to_crt(&win_data, fileinfo) };
    h
}

pub unsafe extern "win64" fn wfindnext(handle: isize, fileinfo: *mut u8) -> i32 {
    if fileinfo.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    let mut win_data = [0u8; 592];
    if unsafe { k32::find_next_file_w(handle, win_data.as_mut_ptr()) } == 0 {
        set_errno(ENOENT);
        return -1;
    }
    unsafe { copy_win_find_to_crt(&win_data, fileinfo) };
    0
}

pub extern "win64" fn findclose(handle: isize) -> i32 {
    if k32::find_close(handle) != 0 { 0 } else { -1 }
}

unsafe fn copy_win_find_to_crt(win: &[u8; 592], crt: *mut u8) {
    // `_wfinddata32_t`: attrib(u32@0), time_create(4), time_access(8), time_write(12), size(u32@16), name([u16;260]@20)
    let attrib = u32::from_le_bytes(win[0..4].try_into().unwrap());
    let size_low = u32::from_le_bytes(win[32..36].try_into().unwrap());
    unsafe {
        std::ptr::write_bytes(crt, 0, 540);
        (crt as *mut u32).write_unaligned(attrib);
        (crt.add(16) as *mut u32).write_unaligned(size_low);
        std::ptr::copy_nonoverlapping(win.as_ptr().add(44), crt.add(20), 520);
    }
}

pub extern "win64" fn fgetwc(file: *mut File) -> u16 {
    let ch = fgetc(file);
    if ch == EOF { u16::MAX } else { ch as u8 as u16 }
}

pub extern "win64" fn putwc(ch: u16, file: *mut File) -> u16 {
    if unsafe { fputc(i32::from(ch & 0xff), file) } == EOF {
        u16::MAX
    } else {
        ch
    }
}

pub extern "win64" fn ungetwc(ch: u16, file: *mut File) -> u16 {
    if ch == u16::MAX {
        return u16::MAX;
    }
    if unsafe { ungetc(i32::from(ch & 0xff), file) } == EOF {
        u16::MAX
    } else {
        ch
    }
}

pub extern "win64" fn fileno(file: *mut File) -> i32 {
    match stream_of(file) {
        Some(s) => match s.inner.lock().unwrap().handle {
            STDIN => 0,
            STDOUT => 1,
            STDERR => 2,
            handle => (handle / 4) as i32,
        },
        None => {
            set_errno(EBADF);
            -1
        }
    }
}

pub extern "win64" fn isatty(fd: i32) -> i32 {
    i32::from((0..=2).contains(&fd) && crate::console::is_tty(fd))
}

pub extern "win64" fn setmode(_fd: i32, _mode: i32) -> i32 {
    0x4000
}
