//! Shell / COM / Path / NTDLL / Version / DWM translations:
//! `shell32.dll`, `ole32.dll`, `shlwapi.dll`, `ntdll.dll`, `version.dll`, `dwmapi.dll`.

use std::ffi::c_void;

use crate::gfx::com::{Guid, S_OK};
use crate::{k32, process};
use crate::translate::{Category, Export, Translation};

// ---------------------------------------------------------------- shell32.dll

fn parse_win_args(cmd: &str) -> Vec<String> {
    let mut args = Vec::new();
    let chars: Vec<char> = cmd.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        while i < chars.len() && (chars[i] == ' ' || chars[i] == '\t') {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let mut cur = String::new();
        let mut in_quotes = false;
        while i < chars.len() {
            if !in_quotes && (chars[i] == ' ' || chars[i] == '\t') {
                break;
            }
            if chars[i] == '\\' {
                let mut bs = 0usize;
                while i < chars.len() && chars[i] == '\\' {
                    bs += 1;
                    i += 1;
                }
                if i < chars.len() && chars[i] == '"' {
                    for _ in 0..(bs / 2) {
                        cur.push('\\');
                    }
                    if bs % 2 == 1 {
                        cur.push('"');
                        i += 1;
                    }
                } else {
                    for _ in 0..bs {
                        cur.push('\\');
                    }
                }
            } else if chars[i] == '"' {
                if in_quotes && i + 1 < chars.len() && chars[i + 1] == '"' {
                    cur.push('"');
                    i += 2;
                } else {
                    in_quotes = !in_quotes;
                    i += 1;
                }
            } else {
                cur.push(chars[i]);
                i += 1;
            }
        }
        args.push(cur);
    }
    args
}

pub extern "win64" fn command_line_to_argv_w(
    cmd_line: *const u16,
    p_num_args: *mut i32,
) -> *mut *mut u16 {
    let text = unsafe { k32::utf16_to_string(cmd_line) }.unwrap_or_default();
    let args = parse_win_args(&text);
    if !p_num_args.is_null() {
        unsafe { p_num_args.write_unaligned(args.len() as i32) };
    }
    let ptrs_bytes = (args.len() + 1) * std::mem::size_of::<usize>();
    let utf16_units: usize = args.iter().map(|a| a.encode_utf16().count() + 1).sum();
    let total = ptrs_bytes + utf16_units * 2;
    let block = process::allocate(total.max(16), true);
    if block.is_null() {
        return std::ptr::null_mut();
    }
    let ptr_table = block as *mut *mut u16;
    let mut str_cursor = unsafe { block.add(ptrs_bytes) } as *mut u16;
    for (idx, a) in args.iter().enumerate() {
        unsafe { ptr_table.add(idx).write_unaligned(str_cursor) };
        for u in a.encode_utf16() {
            unsafe {
                str_cursor.write_unaligned(u);
                str_cursor = str_cursor.add(1);
            }
        }
        unsafe {
            str_cursor.write_unaligned(0);
            str_cursor = str_cursor.add(1);
        }
    }
    unsafe { ptr_table.add(args.len()).write_unaligned(std::ptr::null_mut()) };
    ptr_table
}

fn known_folder_windows_path(csidl: i32) -> String {
    if matches!(csidl & 0xFF, 0x001c | 0x001a | 0x0023) {
        if let Ok(custom) = std::env::var("VERDIGRIS_APPDATA") {
            if !custom.is_empty() {
                return k32::windows_path_for(std::path::Path::new(&custom));
            }
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/user".into());
    let linux = match csidl & 0xFF {
        0x001c | 0x001a | 0x0023 => format!("{}/.local/share", home), // APPDATA / LOCAL_APPDATA
        0x0005 => format!("{}/Documents", home),
        0x0000 => format!("{}/Desktop", home),
        _ => home,
    };
    k32::windows_path_for(std::path::Path::new(&linux))
}

pub extern "win64" fn sh_get_folder_path_w(
    _hwnd: usize,
    csidl: i32,
    _tok: isize,
    _flags: u32,
    path_out: *mut u16,
) -> i32 {
    if path_out.is_null() {
        return -2147024809; // E_INVALIDARG
    }
    let p = known_folder_windows_path(csidl);
    let _ = unsafe { k32::put_utf16(&p, 260, path_out) };
    S_OK
}

pub extern "win64" fn sh_get_folder_path_a(
    _hwnd: usize,
    csidl: i32,
    _tok: isize,
    _flags: u32,
    path_out: *mut u8,
) -> i32 {
    if path_out.is_null() {
        return -2147024809;
    }
    let p = known_folder_windows_path(csidl);
    let _ = unsafe { k32::put_ansi(&p, 260, path_out) };
    S_OK
}

pub extern "win64" fn sh_get_known_folder_path(
    _rfid: *const Guid,
    _flags: u32,
    _tok: isize,
    ppsz_path: *mut *mut u16,
) -> i32 {
    if ppsz_path.is_null() {
        return -2147467261;
    }
    let p = known_folder_windows_path(0x001a);
    let units: Vec<u16> = p.encode_utf16().chain(std::iter::once(0)).collect();
    let ptr = process::allocate(units.len() * 2, false) as *mut u16;
    if ptr.is_null() {
        return -2147024882;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(units.as_ptr(), ptr, units.len());
        ppsz_path.write_unaligned(ptr);
    }
    S_OK
}

pub extern "win64" fn shell_execute_ok(
    _hwnd: usize,
    _op: *const c_void,
    _file: *const c_void,
    _params: *const c_void,
    _dir: *const c_void,
    _show: i32,
) -> usize {
    42
}

pub extern "win64" fn shell_execute_ex_a(_info: *mut c_void) -> i32 {
    1
}

pub extern "win64" fn drag_accept_files(_hwnd: usize, _accept: i32) {}
pub extern "win64" fn drag_finish(_hdrop: usize) {}
pub extern "win64" fn drag_query_file_w(_hdrop: usize, _idx: u32, _buf: *mut u16, _cch: u32) -> u32 {
    0
}
pub extern "win64" fn drag_query_point(_hdrop: usize, _pt: *mut i32) -> i32 {
    0
}
pub extern "win64" fn sh_create_item_from_parsing_name(
    _path: *const u16,
    _pbc: *mut c_void,
    _riid: *const Guid,
    ppv: *mut *mut c_void,
) -> i32 {
    if !ppv.is_null() {
        unsafe { ppv.write_unaligned(std::ptr::null_mut()) };
    }
    -2147467262 // E_NOINTERFACE
}

// ---------------------------------------------------------------- ole32.dll

pub extern "win64" fn clsid_from_string(_lpsz: *const u16, pclsid: *mut Guid) -> i32 {
    if !pclsid.is_null() {
        unsafe { std::ptr::write_bytes(pclsid, 0, 1) };
    }
    S_OK
}

pub extern "win64" fn string_from_clsid(rclsid: *const Guid, lplpsz: *mut *mut u16) -> i32 {
    if rclsid.is_null() || lplpsz.is_null() {
        return -2147024809;
    }
    let buf = process::allocate(80, true) as *mut u16;
    if buf.is_null() {
        return -2147024882;
    }
    string_from_guid2(rclsid, buf, 40);
    unsafe { lplpsz.write_unaligned(buf) };
    S_OK
}

pub extern "win64" fn prop_variant_clear(pvar: *mut u8) -> i32 {
    if !pvar.is_null() {
        unsafe { std::ptr::write_bytes(pvar, 0, 24) };
    }
    S_OK
}

// ---------------------------------------------------------------- imm32.dll & avrt.dll

pub extern "win64" fn imm_get_context(_hwnd: usize) -> usize {
    0
}
pub extern "win64" fn imm_release_context(_hwnd: usize, _himc: usize) -> i32 {
    1
}
pub extern "win64" fn imm_set_candidate_window(_himc: usize, _lp: *const c_void) -> i32 {
    1
}
pub extern "win64" fn imm_set_composition_window(_himc: usize, _lp: *const c_void) -> i32 {
    1
}
pub extern "win64" fn av_set_mm_thread_characteristics_w(_task: *const u16, task_idx: *mut u32) -> usize {
    if !task_idx.is_null() {
        unsafe { task_idx.write_unaligned(1) };
    }
    1
}
pub extern "win64" fn av_revert_mm_thread_characteristics(_h: usize) -> i32 {
    1
}

// ---------------------------------------------------------------- ole32.dll

pub extern "win64" fn co_initialize(_reserved: *mut c_void) -> i32 {
    S_OK
}

pub extern "win64" fn co_initialize_ex(_reserved: *mut c_void, _coinit: u32) -> i32 {
    S_OK
}

pub extern "win64" fn co_uninitialize() {}

pub extern "win64" fn co_task_mem_alloc(cb: usize) -> *mut c_void {
    process::allocate(cb, false).cast()
}

pub extern "win64" fn co_task_mem_free(pv: *mut c_void) {
    unsafe { process::release(pv.cast()) };
}

pub extern "win64" fn co_task_mem_realloc(pv: *mut c_void, cb: usize) -> *mut c_void {
    unsafe { process::resize(pv.cast(), cb, false) }.cast()
}

pub extern "win64" fn co_create_instance(
    _rclsid: *const Guid,
    _outer: *mut c_void,
    _ctx: u32,
    _riid: *const Guid,
    ppv: *mut *mut c_void,
) -> i32 {
    if !ppv.is_null() {
        unsafe { ppv.write_unaligned(std::ptr::null_mut()) };
    }
    -2147221164 // REGDB_E_CLASSNOTREG
}

pub extern "win64" fn string_from_guid2(
    rguid: *const Guid,
    lpsz: *mut u16,
    cch_max: i32,
) -> i32 {
    if rguid.is_null() || lpsz.is_null() || cch_max < 39 {
        return 0;
    }
    let g = unsafe { rguid.read_unaligned() };
    let text = format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7],
    );
    let (written, _) = unsafe { k32::put_utf16(&text, cch_max as u32, lpsz) };
    (written + 1) as i32
}

// ---------------------------------------------------------------- shlwapi.dll

pub extern "win64" fn path_file_exists_w(path: *const u16) -> i32 {
    let Some(s) = (unsafe { k32::utf16_to_string(path) }) else {
        return 0;
    };
    if k32::view_exists(&s) { 1 } else { 0 }
}

pub extern "win64" fn path_file_exists_a(path: *const u8) -> i32 {
    let Some(s) = (unsafe { k32::cstr_to_string(path) }) else {
        return 0;
    };
    if k32::view_exists(&s) { 1 } else { 0 }
}

fn join_win_path(a: &str, b: &str) -> String {
    if b.is_empty() {
        return a.to_string();
    }
    if a.is_empty() || b.starts_with('\\') || b.contains(':') {
        return b.to_string();
    }
    if a.ends_with('\\') || a.ends_with('/') {
        format!("{}{}", a, b)
    } else {
        format!("{}\\{}", a, b)
    }
}

pub extern "win64" fn path_combine_w(out: *mut u16, dir: *const u16, file: *const u16) -> *mut u16 {
    if out.is_null() {
        return std::ptr::null_mut();
    }
    let a = unsafe { k32::utf16_to_string(dir) }.unwrap_or_default();
    let b = unsafe { k32::utf16_to_string(file) }.unwrap_or_default();
    let combined = join_win_path(&a, &b);
    let _ = unsafe { k32::put_utf16(&combined, 260, out) };
    out
}

pub extern "win64" fn path_combine_a(out: *mut u8, dir: *const u8, file: *const u8) -> *mut u8 {
    if out.is_null() {
        return std::ptr::null_mut();
    }
    let a = unsafe { k32::cstr_to_string(dir) }.unwrap_or_default();
    let b = unsafe { k32::cstr_to_string(file) }.unwrap_or_default();
    let combined = join_win_path(&a, &b);
    let _ = unsafe { k32::put_ansi(&combined, 260, out) };
    out
}

pub extern "win64" fn path_find_file_name_w(path: *const u16) -> *const u16 {
    if path.is_null() {
        return path;
    }
    let mut last = path;
    let mut cur = path;
    loop {
        let ch = unsafe { cur.read_unaligned() };
        if ch == 0 {
            break;
        }
        if ch == u16::from(b'\\') || ch == u16::from(b'/') {
            last = unsafe { cur.add(1) };
        }
        cur = unsafe { cur.add(1) };
    }
    last
}

pub extern "win64" fn path_find_file_name_a(path: *const u8) -> *const u8 {
    if path.is_null() {
        return path;
    }
    let mut last = path;
    let mut cur = path;
    loop {
        let ch = unsafe { cur.read_unaligned() };
        if ch == 0 {
            break;
        }
        if ch == b'\\' || ch == b'/' {
            last = unsafe { cur.add(1) };
        }
        cur = unsafe { cur.add(1) };
    }
    last
}

pub extern "win64" fn path_remove_file_spec_w(path: *mut u16) -> i32 {
    if path.is_null() {
        return 0;
    }
    let mut last: Option<*mut u16> = None;
    let mut cur = path;
    loop {
        let ch = unsafe { cur.read_unaligned() };
        if ch == 0 {
            break;
        }
        if ch == u16::from(b'\\') || ch == u16::from(b'/') {
            last = Some(cur);
        }
        cur = unsafe { cur.add(1) };
    }
    if let Some(p) = last {
        unsafe { p.write_unaligned(0) };
        1
    } else {
        0
    }
}

pub extern "win64" fn str_cmp_iw(a: *const u16, b: *const u16) -> i32 {
    let sa = unsafe { k32::utf16_to_string(a) }
        .unwrap_or_default()
        .to_ascii_lowercase();
    let sb = unsafe { k32::utf16_to_string(b) }
        .unwrap_or_default()
        .to_ascii_lowercase();
    match sa.cmp(&sb) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

// ---------------------------------------------------------------- ntdll.dll

#[repr(C)]
pub struct RtlOsVersionInfoW {
    pub size: u32,
    pub major: u32,
    pub minor: u32,
    pub build: u32,
    pub platform_id: u32,
    pub csd: [u16; 128],
}

pub extern "win64" fn rtl_get_version(info: *mut RtlOsVersionInfoW) -> i32 {
    if info.is_null() {
        return -1073741811;
    }
    unsafe {
        (*info).major = 10;
        (*info).minor = 0;
        (*info).build = 19045;
        (*info).platform_id = 2;
        (*info).csd[0] = 0;
    }
    0
}

pub extern "win64" fn rtl_verify_version_info(_info: usize, _type_mask: u32, _condition_mask: u64) -> i32 {
    0
}

pub extern "win64" fn rtl_zero_memory(dst: *mut u8, len: usize) {
    if !dst.is_null() && len > 0 {
        unsafe { std::ptr::write_bytes(dst, 0, len) };
    }
}

pub extern "win64" fn rtl_copy_memory(dst: *mut u8, src: *const u8, len: usize) {
    if !dst.is_null() && !src.is_null() && len > 0 {
        unsafe { std::ptr::copy(src, dst, len) };
    }
}

pub extern "win64" fn rtl_fill_memory(dst: *mut u8, len: usize, val: u8) {
    if !dst.is_null() && len > 0 {
        unsafe { std::ptr::write_bytes(dst, val, len) };
    }
}

pub extern "win64" fn nt_query_performance_counter(counter: *mut i64, freq: *mut i64) -> i32 {
    if !counter.is_null() {
        unsafe { counter.write_unaligned(process::now_ns() as i64) };
    }
    if !freq.is_null() {
        unsafe { freq.write_unaligned(1_000_000_000) };
    }
    0
}

pub extern "win64" fn nt_query_system_information(
    _cls: u32,
    info: *mut u8,
    len: u32,
    ret_len: *mut u32,
) -> i32 {
    if !ret_len.is_null() {
        unsafe { ret_len.write_unaligned(0) };
    }
    if !info.is_null() && len > 0 {
        unsafe { std::ptr::write_bytes(info, 0, len as usize) };
    }
    0
}

pub extern "win64" fn nt_close(handle: isize) -> i32 {
    k32::close(handle);
    0
}

// ---------------------------------------------------------------- version.dll & dwmapi.dll

pub extern "win64" fn get_file_version_info_size(_file: *const c_void, handle: *mut u32) -> u32 {
    if !handle.is_null() {
        unsafe { handle.write_unaligned(0) };
    }
    0
}

pub extern "win64" fn get_file_version_info(
    _file: *const c_void,
    _handle: u32,
    _len: u32,
    _data: *mut c_void,
) -> i32 {
    0
}

pub extern "win64" fn ver_query_value(
    _block: *const c_void,
    _sub: *const c_void,
    buf: *mut *mut c_void,
    len: *mut u32,
) -> i32 {
    if !buf.is_null() {
        unsafe { buf.write_unaligned(std::ptr::null_mut()) };
    }
    if !len.is_null() {
        unsafe { len.write_unaligned(0) };
    }
    0
}

pub extern "win64" fn dwm_is_composition_enabled(enabled: *mut i32) -> i32 {
    if !enabled.is_null() {
        unsafe { enabled.write_unaligned(1) };
    }
    S_OK
}

pub extern "win64" fn dwm_ok_2(_a: usize, _b: *const c_void) -> i32 {
    S_OK
}

pub extern "win64" fn dwm_ok_4(_a: usize, _b: u32, _c: *const c_void, _d: u32) -> i32 {
    S_OK
}

pub extern "win64" fn dwm_flush() -> i32 {
    S_OK
}

/// # Safety
/// `color` and `opaque` may be null or writable.
pub unsafe extern "win64" fn dwm_get_colorization_color(color: *mut u32, opaque: *mut i32) -> i32 {
    if !color.is_null() {
        // SAFETY: caller's promise.
        unsafe { color.write_unaligned(0xFF4C_92FF) };
    }
    if !opaque.is_null() {
        // SAFETY: caller's promise.
        unsafe { opaque.write_unaligned(0) };
    }
    S_OK
}

pub extern "win64" fn set_process_dpi_awareness(_value: i32) -> i32 {
    S_OK
}

/// # Safety
/// `dpi_x` and `dpi_y` may be null or writable `u32`.
pub unsafe extern "win64" fn get_dpi_for_monitor(
    _hmonitor: usize,
    _dpi_type: i32,
    dpi_x: *mut u32,
    dpi_y: *mut u32,
) -> i32 {
    if !dpi_x.is_null() {
        // SAFETY: caller's promise.
        unsafe { dpi_x.write_unaligned(96) };
    }
    if !dpi_y.is_null() {
        // SAFETY: caller's promise.
        unsafe { dpi_y.write_unaligned(96) };
    }
    S_OK
}

/// # Safety
/// `scale` may be null or writable `i32`.
pub unsafe extern "win64" fn get_scale_factor_for_monitor(_hmonitor: usize, scale: *mut i32) -> i32 {
    if !scale.is_null() {
        // SAFETY: caller's promise.
        unsafe { scale.write_unaligned(100) };
    }
    S_OK
}

pub struct ShellTranslation;

impl Translation for ShellTranslation {
    fn id(&self) -> &str {
        "shell"
    }
    fn description(&self) -> &str {
        "Windows shell32, ole32 COM helpers, shlwapi paths, ntdll runtime, version, and DWM"
    }
    fn category(&self) -> Category {
        Category::System
    }
    fn dlls(&self) -> Vec<&str> {
        vec![
            "shell32.dll",
            "ole32.dll",
            "shlwapi.dll",
            "ntdll.dll",
            "version.dll",
            "dwmapi.dll",
            "shcore.dll",
            "imm32.dll",
            "avrt.dll",
        ]
    }
    fn exports(&self) -> Vec<Export> {
        vec![
            Export::named("shell32.dll", "CommandLineToArgvW", command_line_to_argv_w as *const () as usize),
            Export::named("shell32.dll", "SHGetFolderPathW", sh_get_folder_path_w as *const () as usize),
            Export::named("shell32.dll", "SHGetFolderPathA", sh_get_folder_path_a as *const () as usize),
            Export::named("shell32.dll", "SHGetKnownFolderPath", sh_get_known_folder_path as *const () as usize),
            Export::named("shell32.dll", "ShellExecuteW", shell_execute_ok as *const () as usize),
            Export::named("shell32.dll", "ShellExecuteA", shell_execute_ok as *const () as usize),
            Export::named("shell32.dll", "ShellExecuteExA", shell_execute_ex_a as *const () as usize),
            Export::named("shell32.dll", "DragAcceptFiles", drag_accept_files as *const () as usize),
            Export::named("shell32.dll", "DragFinish", drag_finish as *const () as usize),
            Export::named("shell32.dll", "DragQueryFileW", drag_query_file_w as *const () as usize),
            Export::named("shell32.dll", "DragQueryPoint", drag_query_point as *const () as usize),
            Export::named("shell32.dll", "SHCreateItemFromParsingName", sh_create_item_from_parsing_name as *const () as usize),
            Export::named("ole32.dll", "CoInitialize", co_initialize as *const () as usize),
            Export::named("ole32.dll", "CoInitializeEx", co_initialize_ex as *const () as usize),
            Export::named("ole32.dll", "CoUninitialize", co_uninitialize as *const () as usize),
            Export::named("ole32.dll", "CoCreateInstance", co_create_instance as *const () as usize),
            Export::named("ole32.dll", "CoTaskMemAlloc", co_task_mem_alloc as *const () as usize),
            Export::named("ole32.dll", "CoTaskMemFree", co_task_mem_free as *const () as usize),
            Export::named("ole32.dll", "CoTaskMemRealloc", co_task_mem_realloc as *const () as usize),
            Export::named("ole32.dll", "StringFromGUID2", string_from_guid2 as *const () as usize),
            Export::named("ole32.dll", "CLSIDFromString", clsid_from_string as *const () as usize),
            Export::named("ole32.dll", "StringFromCLSID", string_from_clsid as *const () as usize),
            Export::named("ole32.dll", "PropVariantClear", prop_variant_clear as *const () as usize),
            Export::named("imm32.dll", "ImmGetContext", imm_get_context as *const () as usize),
            Export::named("imm32.dll", "ImmReleaseContext", imm_release_context as *const () as usize),
            Export::named("imm32.dll", "ImmSetCandidateWindow", imm_set_candidate_window as *const () as usize),
            Export::named("imm32.dll", "ImmSetCompositionWindow", imm_set_composition_window as *const () as usize),
            Export::named("avrt.dll", "AvSetMmThreadCharacteristicsW", av_set_mm_thread_characteristics_w as *const () as usize),
            Export::named("avrt.dll", "AvRevertMmThreadCharacteristics", av_revert_mm_thread_characteristics as *const () as usize),
            Export::named("shlwapi.dll", "PathFileExistsW", path_file_exists_w as *const () as usize),
            Export::named("shlwapi.dll", "PathFileExistsA", path_file_exists_a as *const () as usize),
            Export::named("shlwapi.dll", "PathCombineW", path_combine_w as *const () as usize),
            Export::named("shlwapi.dll", "PathCombineA", path_combine_a as *const () as usize),
            Export::named("shlwapi.dll", "PathFindFileNameW", path_find_file_name_w as *const () as usize),
            Export::named("shlwapi.dll", "PathFindFileNameA", path_find_file_name_a as *const () as usize),
            Export::named("shlwapi.dll", "PathRemoveFileSpecW", path_remove_file_spec_w as *const () as usize),
            Export::named("shlwapi.dll", "StrCmpIW", str_cmp_iw as *const () as usize),
            Export::named("ntdll.dll", "RtlGetVersion", rtl_get_version as *const () as usize),
            Export::named("ntdll.dll", "RtlVerifyVersionInfo", rtl_verify_version_info as *const () as usize),
            Export::named("ntdll.dll", "RtlZeroMemory", rtl_zero_memory as *const () as usize),
            Export::named("ntdll.dll", "RtlCopyMemory", rtl_copy_memory as *const () as usize),
            Export::named("ntdll.dll", "RtlMoveMemory", rtl_copy_memory as *const () as usize),
            Export::named("ntdll.dll", "RtlFillMemory", rtl_fill_memory as *const () as usize),
            Export::named("ntdll.dll", "NtQueryPerformanceCounter", nt_query_performance_counter as *const () as usize),
            Export::named("ntdll.dll", "NtQuerySystemInformation", nt_query_system_information as *const () as usize),
            Export::named("ntdll.dll", "NtClose", nt_close as *const () as usize),
            Export::named("version.dll", "GetFileVersionInfoSizeW", get_file_version_info_size as *const () as usize),
            Export::named("version.dll", "GetFileVersionInfoSizeA", get_file_version_info_size as *const () as usize),
            Export::named("version.dll", "GetFileVersionInfoW", get_file_version_info as *const () as usize),
            Export::named("version.dll", "GetFileVersionInfoA", get_file_version_info as *const () as usize),
            Export::named("version.dll", "VerQueryValueW", ver_query_value as *const () as usize),
            Export::named("version.dll", "VerQueryValueA", ver_query_value as *const () as usize),
            Export::named("dwmapi.dll", "DwmIsCompositionEnabled", dwm_is_composition_enabled as *const () as usize),
            Export::named("dwmapi.dll", "DwmExtendFrameIntoClientArea", dwm_ok_2 as *const () as usize),
            Export::named("dwmapi.dll", "DwmSetWindowAttribute", dwm_ok_4 as *const () as usize),
            Export::named("dwmapi.dll", "DwmEnableBlurBehindWindow", dwm_ok_2 as *const () as usize),
            Export::named("dwmapi.dll", "DwmGetColorizationColor", dwm_get_colorization_color as *const () as usize),
            Export::named("dwmapi.dll", "DwmFlush", dwm_flush as *const () as usize),
            Export::named("shcore.dll", "SetProcessDpiAwareness", set_process_dpi_awareness as *const () as usize),
            Export::named("shcore.dll", "GetDpiForMonitor", get_dpi_for_monitor as *const () as usize),
            Export::named("shcore.dll", "GetScaleFactorForMonitor", get_scale_factor_for_monitor as *const () as usize),
        ]
    }
}
