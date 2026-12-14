//! PE module manager: maps the main `.exe` and any imported or dynamically
//! loaded (`.dll`) PE32+ images, resolves imports against both built-in/plugin
//! Rust translations and side-by-side PE DLLs, handles `LoadLibrary`,
//! `FreeLibrary`, `GetProcAddress`, `GetModuleHandle`, and export forwarders.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::pe_image::{ExportTable, ExportTarget, ImportSymbol, PeImage, RelocFixup};
use crate::sys::{self, PROT_EXEC, PROT_READ, PROT_WRITE};
use crate::translate;

const IMAGE_RANGE: Range<u64> = 0x40_0000..0x7000_0000_0000;
const VIRTUAL_HMODULE_BASE: usize = 0x7FF0_0000_0000;
const VIRTUAL_HMODULE_STEP: usize = 0x1_0000;

pub const ERROR_MOD_NOT_FOUND: u32 = 126;
#[allow(dead_code)]
pub const ERROR_PROC_NOT_FOUND: u32 = 127;

#[derive(Clone, Copy)]
pub struct PeSegRegion {
    pub start: usize,
    pub end: usize,
    pub protect: u32,
}

impl PeSegRegion {
    pub fn from_pe_segment(seg: &crate::pe_image::PeSegment<'_>) -> Self {
        let pages = seg.pages();
        let protect = match (seg.writable, seg.executable) {
            (false, false) => 0x02, // PAGE_READONLY
            (true, false) => 0x04,  // PAGE_READWRITE
            (false, true) => 0x20,  // PAGE_EXECUTE_READ
            (true, true) => 0x40,   // PAGE_EXECUTE_READWRITE
        };
        Self {
            start: pages.start as usize,
            end: pages.end as usize,
            protect,
        }
    }
}

#[allow(dead_code)]
#[derive(Clone)]
pub struct MainModuleInfo {
    pub base: u64,
    pub end: u64,
    pub path: PathBuf,
    pub exports: ExportTable,
    pub tls_template: Vec<u8>,
    pub tls_len: u64,
    pub tls_callbacks: u64,
    pub segments: Vec<PeSegRegion>,
}

#[derive(Clone)]
struct VirtualModule {
    handle: usize,
    canonical: String,
}

#[derive(Clone)]
struct PeModule {
    handle: usize,
    end: u64,
    name_lower: String,
    path: PathBuf,
    refcount: u32,
    entry: u64,
    has_entry: bool,
    exports: ExportTable,
    segments: Vec<PeSegRegion>,
}

struct ModuleState {
    search_dirs: Vec<PathBuf>,
    dir_cache: HashMap<PathBuf, HashMap<String, PathBuf>>,
    allow_jit: bool,
    trace: bool,
    main_exe: Option<MainModuleInfo>,
    virtual_modules: Vec<VirtualModule>,
    pe_modules: Vec<PeModule>,
}

impl ModuleState {
    fn new() -> Self {
        Self {
            search_dirs: Vec::new(),
            dir_cache: HashMap::new(),
            allow_jit: false,
            trace: false,
            main_exe: None,
            virtual_modules: Vec::new(),
            pe_modules: Vec::new(),
        }
    }

    fn virtual_handle_for(&mut self, canonical: &str) -> usize {
        if let Some(v) = self
            .virtual_modules
            .iter()
            .find(|m| m.canonical.eq_ignore_ascii_case(canonical))
        {
            return v.handle;
        }
        let handle = VIRTUAL_HMODULE_BASE + self.virtual_modules.len() * VIRTUAL_HMODULE_STEP;
        self.virtual_modules.push(VirtualModule {
            handle,
            canonical: canonical.to_ascii_lowercase(),
        });
        handle
    }

    fn find_pe_by_name(&self, name_lower: &str) -> Option<usize> {
        self.pe_modules
            .iter()
            .position(|m| m.name_lower == name_lower)
    }

    fn find_pe_by_handle(&self, handle: usize) -> Option<usize> {
        self.pe_modules.iter().position(|m| m.handle == handle)
    }

    fn find_virtual_by_handle(&self, handle: usize) -> Option<&VirtualModule> {
        self.virtual_modules.iter().find(|m| m.handle == handle)
    }
}

static STATE: OnceLock<Mutex<ModuleState>> = OnceLock::new();
static TRACE_ENABLED: AtomicU64 = AtomicU64::new(0);

fn state() -> &'static Mutex<ModuleState> {
    STATE.get_or_init(|| Mutex::new(ModuleState::new()))
}

pub fn set_trace(enabled: bool) {
    TRACE_ENABLED.store(u64::from(enabled), Ordering::Relaxed);
    if let Ok(mut guard) = state().lock() {
        guard.trace = enabled;
    }
}

pub fn is_trace() -> bool {
    TRACE_ENABLED.load(Ordering::Relaxed) != 0
}

pub fn configure(search_dirs: Vec<PathBuf>, allow_jit: bool, trace: bool) {
    set_trace(trace);
    let mut guard = state().lock().unwrap();
    guard.search_dirs = search_dirs;
    guard.dir_cache.clear();
    guard.allow_jit = allow_jit;
    guard.trace = trace;
}

pub fn set_main_module(info: MainModuleInfo) {
    let mut guard = state().lock().unwrap();
    guard.main_exe = Some(info);
}

#[allow(dead_code)]
pub fn main_module() -> Option<MainModuleInfo> {
    state().lock().unwrap().main_exe.clone()
}

/// Look up a loaded PE image segment containing `address`.
/// Returns `(allocation_base, seg_start, seg_end, protect)`.
pub fn query_pe_region(address: usize) -> Option<(usize, usize, usize, u32)> {
    let guard = state().lock().ok()?;
    if let Some(main) = &guard.main_exe {
        for seg in &main.segments {
            if address >= seg.start && address < seg.end {
                return Some((main.base as usize, seg.start, seg.end, seg.protect));
            }
        }
    }
    for m in &guard.pe_modules {
        for seg in &m.segments {
            if address >= seg.start && address < seg.end {
                return Some((m.handle, seg.start, seg.end, seg.protect));
            }
        }
    }
    None
}

/// Update tracked protection for a loaded PE segment containing `address`, returning previous protection.
pub fn update_pe_protect(address: usize, new_prot: u32) -> Option<u32> {
    let mut guard = state().lock().ok()?;
    if let Some(main) = &mut guard.main_exe {
        for seg in &mut main.segments {
            if address >= seg.start && address < seg.end {
                let prev = seg.protect;
                seg.protect = new_prot;
                return Some(prev);
            }
        }
    }
    for m in &mut guard.pe_modules {
        for seg in &mut m.segments {
            if address >= seg.start && address < seg.end {
                let prev = seg.protect;
                seg.protect = new_prot;
                return Some(prev);
            }
        }
    }
    None
}

pub fn search_dirs() -> Vec<PathBuf> {
    state().lock().unwrap().search_dirs.clone()
}

pub fn allow_jit() -> bool {
    state().lock().unwrap().allow_jit
}

pub fn module_containing(ip: u64) -> Option<(String, u64)> {
    let guard = state().lock().ok()?;
    if let Some(main) = &guard.main_exe {
        if (main.base..main.end).contains(&ip) {
            let name = main
                .path
                .file_name()
                .map_or_else(|| String::from("program.exe"), |s| s.to_string_lossy().into_owned());
            return Some((name, ip - main.base));
        }
    }
    for m in &guard.pe_modules {
        let base = m.handle as u64;
        if (base..m.end).contains(&ip) {
            return Some((m.name_lower.clone(), ip - base));
        }
    }
    None
}

pub fn find_dll_on_disk(dll_name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    let raw = dll_name.rsplit(['\\', '/']).next().unwrap_or(dll_name);
    let want = translate::normalize_dll_name(raw);
    for dir in dirs {
        let direct = dir.join(raw);
        if direct.is_file() {
            return Some(direct);
        }
        let with_ext = dir.join(&want);
        if with_ext.is_file() {
            return Some(with_ext);
        }
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if (name_str.eq_ignore_ascii_case(raw) || name_str.eq_ignore_ascii_case(&want))
                    && entry.path().is_file()
                {
                    return Some(entry.path());
                }
            }
        }
    }
    None
}

fn format_missing_list(missing: &mut Vec<String>) -> String {
    missing.sort();
    missing.dedup();
    format!(
        "it needs {} function{} Verdigris does not have yet:\n{}",
        missing.len(),
        if missing.len() == 1 { "" } else { "s" },
        missing.join("\n")
    )
}

fn format_import_label(dll: &str, sym: &ImportSymbol) -> String {
    match sym {
        ImportSymbol::Name(name) => format!("  {dll}: {name}"),
        ImportSymbol::Ordinal(ord) => format!("  {dll}: #{ord}"),
    }
}

/// Dry-run check used by `--check` (and preflight before running): validates the
/// main `.exe` and recursively verifies every imported PE `.dll` on disk without
/// executing `DllMain` or keeping mappings alive.
pub fn preflight_check(
    exe_bytes: &[u8],
    dirs: &[PathBuf],
    allow_jit: bool,
) -> Result<(), String> {
    let reg = translate::registry().read().unwrap();
    let exe_pe = PeImage::parse(exe_bytes, IMAGE_RANGE, false, allow_jit)
        .map_err(|e| e.describe().to_string())?;

    // Track visited PE DLLs and parsed imports/exports in memory without reparsing.
    let mut visited: HashSet<String> = HashSet::new();
    let mut parsed_dlls: Vec<(String, Vec<crate::pe_image::PeImport>, ExportTable)> = Vec::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    let mut missing: Vec<String> = Vec::new();

    for imp in &exe_pe.imports {
        let norm = translate::normalize_dll_name(&imp.dll);
        if reg.handles_dll(&norm) {
            let ok = match &imp.symbol {
                ImportSymbol::Name(name) => reg.resolve_name(&norm, name).is_some(),
                ImportSymbol::Ordinal(ord) => reg.resolve_ordinal(&norm, *ord).is_some(),
            };
            if !ok {
                missing.push(format_import_label(&imp.dll, &imp.symbol));
            }
        } else if !visited.contains(&norm) {
            visited.insert(norm.clone());
            queue.push_back(imp.dll.clone());
        }
    }

    while let Some(dll_raw) = queue.pop_front() {
        let norm = translate::normalize_dll_name(&dll_raw);
        let Some(path) = find_dll_on_disk(&dll_raw, dirs) else {
            continue;
        };
        let bytes = std::fs::read(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let pe = PeImage::parse(&bytes, IMAGE_RANGE, true, allow_jit)
            .map_err(|e| format!("{}: {}", path.display(), e.describe()))?;
        for imp in &pe.imports {
            let sub_norm = translate::normalize_dll_name(&imp.dll);
            if reg.handles_dll(&sub_norm) {
                let ok = match &imp.symbol {
                    ImportSymbol::Name(name) => reg.resolve_name(&sub_norm, name).is_some(),
                    ImportSymbol::Ordinal(ord) => reg.resolve_ordinal(&sub_norm, *ord).is_some(),
                };
                if !ok {
                    missing.push(format_import_label(&imp.dll, &imp.symbol));
                }
            } else if !visited.contains(&sub_norm) {
                visited.insert(sub_norm.clone());
                queue.push_back(imp.dll.clone());
            }
        }
        parsed_dlls.push((norm, pe.imports, pe.exports));
    }

    let check_pe_import = |dll_raw: &str, sym: &ImportSymbol, missing: &mut Vec<String>| {
        let norm = translate::normalize_dll_name(dll_raw);
        if reg.handles_dll(&norm) {
            return;
        }
        let Some((_, _, exps)) = parsed_dlls.iter().find(|(n, _, _)| *n == norm) else {
            missing.push(format_import_label(dll_raw, sym));
            return;
        };
        let found = match sym {
            ImportSymbol::Name(name) => exps.by_name.get(name),
            ImportSymbol::Ordinal(ord) => exps.by_ordinal.get(ord),
        };
        if found.is_none() {
            missing.push(format_import_label(dll_raw, sym));
        }
    };

    for imp in &exe_pe.imports {
        check_pe_import(&imp.dll, &imp.symbol, &mut missing);
    }
    for (_, imps, _) in &parsed_dlls {
        for imp in imps {
            check_pe_import(&imp.dll, &imp.symbol, &mut missing);
        }
    }

    if !missing.is_empty() {
        return Err(format_missing_list(&mut missing));
    }
    Ok(())
}

/// Map a parsed PE image into memory, apply relocations, bind imports, and set page protections.
pub fn map_pe_and_bind(
    bytes: &[u8],
    allow_dll: bool,
    allow_jit: bool,
    mut resolve_import: impl FnMut(&str, &ImportSymbol) -> Result<u64, String>,
) -> Result<(PeImage<'_>, u64, u64), String> {
    let mut allowed = IMAGE_RANGE;
    for _attempt in 0..256 {
        let pe = PeImage::parse(bytes, allowed.clone(), allow_dll, allow_jit)
            .map_err(|e| e.describe().to_string())?;
        let (first, last) = pe.memory_span();
        if first == 0 || last <= first {
            return Err("it has nothing to load".into());
        }
        if sys::map(first, (last - first) as usize, PROT_READ | PROT_WRITE).is_none() {
            allowed.start = first.saturating_add(0x1_0000);
            continue;
        }

        // Copy segment bytes into mapped memory.
        for seg in &pe.segments {
            if !seg.data.is_empty() {
                // SAFETY: `[first, last)` was mapped above and `seg` bounds were validated.
                unsafe {
                    std::ptr::copy_nonoverlapping(seg.data.as_ptr(), seg.address as *mut u8, seg.data.len());
                }
            }
        }

        // Apply base relocations if moved.
        if pe.delta != 0 {
            // SAFETY: header's ImageBase field lies inside headers segment.
            unsafe { (pe.base_field as *mut u64).write_unaligned(pe.base) };
            for fixup in &pe.reloc_fixups {
                match *fixup {
                    RelocFixup::U64 { address, value } => {
                        // SAFETY: validated relocation address inside mapped image.
                        unsafe { (address as *mut u64).write_unaligned(value) };
                    }
                    RelocFixup::U32 { address, value } => {
                        // SAFETY: validated relocation address inside mapped image.
                        unsafe { (address as *mut u32).write_unaligned(value) };
                    }
                }
            }
        }

        // Bind imports (after relocations so IAT wins).
        let mut import_addrs = Vec::with_capacity(pe.imports.len());
        let mut missing = Vec::new();
        for imp in &pe.imports {
            match resolve_import(&imp.dll, &imp.symbol) {
                Ok(addr) => import_addrs.push((imp.slot, addr)),
                Err(msg) => missing.push(msg),
            }
        }
        if !missing.is_empty() {
            sys::unmap(first, (last - first) as usize);
            return Err(format_missing_list(&mut missing));
        }
        for (slot, addr) in import_addrs {
            // SAFETY: IAT slot validated inside writable/data segment.
            unsafe { (slot as *mut u64).write_unaligned(addr) };
        }

        // Allocate and write a unique static TLS index for this PE module if it has a TLS directory.
        if let Some(tls) = &pe.tls {
            let tls_idx = match crate::loader::register_tls_module(
                tls.template.to_vec(),
                tls.len,
                pe.base,
                tls.callbacks,
            ) {
                Ok(idx) => idx,
                Err(msg) => {
                    sys::unmap(first, (last - first) as usize);
                    return Err(msg);
                }
            };
            if tls.index_slot != 0 {
                // SAFETY: validated TLS index slot inside mapped image.
                unsafe { (tls.index_slot as *mut u32).write_unaligned(tls_idx) };
            }
        }

        // Apply final per-segment page protections.
        for seg in &pe.segments {
            let pages = seg.pages();
            let prot = PROT_READ
                | if seg.writable { PROT_WRITE } else { 0 }
                | if seg.executable { PROT_EXEC } else { 0 };
            if !sys::protect(pages.start, (pages.end - pages.start) as usize, prot) {
                sys::unmap(first, (last - first) as usize);
                return Err("Linux would not give a section its permissions".into());
            }
        }

        return Ok((pe, first, last));
    }
    Err("no free place in memory to load it".into())
}

fn invoke_dll_main(base: u64, entry: u64, reason: u32) -> bool {
    type DllMain = extern "win64" fn(usize, u32, usize) -> i32;
    if entry == 0 {
        return true;
    }
    // SAFETY: validated executable entry point of a mapped PE DLL.
    let func: DllMain = unsafe { std::mem::transmute(entry as usize) };
    func(base as usize, reason, 0) != 0
}

/// Load a DLL by name (either a built-in/plugin virtual module or a PE32+ `.dll` on disk).
/// Returns its `HMODULE` (or `Err(win32_err)`). Safe against re-entrant `LoadLibrary` inside `DllMain`.
pub fn load_library(name: &str) -> Result<usize, u32> {
    let mut pending_init: Vec<(u64, u64, u64)> = Vec::new();
    let handle = load_library_inner(name, &mut pending_init)?;
    // Invoke TLS callbacks and DllMain outside the module lock in dependency-first order.
    for (base, entry, tls_callbacks) in pending_init {
        crate::loader::invoke_tls_callbacks(tls_callbacks, base, 1);
        if !invoke_dll_main(base, entry, 1) {
            if state().lock().unwrap().trace {
                eprintln!("[verdigris] DllMain returned FALSE for base=0x{base:x} entry=0x{entry:x}");
            }
            return Err(ERROR_MOD_NOT_FOUND);
        }
    }
    Ok(handle)
}

fn load_library_inner(name: &str, pending_init: &mut Vec<(u64, u64, u64)>) -> Result<usize, u32> {
    let norm = translate::normalize_dll_name(name);

    {
        let mut guard = state().lock().unwrap();
        if let Some(idx) = guard.find_pe_by_name(&norm) {
            guard.pe_modules[idx].refcount = guard.pe_modules[idx].refcount.saturating_add(1);
            return Ok(guard.pe_modules[idx].handle);
        }
        let handles_virtual = translate::registry().read().unwrap().handles_dll(&norm);
        if handles_virtual {
            let canonical = translate::registry()
                .read()
                .unwrap()
                .canonical_dll(&norm)
                .unwrap_or_else(|| norm.clone());
            let h = guard.virtual_handle_for(&canonical);
            if guard.trace {
                eprintln!("[verdigris] virtual module: {name} -> {canonical} ({h:#x})");
            }
            return Ok(h);
        }
    }

    // Search disk for a PE DLL using cached directory lowercase maps.
    let (path_opt, allow_jit, trace) = {
        let mut guard = state().lock().unwrap();
        let trace = guard.trace;
        let allow_jit = guard.allow_jit;
        let raw = name.rsplit(['\\', '/']).next().unwrap_or(name);
        let want = translate::normalize_dll_name(raw);
        let raw_lower = raw.to_ascii_lowercase();
        let dirs = guard.search_dirs.clone();
        let mut found = None;
        if name.contains('\\') || name.contains('/') {
            let trimmed = name
                .trim_start_matches("\\\\?\\")
                .trim_start_matches("C:\\")
                .trim_start_matches("c:\\")
                .trim_start_matches("C:/")
                .trim_start_matches("c:/")
                .replace('\\', "/");
            let rel = trimmed.trim_start_matches('/');
            let direct_abs = PathBuf::from(&trimmed);
            if trimmed.starts_with('/') && direct_abs.is_file() {
                found = Some(direct_abs);
            } else {
                for dir in &dirs {
                    let cand = dir.join(rel);
                    if cand.is_file() {
                        found = Some(cand);
                        break;
                    }
                    // Case-insensitive relative walk
                    let mut cur = dir.clone();
                    let mut ok = true;
                    for seg in rel.split('/').filter(|s| !s.is_empty()) {
                        let next = cur.join(seg);
                        if next.exists() {
                            cur = next;
                        } else {
                            let seg_low = seg.to_ascii_lowercase();
                            let matched = std::fs::read_dir(&cur)
                                .ok()
                                .and_then(|rd| {
                                    rd.flatten().find(|e| {
                                        e.file_name().to_string_lossy().to_ascii_lowercase() == seg_low
                                    })
                                })
                                .map(|e| e.path());
                            if let Some(m) = matched {
                                cur = m;
                            } else {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok && cur.is_file() {
                        found = Some(cur);
                        break;
                    }
                }
            }
        }
        if found.is_none() {
        for dir in &dirs {
            let direct = dir.join(raw);
            if direct.is_file() {
                found = Some(direct);
                break;
            }
            let with_ext = dir.join(&want);
            if with_ext.is_file() {
                found = Some(with_ext);
                break;
            }
            let entry_map = guard.dir_cache.entry(dir.clone()).or_insert_with(|| {
                let mut m = HashMap::new();
                if let Ok(entries) = std::fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.is_file() {
                            m.insert(entry.file_name().to_string_lossy().to_ascii_lowercase(), p);
                        }
                    }
                }
                m
            });
            if let Some(p) = entry_map.get(&raw_lower).or_else(|| entry_map.get(&want)) {
                found = Some(p.clone());
                break;
            }
        }
        }
        if let Some(ref p) = found {
            if let Some(parent) = p.parent() {
                let pb = parent.to_path_buf();
                if !guard.search_dirs.contains(&pb) {
                    guard.search_dirs.push(pb);
                }
            }
        }
        (found, allow_jit, trace)
    };
    let Some(path) = path_opt else {
        if trace {
            eprintln!("[verdigris] DLL not found: {name}");
        }
        return Err(ERROR_MOD_NOT_FOUND);
    };
    let bytes = std::fs::read(&path).map_err(|_| ERROR_MOD_NOT_FOUND)?;
    if trace {
        eprintln!("[verdigris] loading PE DLL: {}", path.display());
    }

    let (pe, _first, last) = map_pe_and_bind(&bytes, true, allow_jit, |dep_dll, sym| {
        let dep_h = load_library_inner(dep_dll, pending_init)
            .map_err(|_| format_import_label(dep_dll, sym))?;
        resolve_export(dep_h, sym).ok_or_else(|| format_import_label(dep_dll, sym))
    })
    .map_err(|err| {
        if trace {
            eprintln!("[verdigris] failed loading {}: {err}", path.display());
        }
        ERROR_MOD_NOT_FOUND
    })?;

    let handle = pe.base as usize;
    let entry = pe.entry;
    let has_entry = pe.has_entry;
    let tls_callbacks = pe.tls.as_ref().map_or(0, |t| t.callbacks);
    let exports = pe.exports.clone();
    let segments: Vec<PeSegRegion> = pe.segments.iter().map(PeSegRegion::from_pe_segment).collect();
    drop(pe);
    drop(bytes);

    {
        let mut guard = state().lock().unwrap();
        if let Some(idx) = guard.find_pe_by_name(&norm) {
            // Concurrent load beat us; release duplicate mapping.
            let span = (last - handle as u64) as usize;
            sys::unmap(handle as u64, span);
            guard.pe_modules[idx].refcount = guard.pe_modules[idx].refcount.saturating_add(1);
            return Ok(guard.pe_modules[idx].handle);
        }
        guard.pe_modules.push(PeModule {
            handle,
            end: last,
            name_lower: norm,
            path,
            refcount: 1,
            entry,
            has_entry,
            exports,
            segments,
        });
    }

    if has_entry || tls_callbacks != 0 {
        pending_init.push((handle as u64, if has_entry { entry } else { 0 }, tls_callbacks));
    }
    Ok(handle)
}

/// Resolve an import for the main `.exe` during initial load. Returns the target function address
/// and queues any newly mapped PE DLLs for `DllMain` invocation before `main`.
pub fn resolve_main_import(
    dll: &str,
    symbol: &ImportSymbol,
    pending_init: &mut Vec<(u64, u64, u64)>,
) -> Result<u64, String> {
    let hmodule = load_library_inner(dll, pending_init)
        .map_err(|_| format_import_label(dll, symbol))?;
    resolve_export(hmodule, symbol).ok_or_else(|| format_import_label(dll, symbol))
}

pub fn run_pending_dll_mains(pending_init: Vec<(u64, u64, u64)>) {
    for (base, entry, tls_callbacks) in pending_init {
        crate::loader::invoke_tls_callbacks(tls_callbacks, base, 1);
        let _ = invoke_dll_main(base, entry, 1);
    }
}

pub fn get_module_handle_by_name(name: Option<&str>) -> Option<usize> {
    let mut guard = state().lock().unwrap();
    let Some(name) = name else {
        return guard.main_exe.as_ref().map(|m| m.base as usize);
    };
    let norm = translate::normalize_dll_name(name);
    if let Some(main) = &guard.main_exe {
        if let Some(fname) = main.path.file_name().and_then(|s| s.to_str()) {
            if fname.eq_ignore_ascii_case(name) || translate::normalize_dll_name(fname) == norm {
                return Some(main.base as usize);
            }
        }
    }
    if let Some(idx) = guard.find_pe_by_name(&norm) {
        return Some(guard.pe_modules[idx].handle);
    }
    let reg = translate::registry().read().unwrap();
    if reg.handles_dll(&norm) {
        let canonical = reg.canonical_dll(&norm).unwrap_or(norm);
        drop(reg);
        return Some(guard.virtual_handle_for(&canonical));
    }
    None
}

pub fn get_module_handle_from_address(addr: usize) -> Option<usize> {
    let guard = state().lock().unwrap();
    let addr64 = addr as u64;
    if let Some(main) = &guard.main_exe {
        if (main.base..main.end).contains(&addr64) {
            return Some(main.base as usize);
        }
    }
    for m in &guard.pe_modules {
        if (m.handle as u64..m.end).contains(&addr64) {
            return Some(m.handle);
        }
    }
    None
}

pub fn increment_module_refcount(handle: usize) {
    let mut guard = state().lock().unwrap();
    if let Some(idx) = guard.find_pe_by_handle(handle) {
        guard.pe_modules[idx].refcount = guard.pe_modules[idx].refcount.saturating_add(1);
    }
}

pub fn module_path_or_name(handle: usize) -> Option<Result<PathBuf, String>> {
    let guard = state().lock().unwrap();
    if handle == 0 {
        return guard.main_exe.as_ref().map(|m| Ok(m.path.clone()));
    }
    if let Some(main) = &guard.main_exe {
        if main.base as usize == handle {
            return Some(Ok(main.path.clone()));
        }
    }
    if let Some(idx) = guard.find_pe_by_handle(handle) {
        return Some(Ok(guard.pe_modules[idx].path.clone()));
    }
    if let Some(virt) = guard.find_virtual_by_handle(handle) {
        return Some(Err(format!("C:\\Windows\\System32\\{}", virt.canonical)));
    }
    None
}

pub fn free_library(handle: usize) -> bool {
    let detach: Option<(u64, u64, u64)> = {
        let mut guard = state().lock().unwrap();
        if guard.find_virtual_by_handle(handle).is_some() {
            return true;
        }
        let Some(idx) = guard.find_pe_by_handle(handle) else {
            return false;
        };
        if guard.pe_modules[idx].refcount > 1 {
            guard.pe_modules[idx].refcount -= 1;
            return true;
        }
        let removed = guard.pe_modules.remove(idx);
        Some((
            removed.handle as u64,
            if removed.has_entry { removed.entry } else { 0 },
            removed.end,
        ))
    };
    if let Some((base, entry, end)) = detach {
        if entry != 0 {
            let _ = invoke_dll_main(base, entry, 0);
        }
        crate::loader::unregister_tls_module(base);
        sys::unmap(base, (end - base) as usize);
    }
    true
}

pub fn resolve_export(hmodule: usize, sym: &ImportSymbol) -> Option<u64> {
    resolve_export_depth(hmodule, sym, 0)
}

fn resolve_export_depth(hmodule: usize, sym: &ImportSymbol, depth: usize) -> Option<u64> {
    if depth > 16 {
        return None;
    }
    let virt_name = {
        let guard = state().lock().unwrap();
        guard.find_virtual_by_handle(hmodule).map(|v| v.canonical.clone())
    };
    if let Some(dll) = virt_name {
        let reg = translate::registry().read().unwrap();
        return match sym {
            ImportSymbol::Name(name) => reg.resolve_name(&dll, name).map(|a| a as u64),
            ImportSymbol::Ordinal(ord) => reg.resolve_ordinal(&dll, *ord).map(|a| a as u64),
        };
    }

    let target = {
        let guard = state().lock().unwrap();
        let from_main = guard.main_exe.as_ref().and_then(|main| {
            if main.base as usize == hmodule {
                match sym {
                    ImportSymbol::Name(name) => main.exports.by_name.get(name).cloned(),
                    ImportSymbol::Ordinal(ord) => main.exports.by_ordinal.get(ord).cloned(),
                }
            } else {
                None
            }
        });
        from_main.or_else(|| {
            let idx = guard.find_pe_by_handle(hmodule)?;
            let exps = &guard.pe_modules[idx].exports;
            match sym {
                ImportSymbol::Name(name) => exps.by_name.get(name).cloned(),
                ImportSymbol::Ordinal(ord) => exps.by_ordinal.get(ord).cloned(),
            }
        })
    }?;

    match target {
        ExportTarget::Address(addr) => Some(addr),
        ExportTarget::Forwarder { dll, symbol } => {
            let next_mod = load_library(&dll).ok()?;
            resolve_export_depth(next_mod, &symbol, depth + 1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pe_export_resolves_without_main_exe_and_segments_track_protection() {
        let mut exps = ExportTable::default();
        exps.by_name
            .insert("DemoExport".into(), ExportTarget::Address(0x1_8000_1234));
        let mut st = ModuleState::new();
        st.pe_modules.push(PeModule {
            handle: 0x1_8000_0000,
            end: 0x1_8000_4000,
            name_lower: "demo.dll".into(),
            path: PathBuf::from("demo.dll"),
            refcount: 1,
            entry: 0,
            has_entry: false,
            exports: exps,
            segments: vec![PeSegRegion {
                start: 0x1_8000_1000,
                end: 0x1_8000_3000,
                protect: 0x02,
            }],
        });
        assert!(st.main_exe.is_none());
        let idx = st.find_pe_by_handle(0x1_8000_0000).unwrap();
        let target = st.pe_modules[idx].exports.by_name.get("DemoExport");
        assert!(matches!(target, Some(ExportTarget::Address(0x1_8000_1234))));
        assert_eq!(st.pe_modules[idx].segments[0].end - st.pe_modules[idx].segments[0].start, 0x2000);
    }
}
