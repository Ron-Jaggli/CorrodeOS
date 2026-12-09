//! Pure-Rust MSVC C++ runtime translations (`msvcp140.dll`, `vcruntime140.dll`,
//! `vcruntime140_1.dll`): binary-compatible `basic_streambuf`, `basic_ios`,
//! `basic_istream`/`basic_ostream`/`basic_iostream`, `locale`/`codecvt`,
//! `_Fiopen`, `_Lockit`, and exception-support exports for MSVC x64 PE images.

use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::OnceLock;

use crate::k32;
use crate::msvcrt::File;
use crate::translate::{Category, Export, Translation};
use crate::{libc, msvcrt, process, stdio, sys};

const EOF: i32 = -1;

// ---------------------------------------------------------------- vcruntime140 / vcruntime140_1

thread_local! {
    static CURRENT_EXC: [std::cell::Cell<usize>; 2] = const { [std::cell::Cell::new(0), std::cell::Cell::new(0)] };
}

pub extern "win64" fn cxx_throw_exception(_p_exc: *const c_void, _p_throw_info: *const c_void) -> ! {
    crate::console::write(2, b"verdigris: unhandled C++ exception (_CxxThrowException)\n");
    k32::exit_process(3)
}

pub extern "win64" fn current_exception() -> *mut c_void {
    CURRENT_EXC.with(|c| c[0].as_ptr().cast())
}

pub extern "win64" fn current_exception_context() -> *mut c_void {
    CURRENT_EXC.with(|c| c[1].as_ptr().cast())
}

/// `__std_exception_data { const char* _What; bool _DoFree; }` (16 bytes on Win64).
#[repr(C)]
pub struct StdExceptionData {
    what: *const u8,
    do_free: u8,
}

/// # Safety
/// `from` and `to` point at valid `__std_exception_data`.
pub unsafe extern "win64" fn std_exception_copy(from: *const StdExceptionData, to: *mut StdExceptionData) {
    if from.is_null() || to.is_null() {
        return;
    }
    // SAFETY: caller's promise.
    unsafe {
        let src = &*from;
        if src.do_free != 0 && !src.what.is_null() {
            let dup = libc::strdup(src.what);
            (*to).what = dup;
            (*to).do_free = u8::from(!dup.is_null());
        } else {
            (*to).what = src.what;
            (*to).do_free = 0;
        }
    }
}

/// # Safety
/// `data` points at valid `__std_exception_data`.
pub unsafe extern "win64" fn std_exception_destroy(data: *mut StdExceptionData) {
    if data.is_null() {
        return;
    }
    // SAFETY: caller's promise.
    unsafe {
        if (*data).do_free != 0 && !(*data).what.is_null() {
            msvcrt::free((*data).what.cast_mut().cast());
        }
        (*data).what = std::ptr::null();
        (*data).do_free = 0;
    }
}

pub extern "win64" fn std_terminate() -> ! {
    crate::console::write(2, b"verdigris: __std_terminate called\n");
    k32::exit_process(3)
}

pub extern "win64" fn std_type_info_destroy_list(_root: *mut c_void) {}

pub extern "win64" fn cxx_frame_handler4(
    _p_except: *mut c_void,
    _rn_frame: usize,
    _p_context: *mut c_void,
    _p_dispatch: *mut c_void,
) -> i32 {
    1 // ExceptionContinueSearch
}

// ---------------------------------------------------------------- msvcp140 locale & codecvt

#[repr(C)]
struct FacetObj {
    vptr: *const usize,
    refs: AtomicUsize,
}
// SAFETY: read-only vtable and atomic refcount.
unsafe impl Send for FacetObj {}
// SAFETY: read-only vtable and atomic refcount.
unsafe impl Sync for FacetObj {}

#[repr(C)]
struct LocimpObj {
    vptr: *const usize,           // +0x00
    refs: AtomicUsize,            // +0x08 (inherited from locale::facet)
    facetvec: *const usize,       // +0x10
    facetcount: usize,            // +0x18
    catmask: i32,                 // +0x20
    transparent: u8,              // +0x24
    _pad: [u8; 3],                // +0x25..+0x28
    name: [u8; 16],               // +0x28..+0x38
}
// SAFETY: immutable once initialized.
unsafe impl Send for LocimpObj {}
// SAFETY: immutable once initialized.
unsafe impl Sync for LocimpObj {}

/// MSVC `std::locale` is 16 bytes on x64 (`+0x00` unused/pad, `+0x08 _Ptr`).
#[repr(C)]
pub struct MsvcLocale {
    pub _pad: usize,
    pub ptr: *mut c_void,
}

extern "win64" fn vtbl_dtor_null(this: *mut c_void, _flags: u32) -> *mut c_void {
    this
}
extern "win64" fn vtbl_incref(_this: *mut c_void) {}
extern "win64" fn vtbl_decref(_this: *mut c_void) -> *mut c_void {
    std::ptr::null_mut()
}
extern "win64" fn vtbl_noop(_this: *mut c_void) {}

static FACET_VTBL: [usize; 4] = [0; 4];
fn facet_vtbl() -> *const usize {
    static INIT: OnceLock<[usize; 4]> = OnceLock::new();
    INIT.get_or_init(|| {
        let mut t = FACET_VTBL;
        t[0] = vtbl_dtor_null as *const () as usize;
        t[1] = vtbl_incref as *const () as usize;
        t[2] = vtbl_decref as *const () as usize;
        t[3] = vtbl_noop as *const () as usize;
        t
    })
    .as_ptr()
}

static CODECVT_INSTANCE: OnceLock<Box<FacetObj>> = OnceLock::new();
fn global_codecvt() -> &'static FacetObj {
    CODECVT_INSTANCE.get_or_init(|| {
        Box::new(FacetObj {
            vptr: facet_vtbl(),
            refs: AtomicUsize::new(1),
        })
    })
}

static FACET_PTRS: OnceLock<[usize; 4]> = OnceLock::new();
static GLOBALLOCALE_PTR: OnceLock<Box<LocimpObj>> = OnceLock::new();

#[allow(non_upper_case_globals)]
pub static mut ID_CNT: i32 = 1;
#[allow(non_upper_case_globals)]
pub static mut CODECVT_ID: usize = 1;

fn global_locimp() -> *mut c_void {
    let loc = GLOBALLOCALE_PTR.get_or_init(|| {
        let facets = FACET_PTRS.get_or_init(|| {
            let cv = global_codecvt() as *const FacetObj as usize;
            [0, cv, 0, 0]
        });
        Box::new(LocimpObj {
            vptr: facet_vtbl(),
            refs: AtomicUsize::new(1),
            facetvec: facets.as_ptr(),
            facetcount: 2,
            catmask: 0x3F,
            transparent: 0,
            _pad: [0; 3],
            name: *b"C\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
        })
    });
    (loc.as_ref() as *const LocimpObj).cast_mut().cast()
}

pub extern "win64" fn locale_getgloballocale() -> *mut c_void {
    global_locimp()
}

/// # Safety
/// `pfacet` is writable when non-null.
pub unsafe extern "win64" fn codecvt_getcat(pfacet: *mut *const c_void, _ploc: *const MsvcLocale) -> usize {
    if !pfacet.is_null() {
        // SAFETY: caller's promise.
        unsafe { pfacet.write_unaligned((global_codecvt() as *const FacetObj).cast()) };
    }
    1
}

pub extern "win64" fn codecvt_always_noconv(_this: *const c_void) -> u8 {
    1
}

/// # Safety
/// Caller passes valid range/state pointers.
#[allow(clippy::too_many_arguments)]
pub unsafe extern "win64" fn codecvt_in_out(
    _this: *const c_void,
    _state: *mut c_void,
    first1: *const u8,
    _last1: *const u8,
    next1: *mut *const u8,
    first2: *mut u8,
    _last2: *mut u8,
    next2: *mut *mut u8,
) -> i32 {
    if !next1.is_null() {
        unsafe { next1.write_unaligned(first1) };
    }
    if !next2.is_null() {
        unsafe { next2.write_unaligned(first2) };
    }
    3 // codecvt_base::noconv
}

pub extern "win64" fn codecvt_unshift(
    _this: *const c_void,
    _state: *mut c_void,
    first2: *mut u8,
    _last2: *mut u8,
    next2: *mut *mut u8,
) -> i32 {
    if !next2.is_null() {
        unsafe { next2.write_unaligned(first2) };
    }
    3
}

// ---------------------------------------------------------------- basic_streambuf & basic_ios (MSVC x64 layout)

/// Exact MSVC x64 `std::basic_streambuf<char>` layout (104 bytes).
#[repr(C)]
pub struct BasicStreambuf {
    pub vptr: usize,         // +0x00
    pub gfirst: *mut u8,     // +0x08
    pub pfirst: *mut u8,     // +0x10
    pub igfirst: *mut *mut u8, // +0x18
    pub ipfirst: *mut *mut u8, // +0x20
    pub gnext: *mut u8,      // +0x28
    pub pnext: *mut u8,      // +0x30
    pub ignext: *mut *mut u8,  // +0x38
    pub ipnext: *mut *mut u8,  // +0x40
    pub gcount: i32,         // +0x48
    pub pcount: i32,         // +0x4c
    pub igcount: *mut i32,   // +0x50
    pub ipcount: *mut i32,   // +0x58
    pub plocale: *mut MsvcLocale, // +0x60
}

/// Exact MSVC x64 `std::basic_ios<char>` layout (96 bytes).
#[repr(C)]
pub struct BasicIos {
    pub vptr: usize,             // +0x00
    pub stdstr: *const c_void,   // +0x08
    pub mystate: i32,            // +0x10
    pub except: i32,             // +0x14
    pub fmtfl: i32,              // +0x18
    pub _pad1: i32,              // +0x1c
    pub prec: i64,               // +0x20
    pub wide: i64,               // +0x28
    pub arr: *mut c_void,        // +0x30
    pub calls: *mut c_void,      // +0x38
    pub ploc: *mut MsvcLocale,   // +0x40
    pub mystrbuf: *mut BasicStreambuf, // +0x48
    pub tiestr: *mut c_void,     // +0x50
    pub fillch: u8,              // +0x58
    pub _pad2: [u8; 7],          // +0x59
}

#[inline]
unsafe fn virtual_ios(derived: *mut c_void) -> *mut BasicIos {
    // SAFETY: MSVC virtual-base pointer at offset 0 of derived stream points to i32 offsets `[0, ios_offset]`.
    unsafe {
        let vbptr = *(derived as *const *const i32);
        let ios_off = *vbptr.add(1) as isize;
        (derived as *mut u8).offset(ios_off).cast()
    }
}

extern "win64" fn default_sb_lock(_this: *mut BasicStreambuf) {}
extern "win64" fn default_sb_unlock(_this: *mut BasicStreambuf) {}
extern "win64" fn default_sb_overflow(_this: *mut BasicStreambuf, _ch: i32) -> i32 {
    EOF
}
extern "win64" fn default_sb_pbackfail(_this: *mut BasicStreambuf, _ch: i32) -> i32 {
    EOF
}
extern "win64" fn default_sb_showmanyc(_this: *mut BasicStreambuf) -> isize {
    0
}
extern "win64" fn default_sb_underflow(_this: *mut BasicStreambuf) -> i32 {
    EOF
}

pub unsafe extern "win64" fn streambuf_uflow(this: *mut BasicStreambuf) -> i32 {
    if this.is_null() {
        return EOF;
    }
    // SAFETY: caller's promise; vtable slot 6 is `underflow`.
    unsafe {
        let vtbl = (*this).vptr as *const usize;
        type UnderflowFn = extern "win64" fn(*mut BasicStreambuf) -> i32;
        let underflow: UnderflowFn = std::mem::transmute(*vtbl.add(6));
        let ch = underflow(this);
        if ch == EOF {
            return EOF;
        }
        let gcnt = (*this).igcount;
        let gnext = (*this).ignext;
        if !gcnt.is_null() && !gnext.is_null() && *gcnt > 0 && !(*gnext).is_null() {
            let b = *(*gnext) as i32;
            *gnext = (*gnext).add(1);
            *gcnt -= 1;
            return b;
        }
        ch
    }
}

pub unsafe extern "win64" fn streambuf_xsgetn(this: *mut BasicStreambuf, mut dst: *mut u8, mut count: isize) -> isize {
    if this.is_null() || dst.is_null() || count <= 0 {
        return 0;
    }
    let mut copied = 0isize;
    // SAFETY: caller's promise; vtable slot 7 is `uflow`.
    unsafe {
        while count > 0 {
            let gcnt = (*this).igcount;
            let gnext = (*this).ignext;
            if !gcnt.is_null() && !gnext.is_null() && *gcnt > 0 && !(*gnext).is_null() {
                let avail = (*gcnt as isize).min(count);
                std::ptr::copy_nonoverlapping(*gnext, dst, avail as usize);
                *gnext = (*gnext).add(avail as usize);
                *gcnt -= avail as i32;
                dst = dst.add(avail as usize);
                copied += avail;
                count -= avail;
                continue;
            }
            let vtbl = (*this).vptr as *const usize;
            type UflowFn = extern "win64" fn(*mut BasicStreambuf) -> i32;
            let uflow: UflowFn = std::mem::transmute(*vtbl.add(7));
            let ch = uflow(this);
            if ch == EOF {
                break;
            }
            *dst = ch as u8;
            dst = dst.add(1);
            copied += 1;
            count -= 1;
        }
    }
    copied
}

pub unsafe extern "win64" fn streambuf_xsputn(this: *mut BasicStreambuf, mut src: *const u8, mut count: isize) -> isize {
    if this.is_null() || src.is_null() || count <= 0 {
        return 0;
    }
    let mut written = 0isize;
    // SAFETY: caller's promise; vtable slot 3 is `overflow`.
    unsafe {
        while count > 0 {
            let pcnt = (*this).ipcount;
            let pnext = (*this).ipnext;
            if !pcnt.is_null() && !pnext.is_null() && *pcnt > 0 && !(*pnext).is_null() {
                let avail = (*pcnt as isize).min(count);
                std::ptr::copy_nonoverlapping(src, *pnext, avail as usize);
                *pnext = (*pnext).add(avail as usize);
                *pcnt -= avail as i32;
                src = src.add(avail as usize);
                written += avail;
                count -= avail;
                continue;
            }
            let vtbl = (*this).vptr as *const usize;
            type OverflowFn = extern "win64" fn(*mut BasicStreambuf, i32) -> i32;
            let overflow: OverflowFn = std::mem::transmute(*vtbl.add(3));
            if overflow(this, *src as i32) == EOF {
                break;
            }
            src = src.add(1);
            written += 1;
            count -= 1;
        }
    }
    written
}

extern "win64" fn default_sb_seekoff(_this: *mut BasicStreambuf, ret: *mut [u64; 3], _off: i64, _way: i32, _mode: i32) -> *mut [u64; 3] {
    if !ret.is_null() {
        unsafe { *ret = [u64::MAX, 0, 0] };
    }
    ret
}
extern "win64" fn default_sb_seekpos(_this: *mut BasicStreambuf, ret: *mut [u64; 3], _pos: *const [u64; 3], _mode: i32) -> *mut [u64; 3] {
    if !ret.is_null() {
        unsafe { *ret = [u64::MAX, 0, 0] };
    }
    ret
}
pub extern "win64" fn streambuf_setbuf(this: *mut BasicStreambuf, _buf: *mut u8, _sz: isize) -> *mut BasicStreambuf {
    this
}
pub extern "win64" fn streambuf_sync(_this: *mut BasicStreambuf) -> i32 {
    0
}
pub extern "win64" fn streambuf_imbue(_this: *mut BasicStreambuf, _loc: *const MsvcLocale) {}

fn base_streambuf_vtbl() -> *const usize {
    static VT: OnceLock<[usize; 15]> = OnceLock::new();
    VT.get_or_init(|| {
        [
            vtbl_dtor_null as *const () as usize,          // 0: dtor
            default_sb_lock as *const () as usize,         // 1: _Lock
            default_sb_unlock as *const () as usize,       // 2: _Unlock
            default_sb_overflow as *const () as usize,     // 3: overflow
            default_sb_pbackfail as *const () as usize,    // 4: pbackfail
            default_sb_showmanyc as *const () as usize,    // 5: showmanyc
            default_sb_underflow as *const () as usize,    // 6: underflow
            streambuf_uflow as *const () as usize,         // 7: uflow
            streambuf_xsgetn as *const () as usize,        // 8: xsgetn
            streambuf_xsputn as *const () as usize,        // 9: xsputn
            default_sb_seekoff as *const () as usize,      // 10: seekoff
            default_sb_seekpos as *const () as usize,      // 11: seekpos
            streambuf_setbuf as *const () as usize,        // 12: setbuf
            streambuf_sync as *const () as usize,          // 13: sync
            streambuf_imbue as *const () as usize,         // 14: imbue
        ]
    })
    .as_ptr()
}

/// # Safety
/// `this` is a valid writable `BasicStreambuf`.
pub unsafe extern "win64" fn streambuf_init0(this: *mut BasicStreambuf) {
    if this.is_null() {
        return;
    }
    // SAFETY: caller's promise.
    unsafe {
        (*this).gfirst = std::ptr::null_mut();
        (*this).pfirst = std::ptr::null_mut();
        (*this).gnext = std::ptr::null_mut();
        (*this).pnext = std::ptr::null_mut();
        (*this).gcount = 0;
        (*this).pcount = 0;
        (*this).igfirst = &raw mut (*this).gfirst;
        (*this).ipfirst = &raw mut (*this).pfirst;
        (*this).ignext = &raw mut (*this).gnext;
        (*this).ipnext = &raw mut (*this).pnext;
        (*this).igcount = &raw mut (*this).gcount;
        (*this).ipcount = &raw mut (*this).pcount;
    }
}

/// # Safety
/// `this` and pointer-to-pointer parameters are valid.
pub unsafe extern "win64" fn streambuf_init6(
    this: *mut BasicStreambuf,
    gb: *mut *mut u8,
    gn: *mut *mut u8,
    gc: *mut i32,
    pb: *mut *mut u8,
    pn: *mut *mut u8,
    pc: *mut i32,
) {
    if this.is_null() {
        return;
    }
    // SAFETY: caller's promise.
    unsafe {
        (*this).igfirst = gb;
        (*this).ignext = gn;
        (*this).igcount = gc;
        (*this).ipfirst = pb;
        (*this).ipnext = pn;
        (*this).ipcount = pc;
    }
}

/// # Safety
/// `this` is a valid writable `BasicStreambuf`.
pub unsafe extern "win64" fn streambuf_ctor(this: *mut BasicStreambuf) -> *mut BasicStreambuf {
    if this.is_null() {
        return this;
    }
    // SAFETY: caller's promise.
    unsafe {
        std::ptr::write_bytes(this, 0, 1);
        (*this).vptr = base_streambuf_vtbl() as usize;
        (*this).plocale = crate::process::allocate(std::mem::size_of::<MsvcLocale>(), true).cast();
        if !(*this).plocale.is_null() {
            (*(*this).plocale).ptr = global_locimp();
        }
        streambuf_init0(this);
    }
    this
}

/// # Safety
/// `this` is a valid `BasicStreambuf`.
pub unsafe extern "win64" fn streambuf_dtor(this: *mut BasicStreambuf) {
    if this.is_null() {
        return;
    }
    // SAFETY: caller's promise.
    unsafe {
        if !(*this).plocale.is_null() {
            crate::process::release((*this).plocale.cast());
            (*this).plocale = std::ptr::null_mut();
        }
    }
}

/// # Safety
/// `this` is valid and `ret` points at writable 16 bytes for `std::locale`.
pub unsafe extern "win64" fn streambuf_getloc(this: *const BasicStreambuf, ret: *mut MsvcLocale) -> *mut MsvcLocale {
    let ptr = if !this.is_null() && unsafe { !(*this).plocale.is_null() } {
        unsafe { (*(*this).plocale).ptr }
    } else {
        global_locimp()
    };
    if !ret.is_null() {
        unsafe {
            (*ret)._pad = 0;
            (*ret).ptr = if ptr.is_null() { global_locimp() } else { ptr };
        }
    }
    ret
}

pub extern "win64" fn streambuf_sputc(this: *mut BasicStreambuf, ch: u8) -> i32 {
    if this.is_null() {
        return EOF;
    }
    // SAFETY: caller's promise.
    unsafe {
        let pcnt = (*this).ipcount;
        let pnext = (*this).ipnext;
        if !pcnt.is_null() && !pnext.is_null() && *pcnt > 0 && !(*pnext).is_null() {
            *(*pnext) = ch;
            *pnext = (*pnext).add(1);
            *pcnt -= 1;
            return i32::from(ch);
        }
        let vtbl = (*this).vptr as *const usize;
        type OverflowFn = extern "win64" fn(*mut BasicStreambuf, i32) -> i32;
        let overflow: OverflowFn = std::mem::transmute(*vtbl.add(3));
        overflow(this, i32::from(ch))
    }
}

pub extern "win64" fn streambuf_sputn(this: *mut BasicStreambuf, ptr: *const u8, count: isize) -> isize {
    if this.is_null() {
        return 0;
    }
    // SAFETY: caller's promise; vtable slot 9 is `xsputn`.
    unsafe {
        let vtbl = (*this).vptr as *const usize;
        type XsputnFn = extern "win64" fn(*mut BasicStreambuf, *const u8, isize) -> isize;
        let xsputn: XsputnFn = std::mem::transmute(*vtbl.add(9));
        xsputn(this, ptr, count)
    }
}

/// # Safety
/// `this` points at writable `BasicIos`.
pub unsafe extern "win64" fn basic_ios_ctor(this: *mut BasicIos) -> *mut BasicIos {
    if !this.is_null() {
        // SAFETY: caller's promise.
        unsafe {
            std::ptr::write_bytes(this, 0, 1);
            (*this).fmtfl = 0x201; // skipws | dec
            (*this).prec = 6;
            (*this).fillch = b' ';
        }
    }
    this
}

pub extern "win64" fn basic_ios_dtor(_this: *mut BasicIos) {}

pub unsafe extern "win64" fn basic_ios_clear(this: *mut BasicIos, state: i32, _reraise: u8) {
    if !this.is_null() {
        unsafe { (*this).mystate = state };
    }
}

pub unsafe extern "win64" fn basic_ios_setstate(this: *mut BasicIos, state: i32, _reraise: u8) {
    if !this.is_null() {
        unsafe { (*this).mystate |= state };
    }
}

pub unsafe extern "win64" fn ios_base_exceptions(this: *mut BasicIos, new_except: i32) {
    if !this.is_null() {
        unsafe { (*this).except = new_except };
    }
}

pub unsafe extern "win64" fn ios_base_good(this: *const BasicIos) -> u8 {
    if !this.is_null() && unsafe { (*this).mystate } == 0 { 1 } else { 0 }
}

pub extern "win64" fn basic_ios_widen(_this: *const BasicIos, ch: u8) -> u8 {
    ch
}

/// # Safety
/// `this` has an MSVC virtual-base table pointing to `BasicIos`.
pub unsafe extern "win64" fn basic_istream_ctor(
    this: *mut c_void,
    sb: *mut BasicStreambuf,
    _is_std: u8,
) -> *mut c_void {
    if !this.is_null() {
        // SAFETY: caller's promise.
        unsafe {
            let ios = virtual_ios(this);
            (*ios).mystate = i32::from(sb.is_null()) * 4; // badbit if null
            (*ios).mystrbuf = sb;
            (*ios).fillch = b' ';
            (*ios).prec = 6;
            (*ios).fmtfl = 0x201;
        }
    }
    this
}

pub extern "win64" fn basic_istream_dtor(_this: *mut c_void) {}

/// # Safety
/// `this` has an MSVC virtual-base table pointing to `BasicIos`.
pub unsafe extern "win64" fn basic_iostream_ctor(this: *mut c_void, sb: *mut BasicStreambuf) -> *mut c_void {
    // SAFETY: caller's promise.
    unsafe { basic_istream_ctor(this, sb, 0) }
}

pub extern "win64" fn basic_iostream_dtor(_this: *mut c_void) {}

/// Copy all bytes from `src` streambuf into `this`'s `mystrbuf` (used by `ss << file.rdbuf()`).
/// # Safety
/// `this` and `src` are valid MSVC stream/streambuf pointers.
pub unsafe extern "win64" fn ostream_insert_streambuf(this: *mut c_void, src: *mut BasicStreambuf) -> *mut c_void {
    if this.is_null() || src.is_null() {
        return this;
    }
    // SAFETY: caller's promise.
    unsafe {
        let ios = virtual_ios(this);
        let dst = (*ios).mystrbuf;
        if dst.is_null() {
            (*ios).mystate |= 4;
            return this;
        }
        let src_vtbl = (*src).vptr as *const usize;
        type XsgetnFn = extern "win64" fn(*mut BasicStreambuf, *mut u8, isize) -> isize;
        let xsgetn: XsgetnFn = std::mem::transmute(*src_vtbl.add(8));
        let mut buf = [0u8; 4096];
        loop {
            let got = xsgetn(src, buf.as_mut_ptr(), buf.len() as isize);
            if got <= 0 {
                break;
            }
            let put = streambuf_sputn(dst, buf.as_ptr(), got);
            if put < got {
                (*ios).mystate |= 2;
                break;
            }
        }
    }
    this
}

pub extern "win64" fn ostream_osfx(_this: *mut c_void) {}

pub unsafe extern "win64" fn ostream_put(this: *mut c_void, ch: u8) -> *mut c_void {
    if !this.is_null() {
        unsafe {
            let ios = virtual_ios(this);
            if !(*ios).mystrbuf.is_null() {
                streambuf_sputc((*ios).mystrbuf, ch);
            }
        }
    }
    this
}

pub unsafe extern "win64" fn ostream_flush(this: *mut c_void) -> *mut c_void {
    if !this.is_null() {
        unsafe {
            let ios = virtual_ios(this);
            let sb = (*ios).mystrbuf;
            if !sb.is_null() {
                let vtbl = (*sb).vptr as *const usize;
                type SyncFn = extern "win64" fn(*mut BasicStreambuf) -> i32;
                let sync: SyncFn = std::mem::transmute(*vtbl.add(13));
                sync(sb);
            }
        }
    }
    this
}

pub extern "win64" fn ostream_manip(this: *mut c_void, func: usize) -> *mut c_void {
    if func != 0 {
        type Manip = extern "win64" fn(*mut c_void) -> *mut c_void;
        let f: Manip = unsafe { std::mem::transmute(func) };
        return f(this);
    }
    this
}

pub unsafe extern "win64" fn ostream_insert_i32(this: *mut c_void, val: i32) -> *mut c_void {
    let text = val.to_string();
    if !this.is_null() {
        unsafe {
            let ios = virtual_ios(this);
            if !(*ios).mystrbuf.is_null() {
                streambuf_sputn((*ios).mystrbuf, text.as_ptr(), text.len() as isize);
            }
        }
    }
    this
}

pub unsafe extern "win64" fn ostream_insert_u32(this: *mut c_void, val: u32) -> *mut c_void {
    let text = val.to_string();
    if !this.is_null() {
        unsafe {
            let ios = virtual_ios(this);
            if !(*ios).mystrbuf.is_null() {
                streambuf_sputn((*ios).mystrbuf, text.as_ptr(), text.len() as isize);
            }
        }
    }
    this
}

// Static `std::cout` object with vbptr -> StaticCout.ios -> stdout BasicStreambuf
extern "win64" fn stdout_overflow(_this: *mut BasicStreambuf, ch: i32) -> i32 {
    if ch != EOF {
        let b = [ch as u8];
        crate::console::write(1, &b);
    }
    ch & 0xff
}

extern "win64" fn stdout_xsputn(_this: *mut BasicStreambuf, ptr: *const u8, count: isize) -> isize {
    if !ptr.is_null() && count > 0 {
        // SAFETY: caller's promise.
        let slice = unsafe { std::slice::from_raw_parts(ptr, count as usize) };
        crate::console::write(1, slice);
        count
    } else {
        0
    }
}

extern "win64" fn stdout_sync(_this: *mut BasicStreambuf) -> i32 {
    crate::console::flush();
    0
}

#[repr(C)]
struct StaticCout {
    vbptr: *const i32,
    _pad: usize,
    ios: BasicIos,
    sb: BasicStreambuf,
}
// SAFETY: `StaticCout`'s stdout streambuf delegates safely to synchronized console writes.
unsafe impl Send for StaticCout {}
// SAFETY: `StaticCout`'s stdout streambuf delegates safely to synchronized console writes.
unsafe impl Sync for StaticCout {}

static COUT_VB_TABLE: [i32; 2] = [0, 16];
static COUT_OBJ: OnceLock<Box<StaticCout>> = OnceLock::new();

fn std_cout_addr() -> usize {
    let b = COUT_OBJ.get_or_init(|| {
        static VT: OnceLock<[usize; 15]> = OnceLock::new();
        let vtbl = VT.get_or_init(|| {
            let mut t = [0usize; 15];
            t[0] = vtbl_dtor_null as *const () as usize;
            t[1] = default_sb_lock as *const () as usize;
            t[2] = default_sb_unlock as *const () as usize;
            t[3] = stdout_overflow as *const () as usize;
            t[4] = default_sb_pbackfail as *const () as usize;
            t[5] = default_sb_showmanyc as *const () as usize;
            t[6] = default_sb_underflow as *const () as usize;
            t[7] = streambuf_uflow as *const () as usize;
            t[8] = streambuf_xsgetn as *const () as usize;
            t[9] = stdout_xsputn as *const () as usize;
            t[10] = default_sb_seekoff as *const () as usize;
            t[11] = default_sb_seekpos as *const () as usize;
            t[12] = streambuf_setbuf as *const () as usize;
            t[13] = stdout_sync as *const () as usize;
            t[14] = streambuf_imbue as *const () as usize;
            t
        });
        let mut obj = Box::new(StaticCout {
            vbptr: COUT_VB_TABLE.as_ptr(),
            _pad: 0,
            ios: BasicIos {
                vptr: 0,
                stdstr: std::ptr::null(),
                mystate: 0,
                except: 0,
                fmtfl: 0x201,
                _pad1: 0,
                prec: 6,
                wide: 0,
                arr: std::ptr::null_mut(),
                calls: std::ptr::null_mut(),
                ploc: std::ptr::null_mut(),
                mystrbuf: std::ptr::null_mut(),
                tiestr: std::ptr::null_mut(),
                fillch: b' ',
                _pad2: [0; 7],
            },
            sb: BasicStreambuf {
                vptr: vtbl.as_ptr() as usize,
                gfirst: std::ptr::null_mut(),
                pfirst: std::ptr::null_mut(),
                igfirst: std::ptr::null_mut(),
                ipfirst: std::ptr::null_mut(),
                gnext: std::ptr::null_mut(),
                pnext: std::ptr::null_mut(),
                ignext: std::ptr::null_mut(),
                ipnext: std::ptr::null_mut(),
                gcount: 0,
                pcount: 0,
                igcount: std::ptr::null_mut(),
                ipcount: std::ptr::null_mut(),
                plocale: std::ptr::null_mut(),
            },
        });
        let sb_ptr = &raw mut obj.sb;
        obj.ios.mystrbuf = sb_ptr;
        obj
    });
    (b.as_ref() as *const StaticCout) as usize
}

/// `std::_Fiopen(const char*, ios_base::openmode, int)`
/// # Safety
/// `path` is zero-ended C string.
pub unsafe extern "win64" fn std_fiopen(path: *const u8, mode: i32, _prot: i32) -> *mut File {
    if path.is_null() {
        return std::ptr::null_mut();
    }
    let clean = mode & !0x20; // strip ios_base::binary (0x20)
    let bin = mode & 0x20 != 0;
    let c_mode: &[u8] = match (clean & 0x0F, clean & 0x10 != 0) {
        (1, false) => if bin { b"rb\0" } else { b"r\0" },
        (2, _) => if bin { b"wb\0" } else { b"w\0" },
        (3, true) => if bin { b"w+b\0" } else { b"w+\0" },
        (3, false) => if bin { b"r+b\0" } else { b"r+\0" },
        (x, _) if x & 0x08 != 0 => {
            if x & 0x01 != 0 {
                if bin { b"a+b\0" } else { b"a+\0" }
            } else if bin {
                b"ab\0"
            } else {
                b"a\0"
            }
        }
        _ => if bin { b"rb\0" } else { b"r\0" },
    };
    // SAFETY: caller's promise and static mode string.
    unsafe { stdio::fopen(path, c_mode.as_ptr()) }
}

struct LockitSlot {
    state: AtomicU32, // 0 = free, 1 = held, 2 = contended
    owner: AtomicU32,
    depth: AtomicI32,
}

static LOCKIT_SLOTS: [LockitSlot; 4] = [
    LockitSlot { state: AtomicU32::new(0), owner: AtomicU32::new(0), depth: AtomicI32::new(0) },
    LockitSlot { state: AtomicU32::new(0), owner: AtomicU32::new(0), depth: AtomicI32::new(0) },
    LockitSlot { state: AtomicU32::new(0), owner: AtomicU32::new(0), depth: AtomicI32::new(0) },
    LockitSlot { state: AtomicU32::new(0), owner: AtomicU32::new(0), depth: AtomicI32::new(0) },
];

/// # Safety
/// `this` holds an `i32` locktype at offset 0.
pub unsafe extern "win64" fn lockit_ctor(this: *mut i32, kind: i32) -> *mut i32 {
    if !this.is_null() {
        unsafe { this.write_unaligned(kind) };
        let slot = &LOCKIT_SLOTS[(kind as usize) & 3];
        let me = process::current_thread_id();
        if slot.owner.load(Ordering::Relaxed) == me {
            slot.depth.fetch_add(1, Ordering::Relaxed);
        } else {
            if slot.state.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_err() {
                while slot.state.swap(2, Ordering::Acquire) != 0 {
                    let _ = sys::futex_wait(&slot.state, 2, None);
                }
            }
            slot.owner.store(me, Ordering::Relaxed);
            slot.depth.store(1, Ordering::Relaxed);
        }
    }
    this
}

/// # Safety
/// `this` was constructed by `lockit_ctor`.
pub unsafe extern "win64" fn lockit_dtor(this: *mut i32) {
    if !this.is_null() {
        let kind = unsafe { this.read_unaligned() };
        let slot = &LOCKIT_SLOTS[(kind as usize) & 3];
        if slot.owner.load(Ordering::Relaxed) == process::current_thread_id() {
            let prev = slot.depth.fetch_sub(1, Ordering::Relaxed);
            if prev <= 1 {
                slot.owner.store(0, Ordering::Relaxed);
                if slot.state.swap(0, Ordering::Release) == 2 {
                    sys::futex_wake(&slot.state, 1);
                }
            }
        }
    }
}

pub extern "win64" fn xbad_alloc() -> ! {
    crate::console::write(2, b"std::bad_alloc\n");
    k32::exit_process(3)
}

pub extern "win64" fn xlength_error(msg: *const u8) -> ! {
    let s = unsafe { k32::cstr_to_string(msg) }.unwrap_or_else(|| String::from("length error"));
    crate::console::write(2, format!("std::length_error: {s}\n").as_bytes());
    k32::exit_process(3)
}

pub extern "win64" fn xout_of_range(msg: *const u8) -> ! {
    let s = unsafe { k32::cstr_to_string(msg) }.unwrap_or_else(|| String::from("out of range"));
    crate::console::write(2, format!("std::out_of_range: {s}\n").as_bytes());
    k32::exit_process(3)
}

pub extern "win64" fn xtime_get_ticks() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (now.as_nanos() / 100) as i64
}

pub extern "win64" fn uncaught_exceptions() -> i32 {
    0
}

pub struct CxxRtTranslation;

impl Translation for CxxRtTranslation {
    fn id(&self) -> &str {
        "cxxrt"
    }
    fn description(&self) -> &str {
        "MSVC C++ runtime (msvcp140, vcruntime140, vcruntime140_1): streams, locale, EH"
    }
    fn category(&self) -> Category {
        Category::Core
    }
    fn dlls(&self) -> Vec<&str> {
        vec!["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"]
    }
    fn exports(&self) -> Vec<Export> {
        let mut out = Vec::with_capacity(80);
        // vcruntime140.dll
        let mut vr = |n: &str, a: usize| out.push(Export::named("vcruntime140.dll", n, a));
        vr("memcpy", msvcrt::memcpy as *const () as usize);
        vr("memmove", msvcrt::memmove as *const () as usize);
        vr("memset", msvcrt::memset as *const () as usize);
        vr("memcmp", msvcrt::memcmp as *const () as usize);
        vr("memchr", libc::memchr as *const () as usize);
        vr("strchr", libc::strchr as *const () as usize);
        vr("strstr", libc::strstr as *const () as usize);
        vr("__C_specific_handler", msvcrt::c_specific_handler as *const () as usize);
        vr("_CxxThrowException", cxx_throw_exception as *const () as usize);
        vr("__current_exception", current_exception as *const () as usize);
        vr("__current_exception_context", current_exception_context as *const () as usize);
        vr("__std_exception_copy", std_exception_copy as *const () as usize);
        vr("__std_exception_destroy", std_exception_destroy as *const () as usize);
        vr("__std_terminate", std_terminate as *const () as usize);
        vr("__std_type_info_destroy_list", std_type_info_destroy_list as *const () as usize);

        // vcruntime140_1.dll
        out.push(Export::named(
            "vcruntime140_1.dll",
            "__CxxFrameHandler4",
            cxx_frame_handler4 as *const () as usize,
        ));

        // msvcp140.dll
        let mut cp = |n: &str, a: usize| out.push(Export::named("msvcp140.dll", n, a));
        cp("??0?$basic_ios@DU?$char_traits@D@std@@@std@@IEAA@XZ", basic_ios_ctor as *const () as usize);
        cp("??1?$basic_ios@DU?$char_traits@D@std@@@std@@UEAA@XZ", basic_ios_dtor as *const () as usize);
        cp("??0?$basic_iostream@DU?$char_traits@D@std@@@std@@QEAA@PEAV?$basic_streambuf@DU?$char_traits@D@std@@@1@@Z", basic_iostream_ctor as *const () as usize);
        cp("??1?$basic_iostream@DU?$char_traits@D@std@@@std@@UEAA@XZ", basic_iostream_dtor as *const () as usize);
        cp("??0?$basic_istream@DU?$char_traits@D@std@@@std@@QEAA@PEAV?$basic_streambuf@DU?$char_traits@D@std@@@1@_N@Z", basic_istream_ctor as *const () as usize);
        cp("??1?$basic_istream@DU?$char_traits@D@std@@@std@@UEAA@XZ", basic_istream_dtor as *const () as usize);
        cp("??0?$basic_streambuf@DU?$char_traits@D@std@@@std@@IEAA@XZ", streambuf_ctor as *const () as usize);
        cp("??1?$basic_streambuf@DU?$char_traits@D@std@@@std@@UEAA@XZ", streambuf_dtor as *const () as usize);
        cp("??0_Lockit@std@@QEAA@H@Z", lockit_ctor as *const () as usize);
        cp("??1_Lockit@std@@QEAA@XZ", lockit_dtor as *const () as usize);
        cp("??6?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV01@H@Z", ostream_insert_i32 as *const () as usize);
        cp("??6?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV01@I@Z", ostream_insert_u32 as *const () as usize);
        cp("??6?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV01@P6AAEAV01@AEAV01@@Z@Z", ostream_manip as *const () as usize);
        cp("??6?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV01@PEAV?$basic_streambuf@DU?$char_traits@D@std@@@1@@Z", ostream_insert_streambuf as *const () as usize);
        cp("?_Fiopen@std@@YAPEAU_iobuf@@PEBDHH@Z", std_fiopen as *const () as usize);
        cp("?_Getcat@?$codecvt@DDU_Mbstatet@@@std@@SA_KPEAPEBVfacet@locale@2@PEBV42@@Z", codecvt_getcat as *const () as usize);
        cp("?_Getgloballocale@locale@std@@CAPEAV_Locimp@12@XZ", locale_getgloballocale as *const () as usize);
        cp("?_Id_cnt@id@locale@std@@0HA", (&raw const ID_CNT) as usize);
        cp("?_Init@?$basic_streambuf@DU?$char_traits@D@std@@@std@@IEAAXPEAPEAD0PEAH001@Z", streambuf_init6 as *const () as usize);
        cp("?_Init@?$basic_streambuf@DU?$char_traits@D@std@@@std@@IEAAXXZ", streambuf_init0 as *const () as usize);
        cp("?_Lock@?$basic_streambuf@DU?$char_traits@D@std@@@std@@UEAAXXZ", default_sb_lock as *const () as usize);
        cp("?_Osfx@?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAXXZ", ostream_osfx as *const () as usize);
        cp("?_Unlock@?$basic_streambuf@DU?$char_traits@D@std@@@std@@UEAAXXZ", default_sb_unlock as *const () as usize);
        cp("?_Xbad_alloc@std@@YAXXZ", xbad_alloc as *const () as usize);
        cp("?_Xlength_error@std@@YAXPEBD@Z", xlength_error as *const () as usize);
        cp("?_Xout_of_range@std@@YAXPEBD@Z", xout_of_range as *const () as usize);
        cp("?always_noconv@codecvt_base@std@@QEBA_NXZ", codecvt_always_noconv as *const () as usize);
        cp("?clear@?$basic_ios@DU?$char_traits@D@std@@@std@@QEAAXH_N@Z", basic_ios_clear as *const () as usize);
        cp("?cout@std@@3V?$basic_ostream@DU?$char_traits@D@std@@@1@A", std_cout_addr());
        cp("?exceptions@ios_base@std@@QEAAXH@Z", ios_base_exceptions as *const () as usize);
        cp("?flush@?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV12@XZ", ostream_flush as *const () as usize);
        cp("?getloc@?$basic_streambuf@DU?$char_traits@D@std@@@std@@QEBA?AVlocale@2@XZ", streambuf_getloc as *const () as usize);
        cp("?good@ios_base@std@@QEBA_NXZ", ios_base_good as *const () as usize);
        cp("?id@?$codecvt@DDU_Mbstatet@@@std@@2V0locale@2@A", (&raw const CODECVT_ID) as usize);
        cp("?imbue@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAAXAEBVlocale@2@@Z", streambuf_imbue as *const () as usize);
        cp("?in@?$codecvt@DDU_Mbstatet@@@std@@QEBAHAEAU_Mbstatet@@PEBD1AEAPEBDPEAD3AEAPEAD@Z", codecvt_in_out as *const () as usize);
        cp("?out@?$codecvt@DDU_Mbstatet@@@std@@QEBAHAEAU_Mbstatet@@PEBD1AEAPEBDPEAD3AEAPEAD@Z", codecvt_in_out as *const () as usize);
        cp("?put@?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV12@D@Z", ostream_put as *const () as usize);
        cp("?setbuf@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAAPEAV12@PEAD_J@Z", streambuf_setbuf as *const () as usize);
        cp("?setstate@?$basic_ios@DU?$char_traits@D@std@@@std@@QEAAXH_N@Z", basic_ios_setstate as *const () as usize);
        cp("?showmanyc@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAA_JXZ", default_sb_showmanyc as *const () as usize);
        cp("?sputc@?$basic_streambuf@DU?$char_traits@D@std@@@std@@QEAAHD@Z", streambuf_sputc as *const () as usize);
        cp("?sputn@?$basic_streambuf@DU?$char_traits@D@std@@@std@@QEAA_JPEBD_J@Z", streambuf_sputn as *const () as usize);
        cp("?sync@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAAHXZ", streambuf_sync as *const () as usize);
        cp("?uflow@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAAHXZ", streambuf_uflow as *const () as usize);
        cp("?uncaught_exceptions@std@@YAHXZ", uncaught_exceptions as *const () as usize);
        cp("?unshift@?$codecvt@DDU_Mbstatet@@@std@@QEBAHAEAU_Mbstatet@@PEAD1AEAPEAD@Z", codecvt_unshift as *const () as usize);
        cp("?widen@?$basic_ios@DU?$char_traits@D@std@@@std@@QEBADD@Z", basic_ios_widen as *const () as usize);
        cp("?xsgetn@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAA_JPEAD_J@Z", streambuf_xsgetn as *const () as usize);
        cp("?xsputn@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAA_JPEBD_J@Z", streambuf_xsputn as *const () as usize);
        cp("_Xtime_get_ticks", xtime_get_ticks as *const () as usize);
        out
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use super::*;

    #[test]
    fn locimp_offsets_streambuf_and_chunked_insert() {
        assert_eq!(std::mem::offset_of!(LocimpObj, refs), 0x08);
        assert_eq!(std::mem::offset_of!(LocimpObj, facetvec), 0x10);
        assert_eq!(std::mem::offset_of!(LocimpObj, facetcount), 0x18);
        assert_eq!(std::mem::offset_of!(LocimpObj, transparent), 0x24);
        assert_eq!(std::mem::size_of::<BasicStreambuf>(), 104);
        assert_eq!(std::mem::size_of::<BasicIos>(), 96);

        // Mock source streambuf with custom `xsgetn` returning `hello ` then EOF, and sink capturing `xsputn`.
        static SRC_DATA: &[u8] = b"hello world";
        static mut SRC_POS: usize = 0;
        static CAPTURED: Mutex<Vec<u8>> = Mutex::new(Vec::new());

        extern "win64" fn mock_xsgetn(_sb: *mut BasicStreambuf, dst: *mut u8, count: isize) -> isize {
            // SAFETY: single-threaded unit test reading static slice.
            unsafe {
                let rem = SRC_DATA.len().saturating_sub(SRC_POS);
                let take = rem.min(count.max(0) as usize);
                if take > 0 {
                    std::ptr::copy_nonoverlapping(SRC_DATA[SRC_POS..].as_ptr(), dst, take);
                    SRC_POS += take;
                }
                take as isize
            }
        }
        extern "win64" fn mock_xsputn(_sb: *mut BasicStreambuf, src: *const u8, count: isize) -> isize {
            if count > 0 {
                // SAFETY: caller passes `count` valid bytes.
                let slice = unsafe { std::slice::from_raw_parts(src, count as usize) };
                CAPTURED.lock().unwrap().extend_from_slice(slice);
            }
            count
        }

        let mut src_vtbl = [0usize; 15];
        src_vtbl[8] = mock_xsgetn as *const () as usize;
        let mut dst_vtbl = [0usize; 15];
        dst_vtbl[9] = mock_xsputn as *const () as usize;

        #[repr(C)]
        struct FakeOstream {
            vbptr: *const i32,
            _pad: usize,
            ios: BasicIos,
        }
        let vb = [0i32, 16i32];
        let mut src_sb: BasicStreambuf = unsafe { std::mem::zeroed() };
        let mut dst_sb: BasicStreambuf = unsafe { std::mem::zeroed() };
        src_sb.vptr = src_vtbl.as_ptr() as usize;
        dst_sb.vptr = dst_vtbl.as_ptr() as usize;
        let mut ios: BasicIos = unsafe { std::mem::zeroed() };
        ios.mystrbuf = &mut dst_sb;
        let mut os = FakeOstream {
            vbptr: vb.as_ptr(),
            _pad: 0,
            ios,
        };
        unsafe {
            ostream_insert_streambuf((&mut os as *mut FakeOstream).cast(), &mut src_sb);
        }
        assert_eq!(*CAPTURED.lock().unwrap(), b"hello world");
    }
}
