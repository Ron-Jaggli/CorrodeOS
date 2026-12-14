//! Loading a Windows program (and its side-by-side PE DLLs) into this
//! process, setting up TEB/PEB/TLS, spawning Windows threads, and handling
//! faults (with Vectored Exception Handling recovery or crash reporting).

use std::alloc::{self, Layout};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::modules::{self, MainModuleInfo, PeSegRegion};
use crate::process::SyncObj;
use crate::sys::{self, PROT_READ, PROT_WRITE};
use crate::{k32, msvcrt, process};

const PAGE: u64 = 4096;
const MAX_TLS_SLOTS: usize = 128;

/// Why a program could not be started: said to the person, as one message.
pub struct Refusal(pub String);

/// A program, mapped and bound, ready to run.
pub struct Loaded {
    entry: u64,
    callbacks: u64,
    peb: u64,
    teb: u64,
    stack: usize,
    pending_dlls: Vec<(u64, u64, u64)>,
    pub base: u64,
}

#[derive(Clone)]
struct TlsModule {
    template: Vec<u8>,
    len: usize,
    base: u64,
    callbacks: u64,
}

struct TlsBlock {
    ptr: usize,
    layout: Layout,
}

struct ThreadTls {
    vec_addr: u64,
    blocks: Vec<TlsBlock>,
}

struct TlsRegistry {
    modules: Vec<TlsModule>,
    threads: HashMap<u32, ThreadTls>,
}

impl TlsRegistry {
    fn new() -> Self {
        Self {
            modules: Vec::new(),
            threads: HashMap::new(),
        }
    }
}

static TLS_REGISTRY: OnceLock<Mutex<TlsRegistry>> = OnceLock::new();
static SHARED_PEB: AtomicU64 = AtomicU64::new(0);
static STACK_LOW: AtomicU64 = AtomicU64::new(0);
static STACK_HIGH: AtomicU64 = AtomicU64::new(0);

const MOST_STACK: u64 = 1 << 30;
const LEAST_STACK: u64 = 8 << 20;

fn tls_registry() -> &'static Mutex<TlsRegistry> {
    TLS_REGISTRY.get_or_init(|| Mutex::new(TlsRegistry::new()))
}

fn alloc_tls_block(module: &TlsModule) -> Option<TlsBlock> {
    let size = module.len.max(module.template.len()).max(16);
    let layout = Layout::from_size_align(size, 64).ok()?;
    // SAFETY: non-zero aligned layout.
    let ptr = unsafe { alloc::alloc_zeroed(layout) };
    if ptr.is_null() {
        return None;
    }
    if !module.template.is_empty() {
        // SAFETY: `template.len() <= size`, and `ptr` is freshly zeroed and exclusive.
        unsafe {
            std::ptr::copy_nonoverlapping(module.template.as_ptr(), ptr, module.template.len());
        }
    }
    Some(TlsBlock {
        ptr: ptr as usize,
        layout,
    })
}

/// Register a PE module's static TLS directory and backfill its slot in any live threads.
pub fn register_tls_module(
    template: Vec<u8>,
    len: u64,
    base: u64,
    callbacks: u64,
) -> Result<u32, String> {
    let len_usize = usize::try_from(len).map_err(|_| "TLS block exceeds address space".to_string())?;
    let mut reg = tls_registry().lock().unwrap();
    let idx = reg.modules.len();
    if idx >= MAX_TLS_SLOTS {
        return Err(format!("too many static TLS modules (max {MAX_TLS_SLOTS})"));
    }
    let module = TlsModule {
        template,
        len: len_usize,
        base,
        callbacks,
    };
    let mut new_blocks: Vec<TlsBlock> = Vec::with_capacity(reg.threads.len());
    for _ in 0..reg.threads.len() {
        let Some(blk) = alloc_tls_block(&module) else {
            for b in new_blocks {
                // SAFETY: freeing freshly allocated block on allocation failure.
                unsafe { alloc::dealloc(b.ptr as *mut u8, b.layout) };
            }
            return Err("out of memory for TLS block".into());
        };
        new_blocks.push(blk);
    }
    reg.modules.push(module);
    for (thread, blk) in reg.threads.values_mut().zip(new_blocks) {
        // SAFETY: `thread.vec_addr` points into a mapped TEB page with space for `MAX_TLS_SLOTS` pointers.
        unsafe {
            ((thread.vec_addr as *mut u64).add(idx)).write(blk.ptr as u64);
        }
        thread.blocks.push(blk);
    }
    Ok(idx as u32)
}

/// Clear TLS callbacks for an unloaded PE module so newly spawned threads do not
/// jump into unmapped memory (keeps TLS slot indices stable for other modules).
pub fn unregister_tls_module(base: u64) {
    let mut reg = tls_registry().lock().unwrap();
    for m in &mut reg.modules {
        if m.base == base {
            m.callbacks = 0;
        }
    }
}

fn attach_thread_tls(tid: u32, vec_addr: u64) {
    let mut reg = tls_registry().lock().unwrap();
    let mut blocks = Vec::with_capacity(reg.modules.len());
    for (idx, module) in reg.modules.iter().enumerate() {
        if let Some(blk) = alloc_tls_block(module) {
            // SAFETY: `vec_addr` points into the thread's mapped TEB page (`MAX_TLS_SLOTS` slots).
            unsafe {
                ((vec_addr as *mut u64).add(idx)).write(blk.ptr as u64);
            }
            blocks.push(blk);
        }
    }
    reg.threads.insert(tid, ThreadTls { vec_addr, blocks });
}

fn detach_thread_tls(tid: u32) {
    let removed = tls_registry().lock().unwrap().threads.remove(&tid);
    if let Some(thread) = removed {
        for blk in thread.blocks {
            // SAFETY: `blk.ptr` was allocated with `blk.layout` and belongs exclusively to this exited thread.
            unsafe { alloc::dealloc(blk.ptr as *mut u8, blk.layout) };
        }
    }
}

fn tls_callback_snapshot() -> Vec<(u64, u64)> {
    tls_registry()
        .lock()
        .unwrap()
        .modules
        .iter()
        .filter(|m| m.callbacks != 0)
        .map(|m| (m.base, m.callbacks))
        .collect()
}

/// Dry-run check used by `--check` without leaving mappings or running DllMain.
pub fn check_only(bytes: &[u8]) -> Result<(), Refusal> {
    let dirs = modules::search_dirs();
    let allow_jit = modules::allow_jit();
    modules::preflight_check(bytes, &dirs, allow_jit).map_err(Refusal)
}

pub fn load(bytes: &[u8], program_path: &Path) -> Result<Loaded, Refusal> {
    let allow_jit = modules::allow_jit();
    let mut pending_dlls = Vec::new();
    let (pe, first, last) = modules::map_pe_and_bind(bytes, false, allow_jit, |dll, sym| {
        modules::resolve_main_import(dll, sym, &mut pending_dlls)
    })
    .map_err(Refusal)?;

    let tls_template = pe.tls.as_ref().map(|t| t.template.to_vec()).unwrap_or_default();
    let tls_len = pe.tls.as_ref().map_or(0, |t| t.len);
    let callbacks = pe.tls.as_ref().map_or(0, |t| t.callbacks);

    let env_len = 4 * PAGE;
    let Some(teb) = sys::map(0, env_len as usize, PROT_READ | PROT_WRITE) else {
        return Err(Refusal("out of memory".into()));
    };
    let peb = teb + 2 * PAGE;
    let proc_params = teb + 3 * PAGE;
    SHARED_PEB.store(peb, Ordering::Relaxed);

    init_teb_fields(teb, peb, std::process::id());
    // SAFETY: PEB and ProcessParameters pages are mapped and writable.
    unsafe {
        ((peb + 0x10) as *mut u64).write(pe.base); // ImageBaseAddress
        ((peb + 0x20) as *mut u64).write(proc_params); // ProcessParameters
        ((peb + 0x30) as *mut u64).write(process::get_process_heap() as u64); // ProcessHeap
        ((peb + 0x118) as *mut u32).write(10); // OSMajorVersion
        ((peb + 0x11C) as *mut u32).write(0); // OSMinorVersion
        ((peb + 0x120) as *mut u16).write(19045); // OSBuildNumber
        ((peb + 0x124) as *mut u32).write(2); // OSPlatformId (VER_PLATFORM_WIN32_NT)
        ((proc_params + 0x0) as *mut u32).write(PAGE as u32); // MaximumLength
        ((proc_params + 0x4) as *mut u32).write(0x400); // Length
        ((proc_params + 0x8) as *mut u32).write(1); // Flags (RTL_USER_PROC_PARAMS_NORMALIZED)
    }

    let stack = pe.stack_reserve.clamp(LEAST_STACK, MOST_STACK) as usize;
    let base = pe.base;
    let entry = pe.entry;
    let exports = pe.exports.clone();
    let segments: Vec<PeSegRegion> = pe.segments.iter().map(PeSegRegion::from_pe_segment).collect();
    drop(pe);

    modules::set_main_module(MainModuleInfo {
        base,
        end: last,
        path: program_path.to_path_buf(),
        exports,
        tls_template,
        tls_len,
        tls_callbacks: callbacks,
        segments,
    });
    let _ = first;

    Ok(Loaded {
        entry,
        callbacks,
        peb,
        teb,
        stack,
        pending_dlls,
        base,
    })
}

fn init_teb_fields(teb: u64, peb: u64, tid: u32) {
    let tls_vector = teb + PAGE + 0x900;
    let set = |address: u64, value: u64| {
        // SAFETY: inside the mapped TEB pages.
        unsafe { (address as *mut u64).write(value) };
    };
    set(teb + 0x30, teb); // NT_TIB.Self
    set(teb + 0x40, u64::from(std::process::id())); // ClientId.UniqueProcess
    set(teb + 0x48, u64::from(tid)); // ClientId.UniqueThread
    set(teb + 0x58, tls_vector); // ThreadLocalStoragePointer
    set(teb + 0x60, peb); // ProcessEnvironmentBlock
}

pub(crate) fn invoke_tls_callbacks(callbacks: u64, base: u64, reason: u32) {
    type Callback = extern "win64" fn(*mut std::ffi::c_void, u32, *mut std::ffi::c_void);
    if callbacks == 0 {
        return;
    }
    let mut at = callbacks as *const u64;
    loop {
        // SAFETY: validated zero-terminated TLS callback array inside mapped image.
        let callback = unsafe { at.read() };
        if callback == 0 {
            break;
        }
        // SAFETY: Windows TLS callback pointer from PE image.
        let callback: Callback = unsafe { std::mem::transmute(callback as usize) };
        callback(base as *mut _, reason, std::ptr::null_mut());
        // SAFETY: advancing to next callback slot.
        at = unsafe { at.add(1) };
    }
}

/// Start the Windows program on a thread of its own with the requested stack.
pub fn run(loaded: Loaded) -> ! {
    let Loaded {
        entry,
        callbacks,
        peb,
        teb,
        stack,
        pending_dlls,
        base,
    } = loaded;
    let thread = std::thread::Builder::new()
        .name("windows".into())
        .stack_size(stack + (1 << 20))
        .spawn(move || {
            let tid = sys::current_tid();
            process::set_current_thread_id(tid);
            init_teb_fields(teb, peb, tid);
            attach_thread_tls(tid, teb + PAGE + 0x900);
            if !sys::set_gs(teb) {
                eprintln!("verdigris: Linux would not point gs at the thread block");
                std::process::exit(1);
            }
            let here = &base as *const u64 as u64;
            let top = here.div_ceil(PAGE) * PAGE;
            let low = top.saturating_sub(stack as u64);
            // SAFETY: TEB pages are writable.
            unsafe {
                ((teb + 0x08) as *mut u64).write(top);
                ((teb + 0x10) as *mut u64).write(low);
            }
            STACK_LOW.store(low, Ordering::Relaxed);
            STACK_HIGH.store(top, Ordering::Relaxed);
            sys::on_fault(on_fault);
            start(entry, callbacks, base, pending_dlls)
        });
    match thread {
        Ok(handle) => {
            let _ = handle.join();
            k32::terminate(0)
        }
        Err(error) => {
            eprintln!("verdigris: cannot start a thread for the program: {error}");
            std::process::exit(1)
        }
    }
}

fn start(entry: u64, callbacks: u64, base: u64, pending_dlls: Vec<(u64, u64, u64)>) -> ! {
    type Entry = extern "win64" fn() -> u32;
    const DLL_PROCESS_ATTACH: u32 = 1;

    let _ = process::now_ns();
    msvcrt::before_main();
    modules::run_pending_dll_mains(pending_dlls);
    invoke_tls_callbacks(callbacks, base, DLL_PROCESS_ATTACH);
    // SAFETY: validated executable entry point.
    let entry: Entry = unsafe { std::mem::transmute(entry as usize) };
    let code = entry();
    k32::terminate(code)
}

/// Spawn a new Windows thread (`CreateThread` / `_beginthreadex`).
pub fn spawn_windows_thread(
    entry: usize,
    param: usize,
    stack_size: usize,
    suspended: bool,
    sync_obj: Arc<SyncObj>,
) -> Option<u32> {
    let stack = (stack_size as u64).clamp(LEAST_STACK, MOST_STACK) as usize;
    let (tid_tx, tid_rx) = std::sync::mpsc::channel();
    let peb = SHARED_PEB.load(Ordering::Relaxed);

    let builder = std::thread::Builder::new()
        .name("win-thread".into())
        .stack_size(stack + (512 * 1024));
    let spawned = builder.spawn(move || {
        let tid = sys::current_tid();
        process::set_current_thread_id(tid);
        let teb_len = (2 * PAGE) as usize;
        let Some(teb) = sys::map(0, teb_len, PROT_READ | PROT_WRITE) else {
            let _ = tid_tx.send(None);
            sync_obj.finish_thread(1);
            return;
        };
        let tls_vec = teb + PAGE + 0x900;

        // SAFETY: mapped TEB pages.
        unsafe {
            ((teb + 0x30) as *mut u64).write(teb);
            ((teb + 0x40) as *mut u64).write(u64::from(std::process::id()));
            ((teb + 0x48) as *mut u64).write(u64::from(tid));
            ((teb + 0x58) as *mut u64).write(tls_vec);
            ((teb + 0x60) as *mut u64).write(peb);
            let marker = 0u64;
            let top = (&marker as *const u64 as u64).div_ceil(PAGE) * PAGE;
            let low = top.saturating_sub(stack as u64);
            ((teb + 0x08) as *mut u64).write(top);
            ((teb + 0x10) as *mut u64).write(low);
        }

        if !sys::set_gs(teb) {
            sys::unmap(teb, teb_len);
            let _ = tid_tx.send(None);
            sync_obj.finish_thread(1);
            return;
        }
        attach_thread_tls(tid, tls_vec);
        sys::install_altstack();
        process::set_current_thread_exit_info(sync_obj.clone(), teb, teb_len);
        sync_obj.set_thread_id(tid);
        let _ = tid_tx.send(Some(tid));

        if suspended {
            sync_obj.wait_until_resumed();
        }

        for (mod_base, callbacks) in tls_callback_snapshot() {
            invoke_tls_callbacks(callbacks, mod_base, 2); // DLL_THREAD_ATTACH
        }

        let mut exit_jmp = sys::ExitJmpBuf::default();
        let exit_jmp_ptr: *mut sys::ExitJmpBuf = &mut exit_jmp;
        process::set_current_thread_exit_jmp(exit_jmp_ptr);
        let ctx = (entry, param);
        extern "C" fn run_thread_entry(ctx_ptr: usize) -> u32 {
            // SAFETY: points to live `(entry, param)` on the calling thread's stack.
            let &(entry, param) = unsafe { &*(ctx_ptr as *const (usize, usize)) };
            type ThreadProc = extern "win64" fn(usize) -> u32;
            // SAFETY: Windows thread entry point provided to CreateThread.
            let func: ThreadProc = unsafe { std::mem::transmute(entry) };
            func(param)
        }
        // SAFETY: `exit_jmp_ptr` and `ctx` remain live until `run_thread_entry` completes or unwinds via `ExitThread`.
        let code = unsafe {
            sys::verdigris_exit_catch_call(
                exit_jmp_ptr,
                run_thread_entry,
                (&ctx as *const (usize, usize)) as usize,
            )
        };
        process::clear_current_thread_exit_jmp();

        for (mod_base, callbacks) in tls_callback_snapshot() {
            invoke_tls_callbacks(callbacks, mod_base, 3); // DLL_THREAD_DETACH
        }
        detach_thread_tls(tid);
        process::cleanup_current_thread();
        if let Some((sync, teb_addr, len)) = process::take_current_thread_exit_info() {
            sys::unmap(teb_addr, len);
            sync.finish_thread(code);
        }
    });

    if spawned.is_err() {
        return None;
    }
    tid_rx.recv().ok().flatten()
}

extern "C" fn on_fault(signal: i32, info: *const u8, context: *mut u8) {
    if process::dispatch_veh(signal, info, context) {
        return;
    }
    let fault = sys::fault_from(info, context);
    let low = STACK_LOW.load(Ordering::Relaxed);
    let what = match signal {
        sys::SIGSEGV | sys::SIGBUS if low != 0 && fault.address >= low.saturating_sub(1 << 16) && fault.address < low + (1 << 16) => {
            "stack overflow".to_string()
        }
        sys::SIGSEGV | sys::SIGBUS => format!("access violation at address {:#x}", fault.address),
        sys::SIGILL => "illegal instruction".to_string(),
        sys::SIGFPE => "arithmetic exception (divide by zero or overflow)".to_string(),
        _ => format!("signal {signal}"),
    };
    let place = if let Some((module, off)) = modules::module_containing(fault.ip) {
        format!("in {module} at base+{off:#x}")
    } else {
        format!("at {:#x}, outside any loaded PE module", fault.ip)
    };
    crate::console::flush();
    let message = format!("verdigris: the program crashed: {what}, {place}\n");
    sys::write_fd(sys::STDERR_FD, message.as_bytes());
    // SAFETY: ends the process on an unhandled fatal fault.
    unsafe { sys::_exit(128 + signal) }
}
