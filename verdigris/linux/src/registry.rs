//! `advapi32.dll` + `bcrypt.dll` translations: persistent Windows Registry tree,
//! CSPRNG (`BCryptGenRandom` / `CryptGenRandom`), and user/token queries.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

static READ_ONLY: AtomicBool = AtomicBool::new(false);

pub fn set_read_only(ro: bool) {
    READ_ONLY.store(ro, Ordering::Relaxed);
}

use crate::k32;
use crate::sys;
use crate::translate::{Category, Export, Translation};

const HKEY_CLASSES_ROOT: usize = 0x8000_0000;
const HKEY_CURRENT_USER: usize = 0x8000_0001;
const HKEY_LOCAL_MACHINE: usize = 0x8000_0002;
const HKEY_USERS: usize = 0x8000_0003;
const HKEY_CURRENT_CONFIG: usize = 0x8000_0005;

const ERROR_SUCCESS: i32 = 0;
const ERROR_FILE_NOT_FOUND: i32 = 2;
const ERROR_INVALID_HANDLE: i32 = 6;
const ERROR_INVALID_PARAMETER: i32 = 87;
const ERROR_MORE_DATA: i32 = 234;
const ERROR_NO_MORE_ITEMS: i32 = 259;

#[allow(dead_code)]
pub const REG_NONE: u32 = 0;
pub const REG_SZ: u32 = 1;
pub const REG_EXPAND_SZ: u32 = 2;
#[allow(dead_code)]
pub const REG_BINARY: u32 = 3;
pub const REG_DWORD: u32 = 4;

#[derive(Clone)]
struct RegValue {
    ty: u32,
    data: Vec<u8>,
}

#[derive(Clone, Default)]
struct RegNode {
    children: BTreeMap<String, RegNode>,
    values: BTreeMap<String, RegValue>,
}

impl RegNode {
    fn open(&self, parts: &[String]) -> Option<&RegNode> {
        let mut cur = self;
        for p in parts {
            cur = cur.children.get(&p.to_ascii_lowercase())?;
        }
        Some(cur)
    }

    fn open_mut(&mut self, parts: &[String]) -> Option<&mut RegNode> {
        let mut cur = self;
        for p in parts {
            cur = cur.children.get_mut(&p.to_ascii_lowercase())?;
        }
        Some(cur)
    }

    fn ensure_mut(&mut self, parts: &[String]) -> &mut RegNode {
        let mut cur = self;
        for p in parts {
            let key = p.to_ascii_lowercase();
            cur = cur.children.entry(key).or_default();
        }
        cur
    }
}

struct RegistryStore {
    root: RegNode,
    handles: Vec<Option<Vec<String>>>,
    backing_file: Option<PathBuf>,
}

fn encode_utf16le_nul(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity((s.len() + 1) * 2);
    for u in s.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn decode_utf16le_lossy(bytes: &[u8]) -> String {
    let mut u16s = Vec::with_capacity(bytes.len() / 2);
    for c in bytes.as_chunks::<2>().0 {
        let v = u16::from_le_bytes([c[0], c[1]]);
        if v == 0 {
            break;
        }
        u16s.push(v);
    }
    String::from_utf16_lossy(&u16s)
}

impl RegistryStore {
    fn new() -> Self {
        let mut root = RegNode::default();
        for hive in ["hkcr", "hkcu", "hklm", "hku", "hkcc"] {
            root.children.insert(hive.to_string(), RegNode::default());
        }
        let backing_file = if cfg!(test) {
            None
        } else if let Some(val) = std::env::var_os("VERDIGRIS_REGISTRY") {
            let s = val.to_string_lossy();
            if s.is_empty() || s.eq_ignore_ascii_case("none") {
                None
            } else {
                Some(PathBuf::from(val))
            }
        } else {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
                .map(|d| d.join("verdigris/registry.vdf"))
        };

        let mut store = Self {
            root,
            handles: vec![None],
            backing_file,
        };
        store.seed_defaults();
        store.load_from_disk();
        store
    }

    fn seed_defaults(&mut self) {
        let cv = [
            "hklm",
            "software",
            "microsoft",
            "windows nt",
            "currentversion",
        ]
        .map(str::to_string);
        let node = self.root.ensure_mut(&cv);
        node.values.insert(
            "productname".into(),
            RegValue {
                ty: REG_SZ,
                data: encode_utf16le_nul("Windows 10 Pro"),
            },
        );
        node.values.insert(
            "currentversion".into(),
            RegValue {
                ty: REG_SZ,
                data: encode_utf16le_nul("10.0"),
            },
        );
        node.values.insert(
            "currentbuild".into(),
            RegValue {
                ty: REG_SZ,
                data: encode_utf16le_nul("19045"),
            },
        );

        let cpu = [
            "hklm",
            "hardware",
            "description",
            "system",
            "centralprocessor",
            "0",
        ]
        .map(str::to_string);
        let cnode = self.root.ensure_mut(&cpu);
        cnode.values.insert(
            "processornamestring".into(),
            RegValue {
                ty: REG_SZ,
                data: encode_utf16le_nul("x86_64 Processor (Verdigris)"),
            },
        );
        cnode.values.insert(
            "identifier".into(),
            RegValue {
                ty: REG_SZ,
                data: encode_utf16le_nul("Verdigris64 Family 6 Model 158 Stepping 10"),
            },
        );
        cnode.values.insert(
            "~mhz".into(),
            RegValue {
                ty: REG_DWORD,
                data: 3600u32.to_le_bytes().to_vec(),
            },
        );
    }

    fn load_from_disk(&mut self) {
        let Some(ref path) = self.backing_file else {
            return;
        };
        let Ok(text) = fs::read_to_string(path) else {
            return;
        };
        for line in text.lines() {
            let mut parts = line.splitn(4, '\t');
            let (Some(key_path), Some(val_name), Some(ty_str), Some(hex)) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let Ok(ty) = ty_str.parse::<u32>() else {
                continue;
            };
            let data = decode_hex(hex);
            let segs: Vec<String> = key_path
                .split('\\')
                .filter(|s| !s.is_empty())
                .map(|s| s.to_ascii_lowercase())
                .collect();
            if !segs.is_empty() {
                self.root.ensure_mut(&segs).values.insert(
                    val_name.to_ascii_lowercase(),
                    RegValue { ty, data },
                );
            }
        }
    }

    fn save_to_disk(&self) {
        if READ_ONLY.load(Ordering::Relaxed) {
            return;
        }
        let Some(ref path) = self.backing_file else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut out = String::new();
        fn dump(node: &RegNode, prefix: &str, out: &mut String) {
            for (vname, val) in &node.values {
                out.push_str(prefix);
                out.push('\t');
                out.push_str(vname);
                out.push('\t');
                out.push_str(&val.ty.to_string());
                out.push('\t');
                out.push_str(&encode_hex(&val.data));
                out.push('\n');
            }
            for (cname, child) in &node.children {
                let next = if prefix.is_empty() {
                    cname.clone()
                } else {
                    format!("{}\\{}", prefix, cname)
                };
                dump(child, &next, out);
            }
        }
        dump(&self.root, "", &mut out);
        let _ = fs::write(path, out);
    }

    fn base_path(&self, hkey: usize) -> Option<Vec<String>> {
        match hkey {
            HKEY_CLASSES_ROOT => Some(vec!["hkcr".into()]),
            HKEY_CURRENT_USER => Some(vec!["hkcu".into()]),
            HKEY_LOCAL_MACHINE => Some(vec!["hklm".into()]),
            HKEY_USERS => Some(vec!["hku".into()]),
            HKEY_CURRENT_CONFIG => Some(vec!["hkcc".into()]),
            h if h >= 0x5000_0000 => {
                let idx = h - 0x5000_0000;
                self.handles.get(idx).and_then(|o| o.clone())
            }
            _ => None,
        }
    }

    fn alloc_handle(&mut self, path: Vec<String>) -> usize {
        for (idx, slot) in self.handles.iter_mut().enumerate().skip(1) {
            if slot.is_none() {
                *slot = Some(path);
                return 0x5000_0000 + idx;
            }
        }
        let idx = self.handles.len();
        self.handles.push(Some(path));
        0x5000_0000 + idx
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

fn decode_hex(s: &str) -> Vec<u8> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        if let Ok(text) = std::str::from_utf8(pair) {
            if let Ok(v) = u8::from_str_radix(text, 16) {
                out.push(v);
            }
        }
    }
    out
}

fn store() -> &'static Mutex<RegistryStore> {
    static ST: OnceLock<Mutex<RegistryStore>> = OnceLock::new();
    ST.get_or_init(|| Mutex::new(RegistryStore::new()))
}

fn resolve_subpath(mut base: Vec<String>, sub: Option<&str>) -> Vec<String> {
    if let Some(s) = sub {
        for part in s.split(['\\', '/']) {
            if !part.is_empty() {
                base.push(part.to_ascii_lowercase());
            }
        }
    }
    base
}

fn reg_open_common(hkey: usize, sub: Option<&str>, out: *mut usize) -> i32 {
    if out.is_null() {
        return ERROR_INVALID_PARAMETER;
    }
    let mut st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let full = resolve_subpath(base, sub);
    if st.root.open(&full).is_none() {
        return ERROR_FILE_NOT_FOUND;
    }
    let handle = st.alloc_handle(full);
    unsafe { out.write_unaligned(handle) };
    ERROR_SUCCESS
}

fn reg_create_common(hkey: usize, sub: Option<&str>, out: *mut usize, disp: *mut u32) -> i32 {
    if out.is_null() {
        return ERROR_INVALID_PARAMETER;
    }
    let mut st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let full = resolve_subpath(base, sub);
    let existed = st.root.open(&full).is_some();
    if !existed {
        st.root.ensure_mut(&full);
        st.save_to_disk();
    }
    let handle = st.alloc_handle(full);
    unsafe { out.write_unaligned(handle) };
    if !disp.is_null() {
        unsafe { disp.write_unaligned(if existed { 2 } else { 1 }) };
    }
    ERROR_SUCCESS
}

pub extern "win64" fn reg_open_key_ex_w(
    hkey: usize,
    sub_key: *const u16,
    _opts: u32,
    _sam: u32,
    out: *mut usize,
) -> i32 {
    let sub = unsafe { k32::utf16_to_string(sub_key) };
    reg_open_common(hkey, sub.as_deref(), out)
}

pub extern "win64" fn reg_open_key_ex_a(
    hkey: usize,
    sub_key: *const u8,
    _opts: u32,
    _sam: u32,
    out: *mut usize,
) -> i32 {
    let sub = unsafe { k32::cstr_to_string(sub_key) };
    reg_open_common(hkey, sub.as_deref(), out)
}

pub extern "win64" fn reg_open_key_w(hkey: usize, sub_key: *const u16, out: *mut usize) -> i32 {
    reg_open_key_ex_w(hkey, sub_key, 0, 0, out)
}

pub extern "win64" fn reg_open_key_a(hkey: usize, sub_key: *const u8, out: *mut usize) -> i32 {
    reg_open_key_ex_a(hkey, sub_key, 0, 0, out)
}

pub extern "win64" fn reg_create_key_ex_w(
    hkey: usize,
    sub_key: *const u16,
    _res: u32,
    _cls: *const u16,
    _opts: u32,
    _sam: u32,
    _sa: *const c_void,
    out: *mut usize,
    disp: *mut u32,
) -> i32 {
    let sub = unsafe { k32::utf16_to_string(sub_key) };
    reg_create_common(hkey, sub.as_deref(), out, disp)
}

pub extern "win64" fn reg_create_key_ex_a(
    hkey: usize,
    sub_key: *const u8,
    _res: u32,
    _cls: *const u8,
    _opts: u32,
    _sam: u32,
    _sa: *const c_void,
    out: *mut usize,
    disp: *mut u32,
) -> i32 {
    let sub = unsafe { k32::cstr_to_string(sub_key) };
    reg_create_common(hkey, sub.as_deref(), out, disp)
}

pub extern "win64" fn reg_close_key(hkey: usize) -> i32 {
    if hkey >= 0x8000_0000 {
        return ERROR_SUCCESS;
    }
    let mut st = store().lock().unwrap();
    if hkey >= 0x5000_0000 {
        let idx = hkey - 0x5000_0000;
        if let Some(slot) = st.handles.get_mut(idx) {
            if slot.is_some() {
                *slot = None;
                return ERROR_SUCCESS;
            }
        }
    }
    ERROR_INVALID_HANDLE
}

fn copy_query_bytes(bytes: &[u8], out: *mut u8, pcb: *mut u32) -> i32 {
    let needed = bytes.len() as u32;
    if pcb.is_null() {
        return if out.is_null() {
            ERROR_SUCCESS
        } else {
            ERROR_INVALID_PARAMETER
        };
    }
    let room = unsafe { pcb.read_unaligned() };
    unsafe { pcb.write_unaligned(needed) };
    if out.is_null() {
        return ERROR_SUCCESS;
    }
    if room < needed {
        return ERROR_MORE_DATA;
    }
    if needed > 0 {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
    }
    ERROR_SUCCESS
}

pub extern "win64" fn reg_query_value_ex_w(
    hkey: usize,
    val_name: *const u16,
    _res: *mut u32,
    lp_type: *mut u32,
    lp_data: *mut u8,
    lpcb_data: *mut u32,
) -> i32 {
    let name = unsafe { k32::utf16_to_string(val_name) }
        .unwrap_or_default()
        .to_ascii_lowercase();
    let st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let Some(node) = st.root.open(&base) else {
        return ERROR_FILE_NOT_FOUND;
    };
    let Some(val) = node.values.get(&name) else {
        return ERROR_FILE_NOT_FOUND;
    };
    if !lp_type.is_null() {
        unsafe { lp_type.write_unaligned(val.ty) };
    }
    copy_query_bytes(&val.data, lp_data, lpcb_data)
}

pub extern "win64" fn reg_query_value_ex_a(
    hkey: usize,
    val_name: *const u8,
    _res: *mut u32,
    lp_type: *mut u32,
    lp_data: *mut u8,
    lpcb_data: *mut u32,
) -> i32 {
    let name = unsafe { k32::cstr_to_string(val_name) }
        .unwrap_or_default()
        .to_ascii_lowercase();
    let st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let Some(node) = st.root.open(&base) else {
        return ERROR_FILE_NOT_FOUND;
    };
    let Some(val) = node.values.get(&name) else {
        return ERROR_FILE_NOT_FOUND;
    };
    if !lp_type.is_null() {
        unsafe { lp_type.write_unaligned(val.ty) };
    }
    if val.ty == REG_SZ || val.ty == REG_EXPAND_SZ {
        let s = decode_utf16le_lossy(&val.data);
        let mut bytes = s.into_bytes();
        bytes.push(0);
        copy_query_bytes(&bytes, lp_data, lpcb_data)
    } else {
        copy_query_bytes(&val.data, lp_data, lpcb_data)
    }
}

pub extern "win64" fn reg_get_value_w(
    hkey: usize,
    sub_key: *const u16,
    val_name: *const u16,
    _flags: u32,
    lp_type: *mut u32,
    lp_data: *mut u8,
    pcb_data: *mut u32,
) -> i32 {
    let mut target = hkey;
    let mut opened = false;
    let sub = unsafe { k32::utf16_to_string(sub_key) };
    if let Some(ref s) = sub {
        if !s.is_empty() {
            let mut tmp = 0usize;
            let rc = reg_open_common(hkey, Some(s), &mut tmp);
            if rc != ERROR_SUCCESS {
                return rc;
            }
            target = tmp;
            opened = true;
        }
    }
    let rc = reg_query_value_ex_w(target, val_name, std::ptr::null_mut(), lp_type, lp_data, pcb_data);
    if opened {
        reg_close_key(target);
    }
    rc
}

pub extern "win64" fn reg_get_value_a(
    hkey: usize,
    sub_key: *const u8,
    val_name: *const u8,
    _flags: u32,
    lp_type: *mut u32,
    lp_data: *mut u8,
    pcb_data: *mut u32,
) -> i32 {
    let mut target = hkey;
    let mut opened = false;
    let sub = unsafe { k32::cstr_to_string(sub_key) };
    if let Some(ref s) = sub {
        if !s.is_empty() {
            let mut tmp = 0usize;
            let rc = reg_open_common(hkey, Some(s), &mut tmp);
            if rc != ERROR_SUCCESS {
                return rc;
            }
            target = tmp;
            opened = true;
        }
    }
    let rc = reg_query_value_ex_a(target, val_name, std::ptr::null_mut(), lp_type, lp_data, pcb_data);
    if opened {
        reg_close_key(target);
    }
    rc
}

pub extern "win64" fn reg_set_value_ex_w(
    hkey: usize,
    val_name: *const u16,
    _res: u32,
    ty: u32,
    lp_data: *const u8,
    cb_data: u32,
) -> i32 {
    let name = unsafe { k32::utf16_to_string(val_name) }
        .unwrap_or_default()
        .to_ascii_lowercase();
    let data = if lp_data.is_null() || cb_data == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(lp_data, (cb_data as usize).min(1024 * 1024)) }.to_vec()
    };
    let mut st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let node = st.root.ensure_mut(&base);
    node.values.insert(name, RegValue { ty, data });
    st.save_to_disk();
    ERROR_SUCCESS
}

pub extern "win64" fn reg_set_value_ex_a(
    hkey: usize,
    val_name: *const u8,
    _res: u32,
    ty: u32,
    lp_data: *const u8,
    cb_data: u32,
) -> i32 {
    let name = unsafe { k32::cstr_to_string(val_name) }
        .unwrap_or_default()
        .to_ascii_lowercase();
    let raw = if lp_data.is_null() || cb_data == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(lp_data, (cb_data as usize).min(1024 * 1024)) }.to_vec()
    };
    let data = if ty == REG_SZ || ty == REG_EXPAND_SZ {
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        let s = String::from_utf8_lossy(&raw[..end]);
        encode_utf16le_nul(&s)
    } else {
        raw
    };
    let mut st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let node = st.root.ensure_mut(&base);
    node.values.insert(name, RegValue { ty, data });
    st.save_to_disk();
    ERROR_SUCCESS
}

pub extern "win64" fn reg_delete_value_w(hkey: usize, val_name: *const u16) -> i32 {
    let name = unsafe { k32::utf16_to_string(val_name) }
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mut st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let Some(node) = st.root.open_mut(&base) else {
        return ERROR_FILE_NOT_FOUND;
    };
    if node.values.remove(&name).is_none() {
        return ERROR_FILE_NOT_FOUND;
    }
    st.save_to_disk();
    ERROR_SUCCESS
}

pub extern "win64" fn reg_delete_value_a(hkey: usize, val_name: *const u8) -> i32 {
    let name = unsafe { k32::cstr_to_string(val_name) }
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mut st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let Some(node) = st.root.open_mut(&base) else {
        return ERROR_FILE_NOT_FOUND;
    };
    if node.values.remove(&name).is_none() {
        return ERROR_FILE_NOT_FOUND;
    }
    st.save_to_disk();
    ERROR_SUCCESS
}

pub extern "win64" fn reg_delete_key_w(hkey: usize, sub_key: *const u16) -> i32 {
    let Some(sub) = (unsafe { k32::utf16_to_string(sub_key) }) else {
        return ERROR_INVALID_PARAMETER;
    };
    let mut st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let full = resolve_subpath(base, Some(&sub));
    let Some((last, parent)) = full.split_last() else {
        return ERROR_INVALID_PARAMETER;
    };
    let Some(pnode) = st.root.open_mut(parent) else {
        return ERROR_FILE_NOT_FOUND;
    };
    if pnode.children.remove(&last.to_ascii_lowercase()).is_none() {
        return ERROR_FILE_NOT_FOUND;
    }
    st.save_to_disk();
    ERROR_SUCCESS
}

pub extern "win64" fn reg_delete_key_a(hkey: usize, sub_key: *const u8) -> i32 {
    let Some(sub) = (unsafe { k32::cstr_to_string(sub_key) }) else {
        return ERROR_INVALID_PARAMETER;
    };
    let mut st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let full = resolve_subpath(base, Some(&sub));
    let Some((last, parent)) = full.split_last() else {
        return ERROR_INVALID_PARAMETER;
    };
    let Some(pnode) = st.root.open_mut(parent) else {
        return ERROR_FILE_NOT_FOUND;
    };
    if pnode.children.remove(&last.to_ascii_lowercase()).is_none() {
        return ERROR_FILE_NOT_FOUND;
    }
    st.save_to_disk();
    ERROR_SUCCESS
}

pub extern "win64" fn reg_enum_key_ex_w(
    hkey: usize,
    index: u32,
    lp_name: *mut u16,
    lpcch_name: *mut u32,
    _res: *mut u32,
    _cls: *mut u16,
    _lpcch_cls: *mut u32,
    _ft: *mut c_void,
) -> i32 {
    if lp_name.is_null() || lpcch_name.is_null() {
        return ERROR_INVALID_PARAMETER;
    }
    let st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let Some(node) = st.root.open(&base) else {
        return ERROR_FILE_NOT_FOUND;
    };
    let Some(key_name) = node.children.keys().nth(index as usize) else {
        return ERROR_NO_MORE_ITEMS;
    };
    let room = unsafe { lpcch_name.read_unaligned() };
    let (written, truncated) = unsafe { k32::put_utf16(key_name, room, lp_name) };
    if truncated.is_none() && written > room {
        unsafe { lpcch_name.write_unaligned(written) };
        return ERROR_MORE_DATA;
    }
    unsafe { lpcch_name.write_unaligned(written) };
    ERROR_SUCCESS
}

pub extern "win64" fn reg_enum_key_ex_a(
    hkey: usize,
    index: u32,
    lp_name: *mut u8,
    lpcch_name: *mut u32,
    _res: *mut u32,
    _cls: *mut u8,
    _lpcch_cls: *mut u32,
    _ft: *mut c_void,
) -> i32 {
    if lp_name.is_null() || lpcch_name.is_null() {
        return ERROR_INVALID_PARAMETER;
    }
    let st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let Some(node) = st.root.open(&base) else {
        return ERROR_FILE_NOT_FOUND;
    };
    let Some(key_name) = node.children.keys().nth(index as usize) else {
        return ERROR_NO_MORE_ITEMS;
    };
    let room = unsafe { lpcch_name.read_unaligned() };
    let (written, ok) = unsafe { k32::put_ansi(key_name, room, lp_name) };
    if ok.is_none() && written > room {
        unsafe { lpcch_name.write_unaligned(written) };
        return ERROR_MORE_DATA;
    }
    unsafe { lpcch_name.write_unaligned(written) };
    ERROR_SUCCESS
}

pub extern "win64" fn reg_enum_value_w(
    hkey: usize,
    index: u32,
    lp_val_name: *mut u16,
    lpcch_val_name: *mut u32,
    _res: *mut u32,
    lp_type: *mut u32,
    lp_data: *mut u8,
    lpcb_data: *mut u32,
) -> i32 {
    if lp_val_name.is_null() || lpcch_val_name.is_null() {
        return ERROR_INVALID_PARAMETER;
    }
    let st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let Some(node) = st.root.open(&base) else {
        return ERROR_FILE_NOT_FOUND;
    };
    let Some((vname, val)) = node.values.iter().nth(index as usize) else {
        return ERROR_NO_MORE_ITEMS;
    };
    let room = unsafe { lpcch_val_name.read_unaligned() };
    let (written, _) = unsafe { k32::put_utf16(vname, room, lp_val_name) };
    if written > room {
        unsafe { lpcch_val_name.write_unaligned(written) };
        return ERROR_MORE_DATA;
    }
    unsafe { lpcch_val_name.write_unaligned(written) };
    if !lp_type.is_null() {
        unsafe { lp_type.write_unaligned(val.ty) };
    }
    if !lpcb_data.is_null() {
        if val.ty == REG_SZ || val.ty == REG_EXPAND_SZ {
            let s = decode_utf16le_lossy(&val.data);
            let mut bytes = s.into_bytes();
            bytes.push(0);
            return copy_query_bytes(&bytes, lp_data, lpcb_data);
        }
        return copy_query_bytes(&val.data, lp_data, lpcb_data);
    }
    ERROR_SUCCESS
}

pub extern "win64" fn reg_enum_value_a(
    hkey: usize,
    index: u32,
    lp_val_name: *mut u8,
    lpcch_val_name: *mut u32,
    _res: *mut u32,
    lp_type: *mut u32,
    lp_data: *mut u8,
    lpcb_data: *mut u32,
) -> i32 {
    if lp_val_name.is_null() || lpcch_val_name.is_null() {
        return ERROR_INVALID_PARAMETER;
    }
    let st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let Some(node) = st.root.open(&base) else {
        return ERROR_FILE_NOT_FOUND;
    };
    let Some((vname, val)) = node.values.iter().nth(index as usize) else {
        return ERROR_NO_MORE_ITEMS;
    };
    let room = unsafe { lpcch_val_name.read_unaligned() };
    let (written, _) = unsafe { k32::put_ansi(vname, room, lp_val_name) };
    if written > room {
        unsafe { lpcch_val_name.write_unaligned(written) };
        return ERROR_MORE_DATA;
    }
    unsafe { lpcch_val_name.write_unaligned(written) };
    if !lp_type.is_null() {
        unsafe { lp_type.write_unaligned(val.ty) };
    }
    if !lpcb_data.is_null() {
        if val.ty == REG_SZ || val.ty == REG_EXPAND_SZ {
            let s = decode_utf16le_lossy(&val.data);
            let mut bytes = s.into_bytes();
            bytes.push(0);
            return copy_query_bytes(&bytes, lp_data, lpcb_data);
        }
        return copy_query_bytes(&val.data, lp_data, lpcb_data);
    }
    ERROR_SUCCESS
}

pub extern "win64" fn reg_query_info_key_w(
    hkey: usize,
    _cls: *mut u16,
    _cch_cls: *mut u32,
    _res: *mut u32,
    subkeys: *mut u32,
    max_subkey: *mut u32,
    _max_cls: *mut u32,
    values: *mut u32,
    max_val_name: *mut u32,
    max_val_data: *mut u32,
    _sd: *mut u32,
    _ft: *mut c_void,
) -> i32 {
    let st = store().lock().unwrap();
    let Some(base) = st.base_path(hkey) else {
        return ERROR_INVALID_HANDLE;
    };
    let Some(node) = st.root.open(&base) else {
        return ERROR_FILE_NOT_FOUND;
    };
    if !subkeys.is_null() {
        unsafe { subkeys.write_unaligned(node.children.len() as u32) };
    }
    if !max_subkey.is_null() {
        let m = node.children.keys().map(|k| k.len()).max().unwrap_or(0) as u32;
        unsafe { max_subkey.write_unaligned(m) };
    }
    if !values.is_null() {
        unsafe { values.write_unaligned(node.values.len() as u32) };
    }
    if !max_val_name.is_null() {
        let m = node.values.keys().map(|k| k.len()).max().unwrap_or(0) as u32;
        unsafe { max_val_name.write_unaligned(m) };
    }
    if !max_val_data.is_null() {
        let m = node.values.values().map(|v| v.data.len()).max().unwrap_or(0) as u32;
        unsafe { max_val_data.write_unaligned(m) };
    }
    ERROR_SUCCESS
}

pub extern "win64" fn get_user_name_w(buf: *mut u16, len: *mut u32) -> i32 {
    if len.is_null() {
        return 0;
    }
    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    let room = unsafe { len.read_unaligned() };
    let (written, _) = unsafe { k32::put_utf16(&user, room, buf) };
    unsafe { len.write_unaligned(if written > room { written } else { written + 1 }) };
    if written > room || buf.is_null() { 0 } else { 1 }
}

pub extern "win64" fn get_user_name_a(buf: *mut u8, len: *mut u32) -> i32 {
    if len.is_null() {
        return 0;
    }
    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    let room = unsafe { len.read_unaligned() };
    let (written, _) = unsafe { k32::put_ansi(&user, room, buf) };
    unsafe { len.write_unaligned(if written > room { written } else { written + 1 }) };
    if written > room || buf.is_null() { 0 } else { 1 }
}

pub extern "win64" fn open_process_token(_proc: isize, _access: u32, tok: *mut isize) -> i32 {
    if tok.is_null() {
        return 0;
    }
    unsafe { tok.write_unaligned(0x4141) };
    1
}

pub extern "win64" fn get_token_information(
    _tok: isize,
    _class: u32,
    info: *mut u8,
    len: u32,
    ret_len: *mut u32,
) -> i32 {
    if !ret_len.is_null() {
        unsafe { ret_len.write_unaligned(4) };
    }
    if info.is_null() || len < 4 {
        k32::set_last_error(122);
        return 0;
    }
    unsafe { std::ptr::write_bytes(info, 0, 4) };
    1
}

pub extern "win64" fn crypt_acquire_context(
    prov: *mut usize,
    _c: *const c_void,
    _p: *const c_void,
    _t: u32,
    _f: u32,
) -> i32 {
    if !prov.is_null() {
        unsafe { prov.write_unaligned(0x4352_5950) };
    }
    1
}

pub extern "win64" fn crypt_release_context(_prov: usize, _flags: u32) -> i32 {
    1
}

pub extern "win64" fn crypt_gen_random(_prov: usize, len: u32, buf: *mut u8) -> i32 {
    if buf.is_null() {
        return 0;
    }
    let slice = unsafe { std::slice::from_raw_parts_mut(buf, len as usize) };
    if sys::getrandom(slice) { 1 } else { 0 }
}

pub extern "win64" fn rtl_gen_random(buf: *mut u8, len: u32) -> u8 {
    if buf.is_null() {
        return 0;
    }
    let slice = unsafe { std::slice::from_raw_parts_mut(buf, len as usize) };
    if sys::getrandom(slice) { 1 } else { 0 }
}

pub extern "win64" fn bcrypt_open_algorithm_provider(
    out: *mut usize,
    _id: *const u16,
    _impl: *const u16,
    _flags: u32,
) -> i32 {
    if !out.is_null() {
        unsafe { out.write_unaligned(0x4243_5259) };
    }
    0
}

pub extern "win64" fn bcrypt_close_algorithm_provider(_h: usize, _flags: u32) -> i32 {
    0
}

pub extern "win64" fn bcrypt_gen_random(
    _alg: usize,
    buf: *mut u8,
    len: u32,
    _flags: u32,
) -> i32 {
    if buf.is_null() {
        return -1073741811; // STATUS_INVALID_PARAMETER
    }
    let slice = unsafe { std::slice::from_raw_parts_mut(buf, len as usize) };
    if sys::getrandom(slice) { 0 } else { -1073741823 }
}

pub struct AdvapiTranslation;

impl Translation for AdvapiTranslation {
    fn id(&self) -> &str {
        "advapi32"
    }
    fn description(&self) -> &str {
        "Windows Registry, user tokens, CryptGenRandom, and BCrypt CSPRNG"
    }
    fn category(&self) -> Category {
        Category::System
    }
    fn dlls(&self) -> Vec<&str> {
        vec!["advapi32.dll", "bcrypt.dll"]
    }
    fn exports(&self) -> Vec<Export> {
        vec![
            Export::named("advapi32.dll", "RegOpenKeyExW", reg_open_key_ex_w as *const () as usize),
            Export::named("advapi32.dll", "RegOpenKeyExA", reg_open_key_ex_a as *const () as usize),
            Export::named("advapi32.dll", "RegOpenKeyW", reg_open_key_w as *const () as usize),
            Export::named("advapi32.dll", "RegOpenKeyA", reg_open_key_a as *const () as usize),
            Export::named("advapi32.dll", "RegCreateKeyExW", reg_create_key_ex_w as *const () as usize),
            Export::named("advapi32.dll", "RegCreateKeyExA", reg_create_key_ex_a as *const () as usize),
            Export::named("advapi32.dll", "RegCloseKey", reg_close_key as *const () as usize),
            Export::named("advapi32.dll", "RegQueryValueExW", reg_query_value_ex_w as *const () as usize),
            Export::named("advapi32.dll", "RegQueryValueExA", reg_query_value_ex_a as *const () as usize),
            Export::named("advapi32.dll", "RegGetValueW", reg_get_value_w as *const () as usize),
            Export::named("advapi32.dll", "RegGetValueA", reg_get_value_a as *const () as usize),
            Export::named("advapi32.dll", "RegSetValueExW", reg_set_value_ex_w as *const () as usize),
            Export::named("advapi32.dll", "RegSetValueExA", reg_set_value_ex_a as *const () as usize),
            Export::named("advapi32.dll", "RegDeleteValueW", reg_delete_value_w as *const () as usize),
            Export::named("advapi32.dll", "RegDeleteValueA", reg_delete_value_a as *const () as usize),
            Export::named("advapi32.dll", "RegDeleteKeyW", reg_delete_key_w as *const () as usize),
            Export::named("advapi32.dll", "RegDeleteKeyA", reg_delete_key_a as *const () as usize),
            Export::named("advapi32.dll", "RegEnumKeyExW", reg_enum_key_ex_w as *const () as usize),
            Export::named("advapi32.dll", "RegEnumKeyExA", reg_enum_key_ex_a as *const () as usize),
            Export::named("advapi32.dll", "RegEnumValueW", reg_enum_value_w as *const () as usize),
            Export::named("advapi32.dll", "RegEnumValueA", reg_enum_value_a as *const () as usize),
            Export::named("advapi32.dll", "RegQueryInfoKeyW", reg_query_info_key_w as *const () as usize),
            Export::named("advapi32.dll", "GetUserNameW", get_user_name_w as *const () as usize),
            Export::named("advapi32.dll", "GetUserNameA", get_user_name_a as *const () as usize),
            Export::named("advapi32.dll", "OpenProcessToken", open_process_token as *const () as usize),
            Export::named("advapi32.dll", "GetTokenInformation", get_token_information as *const () as usize),
            Export::named("advapi32.dll", "CryptAcquireContextW", crypt_acquire_context as *const () as usize),
            Export::named("advapi32.dll", "CryptAcquireContextA", crypt_acquire_context as *const () as usize),
            Export::named("advapi32.dll", "CryptReleaseContext", crypt_release_context as *const () as usize),
            Export::named("advapi32.dll", "CryptGenRandom", crypt_gen_random as *const () as usize),
            Export::named("advapi32.dll", "SystemFunction036", rtl_gen_random as *const () as usize),
            Export::named("bcrypt.dll", "BCryptOpenAlgorithmProvider", bcrypt_open_algorithm_provider as *const () as usize),
            Export::named("bcrypt.dll", "BCryptCloseAlgorithmProvider", bcrypt_close_algorithm_provider as *const () as usize),
            Export::named("bcrypt.dll", "BCryptGenRandom", bcrypt_gen_random as *const () as usize),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_crud_and_enum_work() {
        let sub: Vec<u16> = "Software\\VerdigrisTest\0".encode_utf16().collect();
        let mut h = 0usize;
        let mut disp = 0u32;
        assert_eq!(
            reg_create_key_ex_w(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                0,
                std::ptr::null(),
                0,
                0,
                std::ptr::null(),
                &mut h,
                &mut disp,
            ),
            ERROR_SUCCESS
        );
        let vname: Vec<u16> = "Answer\0".encode_utf16().collect();
        let val = 42u32.to_le_bytes();
        assert_eq!(
            reg_set_value_ex_w(h, vname.as_ptr(), 0, REG_DWORD, val.as_ptr(), 4),
            ERROR_SUCCESS
        );

        let mut ty = 0u32;
        let mut buf = [0u8; 4];
        let mut cb = 4u32;
        assert_eq!(
            reg_query_value_ex_w(h, vname.as_ptr(), std::ptr::null_mut(), &mut ty, buf.as_mut_ptr(), &mut cb),
            ERROR_SUCCESS
        );
        assert_eq!(ty, REG_DWORD);
        assert_eq!(u32::from_le_bytes(buf), 42);

        let mut enum_name = [0u16; 32];
        let mut enum_cch = 32u32;
        assert_eq!(
            reg_enum_value_w(
                h,
                0,
                enum_name.as_mut_ptr(),
                &mut enum_cch,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            ),
            ERROR_SUCCESS
        );
        assert_eq!(reg_delete_value_w(h, vname.as_ptr()), ERROR_SUCCESS);
        assert_eq!(reg_close_key(h), ERROR_SUCCESS);
        let _ = reg_delete_key_w(HKEY_CURRENT_USER, sub.as_ptr());

        let mut rnd = [0u8; 16];
        assert_eq!(bcrypt_gen_random(0, rnd.as_mut_ptr(), 16, 0), 0);
        assert!(rnd.iter().any(|&b| b != 0));
    }
}
