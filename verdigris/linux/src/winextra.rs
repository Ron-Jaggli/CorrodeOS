//! Additional Win32 / COM / WinHTTP / Crypto / Shell / User32 / Kernel32
//! compatibility translations for Warframe (`Launcher.exe` and `Warframe.x64.exe`)
//! and Steam's `d3ddriverquery64.exe`.

use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::sync::{Condvar, Mutex, OnceLock};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::{k32, modules, process};
use crate::translate::{Category, Export, Translation};

const S_OK: i32 = 0;
const E_NOINTERFACE: i32 = 0x8000_4002_u32 as i32;

static NEXT_FAKE_HANDLE: AtomicUsize = AtomicUsize::new(0x0080_0000);

fn next_handle() -> usize {
    NEXT_FAKE_HANDLE.fetch_add(4, Ordering::Relaxed)
}

unsafe fn write_u16_str(dst: *mut u16, cap: u32, s: &str) -> u32 {
    let units: Vec<u16> = s.encode_utf16().collect();
    if dst.is_null() || cap == 0 {
        return (units.len() + 1) as u32;
    }
    let copy_len = units.len().min((cap as usize).saturating_sub(1));
    for (i, &u) in units[..copy_len].iter().enumerate() {
        dst.add(i).write_unaligned(u);
    }
    dst.add(copy_len).write_unaligned(0);
    copy_len as u32
}

unsafe fn write_u8_str(dst: *mut u8, cap: u32, s: &str) -> u32 {
    let bytes = s.as_bytes();
    if dst.is_null() || cap == 0 {
        return (bytes.len() + 1) as u32;
    }
    let copy_len = bytes.len().min((cap as usize).saturating_sub(1));
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, copy_len);
    dst.add(copy_len).write(0);
    copy_len as u32
}

// ------------------------------------------------------------------ d3d12 #101

pub extern "win64" fn d3d12_get_interface(
    _rclsid: *const c_void,
    _riid: *const c_void,
    ppv: *mut *mut c_void,
) -> i32 {
    if !ppv.is_null() {
        unsafe { *ppv = std::ptr::null_mut() };
    }
    E_NOINTERFACE
}

// ---------------------------------------------------------------- oleaut32.dll

pub extern "win64" fn sys_alloc_string(psz: *const u16) -> *mut u16 {
    if psz.is_null() {
        return std::ptr::null_mut();
    }
    let mut len = 0usize;
    unsafe {
        while psz.add(len).read_unaligned() != 0 {
            len += 1;
        }
    }
    let byte_len = len * 2;
    let raw = process::allocate(4 + byte_len + 2, true);
    if raw.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        (raw as *mut u32).write_unaligned(byte_len as u32);
        let body = raw.add(4) as *mut u16;
        for i in 0..len {
            body.add(i).write_unaligned(psz.add(i).read_unaligned());
        }
        body.add(len).write_unaligned(0);
        body
    }
}

pub extern "win64" fn sys_free_string(_bstr: *mut u16) {}

pub extern "win64" fn variant_init(pvarg: *mut u8) {
    if !pvarg.is_null() {
        unsafe { std::ptr::write_bytes(pvarg, 0, 24) };
    }
}

pub extern "win64" fn variant_clear(pvarg: *mut u8) -> i32 {
    if !pvarg.is_null() {
        unsafe { std::ptr::write_bytes(pvarg, 0, 24) };
    }
    S_OK
}

pub extern "win64" fn variant_copy(pvarg_dest: *mut u8, pvarg_src: *const u8) -> i32 {
    if !pvarg_dest.is_null() && !pvarg_src.is_null() {
        unsafe { std::ptr::copy(pvarg_src, pvarg_dest, 24) };
    }
    S_OK
}

// ---------------------------------------------------------- PE .rsrc loader

unsafe fn pe_rsrc_base(h_module: usize) -> Option<(usize, usize)> {
    let base = if h_module == 0 {
        modules::get_module_handle_by_name(None)?
    } else {
        h_module
    };
    if base == 0 {
        return None;
    }
    let dos = base as *const u8;
    if (dos as *const u16).read_unaligned() != 0x5A4D {
        return None;
    }
    let pe_off = (dos.add(0x3C) as *const u32).read_unaligned() as usize;
    let pe = dos.add(pe_off);
    if (pe as *const u32).read_unaligned() != 0x0000_4550 {
        return None;
    }
    let opt = pe.add(24);
    let magic = (opt as *const u16).read_unaligned();
    let dd_off = match magic {
        0x20B => 112, // PE32+
        0x10B => 96,  // PE32
        _ => return None,
    };
    // Resource Table is DataDirectory[2]
    let rsrc_rva = (opt.add(dd_off + 2 * 8) as *const u32).read_unaligned() as usize;
    let rsrc_size = (opt.add(dd_off + 2 * 8 + 4) as *const u32).read_unaligned() as usize;
    if rsrc_rva == 0 || rsrc_size == 0 {
        return None;
    }
    Some((base, base + rsrc_rva))
}

unsafe fn find_rsrc_entry(rsrc_base: usize, dir_off: usize, key: usize) -> Option<u32> {
    let dir = (rsrc_base + dir_off) as *const u8;
    let num_named = (dir.add(12) as *const u16).read_unaligned() as usize;
    let num_id = (dir.add(14) as *const u16).read_unaligned() as usize;
    let entries = dir.add(16);

    if key <= 0xFFFF {
        let target_id = key as u32;
        for i in num_named..(num_named + num_id) {
            let e = entries.add(i * 8);
            let name_or_id = (e as *const u32).read_unaligned();
            if name_or_id == target_id {
                return Some((e.add(4) as *const u32).read_unaligned());
            }
        }
        return None;
    }

    let wanted = k32::utf16_to_string(key as *const u16)?.to_ascii_uppercase();
    for i in 0..num_named {
        let e = entries.add(i * 8);
        let name_or_id = (e as *const u32).read_unaligned();
        if (name_or_id & 0x8000_0000) == 0 {
            continue;
        }
        let str_ptr = (rsrc_base + (name_or_id & 0x7FFF_FFFF) as usize) as *const u16;
        let len = str_ptr.read_unaligned() as usize;
        let slice = std::slice::from_raw_parts(str_ptr.add(1), len);
        let entry_name = String::from_utf16_lossy(slice).to_ascii_uppercase();
        if entry_name == wanted {
            return Some((e.add(4) as *const u32).read_unaligned());
        }
    }
    None
}

unsafe fn find_rsrc_lang(rsrc_base: usize, dir_off: usize, lang: u16) -> Option<u32> {
    let dir = (rsrc_base + dir_off) as *const u8;
    let num_named = (dir.add(12) as *const u16).read_unaligned() as usize;
    let num_id = (dir.add(14) as *const u16).read_unaligned() as usize;
    let total = num_named + num_id;
    if total == 0 {
        return None;
    }
    let entries = dir.add(16);
    if lang != 0 {
        for i in num_named..total {
            let e = entries.add(i * 8);
            let id = (e as *const u32).read_unaligned();
            if id == lang as u32 {
                return Some((e.add(4) as *const u32).read_unaligned());
            }
        }
    }
    Some((entries.add(4) as *const u32).read_unaligned())
}

pub extern "win64" fn find_resource_ex_w(
    h_module: usize,
    lp_type: usize,
    lp_name: usize,
    w_language: u16,
) -> usize {
    unsafe {
        let Some((_base, rsrc_base)) = pe_rsrc_base(h_module) else {
            return 0;
        };
        let Some(type_off) = find_rsrc_entry(rsrc_base, 0, lp_type) else {
            return 0;
        };
        if (type_off & 0x8000_0000) == 0 {
            return 0;
        }
        let Some(name_off) = find_rsrc_entry(rsrc_base, (type_off & 0x7FFF_FFFF) as usize, lp_name)
        else {
            return 0;
        };
        if (name_off & 0x8000_0000) == 0 {
            return 0;
        }
        let Some(data_off) = find_rsrc_lang(rsrc_base, (name_off & 0x7FFF_FFFF) as usize, w_language)
        else {
            return 0;
        };
        if (data_off & 0x8000_0000) != 0 {
            return 0;
        }
        rsrc_base + data_off as usize
    }
}

pub extern "win64" fn find_resource_w(h_module: usize, lp_name: usize, lp_type: usize) -> usize {
    find_resource_ex_w(h_module, lp_type, lp_name, 0)
}

pub extern "win64" fn sizeof_resource(_h_module: usize, h_res_info: usize) -> u32 {
    if h_res_info == 0 {
        return 0;
    }
    unsafe { ((h_res_info as *const u8).add(4) as *const u32).read_unaligned() }
}

pub extern "win64" fn load_resource(h_module: usize, h_res_info: usize) -> usize {
    if h_res_info == 0 {
        return 0;
    }
    unsafe {
        let base = if h_module == 0 {
            match modules::get_module_handle_by_name(None) {
                Some(b) => b,
                None => return 0,
            }
        } else {
            h_module
        };
        let data_rva = (h_res_info as *const u32).read_unaligned() as usize;
        base + data_rva
    }
}

pub extern "win64" fn lock_resource(h_res_data: usize) -> usize {
    h_res_data
}

// ------------------------------------------------------------ Real IOCP queue

struct IocpEntry {
    bytes: u32,
    key: usize,
    overlapped: usize,
}

struct IocpQueue {
    inner: Mutex<VecDeque<IocpEntry>>,
    cv: Condvar,
}

fn iocp_table() -> &'static Mutex<HashMap<usize, std::sync::Arc<IocpQueue>>> {
    static TABLE: OnceLock<Mutex<HashMap<usize, std::sync::Arc<IocpQueue>>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub extern "win64" fn create_io_completion_port(
    _file_handle: usize,
    existing_port: usize,
    _completion_key: usize,
    _num_threads: u32,
) -> usize {
    if existing_port != 0 {
        return existing_port;
    }
    let handle = next_handle();
    let q = std::sync::Arc::new(IocpQueue {
        inner: Mutex::new(VecDeque::new()),
        cv: Condvar::new(),
    });
    iocp_table().lock().unwrap().insert(handle, q);
    handle
}

pub extern "win64" fn post_queued_completion_status(
    port: usize,
    bytes: u32,
    key: usize,
    overlapped: usize,
) -> i32 {
    let q = { iocp_table().lock().unwrap().get(&port).cloned() };
    let Some(q) = q else {
        return 0;
    };
    let mut guard = q.inner.lock().unwrap();
    guard.push_back(IocpEntry {
        bytes,
        key,
        overlapped,
    });
    q.cv.notify_one();
    1
}

pub extern "win64" fn get_queued_completion_status(
    port: usize,
    out_bytes: *mut u32,
    out_key: *mut usize,
    out_overlapped: *mut usize,
    timeout_ms: u32,
) -> i32 {
    let q = { iocp_table().lock().unwrap().get(&port).cloned() };
    let Some(q) = q else {
        if !out_overlapped.is_null() {
            unsafe { out_overlapped.write_unaligned(0) };
        }
        return 0;
    };
    let mut guard = q.inner.lock().unwrap();
    let entry = if let Some(e) = guard.pop_front() {
        Some(e)
    } else if timeout_ms == 0 {
        None
    } else if timeout_ms == u32::MAX {
        loop {
            guard = q.cv.wait(guard).unwrap();
            if let Some(e) = guard.pop_front() {
                break Some(e);
            }
        }
    } else {
        let (mut g, _) = q
            .cv
            .wait_timeout(guard, Duration::from_millis(timeout_ms as u64))
            .unwrap();
        g.pop_front()
    };
    match entry {
        Some(e) => {
            unsafe {
                if !out_bytes.is_null() {
                    out_bytes.write_unaligned(e.bytes);
                }
                if !out_key.is_null() {
                    out_key.write_unaligned(e.key);
                }
                if !out_overlapped.is_null() {
                    out_overlapped.write_unaligned(e.overlapped);
                }
            }
            1
        }
        None => {
            if !out_overlapped.is_null() {
                unsafe { out_overlapped.write_unaligned(0) };
            }
            0
        }
    }
}

// ------------------------------------------ Overlapped I/O & Alertable APCs

struct ApcItem {
    routine: extern "win64" fn(u32, u32, *mut u8),
    err: u32,
    bytes: u32,
    overlapped: *mut u8,
}

thread_local! {
    static APC_QUEUE: std::cell::RefCell<VecDeque<ApcItem>> = const { std::cell::RefCell::new(VecDeque::new()) };
}

pub fn drain_apcs() -> bool {
    let mut ran = false;
    loop {
        let next = APC_QUEUE.with(|q| q.borrow_mut().pop_front());
        let Some(item) = next else {
            break;
        };
        ran = true;
        (item.routine)(item.err, item.bytes, item.overlapped);
    }
    ran
}

pub unsafe extern "win64" fn read_file_ex(
    handle: isize,
    buffer: *mut u8,
    len: u32,
    overlapped: *mut u8,
    completion: usize,
) -> i32 {
    if overlapped.is_null() {
        k32::set_last_error(87);
        return 0;
    }
    let lo = unsafe { (overlapped.add(16) as *const u32).read_unaligned() } as u64;
    let hi = unsafe { (overlapped.add(20) as *const u32).read_unaligned() } as u64;
    let offset = lo | (hi << 32);
    let into = if len == 0 {
        &mut [][..]
    } else {
        unsafe { std::slice::from_raw_parts_mut(buffer, len as usize) }
    };
    let (err, got) = match k32::pread_handle(handle, offset, into) {
        Ok(n) => (0u32, n as u32),
        Err(code) => {
            k32::set_last_error(code);
            return 0;
        }
    };
    unsafe {
        (overlapped.add(0) as *mut usize).write_unaligned(err as usize);
        (overlapped.add(8) as *mut usize).write_unaligned(got as usize);
    }
    if completion != 0 {
        let routine: extern "win64" fn(u32, u32, *mut u8) = unsafe { std::mem::transmute(completion) };
        APC_QUEUE.with(|q| {
            q.borrow_mut().push_back(ApcItem {
                routine,
                err,
                bytes: got,
                overlapped,
            });
        });
    }
    k32::set_last_error(0);
    1
}

pub unsafe extern "win64" fn write_file_ex(
    handle: isize,
    buffer: *const u8,
    len: u32,
    overlapped: *mut u8,
    completion: usize,
) -> i32 {
    if overlapped.is_null() {
        k32::set_last_error(87);
        return 0;
    }
    let lo = unsafe { (overlapped.add(16) as *const u32).read_unaligned() } as u64;
    let hi = unsafe { (overlapped.add(20) as *const u32).read_unaligned() } as u64;
    let offset = lo | (hi << 32);
    let data = if len == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(buffer, len as usize) }
    };
    let (err, put) = match k32::pwrite_handle(handle, offset, data) {
        Ok(n) => (0u32, n as u32),
        Err(code) => {
            k32::set_last_error(code);
            return 0;
        }
    };
    unsafe {
        (overlapped.add(0) as *mut usize).write_unaligned(err as usize);
        (overlapped.add(8) as *mut usize).write_unaligned(put as usize);
    }
    if completion != 0 {
        let routine: extern "win64" fn(u32, u32, *mut u8) = unsafe { std::mem::transmute(completion) };
        APC_QUEUE.with(|q| {
            q.borrow_mut().push_back(ApcItem {
                routine,
                err,
                bytes: put,
                overlapped,
            });
        });
    }
    k32::set_last_error(0);
    1
}

pub unsafe extern "win64" fn get_overlapped_result(
    _handle: isize,
    overlapped: *const u8,
    out_bytes: *mut u32,
    _wait: i32,
) -> i32 {
    if overlapped.is_null() {
        return 0;
    }
    let bytes = unsafe { (overlapped.add(8) as *const usize).read_unaligned() } as u32;
    if !out_bytes.is_null() {
        unsafe { out_bytes.write_unaligned(bytes) };
    }
    1
}

// ---------------------------------------------------------------- kernel32.dll

pub extern "win64" fn stub_zero() -> usize {
    0
}

pub extern "win64" fn stub_one() -> usize {
    1
}

pub extern "win64" fn stub_void() {}

pub extern "win64" fn stub_handle() -> usize {
    next_handle()
}

pub extern "win64" fn stub_not_impl() -> usize {
    k32::set_last_error(120); // ERROR_CALL_NOT_IMPLEMENTED
    0
}

pub extern "win64" fn activate_act_ctx(_h_act_ctx: usize, cookie: *mut usize) -> i32 {
    if !cookie.is_null() {
        unsafe { cookie.write_unaligned(1) };
    }
    1
}

pub extern "win64" fn create_event_ex_w(
    attrs: usize,
    name: *const u16,
    flags: u32,
    _desired_access: u32,
) -> isize {
    let manual_reset = if (flags & 1) != 0 { 1 } else { 0 };
    let initial_state = if (flags & 2) != 0 { 1 } else { 0 };
    process::create_event_w(attrs, manual_reset, initial_state, name)
}

pub extern "win64" fn create_waitable_timer_w(
    attrs: usize,
    manual_reset: i32,
    name: *const u16,
) -> isize {
    process::create_event_w(attrs, manual_reset, 0, name)
}

pub extern "win64" fn set_waitable_timer(
    h_timer: isize,
    p_due_time: *const i64,
    _period_ms: i32,
    _completion_routine: usize,
    _arg: usize,
    _resume: i32,
) -> i32 {
    if h_timer == 0 || h_timer == -1 {
        return 0;
    }
    process::reset_event(h_timer);
    let due_100ns = if p_due_time.is_null() {
        0i64
    } else {
        unsafe { p_due_time.read_unaligned() }
    };
    let nanos: u64 = if due_100ns < 0 {
        ((-due_100ns) as u64).saturating_mul(100)
    } else {
        0
    };
    if nanos == 0 {
        process::set_event(h_timer);
    } else {
        let dur = Duration::from_nanos(nanos.min(10_000_000_000));
        std::thread::spawn(move || {
            std::thread::sleep(dur);
            process::set_event(h_timer);
        });
    }
    1
}

pub extern "win64" fn compare_file_time(ft1: *const u64, ft2: *const u64) -> i32 {
    if ft1.is_null() || ft2.is_null() {
        return 0;
    }
    let a = unsafe { ft1.read_unaligned() };
    let b = unsafe { ft2.read_unaligned() };
    if a < b {
        -1
    } else if a > b {
        1
    } else {
        0
    }
}

pub extern "win64" fn compare_string_w(
    _locale: u32,
    flags: u32,
    s1: *const u16,
    c1: i32,
    s2: *const u16,
    c2: i32,
) -> i32 {
    unsafe fn read_slice(p: *const u16, c: i32) -> Vec<u16> {
        if p.is_null() {
            return Vec::new();
        }
        if c >= 0 {
            (0..c as usize).map(|i| p.add(i).read_unaligned()).collect()
        } else {
            let mut v = Vec::new();
            let mut i = 0;
            loop {
                let ch = p.add(i).read_unaligned();
                if ch == 0 {
                    break;
                }
                v.push(ch);
                i += 1;
            }
            v
        }
    }
    let a = unsafe { read_slice(s1, c1) };
    let b = unsafe { read_slice(s2, c2) };
    let sa = String::from_utf16_lossy(&a);
    let sb = String::from_utf16_lossy(&b);
    let ord = if (flags & 1) != 0 {
        sa.to_lowercase().cmp(&sb.to_lowercase())
    } else {
        sa.cmp(&sb)
    };
    match ord {
        std::cmp::Ordering::Less => 1,
        std::cmp::Ordering::Equal => 2,
        std::cmp::Ordering::Greater => 3,
    }
}

pub extern "win64" fn mul_div(n_number: i32, n_numerator: i32, n_denominator: i32) -> i32 {
    if n_denominator == 0 {
        return -1;
    }
    let prod = (n_number as i64) * (n_numerator as i64);
    let den = n_denominator as i64;
    let rounded = if (prod >= 0) == (den >= 0) {
        (prod + den.abs() / 2) / den
    } else {
        (prod - den.abs() / 2) / den
    };
    rounded as i32
}

pub extern "win64" fn get_user_default_lcid() -> u32 {
    0x0409
}

pub extern "win64" fn get_user_default_lang_id() -> u16 {
    0x0409
}

pub extern "win64" fn get_system_directory_a(buf: *mut u8, size: u32) -> u32 {
    unsafe { write_u8_str(buf, size, "C:\\Windows\\System32") }
}

pub extern "win64" fn get_system_directory_w(buf: *mut u16, size: u32) -> u32 {
    unsafe { write_u16_str(buf, size, "C:\\Windows\\System32") }
}

pub extern "win64" fn get_computer_name_ex_a(
    _name_type: u32,
    buf: *mut u8,
    n_size: *mut u32,
) -> i32 {
    if n_size.is_null() {
        return 0;
    }
    let cap = unsafe { n_size.read_unaligned() };
    let written = unsafe { write_u8_str(buf, cap, "CORRODE") };
    unsafe { n_size.write_unaligned(written) };
    if buf.is_null() || cap <= 7 {
        0
    } else {
        1
    }
}

pub extern "win64" fn get_computer_name_ex_w(
    _name_type: u32,
    buf: *mut u16,
    n_size: *mut u32,
) -> i32 {
    if n_size.is_null() {
        return 0;
    }
    let cap = unsafe { n_size.read_unaligned() };
    let written = unsafe { write_u16_str(buf, cap, "CORRODE") };
    unsafe { n_size.write_unaligned(written) };
    if buf.is_null() || cap <= 7 {
        0
    } else {
        1
    }
}

pub extern "win64" fn get_locale_info_w(
    _locale: u32,
    _lctype: u32,
    buf: *mut u16,
    cch_data: i32,
) -> i32 {
    let val = "en-US";
    if cch_data <= 0 || buf.is_null() {
        return (val.len() + 1) as i32;
    }
    unsafe { write_u16_str(buf, cch_data as u32, val) as i32 + 1 }
}

pub extern "win64" fn get_date_format_w(
    _locale: u32,
    _flags: u32,
    _date: *const c_void,
    _format: *const u16,
    buf: *mut u16,
    cch_date: i32,
) -> i32 {
    let val = "12/09/2026";
    if cch_date <= 0 || buf.is_null() {
        return (val.len() + 1) as i32;
    }
    unsafe { write_u16_str(buf, cch_date as u32, val) as i32 + 1 }
}

pub extern "win64" fn get_time_format_w(
    _locale: u32,
    _flags: u32,
    _time: *const c_void,
    _format: *const u16,
    buf: *mut u16,
    cch_time: i32,
) -> i32 {
    let val = "12:00:00";
    if cch_time <= 0 || buf.is_null() {
        return (val.len() + 1) as i32;
    }
    unsafe { write_u16_str(buf, cch_time as u32, val) as i32 + 1 }
}

pub extern "win64" fn get_currency_format_w(
    _locale: u32,
    _flags: u32,
    _value: *const u16,
    _format: *const c_void,
    buf: *mut u16,
    cch_currency: i32,
) -> i32 {
    let val = "$0.00";
    if cch_currency <= 0 || buf.is_null() {
        return (val.len() + 1) as i32;
    }
    unsafe { write_u16_str(buf, cch_currency as u32, val) as i32 + 1 }
}

pub extern "win64" fn copy_path_w(src: *const u16, dst: *mut u16, cch: u32) -> u32 {
    let s = unsafe { k32::utf16_to_string(src) }.unwrap_or_default();
    unsafe { write_u16_str(dst, cch, &s) }
}

pub extern "win64" fn get_final_path_name_by_handle_w(
    _h_file: usize,
    dst: *mut u16,
    cch: u32,
    _flags: u32,
) -> u32 {
    unsafe { write_u16_str(dst, cch, "C:\\") }
}

pub extern "win64" fn get_drive_type_w(_root: *const u16) -> u32 {
    3 // DRIVE_FIXED
}

pub extern "win64" fn get_volume_path_name_w(
    _file_name: *const u16,
    volume_path_name: *mut u16,
    cch_buffer_length: u32,
) -> i32 {
    unsafe { write_u16_str(volume_path_name, cch_buffer_length, "C:\\") };
    1
}

pub extern "win64" fn get_volume_information_w(
    _root: *const u16,
    vol_name: *mut u16,
    vol_name_size: u32,
    serial: *mut u32,
    max_comp_len: *mut u32,
    fs_flags: *mut u32,
    fs_name: *mut u16,
    fs_name_size: u32,
) -> i32 {
    unsafe {
        if !vol_name.is_null() && vol_name_size > 0 {
            write_u16_str(vol_name, vol_name_size, "Corrode");
        }
        if !serial.is_null() {
            serial.write_unaligned(0x1234_5678);
        }
        if !max_comp_len.is_null() {
            max_comp_len.write_unaligned(255);
        }
        if !fs_flags.is_null() {
            fs_flags.write_unaligned(0x0000_000F);
        }
        if !fs_name.is_null() && fs_name_size > 0 {
            write_u16_str(fs_name, fs_name_size, "NTFS");
        }
    }
    1
}

pub extern "win64" fn get_system_power_status(status: *mut u8) -> i32 {
    if !status.is_null() {
        unsafe {
            std::ptr::write_bytes(status, 0, 12);
            status.write(1); // ACLineStatus = Online
            status.add(1).write(128); // BatteryFlag = No system battery
            status.add(2).write(255); // BatteryLifePercent = Unknown
            (status.add(4) as *mut u32).write_unaligned(u32::MAX);
            (status.add(8) as *mut u32).write_unaligned(u32::MAX);
        }
    }
    1
}

pub extern "win64" fn system_time_to_tz_specific_local_time(
    _tz: *const c_void,
    utc: *const u8,
    local: *mut u8,
) -> i32 {
    if !utc.is_null() && !local.is_null() {
        unsafe { std::ptr::copy(utc, local, 16) };
        1
    } else {
        0
    }
}

pub extern "win64" fn free_library_and_exit_thread(_h_module: usize, exit_code: u32) -> ! {
    process::exit_thread(exit_code)
}

pub extern "win64" fn create_fiber(_stack: usize, _start: usize, _param: usize) -> usize {
    next_handle()
}

thread_local! {
    static IS_FIBER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub extern "win64" fn convert_thread_to_fiber(_param: usize) -> usize {
    IS_FIBER.with(|f| f.set(true));
    next_handle()
}

pub extern "win64" fn convert_fiber_to_thread() -> i32 {
    IS_FIBER.with(|f| f.set(false));
    1
}

pub extern "win64" fn is_thread_a_fiber() -> i32 {
    if IS_FIBER.with(|f| f.get()) { 1 } else { 0 }
}

pub extern "win64" fn set_thread_affinity_mask(_h_thread: usize, mask: usize) -> usize {
    let n = std::thread::available_parallelism()
        .map(|v| v.get())
        .unwrap_or(8)
        .min(63);
    if mask != 0 { mask } else { (1usize << n) - 1 }
}

pub extern "win64" fn terminate_thread(_h_thread: usize, _exit_code: u32) -> i32 {
    1
}

pub extern "win64" fn get_logical_processor_information_ex(
    relationship: u32,
    buf: *mut u8,
    returned_len: *mut u32,
) -> i32 {
    if returned_len.is_null() {
        k32::set_last_error(87);
        return 0;
    }
    let logical = std::thread::available_parallelism()
        .map(|v| v.get())
        .unwrap_or(8)
        .min(64);
    let smt = logical >= 2 && logical % 2 == 0;
    let cores = if smt { logical / 2 } else { logical };
    let all_mask: u64 = if logical >= 64 {
        u64::MAX
    } else {
        (1u64 << logical) - 1
    };

    let want_cores = relationship == 0 || relationship == 0xFFFF;
    let want_pkg = relationship == 3 || relationship == 0xFFFF;
    let want_group = relationship == 4 || relationship == 0xFFFF;

    let mut total: u32 = 0;
    if want_cores {
        total += (cores as u32) * 48;
    }
    if want_pkg {
        total += 48;
    }
    if want_group {
        total += 80;
    }
    if total == 0 {
        unsafe { returned_len.write_unaligned(0) };
        return 1;
    }

    let cap = unsafe { returned_len.read_unaligned() };
    unsafe { returned_len.write_unaligned(total) };
    if buf.is_null() || cap < total {
        k32::set_last_error(122); // ERROR_INSUFFICIENT_BUFFER
        return 0;
    }

    unsafe {
        std::ptr::write_bytes(buf, 0, total as usize);
        let mut off = 0usize;

        if want_cores {
            for c in 0..cores {
                let p = buf.add(off);
                (p as *mut u32).write_unaligned(0); // RelationProcessorCore
                (p.add(4) as *mut u32).write_unaligned(48);
                p.add(8).write(if smt { 1 } else { 0 }); // LTP_PC_SMT
                (p.add(30) as *mut u16).write_unaligned(1); // GroupCount
                let mask: u64 = if smt {
                    0b11u64 << (c * 2)
                } else {
                    1u64 << c
                };
                (p.add(32) as *mut u64).write_unaligned(mask);
                off += 48;
            }
        }
        if want_pkg {
            let p = buf.add(off);
            (p as *mut u32).write_unaligned(3); // RelationProcessorPackage
            (p.add(4) as *mut u32).write_unaligned(48);
            (p.add(30) as *mut u16).write_unaligned(1); // GroupCount
            (p.add(32) as *mut u64).write_unaligned(all_mask);
            off += 48;
        }
        if want_group {
            let p = buf.add(off);
            (p as *mut u32).write_unaligned(4); // RelationGroup
            (p.add(4) as *mut u32).write_unaligned(80);
            (p.add(8) as *mut u16).write_unaligned(1); // MaximumGroupCount
            (p.add(10) as *mut u16).write_unaligned(1); // ActiveGroupCount
            p.add(32).write(logical as u8); // MaximumProcessorCount
            p.add(33).write(logical as u8); // ActiveProcessorCount
            (p.add(72) as *mut u64).write_unaligned(all_mask);
        }
    }
    1
}

fn split_win_cmdline(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => in_quotes = !in_quotes,
            ' ' | '\t' if !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn win_path_to_host(raw: &str) -> std::path::PathBuf {
    let s = raw.trim().replace('\\', "/");
    if let Some(rest) = s.strip_prefix("Z:/").or_else(|| s.strip_prefix("z:/")) {
        return std::path::PathBuf::from(format!("/{rest}"));
    }
    if s.len() >= 3 && s.as_bytes()[1] == b':' && s.as_bytes()[2] == b'/' {
        let rest = &s[3..];
        let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        return cwd.join(rest);
    }
    std::path::PathBuf::from(s)
}

pub extern "win64" fn create_process_w(
    app_name: *const u16,
    cmd_line: *mut u16,
    _proc_attr: *const c_void,
    _thread_attr: *const c_void,
    _inherit: i32,
    _flags: u32,
    _env: *const c_void,
    cur_dir: *const u16,
    _si: *const c_void,
    pi: *mut u8,
) -> i32 {
    let app = unsafe { k32::utf16_to_string(app_name) }.unwrap_or_default();
    let cmd = unsafe { k32::utf16_to_string(cmd_line) }.unwrap_or_default();
    let dir = unsafe { k32::utf16_to_string(cur_dir) }.unwrap_or_default();

    let mut parts = split_win_cmdline(&cmd);
    let raw_exe = if !app.is_empty() {
        if !parts.is_empty() {
            parts.remove(0);
        }
        app
    } else if !parts.is_empty() {
        parts.remove(0)
    } else {
        return 0;
    };

    let host_exe = win_path_to_host(&raw_exe);
    let verdigris = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => return 0,
    };
    let work_dir = if !dir.is_empty() {
        win_path_to_host(&dir)
    } else {
        std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."))
    };

    let mut command = std::process::Command::new(verdigris);
    command.arg("--allow-write").arg(&work_dir).arg(&host_exe);
    for a in &parts {
        command.arg(a);
    }
    if work_dir.is_dir() {
        command.current_dir(&work_dir);
    }
    match command.spawn() {
        Ok(child) => {
            let pid = child.id();
            if !pi.is_null() {
                unsafe {
                    (pi as *mut usize).write_unaligned(next_handle());
                    (pi.add(8) as *mut usize).write_unaligned(next_handle());
                    (pi.add(16) as *mut u32).write_unaligned(pid);
                    (pi.add(20) as *mut u32).write_unaligned(pid);
                }
            }
            1
        }
        Err(_) => {
            if !pi.is_null() {
                unsafe { std::ptr::write_bytes(pi, 0, 24) };
            }
            k32::set_last_error(2);
            0
        }
    }
}

static SLIST_LOCKS: OnceLock<[Mutex<()>; 64]> = OnceLock::new();

fn slist_lock(head: usize) -> std::sync::MutexGuard<'static, ()> {
    let locks = SLIST_LOCKS.get_or_init(|| std::array::from_fn(|_| Mutex::new(())));
    locks[(head >> 4) & 63]
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub extern "win64" fn interlocked_push_entry_slist(
    head: *mut [usize; 2],
    entry: *mut usize,
) -> *mut usize {
    if head.is_null() || entry.is_null() {
        return std::ptr::null_mut();
    }
    let _g = slist_lock(head as usize);
    unsafe {
        let atomic = &*(head as *const AtomicUsize);
        let prev = atomic.load(Ordering::Acquire);
        entry.write(prev);
        atomic.store(entry as usize, Ordering::Release);
        prev as *mut usize
    }
}

pub extern "win64" fn interlocked_pop_entry_slist(
    head: *mut [usize; 2],
) -> *mut usize {
    if head.is_null() {
        return std::ptr::null_mut();
    }
    let _g = slist_lock(head as usize);
    unsafe {
        let atomic = &*(head as *const AtomicUsize);
        let first = atomic.load(Ordering::Acquire) as *mut usize;
        if first.is_null() {
            return std::ptr::null_mut();
        }
        let next = first.read();
        atomic.store(next, Ordering::Release);
        first
    }
}

// ------------------------------------------------------------ ws2_32 extra

#[repr(C)]
struct HostentBuf {
    h_name: *mut u8,
    h_aliases: *mut *mut u8,
    h_addrtype: i16,
    h_length: i16,
    h_addr_list: *mut *mut u8,
    name_bytes: [u8; 256],
    alias_ptrs: [*mut u8; 1],
    addr_bytes: [u8; 4],
    addr_ptrs: [*mut u8; 2],
}

thread_local! {
    static TLS_HOSTENT: std::cell::UnsafeCell<HostentBuf> = const {
        std::cell::UnsafeCell::new(HostentBuf {
            h_name: std::ptr::null_mut(),
            h_aliases: std::ptr::null_mut(),
            h_addrtype: 2, // AF_INET
            h_length: 4,
            h_addr_list: std::ptr::null_mut(),
            name_bytes: [0; 256],
            alias_ptrs: [std::ptr::null_mut(); 1],
            addr_bytes: [127, 0, 0, 1],
            addr_ptrs: [std::ptr::null_mut(); 2],
        })
    };
}

pub extern "win64" fn ws_gethostbyname(name: *const u8) -> *mut c_void {
    use std::net::{IpAddr, ToSocketAddrs};
    if name.is_null() {
        return std::ptr::null_mut();
    }
    let host = unsafe {
        let mut len = 0usize;
        while *name.add(len) != 0 && len < 255 {
            len += 1;
        }
        String::from_utf8_lossy(std::slice::from_raw_parts(name, len)).into_owned()
    };
    let ipv4 = if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
        Some([127, 0, 0, 1])
    } else if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        Some(ip.octets())
    } else {
        (host.as_str(), 0u16)
            .to_socket_addrs()
            .ok()
            .and_then(|mut it| {
                it.find_map(|sa| match sa.ip() {
                    IpAddr::V4(v4) => Some(v4.octets()),
                    IpAddr::V6(_) => None,
                })
            })
    };
    let Some(octets) = ipv4 else {
        return std::ptr::null_mut();
    };
    TLS_HOSTENT.with(|cell| unsafe {
        let b = &mut *cell.get();
        let bytes = host.as_bytes();
        let n = bytes.len().min(255);
        b.name_bytes[..n].copy_from_slice(&bytes[..n]);
        b.name_bytes[n] = 0;
        b.alias_ptrs[0] = std::ptr::null_mut();
        b.addr_bytes = octets;
        b.addr_ptrs[0] = b.addr_bytes.as_mut_ptr();
        b.addr_ptrs[1] = std::ptr::null_mut();
        b.h_name = b.name_bytes.as_mut_ptr();
        b.h_aliases = b.alias_ptrs.as_mut_ptr();
        b.h_addrtype = 2; // AF_INET
        b.h_length = 4;
        b.h_addr_list = b.addr_ptrs.as_mut_ptr();
        (b as *mut HostentBuf) as *mut c_void
    })
}

pub extern "win64" fn ws_gethostbyaddr(
    _addr: *const u8,
    _len: i32,
    _type: i32,
) -> *mut c_void {
    std::ptr::null_mut()
}

pub extern "win64" fn wsa_send_disconnect(_s: usize, _lp_out: *const c_void) -> i32 {
    0
}

pub extern "win64" fn set_handle_count(u: u32) -> u32 {
    u
}

static EMPTY_ENV_A: [u8; 2] = [0, 0];

pub extern "win64" fn get_environment_strings_a() -> *const u8 {
    EMPTY_ENV_A.as_ptr()
}

pub extern "win64" fn get_string_type_a(
    _locale: u32,
    info_type: u32,
    src: *const u8,
    cch_src: i32,
    char_type: *mut u16,
) -> i32 {
    if src.is_null() || char_type.is_null() {
        return 0;
    }
    let len = if cch_src < 0 {
        let mut n = 0usize;
        unsafe {
            while *src.add(n) != 0 {
                n += 1;
            }
        }
        n + 1
    } else {
        cch_src as usize
    };
    unsafe {
        for i in 0..len {
            let b = *src.add(i);
            let mut flags: u16 = 0;
            if info_type == 1 {
                if b.is_ascii_uppercase() { flags |= 0x0001 | 0x0100; }
                if b.is_ascii_lowercase() { flags |= 0x0002 | 0x0100; }
                if b.is_ascii_digit() { flags |= 0x0004; }
                if b.is_ascii_whitespace() { flags |= 0x0008; }
                if b.is_ascii_punctuation() { flags |= 0x0010; }
                if b.is_ascii_control() { flags |= 0x0020; }
                if b == b' ' || b == b'\t' { flags |= 0x0040; }
                if b.is_ascii_hexdigit() { flags |= 0x0080; }
            }
            char_type.add(i).write_unaligned(flags);
        }
    }
    1
}

pub extern "win64" fn lc_map_string_a(
    _locale: u32,
    flags: u32,
    src: *const u8,
    cch_src: i32,
    dst: *mut u8,
    cch_dst: i32,
) -> i32 {
    if src.is_null() {
        return 0;
    }
    let len = if cch_src < 0 {
        let mut n = 0usize;
        unsafe {
            while *src.add(n) != 0 {
                n += 1;
            }
        }
        n + 1
    } else {
        cch_src as usize
    };
    if dst.is_null() || cch_dst <= 0 {
        return len as i32;
    }
    let copy_len = len.min(cch_dst as usize);
    unsafe {
        for i in 0..copy_len {
            let mut b = *src.add(i);
            if (flags & 0x0100) != 0 {
                b = b.to_ascii_lowercase();
            } else if (flags & 0x0200) != 0 {
                b = b.to_ascii_uppercase();
            }
            dst.add(i).write(b);
        }
    }
    copy_len as i32
}

pub extern "win64" fn get_locale_info_a(
    _locale: u32,
    lctype: u32,
    dst: *mut u8,
    cch: i32,
) -> i32 {
    let val = match lctype & 0xFFFF {
        0x000E => ".",
        0x000F => ",",
        0x0014 => "$",
        0x1004 => "1252",
        _ => "en-US",
    };
    if dst.is_null() || cch <= 0 {
        return (val.len() + 1) as i32;
    }
    unsafe { (write_u8_str(dst, cch as u32, val) + 1) as i32 }
}

pub extern "win64" fn query_act_ctx_w(
    _flags: u32,
    _h_act_ctx: usize,
    _pv_sub_instance: *const c_void,
    info_class: u32,
    pv_buffer: *mut u8,
    cb_buffer: usize,
    pcb_written: *mut usize,
) -> i32 {
    if info_class == 1 {
        if !pcb_written.is_null() {
            unsafe { pcb_written.write_unaligned(16) };
        }
        if pv_buffer.is_null() || cb_buffer < 16 {
            k32::set_last_error(122);
            return 0;
        }
        unsafe {
            (pv_buffer as *mut usize).write_unaligned(1);
            (pv_buffer.add(8) as *mut u32).write_unaligned(0);
        }
        return 1;
    }
    k32::set_last_error(120);
    0
}

pub extern "win64" fn default_class_wnd_proc(
    _hwnd: usize,
    _msg: u32,
    _wparam: usize,
    _lparam: isize,
) -> isize {
    0
}

pub extern "win64" fn get_class_info_ex_w(
    h_inst: usize,
    lpsz_class: *const u16,
    lpwcx: *mut u8,
) -> i32 {
    if lpsz_class.is_null() || lpwcx.is_null() {
        return 0;
    }
    unsafe {
        (lpwcx as *mut u32).write_unaligned(80);
        (lpwcx.add(4) as *mut u32).write_unaligned(0);
        (lpwcx.add(8) as *mut usize).write_unaligned(default_class_wnd_proc as *const () as usize);
        (lpwcx.add(16) as *mut i32).write_unaligned(0);
        (lpwcx.add(20) as *mut i32).write_unaligned(0);
        (lpwcx.add(24) as *mut usize).write_unaligned(h_inst);
        (lpwcx.add(64) as *mut usize).write_unaligned(lpsz_class as usize);
    }
    1
}

pub extern "win64" fn wts_get_active_console_session_id() -> u32 {
    1
}

pub extern "win64" fn process_id_to_session_id(_pid: u32, session_id: *mut u32) -> i32 {
    if !session_id.is_null() {
        unsafe { session_id.write_unaligned(1) };
    }
    1
}

// ----------------------------------------------------------------- winhttp.dll

pub extern "win64" fn winhttp_crack_url(
    pwsz_url: *const u16,
    _dw_url_length: u32,
    _dw_flags: u32,
    lp_url_components: *mut u8,
) -> i32 {
    if pwsz_url.is_null() || lp_url_components.is_null() {
        return 0;
    }
    let url = unsafe { k32::utf16_to_string(pwsz_url) }.unwrap_or_default();
    let (scheme, is_https, rest) = if let Some(r) = url.strip_prefix("https://") {
        ("https", true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        ("http", false, r)
    } else {
        ("http", false, url.as_str())
    };
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.split_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().unwrap_or(if is_https { 443 } else { 80 })),
        None => (host_port, if is_https { 443 } else { 80 }),
    };

    unsafe fn fill_comp(ptr_slot: *mut *mut u16, len_slot: *mut u32, s: &str) {
        let cur_ptr = ptr_slot.read_unaligned();
        let cur_len = len_slot.read_unaligned();
        if cur_ptr.is_null() && cur_len == 0 {
            return;
        }
        let units: Vec<u16> = s.encode_utf16().collect();
        if !cur_ptr.is_null() && cur_len > 0 {
            let n = units.len().min((cur_len as usize).saturating_sub(1));
            for (i, &u) in units[..n].iter().enumerate() {
                cur_ptr.add(i).write_unaligned(u);
            }
            cur_ptr.add(n).write_unaligned(0);
            len_slot.write_unaligned(n as u32);
        } else {
            let buf = process::allocate((units.len() + 1) * 2, true) as *mut u16;
            if !buf.is_null() {
                for (i, &u) in units.iter().enumerate() {
                    buf.add(i).write_unaligned(u);
                }
                buf.add(units.len()).write_unaligned(0);
            }
            ptr_slot.write_unaligned(buf);
            len_slot.write_unaligned(units.len() as u32);
        }
    }

    // URL_COMPONENTSW layout on x86-64 (104 bytes)
    unsafe {
        fill_comp(
            lp_url_components.add(8) as *mut *mut u16,
            lp_url_components.add(16) as *mut u32,
            scheme,
        );
        (lp_url_components.add(20) as *mut i32).write_unaligned(if is_https { 2 } else { 1 });
        fill_comp(
            lp_url_components.add(24) as *mut *mut u16,
            lp_url_components.add(32) as *mut u32,
            host,
        );
        (lp_url_components.add(36) as *mut u16).write_unaligned(port);
        fill_comp(
            lp_url_components.add(72) as *mut *mut u16,
            lp_url_components.add(80) as *mut u32,
            path,
        );
    }
    1
}

// ------------------------------------------------------------ ole32 / dwmapi / iphlpapi / ws2

pub extern "win64" fn co_create_guid(pguid: *mut [u8; 16]) -> i32 {
    if pguid.is_null() {
        return E_NOINTERFACE;
    }
    let id = next_handle() as u64;
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&id.to_le_bytes());
    bytes[8..].copy_from_slice(&(id ^ 0xA5A5_5A5A_1234_5678).to_le_bytes());
    bytes[6] = (bytes[6] & 0x0F) | 0x40;
    bytes[8] = (bytes[8] & 0x3F) | 0x80;
    unsafe { pguid.write_unaligned(bytes) };
    S_OK
}

pub extern "win64" fn co_get_object(
    _psz_name: *const u16,
    _p_bind_options: *const c_void,
    _riid: *const c_void,
    ppv: *mut *mut c_void,
) -> i32 {
    if !ppv.is_null() {
        unsafe { *ppv = std::ptr::null_mut() };
    }
    E_NOINTERFACE
}

pub extern "win64" fn dwm_get_composition_timing_info(_hwnd: usize, info: *mut u8) -> i32 {
    if !info.is_null() {
        unsafe { std::ptr::write_bytes(info, 0, 296) };
    }
    S_OK
}

pub extern "win64" fn get_adapters_info(_info: *mut c_void, size: *mut u32) -> u32 {
    if !size.is_null() {
        unsafe { size.write_unaligned(0) };
    }
    111 // ERROR_BUFFER_OVERFLOW / no adapters
}

pub extern "win64" fn get_best_interface_ex(_dest: *const c_void, idx: *mut u32) -> u32 {
    if !idx.is_null() {
        unsafe { idx.write_unaligned(1) };
    }
    0
}

pub extern "win64" fn wsa_wait_for_multiple_events(
    _c_events: u32,
    _lph_events: *const usize,
    _f_wait_all: i32,
    _dw_timeout: u32,
    _f_alertable: i32,
) -> u32 {
    0x0000_0102 // WSA_WAIT_TIMEOUT
}

pub extern "win64" fn wsa_string_to_address_w(
    _addr_str: *const u16,
    _family: i32,
    _proto: *const c_void,
    _addr: *mut c_void,
    _len: *mut i32,
) -> i32 {
    -1
}

pub struct WinExtraTranslation;

impl Translation for WinExtraTranslation {
    fn id(&self) -> &str {
        "winextra"
    }

    fn description(&self) -> &str {
        "Extended Win32, WinHTTP, Crypto32, OLEAUT32, Shell, and D3D12 ordinal exports"
    }

    fn category(&self) -> Category {
        Category::System
    }

    fn dlls(&self) -> Vec<&str> {
        vec![
            "comctl32.dll",
            "riched20.dll",
            "msftedit.dll",
            "d3d12.dll",
            "oleaut32.dll",
            "winhttp.dll",
            "crypt32.dll",
            "uxtheme.dll",
            "imm32.dll",
            "iphlpapi.dll",
            "wtsapi32.dll",
            "kernel32.dll",
            "advapi32.dll",
            "user32.dll",
            "gdi32.dll",
            "shell32.dll",
            "ole32.dll",
            "dwmapi.dll",
            "ws2_32.dll",
            "winmm.dll",
        ]
    }

    fn exports(&self) -> Vec<Export> {
        let z = stub_zero as *const () as usize;
        let one = stub_one as *const () as usize;
        let v = stub_void as *const () as usize;
        let h = stub_handle as *const () as usize;
        let s_ok = stub_zero as *const () as usize; // S_OK == 0

        vec![
            // comctl32.dll / riched20.dll / msftedit.dll
            Export::named("comctl32.dll", "InitCommonControlsEx", one),
            Export::named("comctl32.dll", "InitCommonControls", v),
            Export::named("comctl32.dll", "ImageList_Create", h),
            Export::named("comctl32.dll", "ImageList_Destroy", one),
            Export::named("comctl32.dll", "ImageList_Add", z),
            Export::named("comctl32.dll", "ImageList_AddMasked", z),
            Export::named("comctl32.dll", "ImageList_ReplaceIcon", z),
            Export::named("comctl32.dll", "TaskDialog", s_ok),
            Export::named("comctl32.dll", "TaskDialogIndirect", s_ok),
            Export::named("riched20.dll", "CreateTextServices", E_NOINTERFACE as usize),
            Export::named("msftedit.dll", "CreateTextServices", E_NOINTERFACE as usize),

            // d3d12.dll ordinal #101
            Export::with_ordinal("d3d12.dll", "D3D12GetInterface", 101, d3d12_get_interface as *const () as usize),

            // oleaut32.dll ordinals
            Export::with_ordinal("oleaut32.dll", "SysAllocString", 2, sys_alloc_string as *const () as usize),
            Export::with_ordinal("oleaut32.dll", "SysFreeString", 6, sys_free_string as *const () as usize),
            Export::with_ordinal("oleaut32.dll", "VariantInit", 8, variant_init as *const () as usize),
            Export::with_ordinal("oleaut32.dll", "VariantClear", 9, variant_clear as *const () as usize),
            Export::with_ordinal("oleaut32.dll", "VariantCopy", 12, variant_copy as *const () as usize),

            // advapi32.dll
            Export::named("advapi32.dll", "AdjustTokenPrivileges", one),
            Export::named("advapi32.dll", "CryptCreateHash", z),
            Export::named("advapi32.dll", "CryptDecrypt", z),
            Export::named("advapi32.dll", "CryptDestroyHash", one),
            Export::named("advapi32.dll", "CryptDestroyKey", one),
            Export::named("advapi32.dll", "CryptEnumProvidersW", z),
            Export::named("advapi32.dll", "CryptExportKey", z),
            Export::named("advapi32.dll", "CryptGetProvParam", z),
            Export::named("advapi32.dll", "CryptGetUserKey", z),
            Export::named("advapi32.dll", "CryptSetHashParam", z),
            Export::named("advapi32.dll", "CryptSignHashW", z),
            Export::named("advapi32.dll", "DeregisterEventSource", one),
            Export::named("advapi32.dll", "GetSecurityInfo", z),
            Export::named("advapi32.dll", "LookupAccountSidW", z),
            Export::named("advapi32.dll", "LookupPrivilegeValueW", one),
            Export::named("advapi32.dll", "RegisterEventSourceW", h),
            Export::named("advapi32.dll", "ReportEventW", one),

            // crypt32.dll
            Export::named("crypt32.dll", "CertCloseStore", one),
            Export::named("crypt32.dll", "CertDuplicateCertificateContext", z),
            Export::named("crypt32.dll", "CertEnumCertificatesInStore", z),
            Export::named("crypt32.dll", "CertFindCertificateInStore", z),
            Export::named("crypt32.dll", "CertFreeCertificateContext", one),
            Export::named("crypt32.dll", "CertGetCertificateContextProperty", z),
            Export::named("crypt32.dll", "CertGetEnhancedKeyUsage", z),
            Export::named("crypt32.dll", "CertGetIntendedKeyUsage", z),
            Export::named("crypt32.dll", "CertOpenStore", z),
            Export::named("crypt32.dll", "CertOpenSystemStoreA", z),
            Export::named("crypt32.dll", "CryptBinaryToStringW", z),

            // gdi32.dll
            Export::named("gdi32.dll", "GetObjectA", crate::gdi::get_object_a as *const () as usize),
            Export::named("gdi32.dll", "SetBitmapDimensionEx", one),

            // imm32.dll
            Export::named("imm32.dll", "ImmAssociateContext", z),
            Export::named("imm32.dll", "ImmGetCandidateListW", z),
            Export::named("imm32.dll", "ImmGetCompositionStringW", z),
            Export::named("imm32.dll", "ImmGetDefaultIMEWnd", z),
            Export::named("imm32.dll", "ImmGetDescriptionW", z),
            Export::named("imm32.dll", "ImmNotifyIME", z),

            // iphlpapi.dll
            Export::named("iphlpapi.dll", "GetAdaptersInfo", get_adapters_info as *const () as usize),
            Export::named("iphlpapi.dll", "GetBestInterfaceEx", get_best_interface_ex as *const () as usize),

            // kernel32.dll
            Export::named("kernel32.dll", "ActivateActCtx", activate_act_ctx as *const () as usize),
            Export::named("kernel32.dll", "AssignProcessToJobObject", one),
            Export::named("kernel32.dll", "ChangeTimerQueueTimer", one),
            Export::named("kernel32.dll", "CompareFileTime", compare_file_time as *const () as usize),
            Export::named("kernel32.dll", "CompareStringW", compare_string_w as *const () as usize),
            Export::named("kernel32.dll", "ConvertFiberToThread", convert_fiber_to_thread as *const () as usize),
            Export::named("kernel32.dll", "ConvertThreadToFiber", convert_thread_to_fiber as *const () as usize),
            Export::named("kernel32.dll", "CreateActCtxW", h),
            Export::named("kernel32.dll", "CreateEventExW", create_event_ex_w as *const () as usize),
            Export::named("kernel32.dll", "CreateFiber", create_fiber as *const () as usize),
            Export::named("kernel32.dll", "CreateIoCompletionPort", create_io_completion_port as *const () as usize),
            Export::named("kernel32.dll", "CreateJobObjectW", h),
            Export::named("kernel32.dll", "CreateNamedPipeW", usize::MAX),
            Export::named("kernel32.dll", "CreateProcessW", create_process_w as *const () as usize),
            Export::named("kernel32.dll", "CreateTimerQueue", h),
            Export::named("kernel32.dll", "CreateTimerQueueTimer", one),
            Export::named("kernel32.dll", "CreateToolhelp32Snapshot", usize::MAX),
            Export::named("kernel32.dll", "CreateWaitableTimerW", create_waitable_timer_w as *const () as usize),
            Export::named("kernel32.dll", "DeactivateActCtx", one),
            Export::named("kernel32.dll", "DeleteFiber", v),
            Export::named("kernel32.dll", "DeleteTimerQueueEx", one),
            Export::named("kernel32.dll", "DeleteTimerQueueTimer", one),
            Export::named("kernel32.dll", "DisconnectNamedPipe", one),
            Export::named("kernel32.dll", "EnumSystemLanguageGroupsW", one),
            Export::named("kernel32.dll", "EnumSystemLocalesW", one),
            Export::named("kernel32.dll", "FindActCtxSectionStringW", stub_not_impl as *const () as usize),
            Export::named("kernel32.dll", "FindResourceExW", find_resource_ex_w as *const () as usize),
            Export::named("kernel32.dll", "FindResourceW", find_resource_w as *const () as usize),
            Export::named("kernel32.dll", "FreeLibraryAndExitThread", free_library_and_exit_thread as *const () as usize),
            Export::named("kernel32.dll", "GetComputerNameExA", get_computer_name_ex_a as *const () as usize),
            Export::named("kernel32.dll", "GetComputerNameExW", get_computer_name_ex_w as *const () as usize),
            Export::named("kernel32.dll", "GetConsoleWindow", z),
            Export::named("kernel32.dll", "GetCurrencyFormatW", get_currency_format_w as *const () as usize),
            Export::named("kernel32.dll", "GetDateFormatW", get_date_format_w as *const () as usize),
            Export::named("kernel32.dll", "GetDriveTypeW", get_drive_type_w as *const () as usize),
            Export::named("kernel32.dll", "GetEnvironmentStrings", get_environment_strings_a as *const () as usize),
            Export::named("kernel32.dll", "GetFinalPathNameByHandleW", get_final_path_name_by_handle_w as *const () as usize),
            Export::named("kernel32.dll", "GetLocaleInfoA", get_locale_info_a as *const () as usize),
            Export::named("kernel32.dll", "GetLocaleInfoW", get_locale_info_w as *const () as usize),
            Export::named("kernel32.dll", "GetLogicalProcessorInformation", z),
            Export::named("kernel32.dll", "GetLogicalProcessorInformationEx", get_logical_processor_information_ex as *const () as usize),
            Export::named("kernel32.dll", "GetLongPathNameW", copy_path_w as *const () as usize),
            Export::named("kernel32.dll", "GetNumberOfConsoleInputEvents", z),
            Export::named("kernel32.dll", "GetOverlappedResult", get_overlapped_result as *const () as usize),
            Export::named("kernel32.dll", "GetProcessHandleCount", z),
            Export::named("kernel32.dll", "GetQueuedCompletionStatus", get_queued_completion_status as *const () as usize),
            Export::named("kernel32.dll", "GetShortPathNameW", copy_path_w as *const () as usize),
            Export::named("kernel32.dll", "GetStringTypeA", get_string_type_a as *const () as usize),
            Export::named("kernel32.dll", "GetSystemDirectoryA", get_system_directory_a as *const () as usize),
            Export::named("kernel32.dll", "GetSystemDirectoryW", get_system_directory_w as *const () as usize),
            Export::named("kernel32.dll", "GetSystemPowerStatus", get_system_power_status as *const () as usize),
            Export::named("kernel32.dll", "GetTimeFormatW", get_time_format_w as *const () as usize),
            Export::named("kernel32.dll", "GetUserDefaultLCID", get_user_default_lcid as *const () as usize),
            Export::named("kernel32.dll", "GetUserDefaultLangID", get_user_default_lang_id as *const () as usize),
            Export::named("kernel32.dll", "GetVolumeInformationW", get_volume_information_w as *const () as usize),
            Export::named("kernel32.dll", "GetVolumePathNameW", get_volume_path_name_w as *const () as usize),
            Export::named("kernel32.dll", "HeapQueryInformation", z),
            Export::named("kernel32.dll", "HeapSetInformation", one),
            Export::named("kernel32.dll", "InterlockedPopEntrySList", interlocked_pop_entry_slist as *const () as usize),
            Export::named("kernel32.dll", "InterlockedPushEntrySList", interlocked_push_entry_slist as *const () as usize),
            Export::named("kernel32.dll", "IsThreadAFiber", is_thread_a_fiber as *const () as usize),
            Export::named("kernel32.dll", "IsValidLocale", one),
            Export::named("kernel32.dll", "K32EnumPageFilesW", one),
            Export::named("kernel32.dll", "K32EnumProcessModules", z),
            Export::named("kernel32.dll", "K32GetPerformanceInfo", z),
            Export::named("kernel32.dll", "K32GetProcessImageFileNameW", z),
            Export::named("kernel32.dll", "K32GetProcessMemoryInfo", z),
            Export::named("kernel32.dll", "LCMapStringA", lc_map_string_a as *const () as usize),
            Export::named("kernel32.dll", "LCMapStringEx", z),
            Export::named("kernel32.dll", "LoadResource", load_resource as *const () as usize),
            Export::named("kernel32.dll", "LockResource", lock_resource as *const () as usize),
            Export::named("kernel32.dll", "Module32FirstW", z),
            Export::named("kernel32.dll", "Module32NextW", z),
            Export::named("kernel32.dll", "MulDiv", mul_div as *const () as usize),
            Export::named("kernel32.dll", "PeekConsoleInputA", z),
            Export::named("kernel32.dll", "PeekNamedPipe", z),
            Export::named("kernel32.dll", "PostQueuedCompletionStatus", post_queued_completion_status as *const () as usize),
            Export::named("kernel32.dll", "Process32FirstW", z),
            Export::named("kernel32.dll", "Process32NextW", z),
            Export::named("kernel32.dll", "ProcessIdToSessionId", process_id_to_session_id as *const () as usize),
            Export::named("kernel32.dll", "QueryActCtxW", query_act_ctx_w as *const () as usize),
            Export::named("kernel32.dll", "QueryDosDeviceW", z),
            Export::named("kernel32.dll", "ReadConsoleInputW", z),
            Export::named("kernel32.dll", "ReadDirectoryChangesW", z),
            Export::named("kernel32.dll", "ReadFileEx", read_file_ex as *const () as usize),
            Export::named("kernel32.dll", "ReplaceFileW", z),
            Export::named("kernel32.dll", "RtlUnwind", v),
            Export::named("kernel32.dll", "SetFileInformationByHandle", one),
            Export::named("kernel32.dll", "SetFileValidData", one),
            Export::named("kernel32.dll", "SetHandleCount", set_handle_count as *const () as usize),
            Export::named("kernel32.dll", "SetThreadAffinityMask", set_thread_affinity_mask as *const () as usize),
            Export::named("kernel32.dll", "SetWaitableTimer", set_waitable_timer as *const () as usize),
            Export::named("kernel32.dll", "SizeofResource", sizeof_resource as *const () as usize),
            Export::named("kernel32.dll", "SwitchToFiber", v),
            Export::named("kernel32.dll", "SystemTimeToTzSpecificLocalTime", system_time_to_tz_specific_local_time as *const () as usize),
            Export::named("kernel32.dll", "TerminateJobObject", one),
            Export::named("kernel32.dll", "TerminateThread", terminate_thread as *const () as usize),
            Export::named("kernel32.dll", "VerifyVersionInfoW", one),
            Export::named("kernel32.dll", "VirtualQueryEx", z),
            Export::named("kernel32.dll", "WTSGetActiveConsoleSessionId", wts_get_active_console_session_id as *const () as usize),
            Export::named("kernel32.dll", "WriteFileEx", write_file_ex as *const () as usize),

            // shell32.dll
            Export::named("shell32.dll", "SHChangeNotify", v),
            Export::named("shell32.dll", "SHCreateDirectoryExW", z),
            Export::named("shell32.dll", "SHCreateShellItem", E_NOINTERFACE as usize),
            Export::named("shell32.dll", "SHFileOperationW", z),
            Export::named("shell32.dll", "SHParseDisplayName", E_NOINTERFACE as usize),

            // user32.dll
            Export::named("user32.dll", "CallNextHookEx", z),
            Export::named("user32.dll", "CloseWindow", one),
            Export::named("user32.dll", "CreateDialogParamW", crate::user::create_dialog_param_w as *const () as usize),
            Export::named("user32.dll", "DialogBoxIndirectParamW", z),
            Export::named("user32.dll", "DialogBoxParamW", z),
            Export::named("user32.dll", "DrawMenuBar", one),
            Export::named("user32.dll", "DrawTextExW", z),
            Export::named("user32.dll", "EnableMenuItem", z),
            Export::named("user32.dll", "EndDialog", one),
            Export::named("user32.dll", "EnumChildWindows", one),
            Export::named("user32.dll", "EnumThreadWindows", one),
            Export::named("user32.dll", "EnumWindows", one),
            Export::named("user32.dll", "GetAncestor", z),
            Export::named("user32.dll", "GetClassInfoExW", get_class_info_ex_w as *const () as usize),
            Export::named("user32.dll", "GetClassNameW", z),
            Export::named("user32.dll", "GetCursorInfo", z),
            Export::named("user32.dll", "GetDlgItem", crate::user::get_dlg_item as *const () as usize),
            Export::named("user32.dll", "GetGuiResources", z),
            Export::named("user32.dll", "GetKeyNameTextW", z),
            Export::named("user32.dll", "GetKeyboardLayout", z),
            Export::named("user32.dll", "GetKeyboardState", z),
            Export::named("user32.dll", "GetMenu", z),
            Export::named("user32.dll", "GetMenuItemCount", z),
            Export::named("user32.dll", "GetProcessWindowStation", h),
            Export::named("user32.dll", "GetScrollInfo", z),
            Export::named("user32.dll", "GetSubMenu", z),
            Export::named("user32.dll", "GetUserObjectInformationW", z),
            Export::named("user32.dll", "GetWindow", z),
            Export::named("user32.dll", "GetWindowInfo", z),
            Export::named("user32.dll", "GetWindowThreadProcessId", one),
            Export::named("user32.dll", "IsChild", z),
            Export::named("user32.dll", "IsDialogMessageW", z),
            Export::named("user32.dll", "IsProcessDPIAware", one),
            Export::named("user32.dll", "LockSetForegroundWindow", one),
            Export::named("user32.dll", "MapDialogRect", one),
            Export::named("user32.dll", "MapWindowPoints", z),
            Export::named("user32.dll", "MessageBoxExW", one),
            Export::named("user32.dll", "MonitorFromRect", h),
            Export::named("user32.dll", "SetMenu", one),
            Export::named("user32.dll", "SetScrollInfo", z),
            Export::named("user32.dll", "SetWindowsHookExW", z),
            Export::named("user32.dll", "UnhookWindowsHookEx", one),
            Export::named("user32.dll", "VkKeyScanW", z),

            // uxtheme.dll
            Export::named("uxtheme.dll", "SetWindowTheme", s_ok),

            // winhttp.dll (libcurl-backed HTTPS/HTTP2)
            Export::named("winhttp.dll", "WinHttpAddRequestHeaders", crate::winhttp::winhttp_add_request_headers as *const () as usize),
            Export::named("winhttp.dll", "WinHttpCloseHandle", crate::winhttp::winhttp_close_handle as *const () as usize),
            Export::named("winhttp.dll", "WinHttpConnect", crate::winhttp::winhttp_connect as *const () as usize),
            Export::named("winhttp.dll", "WinHttpCrackUrl", winhttp_crack_url as *const () as usize),
            Export::named("winhttp.dll", "WinHttpOpen", crate::winhttp::winhttp_open as *const () as usize),
            Export::named("winhttp.dll", "WinHttpOpenRequest", crate::winhttp::winhttp_open_request as *const () as usize),
            Export::named("winhttp.dll", "WinHttpQueryAuthSchemes", crate::winhttp::winhttp_query_auth_schemes as *const () as usize),
            Export::named("winhttp.dll", "WinHttpQueryDataAvailable", crate::winhttp::winhttp_query_data_available as *const () as usize),
            Export::named("winhttp.dll", "WinHttpQueryHeaders", crate::winhttp::winhttp_query_headers as *const () as usize),
            Export::named("winhttp.dll", "WinHttpQueryOption", z),
            Export::named("winhttp.dll", "WinHttpReadData", crate::winhttp::winhttp_read_data as *const () as usize),
            Export::named("winhttp.dll", "WinHttpReceiveResponse", crate::winhttp::winhttp_receive_response as *const () as usize),
            Export::named("winhttp.dll", "WinHttpSendRequest", crate::winhttp::winhttp_send_request as *const () as usize),
            Export::named("winhttp.dll", "WinHttpSetCredentials", one),
            Export::named("winhttp.dll", "WinHttpSetOption", one),
            Export::named("winhttp.dll", "WinHttpSetTimeouts", crate::winhttp::winhttp_set_timeouts as *const () as usize),

            // winmm.dll
            Export::named("winmm.dll", "waveInMessage", z),

            // ws2_32.dll
            Export::with_ordinal("ws2_32.dll", "gethostbyaddr", 51, ws_gethostbyaddr as *const () as usize),
            Export::with_ordinal("ws2_32.dll", "gethostbyname", 52, ws_gethostbyname as *const () as usize),
            Export::named("ws2_32.dll", "WSACloseEvent", one),
            Export::named("ws2_32.dll", "WSACreateEvent", h),
            Export::named("ws2_32.dll", "WSAEnumNetworkEvents", z),
            Export::named("ws2_32.dll", "WSAEventSelect", z),
            Export::named("ws2_32.dll", "WSAIoctl", z),
            Export::named("ws2_32.dll", "WSAResetEvent", one),
            Export::named("ws2_32.dll", "WSASendDisconnect", wsa_send_disconnect as *const () as usize),
            Export::named("ws2_32.dll", "WSAStringToAddressW", wsa_string_to_address_w as *const () as usize),
            Export::named("ws2_32.dll", "WSAWaitForMultipleEvents", wsa_wait_for_multiple_events as *const () as usize),

            // wtsapi32.dll
            Export::named("wtsapi32.dll", "WTSFreeMemory", v),
            Export::named("wtsapi32.dll", "WTSQuerySessionInformationW", z),
            Export::named("wtsapi32.dll", "WTSRegisterSessionNotification", one),
            Export::named("wtsapi32.dll", "WTSUnRegisterSessionNotification", one),

            // dwmapi.dll
            Export::named("dwmapi.dll", "DwmGetCompositionTimingInfo", dwm_get_composition_timing_info as *const () as usize),

            // ole32.dll
            Export::named("ole32.dll", "CoCreateGuid", co_create_guid as *const () as usize),
            Export::named("ole32.dll", "CoGetObject", co_get_object as *const () as usize),
            Export::named("ole32.dll", "OleInitialize", s_ok),
            Export::named("ole32.dll", "OleUninitialize", v),
        ]
    }
}
