#![no_std]
#![no_main]

#[no_mangle]
pub static _fltused: i32 = 0;

use core::arch::asm;
use core::ffi::c_void;
use core::ptr::{null, null_mut};
use core::sync::atomic::{AtomicU16, AtomicU32, Ordering};

#[no_mangle]
pub extern "C" fn __chkstk() {}

#[repr(C)]
struct SockAddrIn {
    sin_family: u16,
    sin_port: u16,
    sin_addr: [u8; 4],
    sin_zero: [u8; 8],
}

#[repr(C)]
struct OsVersionInfoW {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform_id: u32,
    csd: [u16; 128],
}

#[repr(C)]
struct ExceptionRecord {
    code: u32,
    flags: u32,
    record: usize,
    address: usize,
    num_params: u32,
    pad: u32,
    info: [usize; 15],
}

#[repr(C)]
struct ExceptionPointers {
    rec: *mut ExceptionRecord,
    ctx: *mut u8,
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetStdHandle(which: u32) -> isize;
    fn WriteFile(file: isize, buf: *const u8, len: u32, written: *mut u32, ov: *mut c_void) -> i32;
    fn ExitProcess(code: u32) -> !;
    fn CreateThread(sa: *mut c_void, stack: usize, start: extern "system" fn(usize) -> u32, param: usize, flags: u32, tid: *mut u32) -> isize;
    fn WaitForSingleObject(h: isize, ms: u32) -> u32;
    fn CloseHandle(h: isize) -> i32;
    fn AddVectoredExceptionHandler(first: u32, handler: extern "system" fn(*mut ExceptionPointers) -> i32) -> usize;
    fn RemoveVectoredExceptionHandler(handle: usize) -> u32;
}

#[link(name = "advapi32", kind = "raw-dylib")]
extern "system" {
    fn RegCreateKeyExA(hkey: usize, sub: *const u8, res: u32, cls: *const u8, opts: u32, sam: u32, sa: *const c_void, out: *mut usize, disp: *mut u32) -> i32;
    fn RegSetValueExA(hkey: usize, name: *const u8, res: u32, ty: u32, data: *const u8, len: u32) -> i32;
    fn RegQueryValueExA(hkey: usize, name: *const u8, res: *mut u32, ty: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    fn RegCloseKey(hkey: usize) -> i32;
}

#[link(name = "bcrypt", kind = "raw-dylib")]
extern "system" {
    fn BCryptGenRandom(alg: usize, buf: *mut u8, len: u32, flags: u32) -> i32;
}

#[link(name = "ws2_32", kind = "raw-dylib")]
extern "system" {
    fn WSAStartup(ver: u16, data: *mut u8) -> i32;
    fn WSACleanup() -> i32;
    fn socket(af: i32, kind: i32, proto: i32) -> usize;
    fn bind(s: usize, addr: *const SockAddrIn, len: i32) -> i32;
    fn listen(s: usize, backlog: i32) -> i32;
    fn getsockname(s: usize, addr: *mut SockAddrIn, len: *mut i32) -> i32;
    fn accept(s: usize, addr: *mut SockAddrIn, len: *mut i32) -> usize;
    fn connect(s: usize, addr: *const SockAddrIn, len: i32) -> i32;
    fn send(s: usize, buf: *const u8, len: i32, flags: i32) -> i32;
    fn recv(s: usize, buf: *mut u8, len: i32, flags: i32) -> i32;
    fn closesocket(s: usize) -> i32;
}

#[link(name = "winmm", kind = "raw-dylib")]
extern "system" {
    fn timeGetTime() -> u32;
}

#[link(name = "xinput1_4", kind = "raw-dylib")]
extern "system" {
    fn XInputGetState(idx: u32, state: *mut [u8; 16]) -> u32;
}

#[link(name = "ole32", kind = "raw-dylib")]
extern "system" {
    fn CoInitializeEx(res: *mut c_void, flags: u32) -> i32;
    fn CoTaskMemAlloc(cb: usize) -> *mut u8;
    fn CoTaskMemFree(p: *mut u8);
}

#[link(name = "ntdll", kind = "raw-dylib")]
extern "system" {
    fn RtlGetVersion(info: *mut OsVersionInfoW) -> i32;
}

static PORT: AtomicU16 = AtomicU16::new(0);
static VEH_HIT: AtomicU32 = AtomicU32::new(0);

fn print(s: &[u8]) {
    let mut w = 0u32;
    unsafe { WriteFile(GetStdHandle(-11i32 as u32), s.as_ptr(), s.len() as u32, &mut w, null_mut()) };
}

extern "system" fn client_thread(_: usize) -> u32 {
    unsafe {
        let port = PORT.load(Ordering::Acquire);
        let c = socket(2, 1, 6);
        let addr = SockAddrIn {
            sin_family: 2,
            sin_port: port,
            sin_addr: [127, 0, 0, 1],
            sin_zero: [0; 8],
        };
        if connect(c, &addr, 16) != 0 {
            closesocket(c);
            return 1;
        }
        send(c, b"ping".as_ptr(), 4, 0);
        let mut reply = [0u8; 4];
        let n = recv(c, reply.as_mut_ptr(), 4, 0);
        closesocket(c);
        if n == 4 && &reply == b"pong" { 0 } else { 2 }
    }
}

extern "system" fn veh_handler(ep: *mut ExceptionPointers) -> i32 {
    unsafe {
        let rec = &*(*ep).rec;
        if rec.code == 0xC000_0005 {
            VEH_HIT.store(1, Ordering::Release);
            let ctx = (*ep).ctx;
            // Win64 CONTEXT: Rax=120, Rip=248; skip 2-byte `mov eax, [rax]` (`8B 00`).
            (ctx.add(120) as *mut u64).write_unaligned(0x1337);
            let rip = (ctx.add(248) as *const u64).read_unaligned();
            (ctx.add(248) as *mut u64).write_unaligned(rip + 2);
            return -1; // EXCEPTION_CONTINUE_EXECUTION
        }
        0
    }
}

#[no_mangle]
pub extern "C" fn start() -> ! {
    unsafe {
        // 1. Registry
        let mut hk = 0usize;
        let mut disp = 0u32;
        let reg_ok = if RegCreateKeyExA(0x8000_0001, b"Software\\VerdigrisSuite\0".as_ptr(), 0, null(), 0, 0, null(), &mut hk, &mut disp) == 0 {
            let val = 9876u32.to_le_bytes();
            RegSetValueExA(hk, b"Num\0".as_ptr(), 0, 4, val.as_ptr(), 4);
            let mut got = [0u8; 4];
            let mut ty = 0u32;
            let mut sz = 4u32;
            let rc = RegQueryValueExA(hk, b"Num\0".as_ptr(), null_mut(), &mut ty, got.as_mut_ptr(), &mut sz);
            RegCloseKey(hk);
            rc == 0 && u32::from_le_bytes(got) == 9876
        } else {
            false
        };

        // 2. BCryptGenRandom
        let mut rnd = [0u8; 16];
        let rng_ok = BCryptGenRandom(0, rnd.as_mut_ptr(), 16, 0) == 0 && rnd.iter().any(|&b| b != 0);

        // 3. WinSock2 TCP loopback across threads
        let mut wsa = [0u8; 416];
        WSAStartup(0x0202, wsa.as_mut_ptr());
        let srv = socket(2, 1, 6);
        let sa = SockAddrIn { sin_family: 2, sin_port: 0, sin_addr: [127, 0, 0, 1], sin_zero: [0; 8] };
        let mut bound = SockAddrIn { sin_family: 0, sin_port: 0, sin_addr: [0; 4], sin_zero: [0; 8] };
        let mut blen = 16i32;
        let net_ok = if srv != usize::MAX && bind(srv, &sa, 16) == 0 && listen(srv, 4) == 0 && getsockname(srv, &mut bound, &mut blen) == 0 {
            PORT.store(bound.sin_port, Ordering::Release);
            let th = CreateThread(null_mut(), 0, client_thread, 0, 0, null_mut());
            let cli = accept(srv, null_mut(), null_mut());
            let ok = if cli != usize::MAX {
                let mut msg = [0u8; 4];
                let n = recv(cli, msg.as_mut_ptr(), 4, 0);
                send(cli, b"pong".as_ptr(), 4, 0);
                closesocket(cli);
                n == 4 && &msg == b"ping"
            } else {
                false
            };
            WaitForSingleObject(th, 5000);
            CloseHandle(th);
            closesocket(srv);
            ok
        } else {
            false
        };
        WSACleanup();

        // 4. WinMM + XInput + OLE32 + NTDLL
        let _t = timeGetTime();
        let mut pad = [0u8; 16];
        let xrc = XInputGetState(0, &mut pad);
        let xi_ok = xrc == 0 || xrc == 1167;
        let co_hr = CoInitializeEx(null_mut(), 0);
        let p = CoTaskMemAlloc(64);
        let ole_ok = co_hr >= 0 && !p.is_null();
        CoTaskMemFree(p);

        let mut ver: OsVersionInfoW = core::mem::zeroed();
        ver.size = core::mem::size_of::<OsVersionInfoW>() as u32;
        let nt_ok = RtlGetVersion(&mut ver) == 0 && ver.major >= 10;

        // 5. VEH hardware fault recovery
        let vh = AddVectoredExceptionHandler(1, veh_handler);
        let mut recovered: u64 = 0;
        asm!(
            ".byte 0x8b, 0x00",
            inout("rax") recovered,
            options(nostack),
        );
        RemoveVectoredExceptionHandler(vh);
        let veh_ok = VEH_HIT.load(Ordering::Acquire) == 1 && recovered == 0x1337;

        print(if reg_ok && rng_ok && net_ok && xi_ok && ole_ok && nt_ok && veh_ok {
            b"extras_ok=1\n"
        } else {
            b"extras_ok=0\n"
        });
        ExitProcess(if reg_ok && rng_ok && net_ok && xi_ok && ole_ok && nt_ok && veh_ok { 0 } else { 1 });
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
