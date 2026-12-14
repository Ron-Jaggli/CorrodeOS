//! `winhttp.dll` translation backed by native Linux `libcurl.so.4` via `dlopen`.
//! Supports HTTPS/TLS 1.3, HTTP/2, custom headers, request bodies, status/header
//! queries (including `WINHTTP_QUERY_FLAG_NUMBER`), and streaming reads.

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_long, c_void, CString};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::{k32, sys};

const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
const ERROR_WINHTTP_HEADER_NOT_FOUND: u32 = 12150;
const ERROR_WINHTTP_CANNOT_CONNECT: u32 = 12029;

const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const WINHTTP_QUERY_MODIFIER_MASK: u32 = 0xFFFF_0000;

const CURLOPT_WRITEDATA: c_int = 10001;
const CURLOPT_URL: c_int = 10002;
const CURLOPT_POSTFIELDS: c_int = 10015;
const CURLOPT_USERAGENT: c_int = 10018;
const CURLOPT_HTTPHEADER: c_int = 10023;
const CURLOPT_HEADERDATA: c_int = 10029;
const CURLOPT_CUSTOMREQUEST: c_int = 10036;
const CURLOPT_ACCEPT_ENCODING: c_int = 10102;
const CURLOPT_WRITEFUNCTION: c_int = 20011;
const CURLOPT_HEADERFUNCTION: c_int = 20079;
const CURLOPT_FOLLOWLOCATION: c_int = 52;
const CURLOPT_POSTFIELDSIZE: c_int = 60;
const CURLOPT_TIMEOUT_MS: c_int = 155;
const CURLOPT_CONNECTTIMEOUT_MS: c_int = 156;
const CURLOPT_NOSIGNAL: c_int = 99;
const CURLOPT_SSL_VERIFYPEER: c_int = 64;
const CURLOPT_SSL_VERIFYHOST: c_int = 81;
const CURLINFO_RESPONSE_CODE: c_int = 0x0020_0002;

struct CurlApi {
    _lib: sys::SharedLib,
    easy_init: unsafe extern "C" fn() -> *mut c_void,
    easy_cleanup: unsafe extern "C" fn(*mut c_void),
    easy_perform: unsafe extern "C" fn(*mut c_void) -> c_int,
    easy_setopt_ptr: unsafe extern "C" fn(*mut c_void, c_int, *const c_void) -> c_int,
    easy_setopt_long: unsafe extern "C" fn(*mut c_void, c_int, c_long) -> c_int,
    easy_getinfo_long: unsafe extern "C" fn(*mut c_void, c_int, *mut c_long) -> c_int,
    slist_append: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    slist_free_all: unsafe extern "C" fn(*mut c_void),
}

// SAFETY: libcurl function pointers loaded via dlopen are thread-safe to invoke.
unsafe impl Send for CurlApi {}
unsafe impl Sync for CurlApi {}

fn curl() -> Option<&'static CurlApi> {
    static API: OnceLock<Option<CurlApi>> = OnceLock::new();
    API.get_or_init(|| {
        let lib = sys::SharedLib::open_any(&["libcurl.so.4", "libcurl.so"]).ok()?;
        unsafe {
            if let Some(init_global) = lib.sym::<unsafe extern "C" fn(c_long) -> c_int>("curl_global_init") {
                init_global(3); // CURL_GLOBAL_ALL
            }
            Some(CurlApi {
                easy_init: lib.sym("curl_easy_init")?,
                easy_cleanup: lib.sym("curl_easy_cleanup")?,
                easy_perform: lib.sym("curl_easy_perform")?,
                easy_setopt_ptr: lib.sym("curl_easy_setopt")?,
                easy_setopt_long: lib.sym("curl_easy_setopt")?,
                easy_getinfo_long: lib.sym("curl_easy_getinfo")?,
                slist_append: lib.sym("curl_slist_append")?,
                slist_free_all: lib.sym("curl_slist_free_all")?,
                _lib: lib,
            })
        }
    })
    .as_ref()
}

unsafe extern "C" fn write_cb(
    ptr: *const u8,
    size: usize,
    nmemb: usize,
    userdata: *mut c_void,
) -> usize {
    let total = size.saturating_mul(nmemb);
    if !ptr.is_null() && !userdata.is_null() && total > 0 {
        let buf = &mut *(userdata as *mut Vec<u8>);
        buf.extend_from_slice(std::slice::from_raw_parts(ptr, total));
    }
    total
}

enum Handle {
    Session {
        user_agent: String,
        connect_timeout_ms: i32,
        receive_timeout_ms: i32,
    },
    Connect {
        user_agent: String,
        host: String,
        port: u16,
        connect_timeout_ms: i32,
        receive_timeout_ms: i32,
    },
    Request(RequestState),
}

struct RequestState {
    user_agent: String,
    host: String,
    port: u16,
    is_https: bool,
    verb: String,
    path: String,
    req_headers: Vec<String>,
    connect_timeout_ms: i32,
    receive_timeout_ms: i32,
    sent_ok: bool,
    status_code: u32,
    raw_headers: String,
    header_map: HashMap<String, String>,
    body: Vec<u8>,
    read_pos: usize,
}

static NEXT_H: AtomicUsize = AtomicUsize::new(0x0090_0000);

fn handles() -> &'static Mutex<HashMap<usize, Handle>> {
    static MAP: OnceLock<Mutex<HashMap<usize, Handle>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn alloc_handle(h: Handle) -> usize {
    let id = NEXT_H.fetch_add(4, Ordering::Relaxed);
    handles().lock().unwrap().insert(id, h);
    id
}

pub extern "win64" fn winhttp_open(
    agent: *const u16,
    _access_type: u32,
    _proxy: *const u16,
    _proxy_bypass: *const u16,
    _flags: u32,
) -> usize {
    let user_agent = unsafe { k32::utf16_to_string(agent) }.unwrap_or_else(|| "WinHTTP/1.0".into());
    alloc_handle(Handle::Session {
        user_agent,
        connect_timeout_ms: 15_000,
        receive_timeout_ms: 30_000,
    })
}

pub extern "win64" fn winhttp_connect(
    h_session: usize,
    server_name: *const u16,
    server_port: u16,
    _reserved: u32,
) -> usize {
    let Some(host) = (unsafe { k32::utf16_to_string(server_name) }) else {
        return 0;
    };
    let (user_agent, connect_timeout_ms, receive_timeout_ms) = {
        let map = handles().lock().unwrap();
        match map.get(&h_session) {
            Some(Handle::Session {
                user_agent,
                connect_timeout_ms,
                receive_timeout_ms,
            }) => (user_agent.clone(), *connect_timeout_ms, *receive_timeout_ms),
            _ => ("WinHTTP/1.0".into(), 15_000, 30_000),
        }
    };
    alloc_handle(Handle::Connect {
        user_agent,
        host,
        port: server_port,
        connect_timeout_ms,
        receive_timeout_ms,
    })
}

pub extern "win64" fn winhttp_open_request(
    h_connect: usize,
    verb: *const u16,
    object_name: *const u16,
    _version: *const u16,
    _referrer: *const u16,
    _accept_types: *const *const u16,
    flags: u32,
) -> usize {
    let (user_agent, host, port, connect_timeout_ms, receive_timeout_ms) = {
        let map = handles().lock().unwrap();
        match map.get(&h_connect) {
            Some(Handle::Connect {
                user_agent,
                host,
                port,
                connect_timeout_ms,
                receive_timeout_ms,
            }) => (
                user_agent.clone(),
                host.clone(),
                *port,
                *connect_timeout_ms,
                *receive_timeout_ms,
            ),
            _ => return 0,
        }
    };
    let verb = unsafe { k32::utf16_to_string(verb) }
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "GET".into());
    let mut path = unsafe { k32::utf16_to_string(object_name) }.unwrap_or_else(|| "/".into());
    if !path.starts_with('/') {
        path.insert(0, '/');
    }
    let is_https = (flags & WINHTTP_FLAG_SECURE) != 0 || port == 443;
    let port = if port == 0 {
        if is_https { 443 } else { 80 }
    } else {
        port
    };
    alloc_handle(Handle::Request(RequestState {
        user_agent,
        host,
        port,
        is_https,
        verb,
        path,
        req_headers: Vec::new(),
        connect_timeout_ms,
        receive_timeout_ms,
        sent_ok: false,
        status_code: 0,
        raw_headers: String::new(),
        header_map: HashMap::new(),
        body: Vec::new(),
        read_pos: 0,
    }))
}

fn read_u16_n(ptr: *const u16, len: u32) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    if len == u32::MAX || len == 0 {
        return unsafe { k32::utf16_to_string(ptr) };
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr, len as usize) };
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    Some(String::from_utf16_lossy(&slice[..end]))
}

pub extern "win64" fn winhttp_add_request_headers(
    h_request: usize,
    headers: *const u16,
    headers_len: u32,
    _modifiers: u32,
) -> i32 {
    let Some(text) = read_u16_n(headers, headers_len) else {
        return 1;
    };
    let mut map = handles().lock().unwrap();
    if let Some(Handle::Request(req)) = map.get_mut(&h_request) {
        for line in text.split('\n') {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                req.req_headers.push(trimmed.to_string());
            }
        }
        return 1;
    }
    0
}

pub extern "win64" fn winhttp_send_request(
    h_request: usize,
    extra_headers: *const u16,
    extra_headers_len: u32,
    optional: *const u8,
    optional_len: u32,
    _total_len: u32,
    _context: usize,
) -> i32 {
    let Some(api) = curl() else {
        k32::set_last_error(ERROR_WINHTTP_CANNOT_CONNECT);
        return 0;
    };

    let (url, verb, user_agent, headers, connect_ms, recv_ms) = {
        let mut map = handles().lock().unwrap();
        let Some(Handle::Request(req)) = map.get_mut(&h_request) else {
            return 0;
        };
        if let Some(extra) = read_u16_n(extra_headers, extra_headers_len) {
            for line in extra.split('\n') {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    req.req_headers.push(trimmed.to_string());
                }
            }
        }
        let scheme = if req.is_https { "https" } else { "http" };
        let default_port = if req.is_https { 443 } else { 80 };
        let url = if req.port == default_port {
            format!("{scheme}://{}{}", req.host, req.path)
        } else {
            format!("{scheme}://{}:{}{}", req.host, req.port, req.path)
        };
        (
            url,
            req.verb.clone(),
            req.user_agent.clone(),
            req.req_headers.clone(),
            req.connect_timeout_ms,
            req.receive_timeout_ms,
        )
    };

    let post_body: Vec<u8> = if !optional.is_null() && optional_len > 0 {
        unsafe { std::slice::from_raw_parts(optional, optional_len as usize) }.to_vec()
    } else {
        Vec::new()
    };

    let mut resp_body: Vec<u8> = Vec::new();
    let mut resp_hdr_bytes: Vec<u8> = Vec::new();
    let mut status_code: c_long = 0;

    let ok = unsafe {
        let easy = (api.easy_init)();
        if easy.is_null() {
            false
        } else {
            let c_url = CString::new(url).unwrap_or_else(|_| CString::new("https://localhost/").unwrap());
            let c_verb = CString::new(verb).unwrap_or_else(|_| CString::new("GET").unwrap());
            let c_ua = CString::new(user_agent).unwrap_or_else(|_| CString::new("WinHTTP/1.0").unwrap());
            let c_enc = CString::new("").unwrap();

            (api.easy_setopt_ptr)(easy, CURLOPT_URL, c_url.as_ptr() as *const c_void);
            (api.easy_setopt_ptr)(easy, CURLOPT_CUSTOMREQUEST, c_verb.as_ptr() as *const c_void);
            (api.easy_setopt_ptr)(easy, CURLOPT_USERAGENT, c_ua.as_ptr() as *const c_void);
            (api.easy_setopt_ptr)(easy, CURLOPT_ACCEPT_ENCODING, c_enc.as_ptr() as *const c_void);
            (api.easy_setopt_long)(easy, CURLOPT_FOLLOWLOCATION, 1);
            (api.easy_setopt_long)(easy, CURLOPT_NOSIGNAL, 1);
            (api.easy_setopt_long)(easy, CURLOPT_SSL_VERIFYPEER, 1);
            (api.easy_setopt_long)(easy, CURLOPT_SSL_VERIFYHOST, 2);
            if connect_ms > 0 {
                (api.easy_setopt_long)(easy, CURLOPT_CONNECTTIMEOUT_MS, connect_ms as c_long);
            }
            if recv_ms > 0 {
                (api.easy_setopt_long)(easy, CURLOPT_TIMEOUT_MS, recv_ms as c_long);
            }
            (api.easy_setopt_ptr)(easy, CURLOPT_WRITEFUNCTION, write_cb as *const c_void);
            (api.easy_setopt_ptr)(easy, CURLOPT_WRITEDATA, &mut resp_body as *mut Vec<u8> as *const c_void);
            (api.easy_setopt_ptr)(easy, CURLOPT_HEADERFUNCTION, write_cb as *const c_void);
            (api.easy_setopt_ptr)(easy, CURLOPT_HEADERDATA, &mut resp_hdr_bytes as *mut Vec<u8> as *const c_void);

            if !post_body.is_empty() {
                (api.easy_setopt_ptr)(easy, CURLOPT_POSTFIELDS, post_body.as_ptr() as *const c_void);
                (api.easy_setopt_long)(easy, CURLOPT_POSTFIELDSIZE, post_body.len() as c_long);
            }

            let mut slist: *mut c_void = std::ptr::null_mut();
            let mut c_hdrs = Vec::with_capacity(headers.len());
            for h in &headers {
                if let Ok(ch) = CString::new(h.as_str()) {
                    slist = (api.slist_append)(slist, ch.as_ptr());
                    c_hdrs.push(ch);
                }
            }
            if !slist.is_null() {
                (api.easy_setopt_ptr)(easy, CURLOPT_HTTPHEADER, slist);
            }

            let rc = (api.easy_perform)(easy);
            if rc == 0 {
                (api.easy_getinfo_long)(easy, CURLINFO_RESPONSE_CODE, &mut status_code);
            }
            if !slist.is_null() {
                (api.slist_free_all)(slist);
            }
            (api.easy_cleanup)(easy);
            rc == 0
        }
    };

    if !ok {
        k32::set_last_error(ERROR_WINHTTP_CANNOT_CONNECT);
        return 0;
    }

    let raw_headers = String::from_utf8_lossy(&resp_hdr_bytes).into_owned();
    let mut header_map = HashMap::new();
    for line in raw_headers.lines() {
        let line = line.trim_end_matches('\r');
        if let Some((k, v)) = line.split_once(':') {
            header_map.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let mut map = handles().lock().unwrap();
    if let Some(Handle::Request(req)) = map.get_mut(&h_request) {
        req.sent_ok = true;
        req.status_code = status_code as u32;
        req.raw_headers = raw_headers;
        req.header_map = header_map;
        req.body = resp_body;
        req.read_pos = 0;
        1
    } else {
        0
    }
}

pub extern "win64" fn winhttp_receive_response(h_request: usize, _reserved: *mut c_void) -> i32 {
    let map = handles().lock().unwrap();
    match map.get(&h_request) {
        Some(Handle::Request(req)) if req.sent_ok => 1,
        _ => {
            k32::set_last_error(ERROR_WINHTTP_CANNOT_CONNECT);
            0
        }
    }
}

pub extern "win64" fn winhttp_query_headers(
    h_request: usize,
    info_level: u32,
    name: *const u16,
    buffer: *mut u8,
    buffer_len: *mut u32,
    _index: *mut u32,
) -> i32 {
    if buffer_len.is_null() {
        return 0;
    }
    let map = handles().lock().unwrap();
    let Some(Handle::Request(req)) = map.get(&h_request) else {
        return 0;
    };

    let query_id = info_level & !WINHTTP_QUERY_MODIFIER_MASK;
    let as_number = (info_level & WINHTTP_QUERY_FLAG_NUMBER) != 0;

    let value: Option<String> = match query_id {
        19 => Some(req.status_code.to_string()), // WINHTTP_QUERY_STATUS_CODE
        5 => req
            .header_map
            .get("content-length")
            .cloned()
            .or_else(|| Some(req.body.len().to_string())),
        1 => req.header_map.get("content-type").cloned(),
        11 => req.header_map.get("last-modified").cloned(),
        33 => req.header_map.get("location").cloned(),
        54 => req.header_map.get("etag").cloned(),
        21 | 22 => Some(req.raw_headers.clone()), // RAW_HEADERS / RAW_HEADERS_CRLF
        65535 => {
            let key = unsafe { k32::utf16_to_string(name) }
                .unwrap_or_default()
                .to_ascii_lowercase();
            req.header_map.get(&key).cloned()
        }
        _ => None,
    };

    let Some(val) = value else {
        k32::set_last_error(ERROR_WINHTTP_HEADER_NOT_FOUND);
        return 0;
    };

    let cap = unsafe { buffer_len.read_unaligned() };
    if as_number {
        let num = val.trim().parse::<u32>().unwrap_or(0);
        if buffer.is_null() || cap < 4 {
            unsafe { buffer_len.write_unaligned(4) };
            k32::set_last_error(ERROR_INSUFFICIENT_BUFFER);
            return 0;
        }
        unsafe {
            (buffer as *mut u32).write_unaligned(num);
            buffer_len.write_unaligned(4);
        }
        return 1;
    }

    let units: Vec<u16> = val.encode_utf16().collect();
    let needed = ((units.len() + 1) * 2) as u32;
    if buffer.is_null() || cap < needed {
        unsafe { buffer_len.write_unaligned(needed) };
        k32::set_last_error(ERROR_INSUFFICIENT_BUFFER);
        return 0;
    }
    unsafe {
        let dst = buffer as *mut u16;
        for (i, &u) in units.iter().enumerate() {
            dst.add(i).write_unaligned(u);
        }
        dst.add(units.len()).write_unaligned(0);
        buffer_len.write_unaligned((units.len() * 2) as u32);
    }
    1
}

pub extern "win64" fn winhttp_query_data_available(
    h_request: usize,
    out_avail: *mut u32,
) -> i32 {
    let map = handles().lock().unwrap();
    let Some(Handle::Request(req)) = map.get(&h_request) else {
        return 0;
    };
    let rem = req.body.len().saturating_sub(req.read_pos) as u32;
    if !out_avail.is_null() {
        unsafe { out_avail.write_unaligned(rem) };
    }
    1
}

pub extern "win64" fn winhttp_read_data(
    h_request: usize,
    buffer: *mut u8,
    to_read: u32,
    bytes_read: *mut u32,
) -> i32 {
    let mut map = handles().lock().unwrap();
    let Some(Handle::Request(req)) = map.get_mut(&h_request) else {
        return 0;
    };
    let rem = req.body.len().saturating_sub(req.read_pos);
    let n = rem.min(to_read as usize);
    if n > 0 && !buffer.is_null() {
        unsafe {
            std::ptr::copy_nonoverlapping(req.body.as_ptr().add(req.read_pos), buffer, n);
        }
        req.read_pos += n;
    }
    if !bytes_read.is_null() {
        unsafe { bytes_read.write_unaligned(n as u32) };
    }
    1
}

pub extern "win64" fn winhttp_close_handle(h: usize) -> i32 {
    handles().lock().unwrap().remove(&h);
    1
}

pub extern "win64" fn winhttp_set_timeouts(
    h: usize,
    _resolve: i32,
    connect: i32,
    _send: i32,
    receive: i32,
) -> i32 {
    let mut map = handles().lock().unwrap();
    match map.get_mut(&h) {
        Some(Handle::Session {
            connect_timeout_ms,
            receive_timeout_ms,
            ..
        }) => {
            if connect > 0 {
                *connect_timeout_ms = connect;
            }
            if receive > 0 {
                *receive_timeout_ms = receive;
            }
            1
        }
        Some(Handle::Request(req)) => {
            if connect > 0 {
                req.connect_timeout_ms = connect;
            }
            if receive > 0 {
                req.receive_timeout_ms = receive;
            }
            1
        }
        _ => 1,
    }
}

pub extern "win64" fn winhttp_query_auth_schemes(
    _h_request: usize,
    supported: *mut u32,
    first: *mut u32,
    target: *mut u32,
) -> i32 {
    unsafe {
        if !supported.is_null() {
            supported.write_unaligned(0);
        }
        if !first.is_null() {
            first.write_unaligned(0);
        }
        if !target.is_null() {
            target.write_unaligned(0);
        }
    }
    1
}
