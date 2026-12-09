//! `ws2_32.dll` (WinSock2) translation: Linux POSIX sockets, `WSAGetLastError`,
//! `WinFdSet` <-> `poll`, `AF_INET6`/`SOL_SOCKET` translation, `getaddrinfo` ABI
//! adaptation, and standard Winsock2 ordinal + name exports.

use std::cell::Cell;
use std::ffi::{c_char, c_void, CStr, CString};

use crate::k32;
use crate::sys;
use crate::translate::{Category, Export, Translation};

const INVALID_SOCKET: usize = usize::MAX;
const SOCKET_ERROR: i32 = -1;

const WIN_AF_INET6: i32 = 23;
const WIN_SOL_SOCKET: i32 = 0xFFFF;
const WIN_SO_REUSEADDR: i32 = 0x0004;
const WIN_SO_KEEPALIVE: i32 = 0x0008;
const WIN_SO_BROADCAST: i32 = 0x0020;
const WIN_SO_SNDBUF: i32 = 0x1001;
const WIN_SO_RCVBUF: i32 = 0x1002;
const WIN_SO_SNDTIMEO: i32 = 0x1005;
const WIN_SO_RCVTIMEO: i32 = 0x1006;
const WIN_SO_ERROR: i32 = 0x1007;

thread_local! {
    static WSA_ERR: Cell<i32> = const { Cell::new(0) };
}

fn set_wsa_from_errno() {
    let err = match sys::last_errno() {
        11 => 10035,  // EAGAIN -> WSAEWOULDBLOCK
        115 => 10036, // EINPROGRESS -> WSAEINPROGRESS
        114 => 10037, // EALREADY -> WSAEALREADY
        9 => 10038,   // EBADF -> WSAENOTSOCK
        90 => 10040,  // EMSGSIZE
        95 => 10045,  // EOPNOTSUPP
        98 => 10048,  // EADDRINUSE
        99 => 10049,  // EADDRNOTAVAIL
        101 => 10051, // ENETUNREACH
        103 => 10053, // ECONNABORTED
        104 => 10054, // ECONNRESET
        106 => 10056, // EISCONN
        107 => 10057, // ENOTCONN
        110 => 10060, // ETIMEDOUT
        111 => 10061, // ECONNREFUSED
        113 => 10065, // EHOSTUNREACH
        _ => 10022,   // WSAEINVAL
    };
    WSA_ERR.with(|e| e.set(err));
}

fn af_win_to_linux(af: i32) -> i32 {
    if af == WIN_AF_INET6 { sys::AF_INET6 } else { af }
}

fn af_linux_to_win(af: i32) -> i32 {
    if af == sys::AF_INET6 { WIN_AF_INET6 } else { af }
}

fn map_sockopt(level: i32, opt: i32) -> (i32, i32) {
    if level == WIN_SOL_SOCKET {
        let lo = match opt {
            WIN_SO_REUSEADDR => sys::SO_REUSEADDR,
            WIN_SO_KEEPALIVE => sys::SO_KEEPALIVE,
            WIN_SO_BROADCAST => sys::SO_BROADCAST,
            WIN_SO_SNDBUF => sys::SO_SNDBUF,
            WIN_SO_RCVBUF => sys::SO_RCVBUF,
            WIN_SO_SNDTIMEO => sys::SO_SNDTIMEO,
            WIN_SO_RCVTIMEO => sys::SO_RCVTIMEO,
            WIN_SO_ERROR => sys::SO_ERROR,
            other => other,
        };
        (sys::SOL_SOCKET, lo)
    } else {
        (level, opt)
    }
}

fn rewrite_sockaddr_family(buf: &mut [u8], win_to_linux: bool) {
    if buf.len() >= 2 {
        let fam = u16::from_le_bytes([buf[0], buf[1]]) as i32;
        let out = if win_to_linux {
            af_win_to_linux(fam)
        } else {
            af_linux_to_win(fam)
        } as u16;
        let b = out.to_le_bytes();
        buf[0] = b[0];
        buf[1] = b[1];
    }
}

#[repr(C)]
pub struct WinFdSet {
    pub fd_count: u32,
    pub fd_array: [usize; 64],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WinSockTimeval {
    pub tv_sec: i32,
    pub tv_usec: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WinAddrInfoA {
    pub ai_flags: i32,
    pub ai_family: i32,
    pub ai_socktype: i32,
    pub ai_protocol: i32,
    pub ai_addrlen: usize,
    pub ai_canonname: *mut u8,
    pub ai_addr: *mut u8,
    pub ai_next: *mut WinAddrInfoA,
}

#[repr(C)]
pub struct WsaData {
    pub version: u16,
    pub high_version: u16,
    pub max_sockets: u16,
    pub max_udp_dg: u16,
    pub vendor_info: *mut u8,
    pub description: [u8; 257],
    pub system_status: [u8; 129],
}

pub extern "win64" fn wsa_startup(ver: u16, out: *mut WsaData) -> i32 {
    if !out.is_null() {
        let mut d = WsaData {
            version: ver.min(0x0202),
            high_version: 0x0202,
            max_sockets: 32767,
            max_udp_dg: 65507,
            vendor_info: std::ptr::null_mut(),
            description: [0; 257],
            system_status: [0; 129],
        };
        let msg = b"WinSock 2.0 (Verdigris)";
        d.description[..msg.len()].copy_from_slice(msg);
        let st = b"Running";
        d.system_status[..st.len()].copy_from_slice(st);
        unsafe { out.write_unaligned(d) };
    }
    0
}

pub extern "win64" fn wsa_cleanup() -> i32 {
    0
}

pub extern "win64" fn wsa_get_last_error() -> i32 {
    WSA_ERR.with(|e| e.get())
}

pub extern "win64" fn wsa_set_last_error(err: i32) {
    WSA_ERR.with(|e| e.set(err));
}

pub extern "win64" fn ws_socket(af: i32, kind: i32, proto: i32) -> usize {
    let fd = unsafe { sys::socket(af_win_to_linux(af), kind, proto) };
    if fd < 0 {
        set_wsa_from_errno();
        return INVALID_SOCKET;
    }
    fd as usize
}

pub extern "win64" fn wsa_socket_w(
    af: i32,
    kind: i32,
    proto: i32,
    _info: *const c_void,
    _grp: u32,
    _flags: u32,
) -> usize {
    ws_socket(af, kind, proto)
}

pub extern "win64" fn wsa_socket_a(
    af: i32,
    kind: i32,
    proto: i32,
    info: *const c_void,
    grp: u32,
    flags: u32,
) -> usize {
    wsa_socket_w(af, kind, proto, info, grp, flags)
}

pub extern "win64" fn ws_closesocket(s: usize) -> i32 {
    if unsafe { sys::close(s as i32) } < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    0
}

pub extern "win64" fn ws_bind(s: usize, addr: *const u8, len: i32) -> i32 {
    if addr.is_null() || len <= 0 || len > 128 {
        wsa_set_last_error(10022);
        return SOCKET_ERROR;
    }
    let mut copy = unsafe { std::slice::from_raw_parts(addr, len as usize) }.to_vec();
    rewrite_sockaddr_family(&mut copy, true);
    if unsafe { sys::bind(s as i32, copy.as_ptr().cast(), len as u32) } < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    0
}

pub extern "win64" fn ws_connect(s: usize, addr: *const u8, len: i32) -> i32 {
    if addr.is_null() || len <= 0 || len > 128 {
        wsa_set_last_error(10022);
        return SOCKET_ERROR;
    }
    let mut copy = unsafe { std::slice::from_raw_parts(addr, len as usize) }.to_vec();
    rewrite_sockaddr_family(&mut copy, true);
    if unsafe { sys::connect(s as i32, copy.as_ptr().cast(), len as u32) } < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    0
}

pub extern "win64" fn ws_listen(s: usize, backlog: i32) -> i32 {
    if unsafe { sys::listen(s as i32, backlog) } < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    0
}

pub extern "win64" fn ws_accept(s: usize, addr: *mut u8, addrlen: *mut i32) -> usize {
    let mut ulen = if addrlen.is_null() {
        0u32
    } else {
        unsafe { addrlen.read_unaligned().max(0) as u32 }
    };
    let fd = unsafe {
        sys::accept(
            s as i32,
            addr.cast(),
            if addr.is_null() {
                std::ptr::null_mut()
            } else {
                &mut ulen
            },
        )
    };
    if fd < 0 {
        set_wsa_from_errno();
        return INVALID_SOCKET;
    }
    if !addr.is_null() && ulen >= 2 {
        let slice = unsafe { std::slice::from_raw_parts_mut(addr, ulen as usize) };
        rewrite_sockaddr_family(slice, false);
    }
    if !addrlen.is_null() {
        unsafe { addrlen.write_unaligned(ulen as i32) };
    }
    fd as usize
}

pub extern "win64" fn ws_send(s: usize, buf: *const u8, len: i32, flags: i32) -> i32 {
    let r = unsafe { sys::send(s as i32, buf.cast(), len.max(0) as usize, flags) };
    if r < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    r as i32
}

pub extern "win64" fn ws_recv(s: usize, buf: *mut u8, len: i32, flags: i32) -> i32 {
    let r = unsafe { sys::recv(s as i32, buf.cast(), len.max(0) as usize, flags) };
    if r < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    r as i32
}

pub extern "win64" fn ws_sendto(
    s: usize,
    buf: *const u8,
    len: i32,
    flags: i32,
    to: *const u8,
    tolen: i32,
) -> i32 {
    if to.is_null() || tolen <= 0 {
        return ws_send(s, buf, len, flags);
    }
    let mut copy = unsafe { std::slice::from_raw_parts(to, (tolen as usize).min(128)) }.to_vec();
    rewrite_sockaddr_family(&mut copy, true);
    let r = unsafe {
        sys::sendto(
            s as i32,
            buf.cast(),
            len.max(0) as usize,
            flags,
            copy.as_ptr().cast(),
            copy.len() as u32,
        )
    };
    if r < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    r as i32
}

pub extern "win64" fn ws_recvfrom(
    s: usize,
    buf: *mut u8,
    len: i32,
    flags: i32,
    from: *mut u8,
    fromlen: *mut i32,
) -> i32 {
    let mut ulen = if fromlen.is_null() {
        0u32
    } else {
        unsafe { fromlen.read_unaligned().max(0) as u32 }
    };
    let r = unsafe {
        sys::recvfrom(
            s as i32,
            buf.cast(),
            len.max(0) as usize,
            flags,
            from.cast(),
            if from.is_null() {
                std::ptr::null_mut()
            } else {
                &mut ulen
            },
        )
    };
    if r < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    if !from.is_null() && ulen >= 2 {
        let slice = unsafe { std::slice::from_raw_parts_mut(from, ulen as usize) };
        rewrite_sockaddr_family(slice, false);
    }
    if !fromlen.is_null() {
        unsafe { fromlen.write_unaligned(ulen as i32) };
    }
    r as i32
}

pub extern "win64" fn ws_shutdown(s: usize, how: i32) -> i32 {
    if unsafe { sys::shutdown(s as i32, how) } < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    0
}

pub extern "win64" fn ws_setsockopt(
    s: usize,
    level: i32,
    optname: i32,
    optval: *const u8,
    optlen: i32,
) -> i32 {
    let (lvl, opt) = map_sockopt(level, optname);
    if (opt == sys::SO_RCVTIMEO || opt == sys::SO_SNDTIMEO) && !optval.is_null() && optlen >= 4 {
        let ms = unsafe { (optval as *const u32).read_unaligned() } as i64;
        let tv = sys::TimeVal {
            tv_sec: ms / 1000,
            tv_usec: (ms % 1000) * 1000,
        };
        if unsafe {
            sys::setsockopt(
                s as i32,
                lvl,
                opt,
                (&tv as *const sys::TimeVal).cast(),
                std::mem::size_of::<sys::TimeVal>() as u32,
            )
        } < 0
        {
            set_wsa_from_errno();
            return SOCKET_ERROR;
        }
        return 0;
    }
    if unsafe { sys::setsockopt(s as i32, lvl, opt, optval.cast(), optlen.max(0) as u32) } < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    0
}

pub extern "win64" fn ws_getsockopt(
    s: usize,
    level: i32,
    optname: i32,
    optval: *mut u8,
    optlen: *mut i32,
) -> i32 {
    let (lvl, opt) = map_sockopt(level, optname);
    let mut ulen = if optlen.is_null() {
        0u32
    } else {
        unsafe { optlen.read_unaligned().max(0) as u32 }
    };
    if unsafe { sys::getsockopt(s as i32, lvl, opt, optval.cast(), &mut ulen) } < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    if !optlen.is_null() {
        unsafe { optlen.write_unaligned(ulen as i32) };
    }
    0
}

pub extern "win64" fn ws_getsockname(s: usize, name: *mut u8, namelen: *mut i32) -> i32 {
    if name.is_null() || namelen.is_null() {
        return SOCKET_ERROR;
    }
    let mut ulen = unsafe { namelen.read_unaligned().max(0) as u32 };
    if unsafe { sys::getsockname(s as i32, name.cast(), &mut ulen) } < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    if ulen >= 2 {
        rewrite_sockaddr_family(unsafe { std::slice::from_raw_parts_mut(name, ulen as usize) }, false);
    }
    unsafe { namelen.write_unaligned(ulen as i32) };
    0
}

pub extern "win64" fn ws_getpeername(s: usize, name: *mut u8, namelen: *mut i32) -> i32 {
    if name.is_null() || namelen.is_null() {
        return SOCKET_ERROR;
    }
    let mut ulen = unsafe { namelen.read_unaligned().max(0) as u32 };
    if unsafe { sys::getpeername(s as i32, name.cast(), &mut ulen) } < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }
    if ulen >= 2 {
        rewrite_sockaddr_family(unsafe { std::slice::from_raw_parts_mut(name, ulen as usize) }, false);
    }
    unsafe { namelen.write_unaligned(ulen as i32) };
    0
}

pub extern "win64" fn ws_ioctlsocket(s: usize, cmd: i32, argp: *mut u32) -> i32 {
    if (cmd as u32) == 0x8004_667E && !argp.is_null() {
        // FIONBIO
        let nb = unsafe { argp.read_unaligned() } != 0;
        let cur = unsafe { sys::fcntl(s as i32, sys::F_GETFL) };
        if cur < 0 {
            set_wsa_from_errno();
            return SOCKET_ERROR;
        }
        let next = if nb {
            cur | sys::O_NONBLOCK
        } else {
            cur & !sys::O_NONBLOCK
        };
        if unsafe { sys::fcntl(s as i32, sys::F_SETFL, next) } < 0 {
            set_wsa_from_errno();
            return SOCKET_ERROR;
        }
        return 0;
    }
    if (cmd as u32) == 0x4004_667F && !argp.is_null() {
        unsafe { argp.write_unaligned(0) };
        return 0;
    }
    0
}

pub extern "win64" fn ws_fd_isset(fd: usize, set: *const WinFdSet) -> i32 {
    if set.is_null() {
        return 0;
    }
    // SAFETY: caller passes a valid Winsock `fd_set`.
    let s = unsafe { &*set };
    let count = (s.fd_count as usize).min(64);
    i32::from((0..count).any(|i| s.fd_array[i] == fd))
}

pub extern "win64" fn ws_select(
    _nfds: i32,
    readfds: *mut WinFdSet,
    writefds: *mut WinFdSet,
    exceptfds: *mut WinFdSet,
    timeout: *const WinSockTimeval,
) -> i32 {
    let mut pfds: Vec<sys::PollFd> = Vec::new();
    let mut collect = |set: *const WinFdSet, ev: i16| {
        if set.is_null() {
            return;
        }
        let s = unsafe { &*set };
        let count = (s.fd_count as usize).min(64);
        for i in 0..count {
            let fd = s.fd_array[i] as i32;
            if let Some(p) = pfds.iter_mut().find(|p| p.fd == fd) {
                p.events |= ev;
            } else {
                pfds.push(sys::PollFd {
                    fd,
                    events: ev,
                    revents: 0,
                });
            }
        }
    };
    collect(readfds, sys::POLLIN);
    collect(writefds, sys::POLLOUT);
    collect(exceptfds, sys::POLLERR | sys::POLLHUP);

    let timeout_ms = if timeout.is_null() {
        -1
    } else {
        let tv = unsafe { timeout.read_unaligned() };
        tv.tv_sec.saturating_mul(1000).saturating_add(tv.tv_usec / 1000)
    };
    let n = unsafe { sys::poll(pfds.as_mut_ptr(), pfds.len(), timeout_ms) };
    if n < 0 {
        set_wsa_from_errno();
        return SOCKET_ERROR;
    }

    let filter = |set: *mut WinFdSet, ev: i16| {
        if set.is_null() {
            return;
        }
        let s = unsafe { &mut *set };
        let mut out = Vec::new();
        for &raw_fd in &s.fd_array[..(s.fd_count as usize).min(64)] {
            if let Some(p) = pfds.iter().find(|p| p.fd == raw_fd as i32) {
                if (p.revents & ev) != 0 {
                    out.push(raw_fd);
                }
            }
        }
        s.fd_count = out.len() as u32;
        for (i, fd) in out.into_iter().enumerate() {
            s.fd_array[i] = fd;
        }
    };
    filter(readfds, sys::POLLIN);
    filter(writefds, sys::POLLOUT);
    filter(exceptfds, sys::POLLERR | sys::POLLHUP);
    n
}

pub extern "win64" fn ws_gethostname(buf: *mut u8, len: i32) -> i32 {
    if buf.is_null() || len <= 0 {
        return SOCKET_ERROR;
    }
    unsafe { sys::gethostname(buf.cast(), len as usize) }
}

pub extern "win64" fn ws_htons(v: u16) -> u16 {
    v.to_be()
}
pub extern "win64" fn ws_ntohs(v: u16) -> u16 {
    u16::from_be(v)
}
pub extern "win64" fn ws_htonl(v: u32) -> u32 {
    v.to_be()
}
pub extern "win64" fn ws_ntohl(v: u32) -> u32 {
    u32::from_be(v)
}

pub extern "win64" fn ws_inet_addr(cp: *const u8) -> u32 {
    let Some(s) = (unsafe { k32::cstr_to_string(cp) }) else {
        return u32::MAX;
    };
    let Ok(ip) = s.parse::<std::net::Ipv4Addr>() else {
        return u32::MAX;
    };
    u32::from_ne_bytes(ip.octets())
}

pub extern "win64" fn ws_inet_ntoa(in_addr: u32) -> *const u8 {
    use std::cell::RefCell;
    thread_local! {
        static BUF: RefCell<[u8; 32]> = const { RefCell::new([0; 32]) };
    }
    let b = in_addr.to_ne_bytes();
    let s = format!("{}.{}.{}.{}\0", b[0], b[1], b[2], b[3]);
    BUF.with(|cell| {
        let mut arr = cell.borrow_mut();
        let n = s.len().min(arr.len());
        arr[..n].copy_from_slice(&s.as_bytes()[..n]);
        arr.as_ptr()
    })
}

pub extern "win64" fn ws_inet_pton(af: i32, src: *const u8, dst: *mut c_void) -> i32 {
    if src.is_null() || dst.is_null() {
        return -1;
    }
    unsafe { sys::inet_pton(af_win_to_linux(af), src.cast(), dst) }
}

pub extern "win64" fn ws_inet_ntop(af: i32, src: *const c_void, dst: *mut u8, size: usize) -> *const u8 {
    if src.is_null() || dst.is_null() {
        return std::ptr::null();
    }
    unsafe { sys::inet_ntop(af_win_to_linux(af), src, dst.cast(), size as u32) }.cast()
}

pub extern "win64" fn ws_getaddrinfo(
    node: *const u8,
    service: *const u8,
    hints: *const WinAddrInfoA,
    res: *mut *mut WinAddrInfoA,
) -> i32 {
    if res.is_null() {
        return 10022;
    }
    unsafe { res.write_unaligned(std::ptr::null_mut()) };
    let l_hints = if hints.is_null() {
        None
    } else {
        let h = unsafe { hints.read_unaligned() };
        Some(sys::AddrInfo {
            ai_flags: h.ai_flags,
            ai_family: af_win_to_linux(h.ai_family),
            ai_socktype: h.ai_socktype,
            ai_protocol: h.ai_protocol,
            ai_addrlen: 0,
            ai_addr: std::ptr::null_mut(),
            ai_canonname: std::ptr::null_mut(),
            ai_next: std::ptr::null_mut(),
        })
    };
    let mut l_res: *mut sys::AddrInfo = std::ptr::null_mut();
    let rc = unsafe {
        sys::getaddrinfo(
            node.cast(),
            service.cast(),
            l_hints.as_ref().map(|r| r as *const _).unwrap_or(std::ptr::null()),
            &mut l_res,
        )
    };
    if rc != 0 {
        return 11001; // WSAHOST_NOT_FOUND
    }

    let mut head: *mut WinAddrInfoA = std::ptr::null_mut();
    let mut tail: *mut *mut WinAddrInfoA = &mut head;
    let mut cur = l_res;
    while !cur.is_null() {
        let r = unsafe { &*cur };
        let alen = r.ai_addrlen as usize;
        let addr_ptr = if !r.ai_addr.is_null() && alen > 0 {
            let mut v = unsafe { std::slice::from_raw_parts(r.ai_addr as *const u8, alen) }.to_vec();
            rewrite_sockaddr_family(&mut v, false);
            Box::into_raw(v.into_boxed_slice()) as *mut u8
        } else {
            std::ptr::null_mut()
        };
        let canon = if !r.ai_canonname.is_null() {
            let s = unsafe { CStr::from_ptr(r.ai_canonname) }.to_bytes_with_nul().to_vec();
            Box::into_raw(s.into_boxed_slice()) as *mut u8
        } else {
            std::ptr::null_mut()
        };
        let wnode = Box::into_raw(Box::new(WinAddrInfoA {
            ai_flags: r.ai_flags,
            ai_family: af_linux_to_win(r.ai_family),
            ai_socktype: r.ai_socktype,
            ai_protocol: r.ai_protocol,
            ai_addrlen: alen,
            ai_canonname: canon,
            ai_addr: addr_ptr,
            ai_next: std::ptr::null_mut(),
        }));
        unsafe { *tail = wnode };
        tail = unsafe { &mut (*wnode).ai_next };
        cur = r.ai_next;
    }
    unsafe {
        if !l_res.is_null() {
            sys::freeaddrinfo(l_res);
        }
        res.write_unaligned(head);
    }
    0
}

pub extern "win64" fn ws_freeaddrinfo(ai: *mut WinAddrInfoA) {
    let mut cur = ai;
    while !cur.is_null() {
        unsafe {
            let boxed = Box::from_raw(cur);
            if !boxed.ai_addr.is_null() {
                drop(Vec::from_raw_parts(boxed.ai_addr, boxed.ai_addrlen, boxed.ai_addrlen));
            }
            if !boxed.ai_canonname.is_null() {
                let len = CStr::from_ptr(boxed.ai_canonname as *const c_char)
                    .to_bytes_with_nul()
                    .len();
                drop(Vec::from_raw_parts(boxed.ai_canonname, len, len));
            }
            cur = boxed.ai_next;
        }
    }
}

pub extern "win64" fn ws_getaddrinfo_w(
    node: *const u16,
    service: *const u16,
    hints: *const WinAddrInfoA,
    res: *mut *mut WinAddrInfoA,
) -> i32 {
    let nc = unsafe { k32::utf16_to_string(node) }.and_then(|s| CString::new(s).ok());
    let sc = unsafe { k32::utf16_to_string(service) }.and_then(|s| CString::new(s).ok());
    ws_getaddrinfo(
        nc.as_ref().map(|c| c.as_ptr() as *const u8).unwrap_or(std::ptr::null()),
        sc.as_ref().map(|c| c.as_ptr() as *const u8).unwrap_or(std::ptr::null()),
        hints,
        res,
    )
}

pub struct WinsockTranslation;

impl Translation for WinsockTranslation {
    fn id(&self) -> &str {
        "ws2_32"
    }
    fn description(&self) -> &str {
        "WinSock2 TCP/UDP/DNS translation backed by Linux POSIX sockets"
    }
    fn category(&self) -> Category {
        Category::Network
    }
    fn dlls(&self) -> Vec<&str> {
        vec!["ws2_32.dll", "wsock32.dll"]
    }
    fn exports(&self) -> Vec<Export> {
        let mut out = vec![
            Export::with_ordinal("ws2_32.dll", "accept", 1, ws_accept as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "bind", 2, ws_bind as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "closesocket", 3, ws_closesocket as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "connect", 4, ws_connect as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "getpeername", 5, ws_getpeername as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "getsockname", 6, ws_getsockname as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "getsockopt", 7, ws_getsockopt as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "htonl", 8, ws_htonl as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "htons", 9, ws_htons as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "ioctlsocket", 10, ws_ioctlsocket as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "inet_addr", 11, ws_inet_addr as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "inet_ntoa", 12, ws_inet_ntoa as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "listen", 13, ws_listen as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "ntohl", 14, ws_ntohl as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "ntohs", 15, ws_ntohs as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "recv", 16, ws_recv as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "recvfrom", 17, ws_recvfrom as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "select", 18, ws_select as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "send", 19, ws_send as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "sendto", 20, ws_sendto as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "setsockopt", 21, ws_setsockopt as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "shutdown", 22, ws_shutdown as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "socket", 23, ws_socket as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "gethostname", 57, ws_gethostname as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "WSAGetLastError", 111, wsa_get_last_error as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "WSASetLastError", 112, wsa_set_last_error as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "WSAStartup", 115, wsa_startup as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "WSACleanup", 116, wsa_cleanup as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "__WSAFDIsSet", 151, ws_fd_isset as *const () as usize),
            Export::named("ws2_32.dll", "WSASocketW", wsa_socket_w as *const () as usize),
            Export::named("ws2_32.dll", "WSASocketA", wsa_socket_a as *const () as usize),
            Export::named("ws2_32.dll", "getaddrinfo", ws_getaddrinfo as *const () as usize),
            Export::named("ws2_32.dll", "freeaddrinfo", ws_freeaddrinfo as *const () as usize),
            Export::named("ws2_32.dll", "GetAddrInfoW", ws_getaddrinfo_w as *const () as usize),
            Export::named("ws2_32.dll", "FreeAddrInfoW", ws_freeaddrinfo as *const () as usize),
            Export::named("ws2_32.dll", "inet_pton", ws_inet_pton as *const () as usize),
            Export::named("ws2_32.dll", "inet_ntop", ws_inet_ntop as *const () as usize),
        ];
        // Also alias wsock32.dll to the core exports.
        let extra: Vec<Export> = out
            .iter()
            .filter_map(|e| e.ordinal.map(|ord| Export::with_ordinal("wsock32.dll", &e.name, ord, e.address)))
            .collect();
        out.extend(extra);
        out
    }
}
