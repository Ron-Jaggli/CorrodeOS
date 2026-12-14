//! Kernel32 process, threading, synchronization, virtual memory, heap, TLS/FLS,
//! vectored exception handling, time, and system information APIs.

use std::alloc::Layout;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::k32::{self, fail, set_last_error};
use crate::{modules, sys};

pub const ERROR_ACCESS_DENIED: u32 = 5;
pub const ERROR_INVALID_HANDLE: u32 = 6;
pub const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;
pub const ERROR_INVALID_PARAMETER: u32 = 87;
pub const ERROR_INSUFFICIENT_BUFFER: u32 = 122;
pub const ERROR_NOT_OWNER: u32 = 288;
pub const ERROR_TOO_MANY_POSTS: u32 = 298;
pub const ERROR_INVALID_ADDRESS: u32 = 487;
pub const ERROR_NO_UNICODE_TRANSLATION: u32 = 1113;

const WAIT_OBJECT_0: u32 = 0;
const WAIT_TIMEOUT: u32 = 0x102;
const WAIT_FAILED: u32 = u32::MAX;
const INFINITE: u32 = u32::MAX;
const STILL_ACTIVE: u32 = 259;

// ---------------------------------------------------------------- thread id

thread_local! {
    static THREAD_ID: Cell<u32> = Cell::new(sys::current_tid());
    static THREAD_EXIT_INFO: std::cell::RefCell<Option<(std::sync::Arc<SyncObj>, u64, usize)>> = const { std::cell::RefCell::new(None) };
    static CURRENT_THREAD_SYNC: std::cell::RefCell<Option<std::sync::Arc<SyncObj>>> = const { std::cell::RefCell::new(None) };
    static THREAD_EXIT_JMP: Cell<*const sys::ExitJmpBuf> = const { Cell::new(std::ptr::null()) };
}

pub fn set_current_thread_exit_info(sync: std::sync::Arc<SyncObj>, teb: u64, teb_len: usize) {
    CURRENT_THREAD_SYNC.with(|slot| *slot.borrow_mut() = Some(sync.clone()));
    THREAD_EXIT_INFO.with(|slot| *slot.borrow_mut() = Some((sync, teb, teb_len)));
}

pub fn current_thread_sync() -> std::sync::Arc<SyncObj> {
    CURRENT_THREAD_SYNC.with(|slot| {
        if let Some(existing) = slot.borrow().as_ref() {
            return existing.clone();
        }
        let created = Arc::new(SyncObj::Thread {
            tid: Mutex::new(current_thread_id()),
            exit_code: Mutex::new(None),
            resumed: (Mutex::new(true), Condvar::new()),
            done: Condvar::new(),
        });
        *slot.borrow_mut() = Some(created.clone());
        created
    })
}

pub fn take_current_thread_exit_info() -> Option<(std::sync::Arc<SyncObj>, u64, usize)> {
    THREAD_EXIT_INFO.with(|slot| slot.borrow_mut().take())
}

pub fn set_current_thread_exit_jmp(jmp: *const sys::ExitJmpBuf) {
    THREAD_EXIT_JMP.with(|slot| slot.set(jmp));
}

pub fn clear_current_thread_exit_jmp() {
    THREAD_EXIT_JMP.with(|slot| slot.set(std::ptr::null()));
}

pub fn set_current_thread_id(tid: u32) {
    THREAD_ID.with(|c| c.set(tid));
}

pub fn current_thread_id() -> u32 {
    THREAD_ID.with(|c| c.get())
}

// ---------------------------------------------------------------- global wait bus

static WAIT_BUS: OnceLock<(Mutex<u64>, Condvar)> = OnceLock::new();

fn wait_bus() -> &'static (Mutex<u64>, Condvar) {
    WAIT_BUS.get_or_init(|| (Mutex::new(0), Condvar::new()))
}

fn notify_wait_bus() {
    let (lock, cv) = wait_bus();
    let mut seq = lock.lock().unwrap();
    *seq = seq.wrapping_add(1);
    cv.notify_all();
}

// ---------------------------------------------------------------- heap

const HEADER: usize = 16;

pub fn allocate(size: usize, zeroed: bool) -> *mut u8 {
    let Some(total) = size.checked_add(HEADER) else {
        return std::ptr::null_mut();
    };
    let Ok(layout) = Layout::from_size_align(total, 16) else {
        return std::ptr::null_mut();
    };
    // SAFETY: non-zero layout.
    let block = unsafe {
        if zeroed {
            std::alloc::alloc_zeroed(layout)
        } else {
            std::alloc::alloc(layout)
        }
    };
    if block.is_null() {
        return block;
    }
    // SAFETY: `block` has at least `HEADER` bytes.
    unsafe {
        (block as *mut usize).write(total);
        block.add(HEADER)
    }
}

/// # Safety
/// `block` came from `allocate` and has not been released.
pub unsafe fn size_of(block: *mut u8) -> usize {
    // SAFETY: caller's promise.
    unsafe { (block.sub(HEADER) as *const usize).read() - HEADER }
}

/// # Safety
/// `block` is null or came from `allocate` and has not been released.
pub unsafe fn release(block: *mut u8) {
    if block.is_null() {
        return;
    }
    // SAFETY: caller's promise.
    unsafe {
        let start = block.sub(HEADER);
        let total = (start as *const usize).read();
        std::alloc::dealloc(start, Layout::from_size_align_unchecked(total, 16));
    }
}

/// # Safety
/// `block` is null or came from `allocate` and has not been released.
pub unsafe fn resize(block: *mut u8, size: usize, zeroed: bool) -> *mut u8 {
    if block.is_null() {
        return allocate(size, zeroed);
    }
    let new = allocate(size, zeroed);
    if !new.is_null() {
        // SAFETY: both blocks belong to this allocator.
        unsafe {
            let old = size_of(block);
            std::ptr::copy_nonoverlapping(block, new, old.min(size));
            release(block);
        }
    }
    new
}

const PROCESS_HEAP: isize = 0x7000;
const HEAP_ZERO_MEMORY: u32 = 0x8;
const HEAP_REALLOC_IN_PLACE_ONLY: u32 = 0x10;

static EXTRA_HEAPS: OnceLock<Mutex<Vec<isize>>> = OnceLock::new();
static HAS_EXTRA_HEAPS: AtomicBool = AtomicBool::new(false);
static NEXT_HEAP: AtomicU32 = AtomicU32::new(0x7010);

fn extra_heaps() -> &'static Mutex<Vec<isize>> {
    EXTRA_HEAPS.get_or_init(|| Mutex::new(Vec::new()))
}

fn valid_heap(heap: isize) -> bool {
    heap == PROCESS_HEAP
        || (HAS_EXTRA_HEAPS.load(Ordering::Acquire) && extra_heaps().lock().unwrap().contains(&heap))
}

pub extern "win64" fn get_process_heap() -> isize {
    PROCESS_HEAP
}

pub extern "win64" fn heap_create(_options: u32, _init_size: usize, _max_size: usize) -> isize {
    let h = NEXT_HEAP.fetch_add(0x10, Ordering::Relaxed) as isize;
    extra_heaps().lock().unwrap().push(h);
    HAS_EXTRA_HEAPS.store(true, Ordering::Release);
    h
}

pub extern "win64" fn heap_destroy(heap: isize) -> i32 {
    if heap == PROCESS_HEAP {
        return fail(ERROR_ACCESS_DENIED, 0);
    }
    let mut list = extra_heaps().lock().unwrap();
    if let Some(pos) = list.iter().position(|h| *h == heap) {
        list.swap_remove(pos);
        1
    } else {
        fail(ERROR_INVALID_HANDLE, 0)
    }
}

pub extern "win64" fn heap_alloc(heap: isize, flags: u32, size: usize) -> *mut u8 {
    if !valid_heap(heap) {
        return fail(ERROR_INVALID_PARAMETER, std::ptr::null_mut());
    }
    let block = allocate(size.max(1), flags & HEAP_ZERO_MEMORY != 0);
    if block.is_null() {
        set_last_error(ERROR_NOT_ENOUGH_MEMORY);
    }
    block
}

/// # Safety
/// `block` is null or from `heap_alloc`.
pub unsafe extern "win64" fn heap_free(heap: isize, _flags: u32, block: *mut u8) -> i32 {
    if !valid_heap(heap) {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: caller's promise.
    unsafe { release(block) };
    1
}

/// # Safety
/// `block` is null or from `heap_alloc`.
pub unsafe extern "win64" fn heap_re_alloc(heap: isize, flags: u32, block: *mut u8, size: usize) -> *mut u8 {
    if !valid_heap(heap) {
        return fail(ERROR_INVALID_PARAMETER, std::ptr::null_mut());
    }
    if block.is_null() {
        return heap_alloc(heap, flags, size);
    }
    if flags & HEAP_REALLOC_IN_PLACE_ONLY != 0 {
        // SAFETY: caller's promise.
        let old = unsafe { size_of(block) };
        if size <= old {
            return block;
        }
        return fail(ERROR_NOT_ENOUGH_MEMORY, std::ptr::null_mut());
    }
    // SAFETY: caller's promise.
    let new = unsafe { resize(block, size.max(1), flags & HEAP_ZERO_MEMORY != 0) };
    if new.is_null() {
        set_last_error(ERROR_NOT_ENOUGH_MEMORY);
    }
    new
}

/// # Safety
/// `block` is from `heap_alloc`.
pub unsafe extern "win64" fn heap_size(heap: isize, _flags: u32, block: *mut u8) -> usize {
    if !valid_heap(heap) || block.is_null() {
        return fail(ERROR_INVALID_PARAMETER, usize::MAX);
    }
    // SAFETY: caller's promise.
    unsafe { size_of(block) }
}

pub extern "win64" fn local_alloc(flags: u32, size: usize) -> *mut u8 {
    allocate(size.max(1), flags & 0x40 != 0)
}

/// # Safety
/// `ptr` is null or from `local_alloc`.
pub unsafe extern "win64" fn local_free(ptr: *mut u8) -> *mut u8 {
    // SAFETY: caller's promise.
    unsafe { release(ptr) };
    std::ptr::null_mut()
}

pub extern "win64" fn global_alloc(flags: u32, size: usize) -> *mut u8 {
    allocate(size.max(1), flags & 0x40 != 0)
}

/// # Safety
/// `ptr` is null or from `global_alloc`.
pub unsafe extern "win64" fn global_free(ptr: *mut u8) -> *mut u8 {
    // SAFETY: caller's promise.
    unsafe { release(ptr) };
    std::ptr::null_mut()
}

pub extern "win64" fn global_lock(ptr: *mut u8) -> *mut u8 {
    ptr
}

pub extern "win64" fn global_unlock(_ptr: *mut u8) -> i32 {
    1
}

/// # Safety
/// `ptr` is from `global_alloc`.
pub unsafe extern "win64" fn global_size(ptr: *mut u8) -> usize {
    if ptr.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    unsafe { size_of(ptr) }
}

// ---------------------------------------------------------------- virtual memory

const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const MEM_RELEASE: u32 = 0x8000;
const PAGE_NOACCESS: u32 = 0x01;
const PAGE_READONLY: u32 = 0x02;
const PAGE_READWRITE: u32 = 0x04;
const PAGE_WRITECOPY: u32 = 0x08;
const PAGE_EXECUTE: u32 = 0x10;
const PAGE_EXECUTE_READ: u32 = 0x20;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const PAGE_EXECUTE_WRITECOPY: u32 = 0x80;

#[derive(Clone, Copy)]
struct VmRegion {
    start: usize,
    len: usize,
    protect: u32,
}

static MAPPED: OnceLock<Mutex<Vec<VmRegion>>> = OnceLock::new();

fn mapped_vm() -> &'static Mutex<Vec<VmRegion>> {
    MAPPED.get_or_init(|| Mutex::new(Vec::new()))
}

fn win_prot_to_linux(protect: u32, allow_jit: bool) -> Option<i32> {
    let base = protect & 0xff;
    match base {
        PAGE_NOACCESS => Some(sys::PROT_NONE),
        PAGE_READONLY => Some(sys::PROT_READ),
        PAGE_READWRITE | PAGE_WRITECOPY => Some(sys::PROT_READ | sys::PROT_WRITE),
        PAGE_EXECUTE | PAGE_EXECUTE_READ if allow_jit => Some(sys::PROT_READ | sys::PROT_EXEC),
        PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY if allow_jit => {
            Some(sys::PROT_READ | sys::PROT_WRITE | sys::PROT_EXEC)
        }
        _ => None,
    }
}

pub extern "win64" fn virtual_alloc(address: usize, size: usize, kind: u32, protect: u32) -> usize {
    let allow_jit = modules::allow_jit();
    let Some(prot) = win_prot_to_linux(protect, allow_jit) else {
        return fail(ERROR_ACCESS_DENIED, 0);
    };
    if size == 0 || kind & (MEM_COMMIT | MEM_RESERVE) == 0 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let len = size.div_ceil(4096) * 4096;
    let mut regions = mapped_vm().lock().unwrap();
    if address != 0 {
        if let Some(region) = regions
            .iter_mut()
            .find(|r| address >= r.start && address.saturating_add(len) <= r.start + r.len)
        {
            let at = (address / 4096) * 4096;
            let span = len.min(region.start + region.len - at);
            if !sys::protect(at as u64, span, prot) {
                return fail(ERROR_INVALID_ADDRESS, 0);
            }
            region.protect = protect;
            return address;
        }
    }
    let first = if kind & MEM_COMMIT == 0 { sys::PROT_NONE } else { prot };
    match sys::map(((address as u64) / 4096) * 4096, len, first) {
        Some(at) => {
            regions.push(VmRegion {
                start: at as usize,
                len,
                protect,
            });
            at as usize
        }
        None => fail(
            if address != 0 {
                ERROR_INVALID_ADDRESS
            } else {
                ERROR_NOT_ENOUGH_MEMORY
            },
            0,
        ),
    }
}

pub extern "win64" fn virtual_free(address: usize, size: usize, kind: u32) -> i32 {
    let mut regions = mapped_vm().lock().unwrap();
    if kind & MEM_RELEASE == 0 || size != 0 {
        return 1;
    }
    match regions.iter().position(|r| r.start == address) {
        Some(at) => {
            let region = regions.swap_remove(at);
            sys::unmap(region.start as u64, region.len);
            1
        }
        None => fail(ERROR_INVALID_ADDRESS, 0),
    }
}

/// # Safety
/// `info` points at `MEMORY_BASIC_INFORMATION` (48 bytes).
pub unsafe extern "win64" fn virtual_query(address: usize, info: *mut u8, len: usize) -> usize {
    if info.is_null() || len < 48 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let regions = mapped_vm().lock().unwrap();
    let hit = regions
        .iter()
        .find(|r| address >= r.start && address < r.start + r.len)
        .copied();
    drop(regions);

    let (base, alloc_base, region_size, state, protect, mem_type) = if let Some(r) = hit {
        let page = (address / 4096) * 4096;
        (page, r.start, r.start + r.len - page, MEM_COMMIT, r.protect, 0x20000u32) // MEM_PRIVATE
    } else if let Some((alloc_base, _seg_start, seg_end, seg_prot)) = modules::query_pe_region(address) {
        let page = (address / 4096) * 4096;
        (page, alloc_base, seg_end - page, MEM_COMMIT, seg_prot, 0x1000000u32) // MEM_IMAGE
    } else {
        let page = (address / 4096) * 4096;
        (page, page, 4096usize, 0x10000u32, PAGE_NOACCESS, 0x20000u32) // MEM_FREE
    };

    let mut mbi = [0u8; 48];
    mbi[0..8].copy_from_slice(&(base as u64).to_le_bytes());
    mbi[8..16].copy_from_slice(&(alloc_base as u64).to_le_bytes());
    mbi[16..20].copy_from_slice(&protect.to_le_bytes());
    mbi[24..32].copy_from_slice(&(region_size as u64).to_le_bytes());
    mbi[32..36].copy_from_slice(&state.to_le_bytes());
    mbi[36..40].copy_from_slice(&protect.to_le_bytes());
    mbi[40..44].copy_from_slice(&mem_type.to_le_bytes());
    // SAFETY: caller's promise; `len >= 48`.
    unsafe { std::ptr::copy_nonoverlapping(mbi.as_ptr(), info, 48) };
    48
}

/// # Safety
/// `old` is null or writable.
pub unsafe extern "win64" fn virtual_protect(address: usize, len: usize, new_prot: u32, old: *mut u32) -> i32 {
    let allow_jit = modules::allow_jit();
    let Some(prot) = win_prot_to_linux(new_prot, allow_jit) else {
        return fail(ERROR_ACCESS_DENIED, 0);
    };
    if len == 0 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let page_start = (address / 4096) * 4096;
    let page_end = address.saturating_add(len).div_ceil(4096) * 4096;
    let prev = {
        let mut regions = mapped_vm().lock().unwrap();
        if let Some(r) = regions
            .iter_mut()
            .find(|r| address >= r.start && address < r.start + r.len)
        {
            let prev = r.protect;
            r.protect = new_prot;
            prev
        } else {
            drop(regions);
            modules::update_pe_protect(address, new_prot).unwrap_or(PAGE_READWRITE)
        }
    };
    if !sys::protect(page_start as u64, page_end - page_start, prot) {
        return fail(ERROR_INVALID_ADDRESS, 0);
    }
    if !old.is_null() {
        // SAFETY: caller's promise.
        unsafe { old.write_unaligned(prev) };
    }
    1
}

// ---------------------------------------------------------------- TLS / FLS

const TLS_SLOTS: usize = 1088;
const TLS_OUT_OF_INDEXES: u32 = u32::MAX;
const FLS_FREE_SENTINEL: usize = usize::MAX;

static TLS_USED: [AtomicBool; TLS_SLOTS] = [const { AtomicBool::new(false) }; TLS_SLOTS];
static TLS_ALLOC_LOCK: Mutex<()> = Mutex::new(());
static FLS_CALLBACKS: [AtomicUsize; TLS_SLOTS] = [const { AtomicUsize::new(FLS_FREE_SENTINEL) }; TLS_SLOTS];
static FLS_ALLOC_LOCK: Mutex<()> = Mutex::new(());

thread_local! {
    static TLS_VALUES: [Cell<usize>; TLS_SLOTS] = const { [const { Cell::new(0) }; TLS_SLOTS] };
    static FLS_VALUES: [Cell<usize>; TLS_SLOTS] = const { [const { Cell::new(0) }; TLS_SLOTS] };
}

pub extern "win64" fn tls_alloc() -> u32 {
    let _g = TLS_ALLOC_LOCK.lock().unwrap();
    for (slot, used) in TLS_USED.iter().enumerate() {
        if !used.load(Ordering::Relaxed) {
            TLS_VALUES.with(|v| v[slot].set(0));
            used.store(true, Ordering::Release);
            return slot as u32;
        }
    }
    fail(ERROR_NOT_ENOUGH_MEMORY, TLS_OUT_OF_INDEXES)
}

pub extern "win64" fn tls_get_value(index: u32) -> usize {
    let idx = index as usize;
    if idx >= TLS_SLOTS || !TLS_USED[idx].load(Ordering::Acquire) {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    set_last_error(0);
    TLS_VALUES.with(|v| v[idx].get())
}

pub extern "win64" fn tls_set_value(index: u32, value: usize) -> i32 {
    let idx = index as usize;
    if idx >= TLS_SLOTS || !TLS_USED[idx].load(Ordering::Acquire) {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    TLS_VALUES.with(|v| v[idx].set(value));
    1
}

pub extern "win64" fn tls_free(index: u32) -> i32 {
    let _g = TLS_ALLOC_LOCK.lock().unwrap();
    let idx = index as usize;
    let Some(slot) = TLS_USED.get(idx) else {
        return fail(ERROR_INVALID_PARAMETER, 0);
    };
    if !slot.load(Ordering::Relaxed) {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    slot.store(false, Ordering::Release);
    1
}

pub extern "win64" fn fls_alloc(callback: usize) -> u32 {
    if callback == FLS_FREE_SENTINEL {
        return fail(ERROR_INVALID_PARAMETER, TLS_OUT_OF_INDEXES);
    }
    let _g = FLS_ALLOC_LOCK.lock().unwrap();
    for (slot, entry) in FLS_CALLBACKS.iter().enumerate() {
        if entry.load(Ordering::Relaxed) == FLS_FREE_SENTINEL {
            FLS_VALUES.with(|v| v[slot].set(0));
            entry.store(callback, Ordering::Release);
            return slot as u32;
        }
    }
    fail(ERROR_NOT_ENOUGH_MEMORY, TLS_OUT_OF_INDEXES)
}

pub extern "win64" fn fls_get_value(index: u32) -> usize {
    let idx = index as usize;
    if idx >= TLS_SLOTS || FLS_CALLBACKS[idx].load(Ordering::Acquire) == FLS_FREE_SENTINEL {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    set_last_error(0);
    FLS_VALUES.with(|v| v[idx].get())
}

pub extern "win64" fn fls_set_value(index: u32, value: usize) -> i32 {
    let idx = index as usize;
    if idx >= TLS_SLOTS || FLS_CALLBACKS[idx].load(Ordering::Acquire) == FLS_FREE_SENTINEL {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    FLS_VALUES.with(|v| v[idx].set(value));
    1
}

pub extern "win64" fn fls_free(index: u32) -> i32 {
    let _g = FLS_ALLOC_LOCK.lock().unwrap();
    let idx = index as usize;
    let Some(slot) = FLS_CALLBACKS.get(idx) else {
        return fail(ERROR_INVALID_PARAMETER, 0);
    };
    if slot.load(Ordering::Relaxed) == FLS_FREE_SENTINEL {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    slot.store(FLS_FREE_SENTINEL, Ordering::Release);
    1
}

pub fn cleanup_current_thread() {
    type FlsCb = extern "win64" fn(usize);
    let mut callbacks = Vec::new();
    FLS_VALUES.with(|v| {
        for (i, slot) in FLS_CALLBACKS.iter().enumerate() {
            let cb = slot.load(Ordering::Acquire);
            if cb != FLS_FREE_SENTINEL && cb != 0 {
                let val = v[i].get();
                if val != 0 {
                    callbacks.push((cb, val));
                }
            }
        }
    });
    for (cb, val) in callbacks {
        // SAFETY: FLS destructor registered by Windows program.
        let f: FlsCb = unsafe { std::mem::transmute(cb) };
        f(val);
    }
}

// ---------------------------------------------------------------- critical sections, SRWLOCK, CV, InitOnce

#[repr(C)]
pub struct CriticalSection {
    debug_info: usize,
    lock_count: i32,
    recursion_count: i32,
    owning_thread: usize,
    lock_semaphore: usize,
    spin_count: usize,
}

#[inline]
unsafe fn cs_futex(section: *mut CriticalSection) -> &'static AtomicU32 {
    // `lock_semaphore` starts at offset 24 (8-byte aligned inside CS), low u32 is valid futex word.
    // SAFETY: `section` points at an aligned writable `CRITICAL_SECTION`.
    unsafe { &*(std::ptr::addr_of!((*section).lock_semaphore) as *const AtomicU32) }
}

#[inline]
unsafe fn cs_owner(section: *mut CriticalSection) -> &'static AtomicUsize {
    // SAFETY: `section` points at an aligned writable `CRITICAL_SECTION`.
    unsafe { &*(std::ptr::addr_of!((*section).owning_thread) as *const AtomicUsize) }
}

/// # Safety
/// `section` points at a writable `CRITICAL_SECTION`.
pub unsafe extern "win64" fn initialize_critical_section(section: *mut CriticalSection) {
    if section.is_null() {
        return;
    }
    // SAFETY: caller's promise.
    unsafe {
        section.write_unaligned(CriticalSection {
            debug_info: 0,
            lock_count: -1,
            recursion_count: 0,
            owning_thread: 0,
            lock_semaphore: 0,
            spin_count: 0,
        })
    };
}

/// # Safety
/// Same as `initialize_critical_section`.
pub unsafe extern "win64" fn initialize_critical_section_and_spin_count(
    section: *mut CriticalSection,
    spin: u32,
) -> i32 {
    // SAFETY: caller's promise.
    unsafe { initialize_critical_section(section) };
    if !section.is_null() {
        // SAFETY: caller's promise.
        unsafe { (*section).spin_count = spin as usize };
    }
    1
}

/// # Safety
/// Same as `initialize_critical_section`.
pub unsafe extern "win64" fn initialize_critical_section_ex(
    section: *mut CriticalSection,
    spin: u32,
    _flags: u32,
) -> i32 {
    // SAFETY: caller's promise.
    unsafe { initialize_critical_section_and_spin_count(section, spin) }
}

/// # Safety
/// `section` points at an initialized `CRITICAL_SECTION`.
pub unsafe extern "win64" fn enter_critical_section(section: *mut CriticalSection) {
    if section.is_null() {
        return;
    }
    let me = current_thread_id() as usize;
    // SAFETY: `section` points at an initialized, aligned `CRITICAL_SECTION`.
    let owner = unsafe { cs_owner(section) };
    if owner.load(Ordering::Relaxed) == me {
        // SAFETY: current thread already exclusively owns `section`.
        unsafe {
            let rec = (*section).recursion_count + 1;
            (*section).recursion_count = rec;
            (*section).lock_count = rec - 1;
        }
        return;
    }
    // SAFETY: `section` points at an initialized `CRITICAL_SECTION`.
    let futex = unsafe { cs_futex(section) };
    if futex.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_err() {
        // SAFETY: caller's promise.
        let mut spins = unsafe { (*section).spin_count }.min(4000);
        let mut acquired = false;
        while spins > 0 {
            if futex.load(Ordering::Relaxed) == 0
                && futex.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_ok()
            {
                acquired = true;
                break;
            }
            std::hint::spin_loop();
            spins -= 1;
        }
        if !acquired {
            while futex.swap(2, Ordering::Acquire) != 0 {
                let _ = sys::futex_wait(futex, 2, None);
            }
        }
    }
    owner.store(me, Ordering::Relaxed);
    // SAFETY: current thread now exclusively owns `section`.
    unsafe {
        (*section).recursion_count = 1;
        (*section).lock_count = 0;
    }
}

/// # Safety
/// `section` points at an initialized `CRITICAL_SECTION`.
pub unsafe extern "win64" fn try_enter_critical_section(section: *mut CriticalSection) -> i32 {
    if section.is_null() {
        return 0;
    }
    let me = current_thread_id() as usize;
    // SAFETY: `section` points at an initialized `CRITICAL_SECTION`.
    let owner = unsafe { cs_owner(section) };
    if owner.load(Ordering::Relaxed) == me {
        // SAFETY: current thread already owns `section`.
        unsafe {
            let rec = (*section).recursion_count + 1;
            (*section).recursion_count = rec;
            (*section).lock_count = rec - 1;
        }
        return 1;
    }
    // SAFETY: `section` points at an initialized `CRITICAL_SECTION`.
    let futex = unsafe { cs_futex(section) };
    if futex.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_ok() {
        owner.store(me, Ordering::Relaxed);
        // SAFETY: current thread now exclusively owns `section`.
        unsafe {
            (*section).recursion_count = 1;
            (*section).lock_count = 0;
        }
        1
    } else {
        0
    }
}

/// # Safety
/// `section` is held by this thread.
pub unsafe extern "win64" fn leave_critical_section(section: *mut CriticalSection) {
    if section.is_null() {
        return;
    }
    let me = current_thread_id() as usize;
    // SAFETY: `section` points at an initialized `CRITICAL_SECTION`.
    let owner = unsafe { cs_owner(section) };
    if owner.load(Ordering::Relaxed) != me {
        return;
    }
    // SAFETY: current thread holds `section`.
    let rec = unsafe { (*section).recursion_count };
    if rec > 1 {
        // SAFETY: caller's promise.
        unsafe {
            (*section).recursion_count = rec - 1;
            (*section).lock_count = rec - 2;
        }
        return;
    }
    // SAFETY: caller's promise before releasing ownership.
    unsafe {
        (*section).recursion_count = 0;
        (*section).lock_count = -1;
    }
    owner.store(0, Ordering::Relaxed);
    // SAFETY: `section` points at an initialized `CRITICAL_SECTION`.
    let futex = unsafe { cs_futex(section) };
    if futex.swap(0, Ordering::Release) == 2 {
        sys::futex_wake(futex, 1);
    }
}

pub extern "win64" fn delete_critical_section(_section: *mut CriticalSection) {}

// SRWLOCK (32-bit atomic state stored in low u32 of the 8-byte SRWLOCK)
const SRW_WRITER_BIT: u32 = 0x8000_0000;
const SRW_WAITERS_BIT: u32 = 0x4000_0000;
const SRW_READER_MASK: u32 = 0x3FFF_FFFF;

#[inline]
unsafe fn srw_word(lock: *mut usize) -> &'static AtomicU32 {
    // SAFETY: caller passes an aligned `SRWLOCK`.
    unsafe { &*(lock as *const AtomicU32) }
}

/// # Safety
/// `lock` is a writable `SRWLOCK`.
pub unsafe extern "win64" fn initialize_srw_lock(lock: *mut usize) {
    if !lock.is_null() {
        // SAFETY: caller's promise.
        unsafe { lock.write_unaligned(0) };
    }
}

pub extern "win64" fn acquire_srw_lock_exclusive(lock: *mut usize) {
    if lock.is_null() {
        return;
    }
    // SAFETY: valid aligned SRWLOCK.
    let w = unsafe { srw_word(lock) };
    if w.compare_exchange(0, SRW_WRITER_BIT, Ordering::Acquire, Ordering::Relaxed).is_ok() {
        return;
    }
    loop {
        let s = w.load(Ordering::Relaxed);
        if (s & (SRW_WRITER_BIT | SRW_READER_MASK)) == 0 {
            let want = SRW_WRITER_BIT | (s & SRW_WAITERS_BIT);
            if w.compare_exchange_weak(s, want, Ordering::Acquire, Ordering::Relaxed).is_ok() {
                break;
            }
            continue;
        }
        if (s & SRW_WAITERS_BIT) == 0
            && w.compare_exchange_weak(s, s | SRW_WAITERS_BIT, Ordering::Relaxed, Ordering::Relaxed).is_err()
        {
            continue;
        }
        let _ = sys::futex_wait(w, s | SRW_WAITERS_BIT, None);
    }
}

pub extern "win64" fn release_srw_lock_exclusive(lock: *mut usize) {
    if lock.is_null() {
        return;
    }
    // SAFETY: valid aligned SRWLOCK held exclusively.
    let w = unsafe { srw_word(lock) };
    let prev = w.swap(0, Ordering::Release);
    if prev & SRW_WAITERS_BIT != 0 {
        sys::futex_wake(w, i32::MAX);
    }
}

pub extern "win64" fn acquire_srw_lock_shared(lock: *mut usize) {
    if lock.is_null() {
        return;
    }
    // SAFETY: valid aligned SRWLOCK.
    let w = unsafe { srw_word(lock) };
    loop {
        let s = w.load(Ordering::Relaxed);
        if (s & SRW_WRITER_BIT) == 0 && (s & SRW_READER_MASK) < SRW_READER_MASK {
            if w.compare_exchange_weak(s, s + 1, Ordering::Acquire, Ordering::Relaxed).is_ok() {
                break;
            }
            continue;
        }
        if (s & SRW_WAITERS_BIT) == 0
            && w.compare_exchange_weak(s, s | SRW_WAITERS_BIT, Ordering::Relaxed, Ordering::Relaxed).is_err()
        {
            continue;
        }
        let _ = sys::futex_wait(w, s | SRW_WAITERS_BIT, None);
    }
}

pub extern "win64" fn release_srw_lock_shared(lock: *mut usize) {
    if lock.is_null() {
        return;
    }
    // SAFETY: valid aligned SRWLOCK held shared.
    let w = unsafe { srw_word(lock) };
    loop {
        let s = w.load(Ordering::Relaxed);
        let readers = s & SRW_READER_MASK;
        if readers == 0 {
            break;
        }
        let new_readers = readers - 1;
        let new_s = if new_readers == 0 {
            0
        } else {
            (s & !SRW_READER_MASK) | new_readers
        };
        if w.compare_exchange_weak(s, new_s, Ordering::Release, Ordering::Relaxed).is_ok() {
            if new_readers == 0 && (s & SRW_WAITERS_BIT) != 0 {
                sys::futex_wake(w, i32::MAX);
            }
            break;
        }
    }
}

pub extern "win64" fn try_acquire_srw_lock_exclusive(lock: *mut usize) -> u8 {
    if lock.is_null() {
        return 0;
    }
    // SAFETY: valid aligned SRWLOCK.
    let w = unsafe { srw_word(lock) };
    let s = w.load(Ordering::Relaxed);
    if (s & (SRW_WRITER_BIT | SRW_READER_MASK)) == 0
        && w.compare_exchange(s, SRW_WRITER_BIT | (s & SRW_WAITERS_BIT), Ordering::Acquire, Ordering::Relaxed).is_ok()
    {
        1
    } else {
        0
    }
}

pub extern "win64" fn try_acquire_srw_lock_shared(lock: *mut usize) -> u8 {
    if lock.is_null() {
        return 0;
    }
    // SAFETY: valid aligned SRWLOCK.
    let w = unsafe { srw_word(lock) };
    loop {
        let s = w.load(Ordering::Relaxed);
        if (s & SRW_WRITER_BIT) != 0 || (s & SRW_READER_MASK) >= SRW_READER_MASK {
            return 0;
        }
        if w.compare_exchange_weak(s, s + 1, Ordering::Acquire, Ordering::Relaxed).is_ok() {
            return 1;
        }
    }
}

// CONDITION_VARIABLE (32-bit atomic generation counter stored in low u32 of CONDITION_VARIABLE)
#[inline]
unsafe fn cv_word(cv: *mut usize) -> &'static AtomicU32 {
    // SAFETY: caller passes an aligned `CONDITION_VARIABLE`.
    unsafe { &*(cv as *const AtomicU32) }
}

/// # Safety
/// `cv` is a writable `CONDITION_VARIABLE`.
pub unsafe extern "win64" fn initialize_condition_variable(cv: *mut usize) {
    if !cv.is_null() {
        // SAFETY: caller's promise.
        unsafe { cv.write_unaligned(0) };
    }
}

pub extern "win64" fn wake_condition_variable(cv: *mut usize) {
    if !cv.is_null() {
        // SAFETY: valid aligned CONDITION_VARIABLE.
        let seq = unsafe { cv_word(cv) };
        seq.fetch_add(1, Ordering::Release);
        sys::futex_wake(seq, 1);
    }
}

pub extern "win64" fn wake_all_condition_variable(cv: *mut usize) {
    if !cv.is_null() {
        // SAFETY: valid aligned CONDITION_VARIABLE.
        let seq = unsafe { cv_word(cv) };
        seq.fetch_add(1, Ordering::Release);
        sys::futex_wake(seq, i32::MAX);
    }
}

fn wait_cv_generation(seq: &AtomicU32, start_gen: u32, timeout_ms: u32) -> bool {
    if timeout_ms == INFINITE {
        while seq.load(Ordering::Acquire) == start_gen {
            let _ = sys::futex_wait(seq, start_gen, None);
        }
        return false;
    }
    let deadline = Instant::now() + Duration::from_millis(u64::from(timeout_ms));
    while seq.load(Ordering::Acquire) == start_gen {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            return true;
        }
        if sys::futex_wait(seq, start_gen, Some(rem)) == Err(110) {
            return seq.load(Ordering::Acquire) == start_gen;
        }
    }
    false
}

/// # Safety
/// `cs` is held by this thread.
pub unsafe extern "win64" fn sleep_condition_variable_cs(
    cv: *mut usize,
    cs: *mut CriticalSection,
    timeout_ms: u32,
) -> i32 {
    if cv.is_null() || cs.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: caller passes aligned CONDITION_VARIABLE and holds CS.
    let seq = unsafe { cv_word(cv) };
    let start_gen = seq.load(Ordering::Acquire);
    // SAFETY: caller holds `cs`.
    unsafe { leave_critical_section(cs) };
    let timed_out = wait_cv_generation(seq, start_gen, timeout_ms);
    // SAFETY: re-acquire before returning.
    unsafe { enter_critical_section(cs) };
    if timed_out {
        fail(1460, 0) // ERROR_TIMEOUT
    } else {
        1
    }
}

pub extern "win64" fn sleep_condition_variable_srw(
    cv: *mut usize,
    srw: *mut usize,
    timeout_ms: u32,
    flags: u32,
) -> i32 {
    if cv.is_null() || srw.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let shared = flags & 1 != 0;
    // SAFETY: caller passes aligned CONDITION_VARIABLE and holds SRWLOCK.
    let seq = unsafe { cv_word(cv) };
    let start_gen = seq.load(Ordering::Acquire);
    if shared {
        release_srw_lock_shared(srw);
    } else {
        release_srw_lock_exclusive(srw);
    }
    let timed_out = wait_cv_generation(seq, start_gen, timeout_ms);
    if shared {
        acquire_srw_lock_shared(srw);
    } else {
        acquire_srw_lock_exclusive(srw);
    }
    if timed_out {
        fail(1460, 0)
    } else {
        1
    }
}

// InitOnce
#[derive(Clone, Copy, PartialEq, Eq)]
enum OnceState {
    Pending,
    Running,
    Done(usize),
}

type OnceSync = Arc<(Mutex<OnceState>, Condvar)>;
static INIT_ONCE_MAP: OnceLock<Mutex<HashMap<usize, OnceSync>>> = OnceLock::new();

fn init_once_entry(addr: usize) -> OnceSync {
    INIT_ONCE_MAP
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap()
        .entry(addr)
        .or_insert_with(|| Arc::new((Mutex::new(OnceState::Pending), Condvar::new())))
        .clone()
}

/// # Safety
/// `init_once` is valid; `init_fn` is a `PINIT_ONCE_FN`.
pub unsafe extern "win64" fn init_once_execute_once(
    init_once: *mut usize,
    init_fn: usize,
    param: usize,
    context: *mut usize,
) -> i32 {
    if init_once.is_null() || init_fn == 0 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    type InitFn = extern "win64" fn(*mut usize, usize, *mut usize) -> i32;
    let sync = init_once_entry(init_once as usize);
    loop {
        let mut st = sync.0.lock().unwrap();
        match *st {
            OnceState::Done(ctx) => {
                if !context.is_null() {
                    // SAFETY: caller's promise.
                    unsafe { context.write_unaligned(ctx) };
                }
                return 1;
            }
            OnceState::Running => {
                st = sync.1.wait(st).unwrap();
            }
            OnceState::Pending => {
                *st = OnceState::Running;
                drop(st);
                let mut local_ctx = if context.is_null() {
                    0
                } else {
                    // SAFETY: caller's promise.
                    unsafe { context.read_unaligned() }
                };
                // SAFETY: caller-provided InitOnce callback.
                let func: InitFn = unsafe { std::mem::transmute(init_fn) };
                let ok = func(init_once, param, &mut local_ctx);
                let mut st = sync.0.lock().unwrap();
                if ok != 0 {
                    *st = OnceState::Done(local_ctx);
                    if !context.is_null() {
                        // SAFETY: caller's promise.
                        unsafe { context.write_unaligned(local_ctx) };
                    }
                    // SAFETY: caller's promise.
                    unsafe { init_once.write_unaligned(local_ctx | 1) };
                    sync.1.notify_all();
                    return 1;
                } else {
                    *st = OnceState::Pending;
                    sync.1.notify_all();
                    return 0;
                }
            }
        }
    }
}

// ---------------------------------------------------------------- sync objects & threads

pub enum SyncObj {
    Event {
        manual_reset: bool,
        signaled: Mutex<bool>,
        cv: Condvar,
    },
    MutexObj {
        state: Mutex<(u32, u32)>,
        cv: Condvar,
    },
    Semaphore {
        state: Mutex<(i32, i32)>,
        cv: Condvar,
    },
    Thread {
        tid: Mutex<u32>,
        exit_code: Mutex<Option<u32>>,
        resumed: (Mutex<bool>, Condvar),
        done: Condvar,
    },
}

impl SyncObj {
    pub fn set_thread_id(&self, new_tid: u32) {
        if let SyncObj::Thread { tid, .. } = self {
            *tid.lock().unwrap() = new_tid;
        }
    }

    pub fn wait_until_resumed(&self) {
        if let SyncObj::Thread { resumed: (lock, cv), .. } = self {
            let mut r = lock.lock().unwrap();
            while !*r {
                r = cv.wait(r).unwrap();
            }
        }
    }

    pub fn finish_thread(&self, code: u32) {
        if let SyncObj::Thread { exit_code, done, .. } = self {
            *exit_code.lock().unwrap() = Some(code);
            done.notify_all();
            notify_wait_bus();
        }
    }

    fn is_signaled(&self, me: u32) -> bool {
        match self {
            SyncObj::Event { signaled, .. } => *signaled.lock().unwrap(),
            SyncObj::MutexObj { state, .. } => {
                let s = state.lock().unwrap();
                s.0 == 0 || s.0 == me
            }
            SyncObj::Semaphore { state, .. } => state.lock().unwrap().0 > 0,
            SyncObj::Thread { exit_code, .. } => exit_code.lock().unwrap().is_some(),
        }
    }

    fn try_acquire(&self, me: u32) -> bool {
        match self {
            SyncObj::Event { manual_reset, signaled, .. } => {
                let mut sig = signaled.lock().unwrap();
                if *sig {
                    if !*manual_reset {
                        *sig = false;
                    }
                    true
                } else {
                    false
                }
            }
            SyncObj::MutexObj { state, .. } => {
                let mut s = state.lock().unwrap();
                if s.0 == 0 || s.0 == me {
                    s.0 = me;
                    s.1 += 1;
                    true
                } else {
                    false
                }
            }
            SyncObj::Semaphore { state, .. } => {
                let mut s = state.lock().unwrap();
                if s.0 > 0 {
                    s.0 -= 1;
                    true
                } else {
                    false
                }
            }
            SyncObj::Thread { exit_code, .. } => exit_code.lock().unwrap().is_some(),
        }
    }
}

pub extern "win64" fn create_event_w(_attrs: usize, manual_reset: i32, initial_state: i32, _name: *const u16) -> isize {
    let obj = Arc::new(SyncObj::Event {
        manual_reset: manual_reset != 0,
        signaled: Mutex::new(initial_state != 0),
        cv: Condvar::new(),
    });
    k32::new_object(k32::Object::Sync(obj))
}

pub extern "win64" fn create_event_a(_attrs: usize, manual_reset: i32, initial_state: i32, _name: *const u8) -> isize {
    create_event_w(0, manual_reset, initial_state, std::ptr::null())
}

pub extern "win64" fn set_event(handle: isize) -> i32 {
    let Some(obj) = k32::sync_object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let SyncObj::Event { signaled, manual_reset, cv } = obj.as_ref() else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    *signaled.lock().unwrap() = true;
    if *manual_reset {
        cv.notify_all();
    } else {
        cv.notify_one();
    }
    notify_wait_bus();
    1
}

pub extern "win64" fn reset_event(handle: isize) -> i32 {
    let Some(obj) = k32::sync_object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let SyncObj::Event { signaled, .. } = obj.as_ref() else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    *signaled.lock().unwrap() = false;
    1
}

pub extern "win64" fn pulse_event(handle: isize) -> i32 {
    set_event(handle);
    reset_event(handle)
}

pub extern "win64" fn create_mutex_w(_attrs: usize, initial_owner: i32, _name: *const u16) -> isize {
    let initial = if initial_owner != 0 {
        (current_thread_id(), 1)
    } else {
        (0, 0)
    };
    let obj = Arc::new(SyncObj::MutexObj {
        state: Mutex::new(initial),
        cv: Condvar::new(),
    });
    k32::new_object(k32::Object::Sync(obj))
}

pub extern "win64" fn create_mutex_a(_attrs: usize, initial_owner: i32, _name: *const u8) -> isize {
    create_mutex_w(0, initial_owner, std::ptr::null())
}

pub extern "win64" fn release_mutex(handle: isize) -> i32 {
    let Some(obj) = k32::sync_object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let SyncObj::MutexObj { state, cv } = obj.as_ref() else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let me = current_thread_id();
    let mut s = state.lock().unwrap();
    if s.0 != me || s.1 == 0 {
        return fail(ERROR_NOT_OWNER, 0);
    }
    s.1 -= 1;
    if s.1 == 0 {
        s.0 = 0;
        cv.notify_one();
        drop(s);
        notify_wait_bus();
    }
    1
}

pub extern "win64" fn create_semaphore_w(_attributes: usize, initial: i32, most: i32, _name: *const u16) -> isize {
    if most <= 0 || initial < 0 || initial > most {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let obj = Arc::new(SyncObj::Semaphore {
        state: Mutex::new((initial, most)),
        cv: Condvar::new(),
    });
    k32::new_object(k32::Object::Sync(obj))
}

pub extern "win64" fn create_semaphore_a(_attributes: usize, initial: i32, most: i32, _name: *const u8) -> isize {
    create_semaphore_w(0, initial, most, std::ptr::null())
}

/// # Safety
/// `previous` is null or writable.
pub unsafe extern "win64" fn release_semaphore(handle: isize, units: i32, previous: *mut i32) -> i32 {
    let Some(obj) = k32::sync_object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let SyncObj::Semaphore { state, cv } = obj.as_ref() else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    if units <= 0 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let mut s = state.lock().unwrap();
    if s.0.checked_add(units).is_none_or(|c| c > s.1) {
        return fail(ERROR_TOO_MANY_POSTS, 0);
    }
    if !previous.is_null() {
        // SAFETY: caller's promise.
        unsafe { previous.write_unaligned(s.0) };
    }
    s.0 += units;
    cv.notify_all();
    drop(s);
    notify_wait_bus();
    1
}

pub extern "win64" fn wait_for_single_object(handle: isize, timeout: u32) -> u32 {
    let Some(obj) = k32::sync_object(handle) else {
        return fail(ERROR_INVALID_HANDLE, WAIT_FAILED);
    };
    let me = current_thread_id();
    let deadline = (timeout != INFINITE).then(|| Instant::now() + Duration::from_millis(u64::from(timeout)));
    match obj.as_ref() {
        SyncObj::Event { manual_reset, signaled, cv } => {
            let mut s = signaled.lock().unwrap();
            while !*s {
                match deadline {
                    None => s = cv.wait(s).unwrap(),
                    Some(dl) => {
                        let now = Instant::now();
                        if now >= dl {
                            return WAIT_TIMEOUT;
                        }
                        let (ns, res) = cv.wait_timeout(s, dl - now).unwrap();
                        s = ns;
                        if res.timed_out() && !*s {
                            return WAIT_TIMEOUT;
                        }
                    }
                }
            }
            if !*manual_reset {
                *s = false;
            }
            WAIT_OBJECT_0
        }
        SyncObj::MutexObj { state, cv } => {
            let mut s = state.lock().unwrap();
            while s.0 != 0 && s.0 != me {
                match deadline {
                    None => s = cv.wait(s).unwrap(),
                    Some(dl) => {
                        let now = Instant::now();
                        if now >= dl {
                            return WAIT_TIMEOUT;
                        }
                        let (ns, res) = cv.wait_timeout(s, dl - now).unwrap();
                        s = ns;
                        if res.timed_out() && s.0 != 0 && s.0 != me {
                            return WAIT_TIMEOUT;
                        }
                    }
                }
            }
            s.0 = me;
            s.1 += 1;
            WAIT_OBJECT_0
        }
        SyncObj::Semaphore { state, cv } => {
            let mut s = state.lock().unwrap();
            while s.0 <= 0 {
                match deadline {
                    None => s = cv.wait(s).unwrap(),
                    Some(dl) => {
                        let now = Instant::now();
                        if now >= dl {
                            return WAIT_TIMEOUT;
                        }
                        let (ns, res) = cv.wait_timeout(s, dl - now).unwrap();
                        s = ns;
                        if res.timed_out() && s.0 <= 0 {
                            return WAIT_TIMEOUT;
                        }
                    }
                }
            }
            s.0 -= 1;
            WAIT_OBJECT_0
        }
        SyncObj::Thread { exit_code, done, .. } => {
            let mut code = exit_code.lock().unwrap();
            while code.is_none() {
                match deadline {
                    None => code = done.wait(code).unwrap(),
                    Some(dl) => {
                        let now = Instant::now();
                        if now >= dl {
                            return WAIT_TIMEOUT;
                        }
                        let (nc, res) = done.wait_timeout(code, dl - now).unwrap();
                        code = nc;
                        if res.timed_out() && code.is_none() {
                            return WAIT_TIMEOUT;
                        }
                    }
                }
            }
            WAIT_OBJECT_0
        }
    }
}

pub extern "win64" fn wait_for_single_object_ex(handle: isize, timeout: u32, alertable: i32) -> u32 {
    if alertable != 0 && crate::winextra::drain_apcs() {
        return 0x0000_00C0; // WAIT_IO_COMPLETION
    }
    wait_for_single_object(handle, timeout)
}

/// # Safety
/// `handles` points at `count` handles.
pub unsafe extern "win64" fn wait_for_multiple_objects(
    count: u32,
    handles: *const isize,
    wait_all: i32,
    timeout: u32,
) -> u32 {
    if count == 0 || count > 64 || handles.is_null() {
        return fail(ERROR_INVALID_PARAMETER, WAIT_FAILED);
    }
    // SAFETY: caller's promise.
    let slice = unsafe { std::slice::from_raw_parts(handles, count as usize) };
    let mut objs = Vec::with_capacity(slice.len());
    for &h in slice {
        let Some(obj) = k32::sync_object(h) else {
            return fail(ERROR_INVALID_HANDLE, WAIT_FAILED);
        };
        objs.push(obj);
    }
    let me = current_thread_id();
    let deadline = (timeout != INFINITE).then(|| Instant::now() + Duration::from_millis(u64::from(timeout)));
    let (bus_lock, bus_cv) = wait_bus();

    loop {
        let seq = *bus_lock.lock().unwrap();
        if wait_all != 0 {
            if objs.iter().all(|o| o.is_signaled(me)) {
                let mut acquired = 0usize;
                let mut ok = true;
                for obj in &objs {
                    if obj.try_acquire(me) {
                        acquired += 1;
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    return WAIT_OBJECT_0;
                }
                // Roll back mutexes/semaphores if raced before all were acquired.
                for obj in &objs[..acquired] {
                    match obj.as_ref() {
                        SyncObj::MutexObj { state, .. } => {
                            let mut s = state.lock().unwrap();
                            if s.0 == me && s.1 > 0 {
                                s.1 -= 1;
                                if s.1 == 0 {
                                    s.0 = 0;
                                }
                            }
                        }
                        SyncObj::Semaphore { state, .. } => {
                            let mut s = state.lock().unwrap();
                            if s.0 < s.1 {
                                s.0 += 1;
                            }
                        }
                        SyncObj::Event { manual_reset, signaled, .. } => {
                            if !*manual_reset {
                                *signaled.lock().unwrap() = true;
                            }
                        }
                        SyncObj::Thread { .. } => {}
                    }
                }
            }
        } else {
            for (idx, obj) in objs.iter().enumerate() {
                if obj.try_acquire(me) {
                    return WAIT_OBJECT_0 + idx as u32;
                }
            }
        }

        match deadline {
            None => {
                let mut guard = bus_lock.lock().unwrap();
                while *guard == seq {
                    guard = bus_cv.wait(guard).unwrap();
                }
            }
            Some(dl) => {
                let now = Instant::now();
                if now >= dl {
                    return WAIT_TIMEOUT;
                }
                let guard = bus_lock.lock().unwrap();
                if *guard == seq {
                    let (ng, res) = bus_cv.wait_timeout(guard, dl - now).unwrap();
                    drop(ng);
                    if res.timed_out() {
                        // One last check before returning timeout.
                        if wait_all == 0 {
                            for (idx, obj) in objs.iter().enumerate() {
                                if obj.try_acquire(me) {
                                    return WAIT_OBJECT_0 + idx as u32;
                                }
                            }
                        }
                        return WAIT_TIMEOUT;
                    }
                }
            }
        }
    }
}

/// # Safety
/// Same as `wait_for_multiple_objects`.
pub unsafe extern "win64" fn wait_for_multiple_objects_ex(
    count: u32,
    handles: *const isize,
    wait_all: i32,
    timeout: u32,
    _alertable: i32,
) -> u32 {
    // SAFETY: forwarded.
    unsafe { wait_for_multiple_objects(count, handles, wait_all, timeout) }
}

// Threads

const CREATE_SUSPENDED: u32 = 0x4;

/// # Safety
/// `start` is a valid `LPTHREAD_START_ROUTINE`; `thread_id` is null or writable.
pub unsafe extern "win64" fn create_thread(
    _attrs: usize,
    stack_size: usize,
    start: usize,
    param: usize,
    flags: u32,
    thread_id: *mut u32,
) -> isize {
    if start == 0 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let suspended = flags & CREATE_SUSPENDED != 0;
    let obj = Arc::new(SyncObj::Thread {
        tid: Mutex::new(0),
        exit_code: Mutex::new(None),
        resumed: (Mutex::new(!suspended), Condvar::new()),
        done: Condvar::new(),
    });
    let Some(tid) = crate::loader::spawn_windows_thread(start, param, stack_size, suspended, obj.clone()) else {
        return fail(ERROR_NOT_ENOUGH_MEMORY, 0);
    };
    if !thread_id.is_null() {
        // SAFETY: caller's promise.
        unsafe { thread_id.write_unaligned(tid) };
    }
    k32::new_object(k32::Object::Sync(obj))
}

pub extern "win64" fn exit_thread(code: u32) -> ! {
    let jmp = THREAD_EXIT_JMP.with(|slot| slot.get());
    if !jmp.is_null() {
        // SAFETY: `jmp` points to the live `ExitJmpBuf` on this thread's spawn frame.
        unsafe { sys::verdigris_exit_catch_resume(jmp, code) }
    }
    cleanup_current_thread();
    if let Some((sync, teb, teb_len)) = take_current_thread_exit_info() {
        sys::unmap(teb, teb_len);
        sync.finish_thread(code);
    }
    crate::k32::terminate(code)
}

pub extern "win64" fn get_current_thread() -> isize {
    -2
}

pub extern "win64" fn get_current_process_id() -> u32 {
    std::process::id()
}

pub extern "win64" fn get_current_thread_id() -> u32 {
    current_thread_id()
}

/// # Safety
/// `exit_code` is writable.
pub unsafe extern "win64" fn get_exit_code_thread(handle: isize, exit_code: *mut u32) -> i32 {
    if exit_code.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let Some(obj) = k32::sync_object(handle) else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let SyncObj::Thread { exit_code: code_lock, .. } = obj.as_ref() else {
        return fail(ERROR_INVALID_HANDLE, 0);
    };
    let val = code_lock.lock().unwrap().unwrap_or(STILL_ACTIVE);
    // SAFETY: caller's promise.
    unsafe { exit_code.write_unaligned(val) };
    1
}

pub extern "win64" fn resume_thread(handle: isize) -> u32 {
    let Some(obj) = k32::sync_object(handle) else {
        return fail(ERROR_INVALID_HANDLE, u32::MAX);
    };
    let SyncObj::Thread { resumed: (lock, cv), .. } = obj.as_ref() else {
        return fail(ERROR_INVALID_HANDLE, u32::MAX);
    };
    let mut r = lock.lock().unwrap();
    let prev = u32::from(!*r);
    *r = true;
    cv.notify_all();
    prev
}

pub extern "win64" fn suspend_thread(_handle: isize) -> u32 {
    0
}

pub extern "win64" fn switch_to_thread() -> i32 {
    std::thread::yield_now();
    1
}

pub extern "win64" fn set_thread_priority(_handle: isize, _priority: i32) -> i32 {
    1
}

pub extern "win64" fn get_thread_priority(_handle: isize) -> i32 {
    0 // THREAD_PRIORITY_NORMAL
}

// ---------------------------------------------------------------- VEH & exceptions

static UNHANDLED_FILTER: AtomicUsize = AtomicUsize::new(0);
static VEH_HANDLERS: OnceLock<Mutex<Vec<(usize, usize)>>> = OnceLock::new();
static NEXT_VEH_HANDLE: AtomicUsize = AtomicUsize::new(0x9001);
static ENCODE_COOKIE: OnceLock<usize> = OnceLock::new();

fn encode_cookie() -> usize {
    *ENCODE_COOKIE.get_or_init(|| {
        let mut buf = [0u8; 8];
        let _ = sys::getrandom(&mut buf);
        usize::from_le_bytes(buf) ^ 0x5A5A_1234_9876_F00Du64 as usize
    })
}

fn veh_handlers() -> &'static Mutex<Vec<(usize, usize)>> {
    VEH_HANDLERS.get_or_init(|| Mutex::new(Vec::new()))
}

pub extern "win64" fn add_vectored_exception_handler(first: u32, handler: usize) -> usize {
    if handler == 0 {
        return 0;
    }
    let handle = NEXT_VEH_HANDLE.fetch_add(1, Ordering::Relaxed);
    let mut list = veh_handlers().lock().unwrap();
    if first != 0 {
        list.insert(0, (handle, handler));
    } else {
        list.push((handle, handler));
    }
    handle
}

pub extern "win64" fn remove_vectored_exception_handler(handle: usize) -> u32 {
    let mut list = veh_handlers().lock().unwrap();
    if let Some(pos) = list.iter().position(|(h, _)| *h == handle) {
        list.remove(pos);
        1
    } else {
        0
    }
}

pub extern "win64" fn set_unhandled_exception_filter(filter: usize) -> usize {
    UNHANDLED_FILTER.swap(filter, Ordering::Relaxed)
}

#[repr(C)]
struct ExceptionRecord {
    code: u32,
    flags: u32,
    record: usize,
    address: usize,
    num_params: u32,
    _pad: u32,
    info: [usize; 15],
}

#[repr(C, align(16))]
struct Win64Context {
    p_home: [u64; 6],
    context_flags: u32,
    mx_csr: u32,
    segs: [u16; 6],
    eflags: u32,
    dr: [u64; 6],
    rax: u64,
    rcx: u64,
    rdx: u64,
    rbx: u64,
    rsp: u64,
    rbp: u64,
    rsi: u64,
    rdi: u64,
    r8: u64,
    r9: u64,
    r10: u64,
    r11: u64,
    r12: u64,
    r13: u64,
    r14: u64,
    r15: u64,
    rip: u64,
    rest: [u8; 1232 - 256],
}

#[repr(C)]
struct ExceptionPointers {
    exception_record: *mut ExceptionRecord,
    context_record: *mut Win64Context,
}

const CONTEXT_AMD64_FULL: u32 = 0x0010_0007;

pub fn dispatch_veh(signal: i32, info: *const u8, context: *mut u8) -> bool {
    let list: Vec<usize> = {
        let guard = veh_handlers().lock().unwrap();
        if guard.is_empty() {
            return false;
        }
        guard.iter().map(|(_, f)| *f).collect()
    };

    let fault = sys::fault_from(info, context);
    let code = match signal {
        sys::SIGSEGV | sys::SIGBUS => 0xC000_0005u32, // EXCEPTION_ACCESS_VIOLATION
        sys::SIGILL => 0xC000_001Du32,                // EXCEPTION_ILLEGAL_INSTRUCTION
        sys::SIGFPE => 0xC000_0094u32,                // EXCEPTION_INT_DIVIDE_BY_ZERO
        _ => 0xC000_0001u32,
    };

    let mut rec = ExceptionRecord {
        code,
        flags: 0,
        record: 0,
        address: fault.ip as usize,
        num_params: if signal == sys::SIGSEGV || signal == sys::SIGBUS { 2 } else { 0 },
        _pad: 0,
        info: [0; 15],
    };
    rec.info[1] = fault.address as usize;

    // SAFETY: `context` is valid Linux ucontext_t inside signal handler.
    let mut win_ctx = unsafe {
        Win64Context {
            p_home: [0; 6],
            context_flags: CONTEXT_AMD64_FULL,
            mx_csr: 0x1f80,
            segs: [0; 6],
            eflags: sys::greg_get(context, sys::REG_EFL) as u32,
            dr: [0; 6],
            rax: sys::greg_get(context, sys::REG_RAX),
            rcx: sys::greg_get(context, sys::REG_RCX),
            rdx: sys::greg_get(context, sys::REG_RDX),
            rbx: sys::greg_get(context, sys::REG_RBX),
            rsp: sys::greg_get(context, sys::REG_RSP),
            rbp: sys::greg_get(context, sys::REG_RBP),
            rsi: sys::greg_get(context, sys::REG_RSI),
            rdi: sys::greg_get(context, sys::REG_RDI),
            r8: sys::greg_get(context, sys::REG_R8),
            r9: sys::greg_get(context, sys::REG_R9),
            r10: sys::greg_get(context, sys::REG_R10),
            r11: sys::greg_get(context, sys::REG_R11),
            r12: sys::greg_get(context, sys::REG_R12),
            r13: sys::greg_get(context, sys::REG_R13),
            r14: sys::greg_get(context, sys::REG_R14),
            r15: sys::greg_get(context, sys::REG_R15),
            rip: sys::greg_get(context, sys::REG_RIP),
            rest: [0; 1232 - 256],
        }
    };

    let mut ptrs = ExceptionPointers {
        exception_record: &mut rec,
        context_record: &mut win_ctx,
    };

    type VehHandler = extern "win64" fn(*mut ExceptionPointers) -> i32;
    for addr in list {
        // SAFETY: VEH callback registered by Windows program.
        let func: VehHandler = unsafe { std::mem::transmute(addr) };
        if func(&mut ptrs) == -1 {
            // EXCEPTION_CONTINUE_EXECUTION: write back any context register changes.
            // SAFETY: `context` is valid writable ucontext_t inside signal handler.
            unsafe {
                sys::greg_set(context, sys::REG_EFL, u64::from(win_ctx.eflags));
                sys::greg_set(context, sys::REG_RAX, win_ctx.rax);
                sys::greg_set(context, sys::REG_RCX, win_ctx.rcx);
                sys::greg_set(context, sys::REG_RDX, win_ctx.rdx);
                sys::greg_set(context, sys::REG_RBX, win_ctx.rbx);
                sys::greg_set(context, sys::REG_RSP, win_ctx.rsp);
                sys::greg_set(context, sys::REG_RBP, win_ctx.rbp);
                sys::greg_set(context, sys::REG_RSI, win_ctx.rsi);
                sys::greg_set(context, sys::REG_RDI, win_ctx.rdi);
                sys::greg_set(context, sys::REG_R8, win_ctx.r8);
                sys::greg_set(context, sys::REG_R9, win_ctx.r9);
                sys::greg_set(context, sys::REG_R10, win_ctx.r10);
                sys::greg_set(context, sys::REG_R11, win_ctx.r11);
                sys::greg_set(context, sys::REG_R12, win_ctx.r12);
                sys::greg_set(context, sys::REG_R13, win_ctx.r13);
                sys::greg_set(context, sys::REG_R14, win_ctx.r14);
                sys::greg_set(context, sys::REG_R15, win_ctx.r15);
                sys::greg_set(context, sys::REG_RIP, win_ctx.rip);
            }
            return true;
        }
    }
    false
}

/// # Safety
/// `args` holds `num_args` readable `usize` values if non-null.
pub unsafe extern "win64" fn raise_exception(code: u32, flags: u32, num_args: u32, args: *const usize) {
    let list: Vec<usize> = veh_handlers().lock().unwrap().iter().map(|(_, f)| *f).collect();
    if !list.is_empty() {
        let mut rec = ExceptionRecord {
            code,
            flags,
            record: 0,
            address: raise_exception as *const () as usize,
            num_params: num_args.min(15),
            _pad: 0,
            info: [0; 15],
        };
        if !args.is_null() {
            for i in 0..rec.num_params as usize {
                // SAFETY: caller's promise.
                rec.info[i] = unsafe { args.add(i).read_unaligned() };
            }
        }
        let mut win_ctx: Win64Context = unsafe { std::mem::zeroed() };
        win_ctx.context_flags = CONTEXT_AMD64_FULL;
        let mut ptrs = ExceptionPointers {
            exception_record: &mut rec,
            context_record: &mut win_ctx,
        };
        type VehHandler = extern "win64" fn(*mut ExceptionPointers) -> i32;
        for addr in list {
            // SAFETY: registered VEH callback.
            let func: VehHandler = unsafe { std::mem::transmute(addr) };
            if func(&mut ptrs) == -1 {
                return;
            }
        }
    }
    if flags & 1 != 0 {
        crate::console::flush();
        let msg = format!("verdigris: unhandled non-continuable exception {code:#x}\n");
        sys::write_fd(sys::STDERR_FD, msg.as_bytes());
        // SAFETY: terminates process.
        unsafe { sys::_exit(128 + sys::SIGILL) }
    }
}

pub extern "win64" fn is_debugger_present() -> i32 {
    0
}

/// # Safety
/// `msg` is null or a zero-ended C string.
pub unsafe extern "win64" fn output_debug_string_a(msg: *const u8) {
    if !msg.is_null() && modules::is_trace() {
        // SAFETY: caller's promise.
        let text = unsafe { std::ffi::CStr::from_ptr(msg.cast()) }.to_string_lossy();
        eprintln!("[OutputDebugStringA] {text}");
    }
}

/// # Safety
/// `msg` is null or a zero-ended UTF-16 string.
pub unsafe extern "win64" fn output_debug_string_w(msg: *const u16) {
    // SAFETY: caller's promise.
    if let Some(text) = unsafe { k32::utf16_to_string(msg) } {
        if modules::is_trace() {
            eprintln!("[OutputDebugStringW] {text}");
        }
    }
}

pub extern "win64" fn encode_pointer(ptr: usize) -> usize {
    ptr ^ encode_cookie()
}

pub extern "win64" fn decode_pointer(ptr: usize) -> usize {
    ptr ^ encode_cookie()
}

// ---------------------------------------------------------------- start-up & system info

/// # Safety
/// `info` points at a writable `STARTUPINFOA` (104 bytes).
pub unsafe extern "win64" fn get_startup_info_a(info: *mut u8) {
    if !info.is_null() {
        // SAFETY: caller's promise.
        unsafe {
            std::ptr::write_bytes(info, 0, 104);
            (info as *mut u32).write_unaligned(104);
        }
    }
}

/// # Safety
/// `info` points at a writable `STARTUPINFOW` (104 bytes).
pub unsafe extern "win64" fn get_startup_info_w(info: *mut u8) {
    // SAFETY: same size/header layout on Win64.
    unsafe { get_startup_info_a(info) };
}

pub extern "win64" fn set_console_ctrl_handler(_handler: usize, _add: i32) -> i32 {
    1
}

/// # Safety
/// `info` points at a writable `SYSTEM_INFO` (48 bytes).
pub unsafe extern "win64" fn get_system_info(info: *mut u8) {
    if info.is_null() {
        return;
    }
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
    let mut buf = [0u8; 48];
    buf[0..2].copy_from_slice(&9u16.to_le_bytes()); // PROCESSOR_ARCHITECTURE_AMD64
    buf[4..8].copy_from_slice(&4096u32.to_le_bytes()); // dwPageSize
    buf[8..16].copy_from_slice(&0x1_0000u64.to_le_bytes()); // lpMinimumApplicationAddress
    buf[16..24].copy_from_slice(&0x7FFF_FFFE_FFFFu64.to_le_bytes()); // lpMaximumApplicationAddress
    let mask: usize = if cpus >= 64 { usize::MAX } else { (1usize << cpus) - 1 };
    buf[24..32].copy_from_slice(&(mask as u64).to_le_bytes());
    buf[32..36].copy_from_slice(&cpus.to_le_bytes());
    buf[36..40].copy_from_slice(&8664u32.to_le_bytes()); // dwProcessorType
    buf[40..44].copy_from_slice(&0x1_0000u32.to_le_bytes()); // dwAllocationGranularity
    buf[44..46].copy_from_slice(&6u16.to_le_bytes());
    buf[46..48].copy_from_slice(&1u16.to_le_bytes());
    // SAFETY: caller's promise.
    unsafe { std::ptr::copy_nonoverlapping(buf.as_ptr(), info, 48) };
}

/// # Safety
/// `status` points at `MEMORYSTATUSEX` (64 bytes, first u32 = length).
pub unsafe extern "win64" fn global_memory_status_ex(status: *mut u8) -> i32 {
    if status.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: caller's promise.
    let len = unsafe { (status as *const u32).read_unaligned() };
    if len < 64 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let mut total_bytes: u64 = 8 * 1024 * 1024 * 1024;
    let mut avail_bytes: u64 = 4 * 1024 * 1024 * 1024;
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                if let Some(kb) = rest.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()) {
                    total_bytes = kb * 1024;
                }
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                if let Some(kb) = rest.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()) {
                    avail_bytes = kb * 1024;
                }
            }
        }
    }
    let load: u32 = ((total_bytes.saturating_sub(avail_bytes) * 100) / total_bytes.max(1)) as u32;
    let mut buf = [0u8; 64];
    buf[0..4].copy_from_slice(&64u32.to_le_bytes());
    buf[4..8].copy_from_slice(&load.to_le_bytes());
    buf[8..16].copy_from_slice(&total_bytes.to_le_bytes());
    buf[16..24].copy_from_slice(&avail_bytes.to_le_bytes());
    buf[24..32].copy_from_slice(&total_bytes.to_le_bytes());
    buf[32..40].copy_from_slice(&avail_bytes.to_le_bytes());
    buf[40..48].copy_from_slice(&0x7FFF_FFE0_0000u64.to_le_bytes());
    buf[48..56].copy_from_slice(&0x7FFF_FFE0_0000u64.to_le_bytes());
    // SAFETY: caller's promise.
    unsafe { std::ptr::copy_nonoverlapping(buf.as_ptr(), status, 64) };
    1
}

/// # Safety
/// `info` points at `OSVERSIONINFOA` (148+ bytes).
pub unsafe extern "win64" fn get_version_ex_a(info: *mut u8) -> i32 {
    if info.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: caller's promise.
    let size = unsafe { (info as *const u32).read_unaligned() };
    if size < 148 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: caller's promise.
    unsafe {
        std::ptr::write_bytes(info.add(4), 0, size as usize - 4);
        (info.add(4) as *mut u32).write_unaligned(10); // Major: Windows 10
        (info.add(8) as *mut u32).write_unaligned(0);
        (info.add(12) as *mut u32).write_unaligned(19045); // Build
        (info.add(16) as *mut u32).write_unaligned(2); // VER_PLATFORM_WIN32_NT
    }
    1
}

/// # Safety
/// `info` points at `OSVERSIONINFOW` (276+ bytes).
pub unsafe extern "win64" fn get_version_ex_w(info: *mut u8) -> i32 {
    if info.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: caller's promise.
    let size = unsafe { (info as *const u32).read_unaligned() };
    if size < 276 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: caller's promise.
    unsafe {
        std::ptr::write_bytes(info.add(4), 0, size as usize - 4);
        (info.add(4) as *mut u32).write_unaligned(10);
        (info.add(8) as *mut u32).write_unaligned(0);
        (info.add(12) as *mut u32).write_unaligned(19045);
        (info.add(16) as *mut u32).write_unaligned(2);
    }
    1
}

pub extern "win64" fn get_version() -> u32 {
    0x4A65_000A // build 19045, major 10, minor 0
}

pub extern "win64" fn is_processor_feature_present(feature: u32) -> i32 {
    match feature {
        6 | 10 | 12 | 17 | 23 | 28 => 1, // SSE, SSE2, SSE3, XSAVE, AVX, AVX2/CMPXCHG16B
        _ => 0,
    }
}

/// # Safety
/// `proc_mask` and `sys_mask` are writable.
pub unsafe extern "win64" fn get_process_affinity_mask(
    _proc: isize,
    proc_mask: *mut usize,
    sys_mask: *mut usize,
) -> i32 {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get()).min(64);
    let mask = if cpus >= 64 { usize::MAX } else { (1usize << cpus) - 1 };
    // SAFETY: caller's promise.
    unsafe {
        if !proc_mask.is_null() {
            proc_mask.write_unaligned(mask);
        }
        if !sys_mask.is_null() {
            sys_mask.write_unaligned(mask);
        }
    }
    1
}

// ---------------------------------------------------------------- time

static START_MONOTONIC_NS: AtomicU64 = AtomicU64::new(0);

#[inline]
pub fn now_ns() -> u64 {
    let cur = sys::monotonic_ns();
    let mut base = START_MONOTONIC_NS.load(Ordering::Relaxed);
    if base == 0 {
        let _ = START_MONOTONIC_NS.compare_exchange(0, cur, Ordering::Relaxed, Ordering::Relaxed);
        base = START_MONOTONIC_NS.load(Ordering::Relaxed);
    }
    cur.saturating_sub(base)
}

pub fn unix_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

pub extern "win64" fn sleep(ms: u32) {
    crate::console::flush();
    if ms == u32::MAX {
        loop {
            std::thread::sleep(Duration::from_secs(3600));
        }
    }
    std::thread::sleep(Duration::from_millis(ms as u64));
}

pub extern "win64" fn sleep_ex(ms: u32, alertable: i32) -> u32 {
    if alertable != 0 && crate::winextra::drain_apcs() {
        return 0x0000_00C0; // WAIT_IO_COMPLETION
    }
    sleep(ms);
    0
}

/// # Safety
/// `count` points at 8 writable bytes.
pub unsafe extern "win64" fn query_performance_counter(count: *mut i64) -> i32 {
    // SAFETY: caller's promise.
    unsafe { count.write_unaligned(now_ns() as i64) };
    1
}

/// # Safety
/// `frequency` points at 8 writable bytes.
pub unsafe extern "win64" fn query_performance_frequency(frequency: *mut i64) -> i32 {
    // SAFETY: caller's promise.
    unsafe { frequency.write_unaligned(1_000_000_000) };
    1
}

pub extern "win64" fn get_tick_count() -> u32 {
    (now_ns() / 1_000_000) as u32
}

pub extern "win64" fn get_tick_count64() -> u64 {
    now_ns() / 1_000_000
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SystemTimeWin {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

fn unix_secs_to_ymd_hms(secs: i64) -> (i32, u32, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400) as u32;
    let dow = ((days + 4).rem_euclid(7)) as u32; // 1970-01-01 was Thursday (4)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    (year, m as u32, d as u32, dow, rem / 3600, (rem % 3600) / 60, rem % 60)
}

/// # Safety
/// `st` is writable.
pub unsafe extern "win64" fn get_system_time(st: *mut SystemTimeWin) {
    if st.is_null() {
        return;
    }
    let dur = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let (y, m, d, dow, h, min, s) = unix_secs_to_ymd_hms(dur.as_secs() as i64);
    // SAFETY: caller's promise.
    unsafe {
        st.write_unaligned(SystemTimeWin {
            year: y as u16,
            month: m as u16,
            day_of_week: dow as u16,
            day: d as u16,
            hour: h as u16,
            minute: min as u16,
            second: s as u16,
            milliseconds: dur.subsec_millis() as u16,
        });
    }
}

/// # Safety
/// `st` is writable.
pub unsafe extern "win64" fn get_local_time(st: *mut SystemTimeWin) {
    // SAFETY: forwarded.
    unsafe { get_system_time(st) };
}

const FILETIME_1970: u64 = 116_444_736_000_000_000;

/// # Safety
/// `st` is readable and `ft` is writable.
pub unsafe extern "win64" fn system_time_to_file_time(st: *const SystemTimeWin, ft: *mut u64) -> i32 {
    if st.is_null() || ft.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: caller's promise.
    let s = unsafe { st.read_unaligned() };
    let mut y = i64::from(s.year);
    let mut m = i64::from(s.month);
    if m <= 2 {
        y -= 1;
        m += 12;
    }
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m - 3) + 2) / 5 + i64::from(s.day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86400 + i64::from(s.hour) * 3600 + i64::from(s.minute) * 60 + i64::from(s.second);
    let ticks = FILETIME_1970.wrapping_add((secs as u64).wrapping_mul(10_000_000)) + u64::from(s.milliseconds) * 10_000;
    // SAFETY: caller's promise.
    unsafe { ft.write_unaligned(ticks) };
    1
}

/// # Safety
/// `ft` is readable and `st` is writable.
pub unsafe extern "win64" fn file_time_to_system_time(ft: *const u64, st: *mut SystemTimeWin) -> i32 {
    if ft.is_null() || st.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: caller's promise.
    let ticks = unsafe { ft.read_unaligned() };
    let unix_100ns = ticks.saturating_sub(FILETIME_1970);
    let secs = (unix_100ns / 10_000_000) as i64;
    let ms = ((unix_100ns % 10_000_000) / 10_000) as u16;
    let (y, m, d, dow, h, min, s) = unix_secs_to_ymd_hms(secs);
    // SAFETY: caller's promise.
    unsafe {
        st.write_unaligned(SystemTimeWin {
            year: y as u16,
            month: m as u16,
            day_of_week: dow as u16,
            day: d as u16,
            hour: h as u16,
            minute: min as u16,
            second: s as u16,
            milliseconds: ms,
        });
    }
    1
}

/// # Safety
/// `tzi` points at 172 writable bytes (`TIME_ZONE_INFORMATION`).
pub unsafe extern "win64" fn get_time_zone_information(tzi: *mut u8) -> u32 {
    if !tzi.is_null() {
        // SAFETY: caller's promise.
        unsafe { std::ptr::write_bytes(tzi, 0, 172) };
    }
    0 // TIME_ZONE_ID_UNKNOWN (UTC)
}

// ---------------------------------------------------------------- code pages

pub const CP_UTF8: u32 = 65001;

fn is_utf8(code_page: u32) -> bool {
    matches!(code_page, 0 | 1 | 3 | CP_UTF8 | 1252 | 20127)
}

pub extern "win64" fn get_acp() -> u32 {
    CP_UTF8
}

pub extern "win64" fn get_console_cp() -> u32 {
    CP_UTF8
}

pub extern "win64" fn set_console_cp(code_page: u32) -> i32 {
    i32::from(is_utf8(code_page))
}

pub extern "win64" fn is_dbcs_lead_byte_ex(_code_page: u32, _byte: u8) -> i32 {
    0
}

/// # Safety
/// `text` holds `len` units, or is zero-ended when `len` is -1.
unsafe fn units<'a, T: Copy + PartialEq + Default>(text: *const T, len: i32) -> &'a [T] {
    let len = if len < 0 {
        // SAFETY: caller's promise.
        (0..).find(|i| unsafe { text.add(*i).read_unaligned() } == T::default()).unwrap_or(0) + 1
    } else {
        len as usize
    };
    // SAFETY: caller's promise.
    unsafe { std::slice::from_raw_parts(text, len) }
}

/// # Safety
/// As Windows `MultiByteToWideChar`.
pub unsafe extern "win64" fn multi_byte_to_wide_char(
    code_page: u32,
    flags: u32,
    text: *const u8,
    len: i32,
    out: *mut u16,
    room: i32,
) -> i32 {
    const MB_ERR_INVALID_CHARS: u32 = 0x8;
    if !is_utf8(code_page) || text.is_null() || len == 0 || room < 0 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: caller's promise.
    let bytes = unsafe { units(text, len) };
    let mut written = 0usize;
    let mut put = |unit: u16| -> bool {
        if room != 0 {
            if written == room as usize {
                return false;
            }
            // SAFETY: below `room`.
            unsafe { out.add(written).write_unaligned(unit) };
        }
        written += 1;
        true
    };
    for chunk in bytes.utf8_chunks() {
        for character in chunk.valid().chars() {
            let mut buffer = [0u16; 2];
            for unit in character.encode_utf16(&mut buffer) {
                if !put(*unit) {
                    return fail(ERROR_INSUFFICIENT_BUFFER, 0);
                }
            }
        }
        if !chunk.invalid().is_empty() {
            if flags & MB_ERR_INVALID_CHARS != 0 {
                return fail(ERROR_NO_UNICODE_TRANSLATION, 0);
            }
            if !put(0xfffd) {
                return fail(ERROR_INSUFFICIENT_BUFFER, 0);
            }
        }
    }
    written as i32
}

/// # Safety
/// `out` is writable.
pub unsafe extern "win64" fn get_system_time_precise_as_file_time(out: *mut u64) {
    if !out.is_null() {
        // SAFETY: caller's promise.
        unsafe { crate::k32::get_system_time_as_file_time(out) };
    }
}

/// # Safety
/// Pointer outputs are writable when non-null.
pub unsafe extern "win64" fn get_system_time_adjustment(
    adj: *mut u32,
    inc: *mut u32,
    disabled: *mut i32,
) -> i32 {
    // SAFETY: caller's promise.
    unsafe {
        if !adj.is_null() { adj.write_unaligned(156_250); }
        if !inc.is_null() { inc.write_unaligned(156_250); }
        if !disabled.is_null() { disabled.write_unaligned(1); }
    }
    1
}

/// # Safety
/// Time outputs are writable FILETIMEs when non-null.
pub unsafe extern "win64" fn get_process_times(
    _proc: isize,
    creation: *mut u64,
    exit: *mut u64,
    kernel: *mut u64,
    user: *mut u64,
) -> i32 {
    let now = now_ns() / 100;
    // SAFETY: caller's promise.
    unsafe {
        if !creation.is_null() { creation.write_unaligned(FILETIME_1970); }
        if !exit.is_null() { exit.write_unaligned(0); }
        if !kernel.is_null() { kernel.write_unaligned(now / 10); }
        if !user.is_null() { user.write_unaligned(now); }
    }
    1
}

/// # Safety
/// Time outputs are writable FILETIMEs when non-null.
pub unsafe extern "win64" fn get_thread_times(
    thread: isize,
    creation: *mut u64,
    exit: *mut u64,
    kernel: *mut u64,
    user: *mut u64,
) -> i32 {
    // SAFETY: caller's promise.
    unsafe { get_process_times(thread, creation, exit, kernel, user) }
}

pub extern "win64" fn set_system_time(_st: *const SystemTimeWin) -> i32 {
    1
}

pub extern "win64" fn set_process_affinity_mask(_proc: isize, _mask: usize) -> i32 {
    1
}

pub extern "win64" fn set_thread_execution_state(_flags: u32) -> u32 {
    0x8000_0000 // ES_CONTINUOUS
}

/// # Safety
/// `ctx` points at writable 1232 bytes (`CONTEXT`) when non-null.
pub unsafe extern "win64" fn get_thread_context(_thread: isize, ctx: *mut u8) -> i32 {
    if !ctx.is_null() {
        // SAFETY: caller's promise.
        unsafe { std::ptr::write_bytes(ctx, 0, 1232) };
    }
    1
}

pub extern "win64" fn set_thread_context(_thread: isize, _ctx: *const u8) -> i32 {
    1
}

pub extern "win64" fn debug_break() {}

/// # Safety
/// `head` points at writable 16 bytes (`SLIST_HEADER`).
pub unsafe extern "win64" fn initialize_slist_head(head: *mut u8) {
    if !head.is_null() {
        // SAFETY: caller's promise.
        unsafe { std::ptr::write_bytes(head, 0, 16) };
    }
}

/// # Safety
/// `head` points to a 16-byte aligned `SLIST_HEADER`.
pub unsafe extern "win64" fn interlocked_flush_slist(head: *mut usize) -> usize {
    if head.is_null() {
        return 0;
    }
    // SAFETY: Windows `PSLIST_HEADER` is 16-byte aligned.
    let atomic = unsafe { &*(head as *const AtomicUsize) };
    let prev = atomic.swap(0, Ordering::AcqRel);
    prev & !0xFusize
}

/// # Safety
/// `ctx` points at a 1232-byte writable `CONTEXT`.
pub unsafe extern "win64" fn rtl_capture_context(ctx: *mut u8) {
    if !ctx.is_null() {
        // SAFETY: caller's promise.
        unsafe {
            std::ptr::write_bytes(ctx, 0, 1232);
            (ctx.add(48) as *mut u32).write_unaligned(CONTEXT_AMD64_FULL);
        }
    }
}

pub extern "win64" fn rtl_add_function_table(_table: usize, _count: u32, _base: usize) -> u8 {
    1
}

/// # Safety
/// `image_base` is writable when non-null.
pub unsafe extern "win64" fn rtl_lookup_function_entry(
    pc: usize,
    image_base: *mut usize,
    _history: usize,
) -> usize {
    if !image_base.is_null() {
        let base = modules::get_module_handle_from_address(pc).unwrap_or(0);
        // SAFETY: caller's promise.
        unsafe { image_base.write_unaligned(base) };
    }
    0
}

/// # Safety
/// `base_of_image` is writable when non-null.
pub unsafe extern "win64" fn rtl_pc_to_file_header(pc: usize, base_of_image: *mut usize) -> usize {
    let base = modules::get_module_handle_from_address(pc).unwrap_or(0);
    if !base_of_image.is_null() {
        // SAFETY: caller's promise.
        unsafe { base_of_image.write_unaligned(base) };
    }
    base
}

/// # Safety
/// Output pointers are writable when non-null.
#[allow(clippy::too_many_arguments)]
pub unsafe extern "win64" fn rtl_virtual_unwind(
    _handler_type: u32,
    _image_base: usize,
    _control_pc: usize,
    _function_entry: usize,
    _context: usize,
    handler_data: *mut usize,
    establisher_frame: *mut usize,
    _nv_ctx: usize,
) -> usize {
    // SAFETY: caller's promise.
    unsafe {
        if !handler_data.is_null() { handler_data.write_unaligned(0); }
        if !establisher_frame.is_null() { establisher_frame.write_unaligned(0); }
    }
    0
}

#[allow(clippy::too_many_arguments)]
pub extern "win64" fn rtl_unwind_ex(
    _target_frame: usize,
    _target_ip: usize,
    _exception_record: usize,
    _return_value: usize,
    _context_record: usize,
    _history_table: usize,
) {
}

pub extern "win64" fn unhandled_exception_filter(_info: usize) -> i32 {
    0 // EXCEPTION_CONTINUE_SEARCH
}

pub extern "win64" fn ver_set_condition_mask(mut mask: u64, type_mask: u32, condition: u8) -> u64 {
    let cond = u64::from(condition & 0x07);
    if type_mask == 0 {
        return mask;
    }
    for bit in 0..8u32 {
        if (type_mask & (1 << bit)) != 0 {
            let shift = bit * 3;
            mask = (mask & !(0x7u64 << shift)) | (cond << shift);
        }
    }
    mask
}

/// # Safety
/// `info` points at writable `CPINFO` (20 bytes).
pub unsafe extern "win64" fn get_cp_info(_cp: u32, info: *mut u8) -> i32 {
    if info.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    let mut buf = [0u8; 20];
    buf[0..4].copy_from_slice(&4u32.to_le_bytes()); // MaxCharSize
    buf[4] = b'?';
    // SAFETY: caller's promise.
    unsafe { std::ptr::copy_nonoverlapping(buf.as_ptr(), info, 20) };
    1
}

pub extern "win64" fn get_oem_cp() -> u32 {
    CP_UTF8
}

pub extern "win64" fn is_valid_code_page(cp: u32) -> i32 {
    i32::from(is_utf8(cp) || cp != 0)
}

/// # Safety
/// `src` holds `cch` UTF-16 units; `out` holds matching `u16` CT_* bitmasks.
pub unsafe extern "win64" fn get_string_type_w(
    info_type: u32,
    src: *const u16,
    cch: i32,
    out: *mut u16,
) -> i32 {
    if src.is_null() || out.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: caller's promise.
    let slice = unsafe { units(src, cch) };
    for (i, &u) in slice.iter().enumerate() {
        let flags: u16 = if info_type == 1 {
            match char::from_u32(u32::from(u)) {
                Some(c) if c.is_ascii() => {
                    let b = c as u8;
                    let mut f = 0u16;
                    if b.is_ascii_uppercase() { f |= 0x001 | 0x100; }
                    if b.is_ascii_lowercase() { f |= 0x002 | 0x100; }
                    if b.is_ascii_digit() { f |= 0x004; }
                    if b.is_ascii_whitespace() { f |= 0x008; }
                    if b.is_ascii_punctuation() { f |= 0x010; }
                    if b.is_ascii_control() { f |= 0x020; }
                    if b == b' ' || b == b'\t' { f |= 0x040; }
                    if b.is_ascii_hexdigit() { f |= 0x080; }
                    f
                }
                Some(c) if c.is_whitespace() => 0x008,
                Some(c) if c.is_uppercase() => 0x001 | 0x100,
                Some(c) if c.is_lowercase() => 0x002 | 0x100,
                Some(c) if c.is_alphabetic() => 0x100,
                _ => 0,
            }
        } else {
            0
        };
        // SAFETY: caller's promise.
        unsafe { out.add(i).write_unaligned(flags) };
    }
    1
}

/// # Safety
/// `src` holds `cch_src` units; `dst` holds `cch_dst` units when `cch_dst > 0`.
pub unsafe extern "win64" fn lc_map_string_w(
    _locale: u32,
    flags: u32,
    src: *const u16,
    cch_src: i32,
    dst: *mut u16,
    cch_dst: i32,
) -> i32 {
    if src.is_null() {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    // SAFETY: caller's promise.
    let slice = unsafe { units(src, cch_src) };
    if cch_dst == 0 {
        return slice.len() as i32;
    }
    if dst.is_null() || (cch_dst as usize) < slice.len() {
        return fail(ERROR_INSUFFICIENT_BUFFER, 0);
    }
    let lower = flags & 0x100 != 0;
    let upper = flags & 0x200 != 0;
    for (i, &u) in slice.iter().enumerate() {
        let mapped = if lower && (u as u32) < 128 {
            u16::from((u as u8).to_ascii_lowercase())
        } else if upper && (u as u32) < 128 {
            u16::from((u as u8).to_ascii_uppercase())
        } else {
            u
        };
        // SAFETY: inside `cch_dst`.
        unsafe { dst.add(i).write_unaligned(mapped) };
    }
    slice.len() as i32
}

/// # Safety
/// As Windows `WideCharToMultiByte`.
pub unsafe extern "win64" fn wide_char_to_multi_byte(
    code_page: u32,
    _flags: u32,
    text: *const u16,
    len: i32,
    out: *mut u8,
    room: i32,
    default: *const u8,
    used_default: *mut i32,
) -> i32 {
    if !is_utf8(code_page) || text.is_null() || len == 0 || room < 0 {
        return fail(ERROR_INVALID_PARAMETER, 0);
    }
    if !default.is_null() || !used_default.is_null() {
        if code_page == CP_UTF8 {
            return fail(ERROR_INVALID_PARAMETER, 0);
        }
        if !used_default.is_null() {
            // SAFETY: caller's promise.
            unsafe { used_default.write_unaligned(0) };
        }
    }
    // SAFETY: caller's promise.
    let wide = unsafe { units(text, len) };
    let mut written = 0usize;
    for character in char::decode_utf16(wide.iter().copied()) {
        let character = character.unwrap_or(char::REPLACEMENT_CHARACTER);
        let mut buffer = [0u8; 4];
        let encoded = character.encode_utf8(&mut buffer).as_bytes();
        if room != 0 {
            if written + encoded.len() > room as usize {
                return fail(ERROR_INSUFFICIENT_BUFFER, 0);
            }
            // SAFETY: inside `room`.
            unsafe { std::ptr::copy_nonoverlapping(encoded.as_ptr(), out.add(written), encoded.len()) };
        }
        written += encoded.len();
    }
    written as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_cs_srwlock_and_lockfree_tls() {
        #[repr(C)]
        struct RawCs([u8; 40]);
        assert_eq!(std::mem::size_of::<CriticalSection>(), 40);
        let mut cs = RawCs([0; 40]);
        let cs_ptr = cs.0.as_mut_ptr().cast::<CriticalSection>();
        // SAFETY: properly sized 40-byte CRITICAL_SECTION buffer.
        unsafe { initialize_critical_section(cs_ptr) };

        let shared = Arc::new((AtomicUsize::new(0), std::sync::Mutex::new(())));
        let cs_addr = cs_ptr as usize;
        std::thread::scope(|s| {
            for _ in 0..4 {
                let st = shared.clone();
                s.spawn(move || {
                    for _ in 0..500 {
                        // SAFETY: `cs_addr` points at initialized `CRITICAL_SECTION` alive across scope.
                        unsafe {
                            enter_critical_section(cs_addr as *mut CriticalSection);
                            st.0.fetch_add(1, Ordering::Relaxed);
                            leave_critical_section(cs_addr as *mut CriticalSection);
                        }
                    }
                });
            }
        });
        assert_eq!(shared.0.load(Ordering::Relaxed), 2000);
        delete_critical_section(cs_ptr);

        let mut srw = 0usize;
        // SAFETY: valid SRWLOCK word on stack.
        unsafe {
            initialize_srw_lock(&mut srw);
            acquire_srw_lock_exclusive(&mut srw);
            assert_eq!(try_acquire_srw_lock_exclusive(&mut srw), 0);
            release_srw_lock_exclusive(&mut srw);
            acquire_srw_lock_shared(&mut srw);
            assert_eq!(try_acquire_srw_lock_shared(&mut srw), 1);
            release_srw_lock_shared(&mut srw);
            release_srw_lock_shared(&mut srw);
        }

        let mut slots = Vec::new();
        for i in 0..100usize {
            let slot = tls_alloc();
            assert_ne!(slot, TLS_OUT_OF_INDEXES);
            assert_eq!(tls_set_value(slot, i + 1000), 1);
            slots.push((slot, i + 1000));
        }
        for &(slot, expected) in &slots {
            assert_eq!(tls_get_value(slot), expected);
            assert_eq!(tls_free(slot), 1);
        }
    }
}
