//! Verdigris's msvcrt.dll and UCRT core: start-up, streams, printf/scanf
//! front ends, heap, strings, locale, signals, and `_beginthreadex`.
//! Thread-safe: per-thread `errno`, mutex-protected atexit/locks/signals.

use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use crate::format::{format, Args};
use crate::k32::{exit_process, get_command_line_w};
use crate::process::{allocate, release, resize, SyncObj};
use crate::text::split;

fn write_out(which: i32, bytes: &[u8]) {
    crate::console::write(which, bytes);
}

// ---------------------------------------------------------------- data

pub static mut MSVCRT_FMODE: i32 = 0;
pub static mut MSVCRT_COMMODE: i32 = 0;
pub static mut MSVCRT_INITENV: *mut *mut u8 = std::ptr::null_mut();
pub static mut MSVCRT_ACMDLN: *mut u8 = std::ptr::null_mut();

static ARGC_STORAGE: AtomicI32 = AtomicI32::new(0);
static ARGV_STORAGE: AtomicUsize = AtomicUsize::new(0);
static AT_EXIT: OnceLock<Mutex<Vec<usize>>> = OnceLock::new();
static SIGNALS: OnceLock<Mutex<[usize; 23]>> = OnceLock::new();

fn at_exit_list() -> &'static Mutex<Vec<usize>> {
    AT_EXIT.get_or_init(|| Mutex::new(Vec::new()))
}

fn signals_table() -> &'static Mutex<[usize; 23]> {
    SIGNALS.get_or_init(|| Mutex::new([0; 23]))
}

pub(crate) const EINVAL: i32 = 22;
const ENOMEM: i32 = 12;
pub(crate) const EBADF: i32 = 9;
pub(crate) const EOF: i32 = -1;

struct ThreadErrno(UnsafeCell<i32>);

thread_local! {
    static ERRNO: ThreadErrno = const { ThreadErrno(UnsafeCell::new(0)) };
}

pub extern "win64" fn errno() -> *mut i32 {
    ERRNO.with(|e| e.0.get())
}

pub(crate) fn set_errno(value: i32) {
    // SAFETY: `ERRNO` is thread-local to the calling thread.
    unsafe { *errno() = value };
}

/// A string kept for the life of the program, zero-ended.
pub(crate) fn leak(bytes: &[u8]) -> *mut u8 {
    let block = allocate(bytes.len() + 1, true);
    if !block.is_null() {
        // SAFETY: freshly allocated for `bytes.len() + 1`.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), block, bytes.len()) };
    }
    block
}

/// Called before the program's first instruction.
pub fn before_main() {
    let wide = get_command_line_w();
    let units = (0..).map(|i| {
        // SAFETY: zero-ended command line buffer.
        unsafe { wide.add(i).read() }
    });
    let mut line = String::new();
    for character in char::decode_utf16(units.take_while(|u| *u != 0)) {
        line.push(character.unwrap_or(char::REPLACEMENT_CHARACTER));
    }
    let arguments: Vec<*mut u8> = split(line.as_bytes()).iter().map(|a| leak(a)).collect();
    let argv = allocate((arguments.len() + 1) * 8, true) as *mut *mut u8;
    let strings: Vec<*mut u8> = crate::k32::env_snapshot()
        .into_iter()
        .map(|(name, value)| leak(format!("{name}={value}").as_bytes()))
        .collect();
    let environment = allocate((strings.len() + 1) * 8, true) as *mut *mut u8;
    if !environment.is_null() {
        for (i, s) in strings.iter().enumerate() {
            // SAFETY: allocated `(strings.len() + 1) * 8`.
            unsafe { environment.add(i).write(*s) };
        }
    }
    if !argv.is_null() {
        for (i, a) in arguments.iter().enumerate() {
            // SAFETY: allocated `(arguments.len() + 1) * 8`.
            unsafe { argv.add(i).write(*a) };
        }
    }
    ARGC_STORAGE.store(arguments.len() as i32, Ordering::Relaxed);
    ARGV_STORAGE.store(argv as usize, Ordering::Relaxed);
    // SAFETY: called once before Windows code starts.
    unsafe {
        MSVCRT_INITENV = environment;
        MSVCRT_ACMDLN = leak(line.as_bytes());
    }
}

/// # Safety
/// The three pointers are writable.
pub unsafe extern "win64" fn getmainargs(
    argc: *mut i32,
    argv: *mut *mut *mut u8,
    env: *mut *mut *mut u8,
    _wildcard: i32,
    _startup: *mut c_void,
) -> i32 {
    let list = ARGV_STORAGE.load(Ordering::Relaxed) as *mut *mut u8;
    if list.is_null() {
        return -1;
    }
    // SAFETY: caller's promise.
    unsafe {
        argc.write(ARGC_STORAGE.load(Ordering::Relaxed));
        argv.write(list);
        env.write(MSVCRT_INITENV);
    }
    0
}

pub extern "win64" fn p_argc() -> *const i32 {
    (&raw const ARGC_STORAGE).cast()
}

pub extern "win64" fn p_argv() -> *const *mut *mut u8 {
    (&raw const ARGV_STORAGE).cast()
}

pub extern "win64" fn configure_narrow_argv(_mode: i32) -> i32 {
    0
}

pub extern "win64" fn initialize_narrow_environment() -> i32 {
    0
}

pub extern "win64" fn get_initial_narrow_environment() -> *mut *mut u8 {
    // SAFETY: initialized once before main.
    unsafe { MSVCRT_INITENV }
}

/// # Safety
/// `[begin, end)` contains function pointers or nulls.
pub unsafe extern "win64" fn initterm(begin: *const usize, end: *const usize) {
    let mut at = begin;
    while at < end {
        // SAFETY: caller's promise.
        let function = unsafe { at.read() };
        if function != 0 {
            // SAFETY: program initializer.
            let function: extern "win64" fn() = unsafe { std::mem::transmute(function) };
            function();
        }
        // SAFETY: advancing inside `[begin, end)`.
        at = unsafe { at.add(1) };
    }
}

/// # Safety
/// `[begin, end)` contains `extern "win64" fn() -> i32` pointers or nulls.
pub unsafe extern "win64" fn initterm_e(begin: *const usize, end: *const usize) -> i32 {
    let mut at = begin;
    while at < end {
        // SAFETY: caller's promise.
        let function = unsafe { at.read() };
        if function != 0 {
            // SAFETY: program initializer.
            let function: extern "win64" fn() -> i32 = unsafe { std::mem::transmute(function) };
            let r = function();
            if r != 0 {
                return r;
            }
        }
        // SAFETY: advancing inside `[begin, end)`.
        at = unsafe { at.add(1) };
    }
    0
}

pub extern "win64" fn onexit(function: usize) -> usize {
    if function != 0 {
        at_exit_list().lock().unwrap().push(function);
    }
    function
}

pub extern "win64" fn atexit(function: usize) -> i32 {
    if onexit(function) == 0 { -1 } else { 0 }
}

/// # Safety
/// `table` points at a writable `_onexit_table_t` (24 bytes).
pub unsafe extern "win64" fn initialize_onexit_table(table: *mut usize) -> i32 {
    if table.is_null() {
        return -1;
    }
    // SAFETY: caller's promise.
    unsafe {
        table.write(0);
        table.add(1).write(0);
        table.add(2).write(0);
    }
    0
}

pub extern "win64" fn register_onexit_function(_table: *mut usize, function: usize) -> i32 {
    atexit(function)
}

pub extern "win64" fn execute_onexit_table(_table: *mut usize) -> i32 {
    run_at_exit();
    0
}

pub extern "win64" fn crt_atexit(function: usize) -> i32 {
    atexit(function)
}

fn run_at_exit() {
    loop {
        let next = at_exit_list().lock().unwrap().pop();
        let Some(function) = next else { break };
        // SAFETY: registered exit handler.
        let function: extern "win64" fn() = unsafe { std::mem::transmute(function) };
        function();
    }
}

pub extern "win64" fn exit(code: i32) -> ! {
    run_at_exit();
    exit_process(code as u32)
}

pub extern "win64" fn exit_now(code: i32) -> ! {
    exit_process(code as u32)
}

pub extern "win64" fn cexit() {
    run_at_exit();
}

pub extern "win64" fn amsg_exit(number: i32) -> ! {
    let mut line = String::new();
    let _ = std::fmt::write(&mut line, format_args!("runtime error R60{number:02}\n"));
    write_out(2, line.as_bytes());
    exit_process(255)
}

pub extern "win64" fn abort() -> ! {
    write_out(2, b"abnormal program termination\n");
    exit_process(3)
}

pub extern "win64" fn seh_filter_exe(_code: u32, _info: usize) -> i32 {
    0 // EXCEPTION_CONTINUE_SEARCH
}

pub extern "win64" fn set_new_mode(_mode: i32) -> i32 {
    0
}

type CrtReentrantLock = Arc<(Mutex<(u32, u32)>, Condvar)>;

// Reentrant CRT locks for `_lock` / `_unlock`.
static CRT_LOCKS: OnceLock<Mutex<HashMapLock>> = OnceLock::new();
struct HashMapLock(std::collections::HashMap<i32, CrtReentrantLock>);

fn crt_lock_entry(which: i32) -> CrtReentrantLock {
    let map = CRT_LOCKS.get_or_init(|| Mutex::new(HashMapLock(std::collections::HashMap::new())));
    let mut guard = map.lock().unwrap();
    guard
        .0
        .entry(which)
        .or_insert_with(|| Arc::new((Mutex::new((0, 0)), Condvar::new())))
        .clone()
}

pub extern "win64" fn lock(which: i32) {
    let me = crate::process::current_thread_id();
    let entry = crt_lock_entry(which);
    let mut s = entry.0.lock().unwrap();
    while s.0 != 0 && s.0 != me {
        s = entry.1.wait(s).unwrap();
    }
    s.0 = me;
    s.1 += 1;
}

pub extern "win64" fn unlock(which: i32) {
    let me = crate::process::current_thread_id();
    let entry = crt_lock_entry(which);
    let mut s = entry.0.lock().unwrap();
    if s.0 == me && s.1 > 0 {
        s.1 -= 1;
        if s.1 == 0 {
            s.0 = 0;
            entry.1.notify_one();
        }
    }
}

pub extern "win64" fn set_app_type(_kind: i32) {}

pub extern "win64" fn setusermatherr(_handler: usize) {}

pub extern "win64" fn c_specific_handler(_record: usize, _frame: usize, _context: usize, _dispatch: usize) -> i32 {
    1 // ExceptionContinueSearch
}

pub extern "win64" fn signal(number: i32, handler: usize) -> usize {
    const SIG_ERR: usize = usize::MAX;
    match number {
        2 | 4 | 8 | 11 | 15 | 21 | 22 => {
            let mut table = signals_table().lock().unwrap();
            std::mem::replace(&mut table[number as usize], handler)
        }
        _ => {
            set_errno(EINVAL);
            SIG_ERR
        }
    }
}

/// `_beginthreadex` / `_endthreadex`
/// # Safety
/// `start` is `unsigned (__stdcall *)(void*)`; `thread_id` is null or writable.
pub unsafe extern "win64" fn beginthreadex(
    _security: usize,
    stack_size: u32,
    start: usize,
    arglist: usize,
    initflag: u32,
    thread_id: *mut u32,
) -> usize {
    if start == 0 {
        set_errno(EINVAL);
        return 0;
    }
    let suspended = initflag & 0x4 != 0;
    let obj = Arc::new(SyncObj::Thread {
        tid: Mutex::new(0),
        exit_code: Mutex::new(None),
        resumed: (Mutex::new(!suspended), Condvar::new()),
        done: Condvar::new(),
    });
    let Some(tid) = crate::loader::spawn_windows_thread(start, arglist, stack_size as usize, suspended, obj.clone()) else {
        set_errno(ENOMEM);
        return 0;
    };
    if !thread_id.is_null() {
        // SAFETY: caller's promise.
        unsafe { thread_id.write_unaligned(tid) };
    }
    crate::k32::new_object(crate::k32::Object::Sync(obj)) as usize
}

pub extern "win64" fn endthreadex(code: u32) -> ! {
    crate::process::exit_thread(code)
}

// ---------------------------------------------------------------- locale

pub extern "win64" fn lc_codepage() -> u32 {
    crate::process::CP_UTF8
}

pub extern "win64" fn mb_cur_max() -> i32 {
    4
}

pub extern "win64" fn setlocale(_category: i32, locale: *const u8) -> *const u8 {
    static C_LOC: &[u8] = b"C\0";
    if locale.is_null() {
        return C_LOC.as_ptr();
    }
    // SAFETY: null-checked above.
    let s = unsafe { std::ffi::CStr::from_ptr(locale.cast()) }.to_bytes();
    if s.is_empty() || s == b"C" || s == b"POSIX" || s == b"en_US.UTF-8" {
        C_LOC.as_ptr()
    } else {
        std::ptr::null()
    }
}

#[repr(C)]
pub struct Lconv {
    strings: [*const u8; 10],
    numbers: [u8; 8],
    wide: [*const u16; 6],
}

// SAFETY: immutable static.
unsafe impl Sync for Lconv {}

static POINT: &[u8] = b".\0";
static EMPTY: &[u8] = b"\0";
static WIDE_POINT: [u16; 2] = [b'.' as u16, 0];
static WIDE_EMPTY: [u16; 1] = [0];

static C_LOCALE: Lconv = Lconv {
    strings: [
        POINT.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
    ],
    numbers: [127; 8],
    wide: [
        WIDE_POINT.as_ptr(),
        WIDE_EMPTY.as_ptr(),
        WIDE_EMPTY.as_ptr(),
        WIDE_EMPTY.as_ptr(),
        WIDE_EMPTY.as_ptr(),
        WIDE_EMPTY.as_ptr(),
    ],
};

pub extern "win64" fn localeconv() -> *const Lconv {
    &C_LOCALE
}

pub extern "win64" fn strerror(number: i32) -> *const u8 {
    let text: &'static [u8] = match number {
        0 => b"No error\0",
        1 => b"Operation not permitted\0",
        2 => b"No such file or directory\0",
        3 => b"No such process\0",
        4 => b"Interrupted function call\0",
        5 => b"Input/output error\0",
        7 => b"Arg list too long\0",
        8 => b"Exec format error\0",
        9 => b"Bad file descriptor\0",
        12 => b"Not enough space\0",
        13 => b"Permission denied\0",
        17 => b"File exists\0",
        20 => b"Not a directory\0",
        21 => b"Is a directory\0",
        22 => b"Invalid argument\0",
        24 => b"Too many open files\0",
        28 => b"No space left on device\0",
        32 => b"Broken pipe\0",
        33 => b"Domain error\0",
        34 => b"Result too large\0",
        _ => b"Unknown error\0",
    };
    text.as_ptr()
}

// ---------------------------------------------------------------- streams

#[repr(C)]
pub struct File {
    pub(crate) ptr: *mut u8,
    pub(crate) count: i32,
    pub(crate) base: *mut u8,
    pub(crate) flag: i32,
    pub(crate) file: i32,
    charbuf: i32,
    bufsiz: i32,
    tmpfname: *mut u8,
}

pub(crate) const fn stream(file: i32) -> File {
    File {
        ptr: std::ptr::null_mut(),
        count: 0,
        base: std::ptr::null_mut(),
        flag: 0,
        file,
        charbuf: 0,
        bufsiz: 0,
        tmpfname: std::ptr::null_mut(),
    }
}

struct StaticIob(UnsafeCell<[File; 3]>);
// SAFETY: `IOB` elements live in writable static storage because Windows CRT/MinGW
// callers occasionally read/write `FILE._flag` directly on `__iob_func()` entries
// while actual stream I/O goes through `stdio`'s mutexes.
unsafe impl Sync for StaticIob {}
static IOB: StaticIob = StaticIob(UnsafeCell::new([stream(0), stream(1), stream(2)]));

pub extern "win64" fn iob_func() -> *mut File {
    IOB.0.get().cast()
}

pub extern "win64" fn acrt_iob_func(index: u32) -> *mut File {
    if index < 3 {
        // SAFETY: `IOB.0` has 3 elements.
        unsafe { iob_func().add(index as usize) }
    } else {
        std::ptr::null_mut()
    }
}

pub(crate) fn is_standard(file: *const File) -> bool {
    standard_index(file).is_some()
}

pub(crate) fn standard_index(file: *const File) -> Option<usize> {
    let first = IOB.0.get() as *const File;
    // SAFETY: pointer identity check within the 3-element array.
    (0..3).find(|i| std::ptr::eq(unsafe { first.add(*i) }, file))
}

/// # Safety
/// As `format`.
pub unsafe extern "win64" fn vfprintf(file: *mut File, text: *const u8, args: *const u64) -> i32 {
    let mut line = Vec::new();
    // SAFETY: caller's promise.
    let count = unsafe { format(text, &mut Args(args), &mut |byte| line.push(byte)) };
    match crate::stdio::write_to(file, &line) {
        Some(true) => count as i32,
        Some(false) => -1,
        None => {
            set_errno(EBADF);
            -1
        }
    }
}

/// # Safety
/// As `format`.
pub unsafe extern "win64" fn vprintf(text: *const u8, args: *const u64) -> i32 {
    // SAFETY: forwarded.
    unsafe { vfprintf(iob_func().add(1), text, args) }
}

/// Microsoft `_vsnprintf`: returns `-1` if output exceeds `room`.
///
/// # Safety
/// As `format`; `buffer` holds `room` bytes.
pub unsafe extern "win64" fn vsnprintf(buffer: *mut u8, room: usize, text: *const u8, args: *const u64) -> i32 {
    let mut written = 0usize;
    // SAFETY: caller's promise.
    let count = unsafe {
        format(text, &mut Args(args), &mut |byte| {
            if written < room {
                buffer.add(written).write(byte);
                written += 1;
            }
        })
    };
    if count < room {
        // SAFETY: inside buffer.
        unsafe { buffer.add(count).write(0) };
        count as i32
    } else if count == room {
        count as i32
    } else {
        -1
    }
}

/// C99 `vsnprintf`: always NUL-terminates when `room > 0` and returns total count.
///
/// # Safety
/// As `format`; `buffer` holds `room` bytes if `room > 0`.
pub unsafe extern "win64" fn c99_vsnprintf(buffer: *mut u8, room: usize, text: *const u8, args: *const u64) -> i32 {
    let mut written = 0usize;
    // SAFETY: caller's promise.
    let count = unsafe {
        format(text, &mut Args(args), &mut |byte| {
            if room > 0 && written + 1 < room {
                buffer.add(written).write(byte);
                written += 1;
            }
        })
    };
    if room > 0 && !buffer.is_null() {
        // SAFETY: `written < room`.
        unsafe { buffer.add(written).write(0) };
    }
    count as i32
}

/// # Safety
/// `buffer` is big enough.
pub unsafe extern "win64" fn vsprintf(buffer: *mut u8, text: *const u8, args: *const u64) -> i32 {
    // SAFETY: forwarded.
    unsafe { vsnprintf(buffer, usize::MAX, text, args) }
}

/// # Safety
/// UCRT `__stdio_common_vfprintf`.
pub unsafe extern "win64" fn stdio_common_vfprintf(
    _options: u64,
    file: *mut File,
    fmt: *const u8,
    _locale: usize,
    args: *const u64,
) -> i32 {
    // SAFETY: forwarded.
    unsafe { vfprintf(file, fmt, args) }
}

/// # Safety
/// UCRT `__stdio_common_vsprintf`.
pub unsafe extern "win64" fn stdio_common_vsprintf(
    options: u64,
    buf: *mut u8,
    room: usize,
    fmt: *const u8,
    _locale: usize,
    args: *const u64,
) -> i32 {
    if buf.is_null() && room == 0 {
        // SAFETY: size query.
        return unsafe { crate::libc::vscprintf(fmt, args) };
    }
    if options & 1 != 0 {
        // _CRT_INTERNAL_PRINTF_LEGACY_VSPRINTF_NULL_TERMINATION -> C99-style or legacy
        // SAFETY: forwarded.
        unsafe { c99_vsnprintf(buf, room, fmt, args) }
    } else {
        // SAFETY: forwarded.
        unsafe { vsnprintf(buf, room, fmt, args) }
    }
}

/// # Safety
/// `buffer` holds `room` UTF-16 units; `text` is a narrow or wide format.
pub unsafe extern "win64" fn vsnwprintf(buffer: *mut u16, room: usize, text: *const u16, args: *const u64) -> i32 {
    let Some(fmt) = (unsafe { crate::k32::utf16_to_string(text) }) else {
        return -1;
    };
    let mut fmt_c = fmt.into_bytes();
    fmt_c.push(0);
    let mut out = Vec::new();
    // SAFETY: `fmt_c` is zero-ended UTF-8.
    let _ = unsafe { format(fmt_c.as_ptr(), &mut Args(args), &mut |b| out.push(b)) };
    let text_out = String::from_utf8_lossy(&out);
    let units: Vec<u16> = text_out.encode_utf16().collect();
    if room > 0 && !buffer.is_null() {
        let copy = units.len().min(room - 1);
        // SAFETY: caller's promise.
        unsafe {
            std::ptr::copy_nonoverlapping(units.as_ptr(), buffer, copy);
            buffer.add(copy).write(0);
        }
    }
    if units.len() < room {
        units.len() as i32
    } else {
        -1
    }
}

// ---------------------------------------------------------------- scanf / sscanf

/// Minimal C `vsscanf` supporting `%d`, `%i`, `%u`, `%x`, `%o`, `%ld`, `%lld`,
/// `%lu`, `%llu`, `%f`, `%lf`, `%s`, `%c`, `%n`, `%%`, width specifiers, and `*` suppression.
///
/// # Safety
/// `input` and `fmt` are zero-ended C strings; `args` holds pointers matching `fmt`.
pub unsafe extern "win64" fn vsscanf(input: *const u8, fmt: *const u8, args: *const u64) -> i32 {
    if input.is_null() || fmt.is_null() {
        return EOF;
    }
    // SAFETY: caller's promise.
    let inp = unsafe { std::ffi::CStr::from_ptr(input.cast()) }.to_bytes();
    // SAFETY: caller's promise.
    let f = unsafe { std::ffi::CStr::from_ptr(fmt.cast()) }.to_bytes();
    let mut ii = 0usize;
    let mut fi = 0usize;
    let mut ai = 0usize;
    let mut assigned = 0i32;

    let mut next_arg = || -> usize {
        // SAFETY: caller passed matching variadic pointers.
        let val = unsafe { args.add(ai).read_unaligned() } as usize;
        ai += 1;
        val
    };

    while fi < f.len() {
        if f[fi].is_ascii_whitespace() {
            while fi < f.len() && f[fi].is_ascii_whitespace() {
                fi += 1;
            }
            while ii < inp.len() && inp[ii].is_ascii_whitespace() {
                ii += 1;
            }
            continue;
        }
        if f[fi] != b'%' {
            if ii >= inp.len() || inp[ii] != f[fi] {
                return if assigned == 0 && ii >= inp.len() { EOF } else { assigned };
            }
            ii += 1;
            fi += 1;
            continue;
        }
        fi += 1;
        if fi < f.len() && f[fi] == b'%' {
            if ii >= inp.len() || inp[ii] != b'%' {
                return assigned;
            }
            ii += 1;
            fi += 1;
            continue;
        }
        let suppress = if fi < f.len() && f[fi] == b'*' {
            fi += 1;
            true
        } else {
            false
        };
        let mut width: Option<usize> = None;
        while fi < f.len() && f[fi].is_ascii_digit() {
            width = Some(width.unwrap_or(0) * 10 + usize::from(f[fi] - b'0'));
            fi += 1;
        }
        let mut long_count = 0u8;
        while fi < f.len() && f[fi] == b'l' {
            long_count += 1;
            fi += 1;
        }
        if fi >= f.len() {
            break;
        }
        let spec = f[fi];
        fi += 1;

        if spec == b'n' {
            if !suppress {
                let ptr = next_arg() as *mut i32;
                if !ptr.is_null() {
                    // SAFETY: caller's promise.
                    unsafe { ptr.write_unaligned(ii as i32) };
                }
            }
            continue;
        }
        if spec == b'c' {
            let w = width.unwrap_or(1);
            if ii + w > inp.len() {
                return if assigned == 0 { EOF } else { assigned };
            }
            if !suppress {
                let ptr = next_arg() as *mut u8;
                if !ptr.is_null() {
                    // SAFETY: caller's promise.
                    unsafe { std::ptr::copy_nonoverlapping(inp.as_ptr().add(ii), ptr, w) };
                }
                assigned += 1;
            }
            ii += w;
            continue;
        }

        while ii < inp.len() && inp[ii].is_ascii_whitespace() {
            ii += 1;
        }
        if ii >= inp.len() {
            return if assigned == 0 { EOF } else { assigned };
        }
        let max_len = width.unwrap_or(usize::MAX);
        match spec {
            b's' => {
                let start = ii;
                let mut taken = 0;
                while ii < inp.len() && !inp[ii].is_ascii_whitespace() && taken < max_len {
                    ii += 1;
                    taken += 1;
                }
                if taken == 0 {
                    return assigned;
                }
                if !suppress {
                    let ptr = next_arg() as *mut u8;
                    if !ptr.is_null() {
                        // SAFETY: caller's promise.
                        unsafe {
                            std::ptr::copy_nonoverlapping(inp.as_ptr().add(start), ptr, taken);
                            ptr.add(taken).write(0);
                        }
                    }
                    assigned += 1;
                }
            }
            b'd' | b'i' | b'u' | b'x' | b'X' | b'o' => {
                let base = match spec {
                    b'd' | b'u' => 10,
                    b'x' | b'X' => 16,
                    b'o' => 8,
                    _ => 0,
                };
                let slice = &inp[ii..(ii.saturating_add(max_len)).min(inp.len())];
                let parsed = crate::text::number(slice, base);
                if parsed.len == 0 {
                    return assigned;
                }
                ii += parsed.len;
                if !suppress {
                    let ptr = next_arg();
                    if ptr != 0 {
                        let mag = parsed.magnitude.unwrap_or(u64::MAX);
                        let signed_val: i64 = if parsed.negative {
                            mag.wrapping_neg() as i64
                        } else {
                            mag as i64
                        };
                        // SAFETY: caller's promise.
                        unsafe {
                            if long_count >= 2 {
                                (ptr as *mut i64).write_unaligned(signed_val);
                            } else {
                                (ptr as *mut i32).write_unaligned(signed_val as i32);
                            }
                        }
                    }
                    assigned += 1;
                }
            }
            b'f' | b'F' | b'g' | b'G' | b'e' | b'E' => {
                let start = ii;
                let mut taken = 0;
                if ii < inp.len() && (inp[ii] == b'+' || inp[ii] == b'-') && taken < max_len {
                    ii += 1;
                    taken += 1;
                }
                let mut saw_digit = false;
                while ii < inp.len() && inp[ii].is_ascii_digit() && taken < max_len {
                    ii += 1;
                    taken += 1;
                    saw_digit = true;
                }
                if ii < inp.len() && inp[ii] == b'.' && taken < max_len {
                    ii += 1;
                    taken += 1;
                    while ii < inp.len() && inp[ii].is_ascii_digit() && taken < max_len {
                        ii += 1;
                        taken += 1;
                        saw_digit = true;
                    }
                }
                if !saw_digit {
                    return assigned;
                }
                if ii < inp.len() && (inp[ii] == b'e' || inp[ii] == b'E') && taken < max_len {
                    let save_ii = ii;
                    ii += 1;
                    taken += 1;
                    if ii < inp.len() && (inp[ii] == b'+' || inp[ii] == b'-') && taken < max_len {
                        ii += 1;
                        taken += 1;
                    }
                    let mut exp_digits = false;
                    while ii < inp.len() && inp[ii].is_ascii_digit() && taken < max_len {
                        ii += 1;
                        taken += 1;
                        exp_digits = true;
                    }
                    if !exp_digits {
                        ii = save_ii;
                    }
                }
                let Ok(val) = std::str::from_utf8(&inp[start..ii]).unwrap_or("").parse::<f64>() else {
                    return assigned;
                };
                if !suppress {
                    let ptr = next_arg();
                    if ptr != 0 {
                        // SAFETY: caller's promise.
                        unsafe {
                            if long_count >= 1 {
                                (ptr as *mut f64).write_unaligned(val);
                            } else {
                                (ptr as *mut f32).write_unaligned(val as f32);
                            }
                        }
                    }
                    assigned += 1;
                }
            }
            _ => return assigned,
        }
    }
    assigned
}

/// # Safety
/// `file` is a valid stream; `fmt` is zero-ended C string.
pub unsafe extern "win64" fn vfscanf(file: *mut File, fmt: *const u8, args: *const u64) -> i32 {
    let mut buf = Vec::new();
    let mut line = [0u8; 1024];
    // SAFETY: reading line from stream.
    let ptr = unsafe { crate::stdio::fgets(line.as_mut_ptr(), line.len() as i32, file) };
    if ptr.is_null() {
        return EOF;
    }
    // SAFETY: `fgets` zero-terminated `line`.
    let bytes = unsafe { std::ffi::CStr::from_ptr(line.as_ptr().cast()) }.to_bytes();
    buf.extend_from_slice(bytes);
    buf.push(0);
    // SAFETY: forwarded.
    unsafe { vsscanf(buf.as_ptr(), fmt, args) }
}

/// # Safety
/// `fmt` is zero-ended C string.
pub unsafe extern "win64" fn vscanf(fmt: *const u8, args: *const u64) -> i32 {
    // SAFETY: stdin is element 0.
    unsafe { vfscanf(iob_func(), fmt, args) }
}

/// # Safety
/// UCRT `__stdio_common_vsscanf`.
pub unsafe extern "win64" fn stdio_common_vsscanf(
    _options: u64,
    buf: *const u8,
    _len: usize,
    fmt: *const u8,
    _locale: usize,
    args: *const u64,
) -> i32 {
    // SAFETY: forwarded.
    unsafe { vsscanf(buf, fmt, args) }
}

// Variadic Win64 shims

#[unsafe(naked)]
pub unsafe extern "win64" fn printf() {
    core::arch::naked_asm!(
        "mov [rsp + 8], rcx",
        "mov [rsp + 16], rdx",
        "mov [rsp + 24], r8",
        "mov [rsp + 32], r9",
        "sub rsp, 40",
        "lea rdx, [rsp + 40 + 16]",
        "call {v}",
        "add rsp, 40",
        "ret",
        v = sym vprintf,
    )
}

#[unsafe(naked)]
pub unsafe extern "win64" fn fprintf() {
    core::arch::naked_asm!(
        "mov [rsp + 8], rcx",
        "mov [rsp + 16], rdx",
        "mov [rsp + 24], r8",
        "mov [rsp + 32], r9",
        "sub rsp, 40",
        "lea r8, [rsp + 40 + 24]",
        "call {v}",
        "add rsp, 40",
        "ret",
        v = sym vfprintf,
    )
}

#[unsafe(naked)]
pub unsafe extern "win64" fn sprintf() {
    core::arch::naked_asm!(
        "mov [rsp + 8], rcx",
        "mov [rsp + 16], rdx",
        "mov [rsp + 24], r8",
        "mov [rsp + 32], r9",
        "sub rsp, 40",
        "lea r8, [rsp + 40 + 24]",
        "call {v}",
        "add rsp, 40",
        "ret",
        v = sym vsprintf,
    )
}

#[unsafe(naked)]
pub unsafe extern "win64" fn snprintf() {
    core::arch::naked_asm!(
        "mov [rsp + 8], rcx",
        "mov [rsp + 16], rdx",
        "mov [rsp + 24], r8",
        "mov [rsp + 32], r9",
        "sub rsp, 40",
        "lea r9, [rsp + 40 + 32]",
        "call {v}",
        "add rsp, 40",
        "ret",
        v = sym vsnprintf,
    )
}

#[unsafe(naked)]
pub unsafe extern "win64" fn c99_snprintf() {
    core::arch::naked_asm!(
        "mov [rsp + 8], rcx",
        "mov [rsp + 16], rdx",
        "mov [rsp + 24], r8",
        "mov [rsp + 32], r9",
        "sub rsp, 40",
        "lea r9, [rsp + 40 + 32]",
        "call {v}",
        "add rsp, 40",
        "ret",
        v = sym c99_vsnprintf,
    )
}

#[unsafe(naked)]
pub unsafe extern "win64" fn snwprintf() {
    core::arch::naked_asm!(
        "mov [rsp + 8], rcx",
        "mov [rsp + 16], rdx",
        "mov [rsp + 24], r8",
        "mov [rsp + 32], r9",
        "sub rsp, 40",
        "lea r9, [rsp + 40 + 32]",
        "call {v}",
        "add rsp, 40",
        "ret",
        v = sym vsnwprintf,
    )
}

#[unsafe(naked)]
pub unsafe extern "win64" fn sscanf() {
    core::arch::naked_asm!(
        "mov [rsp + 8], rcx",
        "mov [rsp + 16], rdx",
        "mov [rsp + 24], r8",
        "mov [rsp + 32], r9",
        "sub rsp, 40",
        "lea r8, [rsp + 40 + 24]",
        "call {v}",
        "add rsp, 40",
        "ret",
        v = sym vsscanf,
    )
}

#[unsafe(naked)]
pub unsafe extern "win64" fn fscanf() {
    core::arch::naked_asm!(
        "mov [rsp + 8], rcx",
        "mov [rsp + 16], rdx",
        "mov [rsp + 24], r8",
        "mov [rsp + 32], r9",
        "sub rsp, 40",
        "lea r8, [rsp + 40 + 24]",
        "call {v}",
        "add rsp, 40",
        "ret",
        v = sym vfscanf,
    )
}

#[unsafe(naked)]
pub unsafe extern "win64" fn scanf() {
    core::arch::naked_asm!(
        "mov [rsp + 8], rcx",
        "mov [rsp + 16], rdx",
        "mov [rsp + 24], r8",
        "mov [rsp + 32], r9",
        "sub rsp, 40",
        "lea rdx, [rsp + 40 + 16]",
        "call {v}",
        "add rsp, 40",
        "ret",
        v = sym vscanf,
    )
}

// ---------------------------------------------------------------- memory

pub extern "win64" fn malloc(size: usize) -> *mut u8 {
    let block = allocate(size.max(1), false);
    if block.is_null() {
        set_errno(ENOMEM);
    }
    block
}

pub extern "win64" fn calloc(count: usize, size: usize) -> *mut u8 {
    let Some(len) = count.checked_mul(size) else {
        set_errno(ENOMEM);
        return std::ptr::null_mut();
    };
    let block = allocate(len.max(1), true);
    if block.is_null() {
        set_errno(ENOMEM);
    }
    block
}

/// # Safety
/// `block` is null or from this runtime's allocator.
pub unsafe extern "win64" fn realloc(block: *mut u8, size: usize) -> *mut u8 {
    if size == 0 && !block.is_null() {
        // SAFETY: caller's promise.
        unsafe { release(block) };
        return std::ptr::null_mut();
    }
    // SAFETY: caller's promise.
    let new = unsafe { resize(block, size.max(1), false) };
    if new.is_null() {
        set_errno(ENOMEM);
    }
    new
}

/// # Safety
/// `block` is null or from this runtime's allocator.
pub unsafe extern "win64" fn free(block: *mut u8) {
    // SAFETY: caller's promise.
    unsafe { release(block) };
}

// ---------------------------------------------------------------- setjmp / longjmp + UCRT/CRT helpers

core::arch::global_asm!(
    ".globl verdigris_win64_setjmp",
    ".type verdigris_win64_setjmp, @function",
    "verdigris_win64_setjmp:",
    "mov [rcx + 0x00], rdx",
    "mov [rcx + 0x08], rbx",
    "lea rax, [rsp + 8]",
    "mov [rcx + 0x10], rax",
    "mov [rcx + 0x18], rbp",
    "mov [rcx + 0x20], rsi",
    "mov [rcx + 0x28], rdi",
    "mov [rcx + 0x30], r12",
    "mov [rcx + 0x38], r13",
    "mov [rcx + 0x40], r14",
    "mov [rcx + 0x48], r15",
    "mov rax, [rsp]",
    "mov [rcx + 0x50], rax",
    "stmxcsr [rcx + 0x58]",
    "fnstcw [rcx + 0x5c]",
    "movdqu [rcx + 0x60], xmm6",
    "movdqu [rcx + 0x70], xmm7",
    "movdqu [rcx + 0x80], xmm8",
    "movdqu [rcx + 0x90], xmm9",
    "movdqu [rcx + 0xa0], xmm10",
    "movdqu [rcx + 0xb0], xmm11",
    "movdqu [rcx + 0xc0], xmm12",
    "movdqu [rcx + 0xd0], xmm13",
    "movdqu [rcx + 0xe0], xmm14",
    "movdqu [rcx + 0xf0], xmm15",
    "xor eax, eax",
    "ret",
    ".globl verdigris_win64_longjmp",
    ".type verdigris_win64_longjmp, @function",
    "verdigris_win64_longjmp:",
    "mov eax, edx",
    "test eax, eax",
    "jnz 1f",
    "mov eax, 1",
    "1:",
    "mov rbx, [rcx + 0x08]",
    "mov rbp, [rcx + 0x18]",
    "mov rsi, [rcx + 0x20]",
    "mov rdi, [rcx + 0x28]",
    "mov r12, [rcx + 0x30]",
    "mov r13, [rcx + 0x38]",
    "mov r14, [rcx + 0x40]",
    "mov r15, [rcx + 0x48]",
    "ldmxcsr [rcx + 0x58]",
    "fldcw [rcx + 0x5c]",
    "movdqu xmm6, [rcx + 0x60]",
    "movdqu xmm7, [rcx + 0x70]",
    "movdqu xmm8, [rcx + 0x80]",
    "movdqu xmm9, [rcx + 0x90]",
    "movdqu xmm10, [rcx + 0xa0]",
    "movdqu xmm11, [rcx + 0xb0]",
    "movdqu xmm12, [rcx + 0xc0]",
    "movdqu xmm13, [rcx + 0xd0]",
    "movdqu xmm14, [rcx + 0xe0]",
    "movdqu xmm15, [rcx + 0xf0]",
    "mov rsp, [rcx + 0x10]",
    "jmp qword ptr [rcx + 0x50]",
);

extern "win64" {
    pub fn verdigris_win64_setjmp(buf: *mut u8, frame: usize) -> i32;
    pub fn verdigris_win64_longjmp(buf: *const u8, val: i32) -> !;
}

pub extern "win64" fn lconv_init() -> i32 {
    0
}

pub extern "win64" fn callnewh(size: usize) -> i32 {
    let _ = size;
    0
}

pub extern "win64" fn seh_filter_dll(_code: u32, _info: usize) -> i32 {
    0
}

pub extern "win64" fn terminate_fn() -> ! {
    abort()
}

pub extern "win64" fn crt_assert(expr: *const u8, file: *const u8, line: u32) -> ! {
    let e = unsafe { crate::k32::cstr_to_string(expr) }.unwrap_or_default();
    let f = unsafe { crate::k32::cstr_to_string(file) }.unwrap_or_default();
    write_out(2, format!("Assertion failed: {e}, file {f}, line {line}\n").as_bytes());
    abort()
}

pub extern "win64" fn wassert(expr: *const u16, file: *const u16, line: u32) -> ! {
    let e = unsafe { crate::k32::utf16_to_string(expr) }.unwrap_or_default();
    let f = unsafe { crate::k32::utf16_to_string(file) }.unwrap_or_default();
    write_out(2, format!("Assertion failed: {e}, file {f}, line {line}\n").as_bytes());
    abort()
}

pub extern "win64" fn aligned_malloc(size: usize, alignment: usize) -> *mut u8 {
    let align = alignment.max(16).next_power_of_two();
    let Some(total) = size.max(1).checked_add(align + 16) else {
        set_errno(ENOMEM);
        return std::ptr::null_mut();
    };
    let raw = allocate(total, false);
    if raw.is_null() {
        set_errno(ENOMEM);
        return std::ptr::null_mut();
    }
    let aligned = ((raw as usize + 16 + align - 1) & !(align - 1)) as *mut u8;
    // SAFETY: at least 16 bytes precede `aligned` inside `raw`.
    unsafe {
        (aligned.sub(16) as *mut usize).write(raw as usize);
        (aligned.sub(8) as *mut usize).write(size);
    }
    aligned
}

/// # Safety
/// `ptr` is null or returned by `aligned_malloc`/`aligned_realloc`.
pub unsafe extern "win64" fn aligned_free(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }
    // SAFETY: caller's promise.
    unsafe {
        let raw = (ptr.sub(16) as *const usize).read() as *mut u8;
        release(raw);
    }
}

/// # Safety
/// `ptr` is null or returned by `aligned_malloc`/`aligned_realloc`.
pub unsafe extern "win64" fn aligned_realloc(ptr: *mut u8, size: usize, alignment: usize) -> *mut u8 {
    if ptr.is_null() {
        return aligned_malloc(size, alignment);
    }
    let new = aligned_malloc(size, alignment);
    if !new.is_null() {
        // SAFETY: caller's promise.
        unsafe {
            let old_size = (ptr.sub(8) as *const usize).read();
            std::ptr::copy_nonoverlapping(ptr, new, old_size.min(size));
            aligned_free(ptr);
        }
    }
    new
}

/// # Safety
/// `buf` is writable.
pub unsafe extern "win64" fn ultoa(mut val: u32, buf: *mut u8, radix: i32) -> *mut u8 {
    if buf.is_null() || !(2..=36).contains(&radix) {
        set_errno(EINVAL);
        return buf;
    }
    let r = radix as u32;
    let mut digits = [0u8; 34];
    let mut i = 0usize;
    loop {
        let d = (val % r) as u8;
        digits[i] = if d < 10 { b'0' + d } else { b'a' + (d - 10) };
        i += 1;
        val /= r;
        if val == 0 {
            break;
        }
    }
    // SAFETY: caller supplies sufficiently sized buffer.
    unsafe {
        for j in 0..i {
            buf.add(j).write(digits[i - 1 - j]);
        }
        buf.add(i).write(0);
    }
    buf
}

type WEnvCache = OnceLock<Mutex<Vec<(String, Vec<u16>)>>>;
static GOT_WENV: WEnvCache = OnceLock::new();

/// # Safety
/// `name` is zero-ended UTF-16.
pub unsafe extern "win64" fn wgetenv(name: *const u16) -> *mut u16 {
    let Some(key) = (unsafe { crate::k32::utf16_to_string(name) }) else {
        return std::ptr::null_mut();
    };
    let Some(val) = crate::k32::env_get(&key) else {
        return std::ptr::null_mut();
    };
    let cache = GOT_WENV.get_or_init(|| Mutex::new(Vec::new()));
    let mut guard = cache.lock().unwrap();
    if let Some((_, units)) = guard.iter_mut().find(|(v, _)| *v == val) {
        return units.as_mut_ptr();
    }
    let units: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
    guard.push((val, units));
    guard.last_mut().unwrap().1.as_mut_ptr()
}

/// # Safety
/// `dst` holds up to 4 bytes; `s` is readable for `n` bytes when non-null.
pub unsafe extern "win64" fn mbrtowc(pwc: *mut u16, s: *const u8, n: usize, _ps: *mut u8) -> usize {
    if s.is_null() {
        return 0;
    }
    if n == 0 {
        return usize::MAX - 1; // (size_t)-2
    }
    let b0 = unsafe { *s };
    if b0 == 0 {
        if !pwc.is_null() {
            unsafe { pwc.write_unaligned(0) };
        }
        return 0;
    }
    let slice = unsafe { std::slice::from_raw_parts(s, n.min(4)) };
    let need = match b0 {
        0..=0x7F => 1,
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => {
            set_errno(42);
            return usize::MAX;
        }
    };
    if slice.len() < need {
        return usize::MAX - 1;
    }
    let Ok(str_val) = std::str::from_utf8(&slice[..need]) else {
        set_errno(42);
        return usize::MAX;
    };
    let ch = str_val.chars().next().unwrap();
    if !pwc.is_null() {
        unsafe { pwc.write_unaligned((ch as u32) as u16) };
    }
    need
}

/// # Safety
/// `s` holds up to 4 writable bytes when non-null.
pub unsafe extern "win64" fn wcrtomb(s: *mut u8, wc: u16, _ps: *mut u8) -> usize {
    if s.is_null() {
        return 1;
    }
    let ch = char::from_u32(u32::from(wc)).unwrap_or(char::REPLACEMENT_CHARACTER);
    let mut tmp = [0u8; 4];
    let encoded = ch.encode_utf8(&mut tmp).as_bytes();
    unsafe { std::ptr::copy_nonoverlapping(encoded.as_ptr(), s, encoded.len()) };
    encoded.len()
}

// ---------------------------------------------------------------- strings

/// # Safety
/// `to` and `from` hold `len` bytes.
pub unsafe extern "win64" fn memcpy(to: *mut u8, from: *const u8, len: usize) -> *mut u8 {
    // SAFETY: caller's promise.
    unsafe { std::ptr::copy(from, to, len) };
    to
}

/// # Safety
/// `to` and `from` hold `len` bytes.
pub unsafe extern "win64" fn memmove(to: *mut u8, from: *const u8, len: usize) -> *mut u8 {
    // SAFETY: caller's promise.
    unsafe { std::ptr::copy(from, to, len) };
    to
}

/// # Safety
/// `to` holds `len` bytes.
pub unsafe extern "win64" fn memset(to: *mut u8, value: i32, len: usize) -> *mut u8 {
    // SAFETY: caller's promise.
    unsafe { std::ptr::write_bytes(to, value as u8, len) };
    to
}

/// # Safety
/// `a` and `b` hold `len` bytes.
pub unsafe extern "win64" fn memcmp(a: *const u8, b: *const u8, len: usize) -> i32 {
    for i in 0..len {
        // SAFETY: caller's promise.
        let (x, y) = unsafe { (a.add(i).read(), b.add(i).read()) };
        if x != y {
            return x as i32 - y as i32;
        }
    }
    0
}

/// # Safety
/// `text` is zero-ended.
pub unsafe extern "win64" fn strlen(text: *const u8) -> usize {
    // SAFETY: caller's promise.
    unsafe { std::ffi::CStr::from_ptr(text.cast()) }.count_bytes()
}

/// # Safety
/// `text` is zero-ended UTF-16.
pub unsafe extern "win64" fn wcslen(text: *const u16) -> usize {
    // SAFETY: caller's promise.
    (0..).find(|i| unsafe { text.add(*i).read_unaligned() } == 0).unwrap_or(0)
}

/// # Safety
/// `a` and `b` are zero-ended or at least `most` bytes.
pub unsafe extern "win64" fn strncmp(a: *const u8, b: *const u8, most: usize) -> i32 {
    for i in 0..most {
        // SAFETY: caller's promise.
        let (x, y) = unsafe { (a.add(i).read(), b.add(i).read()) };
        if x != y || x == 0 {
            return x as i32 - y as i32;
        }
    }
    0
}

/// # Safety
/// `a` and `b` are zero-ended.
pub unsafe extern "win64" fn strcmp(a: *const u8, b: *const u8) -> i32 {
    // SAFETY: caller's promise.
    unsafe { strncmp(a, b, usize::MAX) }
}

/// # Safety
/// `from` is zero-ended; `to` is big enough.
pub unsafe extern "win64" fn strcpy(to: *mut u8, from: *const u8) -> *mut u8 {
    // SAFETY: caller's promise.
    unsafe {
        let len = strlen(from);
        std::ptr::copy(from, to, len + 1);
    }
    to
}
