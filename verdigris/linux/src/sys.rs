//! Linux system calls and dynamic shared-library bindings declared directly,
//! keeping Verdigris free of external crates.io dependencies.

use std::ffi::{c_char, c_int, c_void, CStr, CString};

pub const PROT_NONE: i32 = 0;
pub const PROT_READ: i32 = 1;
pub const PROT_WRITE: i32 = 2;
pub const PROT_EXEC: i32 = 4;

pub const MAP_PRIVATE: i32 = 0x02;
pub const MAP_ANONYMOUS: i32 = 0x20;
pub const MAP_NORESERVE: i32 = 0x4000;
/// Fail rather than replace what is mapped there.
pub const MAP_FIXED_NOREPLACE: i32 = 0x10_0000;

const SYS_ARCH_PRCTL: i64 = 158;
const ARCH_SET_GS: i64 = 0x1001;
const SYS_GETTID: i64 = 186;
const SYS_FUTEX: i64 = 202;
const SYS_GETRANDOM: i64 = 318;
const FUTEX_WAIT_PRIVATE: i32 = 128;
const FUTEX_WAKE_PRIVATE: i32 = 129;

pub const SIGILL: i32 = 4;
pub const SIGBUS: i32 = 7;
pub const SIGFPE: i32 = 8;
pub const SIGSEGV: i32 = 11;
#[allow(dead_code)]
pub const SIG_DFL: usize = 0;

pub const STDIN_FD: i32 = 0;
pub const STDOUT_FD: i32 = 1;
pub const STDERR_FD: i32 = 2;

const SA_SIGINFO: i32 = 4;
const SA_ONSTACK: i32 = 0x0800_0000;
const SA_NODEFER: i32 = 0x4000_0000;

#[allow(dead_code)]
pub const RTLD_LAZY: i32 = 1;
pub const RTLD_NOW: i32 = 2;
pub const RTLD_LOCAL: i32 = 0;

// x86-64 ucontext gregs indices.
pub const REG_R8: usize = 0;
pub const REG_R9: usize = 1;
pub const REG_R10: usize = 2;
pub const REG_R11: usize = 3;
pub const REG_R12: usize = 4;
pub const REG_R13: usize = 5;
pub const REG_R14: usize = 6;
pub const REG_R15: usize = 7;
pub const REG_RDI: usize = 8;
pub const REG_RSI: usize = 9;
pub const REG_RBP: usize = 10;
pub const REG_RBX: usize = 11;
pub const REG_RDX: usize = 12;
pub const REG_RAX: usize = 13;
pub const REG_RCX: usize = 14;
pub const REG_RSP: usize = 15;
pub const REG_RIP: usize = 16;
pub const REG_EFL: usize = 17;

// Socket & poll constants (verified against glibc x86-64 headers).
#[allow(dead_code)]
pub const AF_UNSPEC: i32 = 0;
#[allow(dead_code)]
pub const AF_INET: i32 = 2;
pub const AF_INET6: i32 = 10;
#[allow(dead_code)]
pub const SOCK_STREAM: i32 = 1;
#[allow(dead_code)]
pub const SOCK_DGRAM: i32 = 2;
#[allow(dead_code)]
pub const SOCK_RAW: i32 = 3;
#[allow(dead_code)]
pub const IPPROTO_TCP: i32 = 6;
#[allow(dead_code)]
pub const IPPROTO_UDP: i32 = 17;
pub const SOL_SOCKET: i32 = 1;
pub const SO_REUSEADDR: i32 = 2;
pub const SO_ERROR: i32 = 4;
pub const SO_BROADCAST: i32 = 6;
pub const SO_SNDBUF: i32 = 7;
pub const SO_RCVBUF: i32 = 8;
pub const SO_KEEPALIVE: i32 = 9;
pub const SO_RCVTIMEO: i32 = 20;
pub const SO_SNDTIMEO: i32 = 21;
#[allow(dead_code)]
pub const TCP_NODELAY: i32 = 1;
pub const F_GETFL: i32 = 3;
pub const F_SETFL: i32 = 4;
pub const O_NONBLOCK: i32 = 0x800;
pub const POLLIN: i16 = 1;
pub const POLLOUT: i16 = 4;
pub const POLLERR: i16 = 8;
pub const POLLHUP: i16 = 16;

extern "C" {
    pub fn mmap(addr: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, offset: i64) -> *mut c_void;
    pub fn munmap(addr: *mut c_void, len: usize) -> i32;
    pub fn mprotect(addr: *mut c_void, len: usize, prot: i32) -> i32;
    pub fn isatty(fd: i32) -> i32;
    pub fn write(fd: i32, buf: *const c_void, len: usize) -> isize;
    pub fn read(fd: i32, buf: *mut c_void, len: usize) -> isize;
    pub fn close(fd: i32) -> i32;
    pub fn _exit(code: i32) -> !;
    fn syscall(number: i64, ...) -> i64;
    fn sigaction(signal: i32, action: *const SigAction, old: *mut SigAction) -> i32;
    fn sigaltstack(new: *const StackT, old: *mut StackT) -> i32;
    fn sigemptyset(set: *mut [u64; 16]) -> i32;

    pub fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    pub fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    pub fn dlclose(handle: *mut c_void) -> c_int;
    pub fn dlerror() -> *const c_char;

    pub fn socket(domain: c_int, kind: c_int, protocol: c_int) -> c_int;
    pub fn connect(sockfd: c_int, addr: *const c_void, addrlen: u32) -> c_int;
    pub fn bind(sockfd: c_int, addr: *const c_void, addrlen: u32) -> c_int;
    pub fn listen(sockfd: c_int, backlog: c_int) -> c_int;
    pub fn accept(sockfd: c_int, addr: *mut c_void, addrlen: *mut u32) -> c_int;
    pub fn send(sockfd: c_int, buf: *const c_void, len: usize, flags: c_int) -> isize;
    pub fn recv(sockfd: c_int, buf: *mut c_void, len: usize, flags: c_int) -> isize;
    pub fn sendto(
        sockfd: c_int,
        buf: *const c_void,
        len: usize,
        flags: c_int,
        dest_addr: *const c_void,
        addrlen: u32,
    ) -> isize;
    pub fn recvfrom(
        sockfd: c_int,
        buf: *mut c_void,
        len: usize,
        flags: c_int,
        src_addr: *mut c_void,
        addrlen: *mut u32,
    ) -> isize;
    pub fn shutdown(sockfd: c_int, how: c_int) -> c_int;
    pub fn setsockopt(sockfd: c_int, level: c_int, optname: c_int, optval: *const c_void, optlen: u32) -> c_int;
    pub fn getsockopt(sockfd: c_int, level: c_int, optname: c_int, optval: *mut c_void, optlen: *mut u32) -> c_int;
    pub fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    pub fn poll(fds: *mut PollFd, nfds: usize, timeout: c_int) -> c_int;
    pub fn getsockname(sockfd: c_int, addr: *mut c_void, addrlen: *mut u32) -> c_int;
    pub fn getpeername(sockfd: c_int, addr: *mut c_void, addrlen: *mut u32) -> c_int;
    pub fn gethostname(name: *mut c_char, len: usize) -> c_int;
    pub fn getaddrinfo(node: *const c_char, service: *const c_char, hints: *const AddrInfo, res: *mut *mut AddrInfo) -> c_int;
    pub fn freeaddrinfo(res: *mut AddrInfo);
    pub fn inet_pton(af: c_int, src: *const c_char, dst: *mut c_void) -> c_int;
    pub fn inet_ntop(af: c_int, src: *const c_void, dst: *mut c_char, size: u32) -> *const c_char;
    fn clock_gettime(clk_id: c_int, tp: *mut Timespec) -> c_int;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PollFd {
    pub fd: i32,
    pub events: i16,
    pub revents: i16,
}

#[repr(C)]
pub struct AddrInfo {
    pub ai_flags: i32,
    pub ai_family: i32,
    pub ai_socktype: i32,
    pub ai_protocol: i32,
    pub ai_addrlen: u32,
    pub ai_addr: *mut c_void,
    pub ai_canonname: *mut c_char,
    pub ai_next: *mut AddrInfo,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TimeVal {
    pub tv_sec: i64,
    pub tv_usec: i64,
}

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

/// Fast vDSO monotonic nanoseconds.
#[inline]
pub fn monotonic_ns() -> u64 {
    let mut ts = Timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `CLOCK_MONOTONIC` (`1`) with valid stack `Timespec`.
    unsafe { clock_gettime(1, &mut ts) };
    (ts.tv_sec as u64)
        .saturating_mul(1_000_000_000)
        .saturating_add(ts.tv_nsec as u64)
}

/// Park the calling thread on `addr` while `*addr == expected` (private futex).
/// Returns `Ok(())` on wakeup or `Err(errno)` (`11` = `EAGAIN`, `110` = `ETIMEDOUT`, `4` = `EINTR`).
pub fn futex_wait(addr: &std::sync::atomic::AtomicU32, expected: u32, timeout: Option<std::time::Duration>) -> Result<(), i32> {
    let ts = timeout.map(|d| Timespec {
        tv_sec: d.as_secs() as i64,
        tv_nsec: d.subsec_nanos() as i64,
    });
    let ts_ptr = ts.as_ref().map_or(std::ptr::null(), |t| t as *const Timespec);
    // SAFETY: valid private AtomicU32 address and optional Timespec.
    let rc = unsafe { syscall(SYS_FUTEX, addr.as_ptr(), FUTEX_WAIT_PRIVATE, expected, ts_ptr, 0usize, 0i32) };
    if rc == 0 {
        Ok(())
    } else {
        Err(last_errno())
    }
}

/// Wake up to `count` threads waiting on `addr` via private futex.
pub fn futex_wake(addr: &std::sync::atomic::AtomicU32, count: i32) {
    // SAFETY: valid private AtomicU32 address.
    unsafe {
        syscall(SYS_FUTEX, addr.as_ptr(), FUTEX_WAKE_PRIVATE, count, 0usize, 0usize, 0i32);
    }
}

/// Saved callee-saved register state for clean `ExitThread` unwinding on a
/// spawned Windows thread without triggering libgcc forced-unwind aborts.
#[repr(C)]
#[derive(Default)]
pub struct ExitJmpBuf([u64; 8]);

std::arch::global_asm!(
    ".globl verdigris_exit_catch_call",
    ".type verdigris_exit_catch_call, @function",
    "verdigris_exit_catch_call:",
    "mov [rdi + 0], rbx",
    "mov [rdi + 8], rbp",
    "mov [rdi + 16], r12",
    "mov [rdi + 24], r13",
    "mov [rdi + 32], r14",
    "mov [rdi + 40], r15",
    "lea rax, [rsp + 8]",
    "mov [rdi + 48], rax",
    "mov rax, [rsp]",
    "mov [rdi + 56], rax",
    "mov rdi, rdx",
    "jmp rsi",
    ".globl verdigris_exit_catch_resume",
    ".type verdigris_exit_catch_resume, @function",
    "verdigris_exit_catch_resume:",
    "mov rbx, [rdi + 0]",
    "mov rbp, [rdi + 8]",
    "mov r12, [rdi + 16]",
    "mov r13, [rdi + 24]",
    "mov r14, [rdi + 32]",
    "mov r15, [rdi + 40]",
    "mov rsp, [rdi + 48]",
    "mov eax, esi",
    "jmp qword ptr [rdi + 56]",
);

extern "C" {
    pub fn verdigris_exit_catch_call(
        buf: *mut ExitJmpBuf,
        trampoline: extern "C" fn(usize) -> u32,
        ctx: usize,
    ) -> u32;
    pub fn verdigris_exit_catch_resume(buf: *const ExitJmpBuf, code: u32) -> !;
}

/// glibc's `struct sigaction` on x86-64.
#[repr(C)]
struct SigAction {
    handler: usize,
    mask: [u64; 16],
    flags: i32,
    restorer: usize,
}

#[repr(C)]
struct StackT {
    sp: *mut c_void,
    flags: i32,
    size: usize,
}

/// Last OS errno on the current thread.
pub fn last_errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(5)
}

/// Return the current Linux thread ID (`gettid`).
pub fn current_tid() -> u32 {
    // SAFETY: gettid syscall takes no arguments and always returns a positive pid_t.
    let tid = unsafe { syscall(SYS_GETTID) };
    if tid > 0 { tid as u32 } else { std::process::id() }
}

/// Fill `buf` with cryptographically secure random bytes via Linux `getrandom(2)`.
pub fn getrandom(buf: &mut [u8]) -> bool {
    let mut off = 0;
    while off < buf.len() {
        // SAFETY: valid slice range.
        let got = unsafe { syscall(SYS_GETRANDOM, buf.as_mut_ptr().add(off), buf.len() - off, 0i64) };
        if got > 0 {
            off += got as usize;
        } else if got < 0 && last_errno() == 4 {
            continue;
        } else {
            break;
        }
    }
    if off == buf.len() {
        return true;
    }
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        return f.read_exact(&mut buf[off..]).is_ok();
    }
    false
}

/// Wrapper around a dynamically opened native Linux shared library (`dlopen`).
pub struct SharedLib {
    handle: *mut c_void,
}

// SAFETY: Linux dlopen handles are thread-safe to hold and query via dlsym.
unsafe impl Send for SharedLib {}
// SAFETY: same as above.
unsafe impl Sync for SharedLib {}

impl SharedLib {
    /// Open a single native Linux shared library by name or path.
    pub fn open(name: &str) -> Result<Self, String> {
        Self::open_any(&[name])
    }

    /// Try opening any of the candidate library names (e.g. `["libvulkan.so.1", "libvulkan.so"]`).
    pub fn open_any(names: &[&str]) -> Result<Self, String> {
        let mut last_err = String::from("no candidates");
        for &name in names {
            let Ok(cname) = CString::new(name) else { continue };
            // SAFETY: null-terminated C string passed to dlopen.
            let handle = unsafe { dlopen(cname.as_ptr(), RTLD_NOW | RTLD_LOCAL) };
            if !handle.is_null() {
                return Ok(SharedLib { handle });
            }
            // SAFETY: dlerror returns null or a C string on this thread.
            let err = unsafe { dlerror() };
            if !err.is_null() {
                last_err = unsafe { CStr::from_ptr(err) }.to_string_lossy().into_owned();
            }
        }
        Err(last_err)
    }

    pub fn raw_sym(&self, name: &str) -> Option<*mut c_void> {
        let cname = CString::new(name).ok()?;
        // SAFETY: valid handle and null-terminated symbol name.
        let ptr = unsafe { dlsym(self.handle, cname.as_ptr()) };
        if ptr.is_null() { None } else { Some(ptr) }
    }

    /// # Safety
    /// Caller guarantees `T` is the exact ABI signature of `name`.
    pub unsafe fn sym<T: Copy>(&self, name: &str) -> Option<T> {
        let ptr = self.raw_sym(name)?;
        if std::mem::size_of::<T>() != std::mem::size_of::<*mut c_void>() {
            return None;
        }
        // SAFETY: caller's promise and pointer-sized function pointer type.
        Some(unsafe { std::mem::transmute_copy(&ptr) })
    }
}

impl Drop for SharedLib {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // SAFETY: handle opened by dlopen.
            unsafe { dlclose(self.handle) };
        }
    }
}

/// Point `gs` at `base` for this thread: where Windows code finds its TEB.
/// Linux and glibc keep their own thread data behind `fs`, so `gs` is free.
pub fn set_gs(base: u64) -> bool {
    // SAFETY: arch_prctl with a code and an address; it reads nothing.
    unsafe { syscall(SYS_ARCH_PRCTL, ARCH_SET_GS, base) == 0 }
}

/// `read(2)` into `buf`: how many bytes, 0 at the end, or the errno.
pub fn read_fd(fd: i32, buf: &mut [u8]) -> Result<usize, i32> {
    loop {
        // SAFETY: `buf` is writable for its length.
        let got = unsafe { read(fd, buf.as_mut_ptr().cast(), buf.len()) };
        if got >= 0 {
            return Ok(got as usize);
        }
        let error = last_errno();
        if error != 4 {
            return Err(error);
        }
    }
}

/// `write(2)` all of `buf`; `false` if the descriptor is gone (a closed pipe).
pub fn write_fd(fd: i32, mut buf: &[u8]) -> bool {
    while !buf.is_empty() {
        // SAFETY: `buf` is readable for its length.
        let put = unsafe { write(fd, buf.as_ptr().cast(), buf.len()) };
        if put < 0 {
            if last_errno() == 4 {
                continue;
            }
            return false;
        }
        buf = &buf[put as usize..];
    }
    true
}

pub fn is_tty(fd: i32) -> bool {
    // SAFETY: only asks.
    unsafe { isatty(fd) == 1 }
}

/// Map `len` zeroed bytes of private memory, at `at` if it is free (and
/// nowhere else), or anywhere if `at` is 0.
pub fn map(at: u64, len: usize, prot: i32) -> Option<u64> {
    let mut flags = MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE;
    if at != 0 {
        flags |= MAP_FIXED_NOREPLACE;
    }
    // SAFETY: a new anonymous mapping; with a fixed address it never
    // replaces one.
    let got = unsafe { mmap(at as *mut c_void, len, prot, flags, -1, 0) };
    if got as isize == -1 {
        return None;
    }
    // Kernels older than 4.17 take MAP_FIXED_NOREPLACE as a hint.
    if at != 0 && got as u64 != at {
        // SAFETY: the mapping was just made, here.
        unsafe { munmap(got, len) };
        return None;
    }
    Some(got as u64)
}

pub fn unmap(at: u64, len: usize) {
    if at != 0 && len > 0 {
        // SAFETY: range mapped via `map`.
        unsafe { munmap(at as *mut c_void, len) };
    }
}

pub fn protect(at: u64, len: usize, prot: i32) -> bool {
    // SAFETY: a range this program mapped.
    unsafe { mprotect(at as *mut c_void, len, prot) == 0 }
}

/// What a fault leaves for its handler.
pub struct Fault {
    /// The address the program touched.
    pub address: u64,
    /// Where it was running.
    pub ip: u64,
}

/// Install a 64 KiB alternate signal stack for the current thread.
pub fn install_altstack() {
    const ALT: usize = 64 * 1024;
    // SAFETY: fresh anonymous mapping dedicated to signal handling on this thread.
    unsafe {
        let stack = mmap(
            std::ptr::null_mut(),
            ALT,
            PROT_READ | PROT_WRITE,
            MAP_PRIVATE | MAP_ANONYMOUS,
            -1,
            0,
        );
        if stack as isize != -1 {
            let new = StackT { sp: stack, flags: 0, size: ALT };
            sigaltstack(&new, std::ptr::null_mut());
        }
    }
}

/// Run `handler` when the program faults, on a stack of its own (the fault
/// may be a stack overflow). If a Vectored Exception Handler returns
/// `EXCEPTION_CONTINUE_EXECUTION`, `handler` may return to resume execution;
/// otherwise it must terminate the process.
pub fn on_fault(handler: extern "C" fn(i32, *const u8, *mut u8)) {
    install_altstack();
    // SAFETY: sigaction with SA_SIGINFO | SA_ONSTACK | SA_NODEFER.
    unsafe {
        for signal in [SIGSEGV, SIGBUS, SIGILL, SIGFPE] {
            let mut action = SigAction { handler: handler as usize, mask: [0; 16], flags: 0, restorer: 0 };
            sigemptyset(&mut action.mask);
            action.flags = SA_SIGINFO | SA_ONSTACK | SA_NODEFER;
            sigaction(signal, &action, std::ptr::null_mut());
        }
    }
}

/// Read general register `index` (`REG_*`) from a `ucontext_t*`.
///
/// # Safety
/// `context` is a valid `ucontext_t*` from a signal handler.
pub unsafe fn greg_get(context: *const u8, index: usize) -> u64 {
    // SAFETY: `uc_mcontext.gregs` starts at byte offset 40 on x86-64 glibc.
    unsafe { (context.add(40 + index * 8) as *const u64).read_unaligned() }
}

/// Write general register `index` (`REG_*`) inside a `ucontext_t*`.
///
/// # Safety
/// `context` is a valid writable `ucontext_t*` from a signal handler.
pub unsafe fn greg_set(context: *mut u8, index: usize, value: u64) {
    // SAFETY: `uc_mcontext.gregs` starts at byte offset 40 on x86-64 glibc.
    unsafe { (context.add(40 + index * 8) as *mut u64).write_unaligned(value) }
}

/// Where `ucontext` keeps the instruction pointer (`REG_RIP`) and siginfo keeps `si_addr`.
pub fn fault_from(info: *const u8, context: *mut u8) -> Fault {
    // SAFETY: the kernel gave the handler a siginfo (si_addr at offset 16)
    // and a ucontext (gregs from offset 40, RIP at index 16).
    unsafe {
        Fault {
            address: (info.add(16) as *const u64).read_unaligned(),
            ip: greg_get(context, REG_RIP),
        }
    }
}
