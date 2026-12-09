//! `opengl32.dll` translation: lazy `dlopen("libGL.so.1")`, hardware GLX WGL 4.x bridge
//! with X11 visual-matched FBConfig context creation, per-thread WGL state,
//! cached zero-allocation GL dispatch, and strict `extern "win64"` wrappers.

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void, CString};
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::display;
use crate::gdi;
use crate::k32;
use crate::sys::SharedLib;
use crate::translate::Export;
use crate::user;

struct GlLib {
    lib: SharedLib,
    x_free: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    glx_choose_visual: unsafe extern "C" fn(*mut c_void, c_int, *const c_int) -> *mut c_void,
    glx_create_context: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, c_int) -> *mut c_void,
    glx_destroy_context: unsafe extern "C" fn(*mut c_void, *mut c_void),
    glx_make_current: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) -> c_int,
    glx_swap_buffers: unsafe extern "C" fn(*mut c_void, u64),
    glx_get_proc_address_arb: Option<unsafe extern "C" fn(*const u8) -> *mut c_void>,
    glx_get_proc_address: Option<unsafe extern "C" fn(*const u8) -> *mut c_void>,
    glx_get_fb_configs: Option<unsafe extern "C" fn(*mut c_void, c_int, *mut c_int) -> *mut *mut c_void>,
    glx_get_fb_config_attrib: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, c_int, *mut c_int) -> c_int>,
    glx_create_context_attribs_arb:
        Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, c_int, *const c_int) -> *mut c_void>,
    glx_create_new_context: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, c_int, *mut c_void, c_int) -> *mut c_void>,
    glx_swap_interval_ext: Option<unsafe extern "C" fn(*mut c_void, u64, c_int)>,
    glx_swap_interval_mesa: Option<unsafe extern "C" fn(c_int) -> c_int>,
    glx_swap_interval_sgi: Option<unsafe extern "C" fn(c_int) -> c_int>,
}

// SAFETY: libGL and libX11 symbols are thread-safe behind XInitThreads().
unsafe impl Send for GlLib {}
// SAFETY: same as above.
unsafe impl Sync for GlLib {}

fn glx_proc<T: Copy>(lib: &SharedLib, gpa_arb: Option<unsafe extern "C" fn(*const u8) -> *mut c_void>, name: &str) -> Option<T> {
    if let Some(f) = unsafe { lib.sym::<T>(name) } {
        return Some(f);
    }
    let gp = gpa_arb?;
    let c = CString::new(name).ok()?;
    let p = unsafe { gp(c.as_ptr() as *const u8) };
    if p.is_null() {
        return None;
    }
    Some(unsafe { std::mem::transmute_copy(&p) })
}

fn gl_lib() -> Option<&'static GlLib> {
    static LIB: OnceLock<Option<GlLib>> = OnceLock::new();
    LIB.get_or_init(|| {
        let lib = SharedLib::open_any(&["libGL.so.1", "libGL.so"]).ok()?;
        let x11 = SharedLib::open_any(&["libX11.so.6", "libX11.so"]).ok();
        let x_free = x11.as_ref().and_then(|x| unsafe { x.sym("XFree") });
        std::mem::forget(x11);
        // SAFETY: standard GLX signatures from libGL.so.1.
        unsafe {
            let gpa_arb: Option<unsafe extern "C" fn(*const u8) -> *mut c_void> = lib.sym("glXGetProcAddressARB");
            let gpa: Option<unsafe extern "C" fn(*const u8) -> *mut c_void> = lib.sym("glXGetProcAddress");
            Some(GlLib {
                glx_choose_visual: lib.sym("glXChooseVisual")?,
                glx_create_context: lib.sym("glXCreateContext")?,
                glx_destroy_context: lib.sym("glXDestroyContext")?,
                glx_make_current: lib.sym("glXMakeCurrent")?,
                glx_swap_buffers: lib.sym("glXSwapBuffers")?,
                glx_get_fb_configs: glx_proc(&lib, gpa_arb, "glXGetFBConfigs"),
                glx_get_fb_config_attrib: glx_proc(&lib, gpa_arb, "glXGetFBConfigAttrib"),
                glx_create_context_attribs_arb: glx_proc(&lib, gpa_arb, "glXCreateContextAttribsARB"),
                glx_create_new_context: glx_proc(&lib, gpa_arb, "glXCreateNewContext"),
                glx_swap_interval_ext: glx_proc(&lib, gpa_arb, "glXSwapIntervalEXT"),
                glx_swap_interval_mesa: glx_proc(&lib, gpa_arb, "glXSwapIntervalMESA"),
                glx_swap_interval_sgi: glx_proc(&lib, gpa_arb, "glXSwapIntervalSGI"),
                glx_get_proc_address_arb: gpa_arb,
                glx_get_proc_address: gpa,
                x_free,
                lib,
            })
        }
    })
    .as_ref()
}

#[inline(never)]
fn resolve_cached(slot: &AtomicUsize, name: &str) -> usize {
    if let Some(g) = gl_lib() {
        if let Some(p) = g.lib.raw_sym(name) {
            slot.store(p as usize, Ordering::Relaxed);
            return p as usize;
        }
        if let Ok(c) = CString::new(name) {
            if let Some(gp) = g.glx_get_proc_address_arb {
                let p = unsafe { gp(c.as_ptr() as *const u8) };
                if !p.is_null() {
                    slot.store(p as usize, Ordering::Relaxed);
                    return p as usize;
                }
            }
            if let Some(gp) = g.glx_get_proc_address {
                let p = unsafe { gp(c.as_ptr() as *const u8) };
                if !p.is_null() {
                    slot.store(p as usize, Ordering::Relaxed);
                    return p as usize;
                }
            }
        }
    }
    slot.store(1, Ordering::Relaxed);
    0
}

trait GlDefault {
    fn gl_default() -> Self;
}
impl GlDefault for () { fn gl_default() {} }
impl GlDefault for u8 { fn gl_default() -> Self { 0 } }
impl GlDefault for i8 { fn gl_default() -> Self { 0 } }
impl GlDefault for u16 { fn gl_default() -> Self { 0 } }
impl GlDefault for i16 { fn gl_default() -> Self { 0 } }
impl GlDefault for u32 { fn gl_default() -> Self { 0 } }
impl GlDefault for i32 { fn gl_default() -> Self { 0 } }
impl GlDefault for u64 { fn gl_default() -> Self { 0 } }
impl GlDefault for i64 { fn gl_default() -> Self { 0 } }
impl GlDefault for isize { fn gl_default() -> Self { 0 } }
impl GlDefault for usize { fn gl_default() -> Self { 0 } }
impl GlDefault for f32 { fn gl_default() -> Self { 0.0 } }
impl GlDefault for f64 { fn gl_default() -> Self { 0.0 } }
impl<T> GlDefault for *const T { fn gl_default() -> Self { std::ptr::null() } }
impl<T> GlDefault for *mut T { fn gl_default() -> Self { std::ptr::null_mut() } }

macro_rules! gl_table {
    ($(($rust_fn:ident, $gl_name:literal, ($($arg:ident: $ty:ty),*) $(-> $ret:ty)?),)*) => {
        $(
            #[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
            pub unsafe extern "win64" fn $rust_fn($($arg: $ty),*) $(-> $ret)? {
                static FP: AtomicUsize = AtomicUsize::new(0);
                let addr = match FP.load(Ordering::Relaxed) {
                    0 => resolve_cached(&FP, $gl_name),
                    1 => 0,
                    p => p,
                };
                if addr == 0 {
                    return GlDefault::gl_default();
                }
                // SAFETY: resolved OpenGL entry point matching declared C signature.
                let func: unsafe extern "C" fn($($ty),*) $(-> $ret)? = unsafe { std::mem::transmute(addr) };
                unsafe { func($($arg),*) }
            }
        )*

        fn gl_proc_entries() -> Vec<(&'static str, usize)> {
            vec![
                $(($gl_name, $rust_fn as *const () as usize),)*
            ]
        }
    };
}

// ---------------------------------------------------------------- GLX / WGL Context State

const GLX_VISUAL_ID: c_int = 0x800b;
const GLX_DRAWABLE_TYPE: c_int = 0x8010;
const GLX_RENDER_TYPE: c_int = 0x8011;
const GLX_DOUBLEBUFFER: c_int = 0x5;
const GLX_DEPTH_SIZE: c_int = 0xc;
const GLX_STENCIL_SIZE: c_int = 0xd;
const GLX_WINDOW_BIT: c_int = 0x1;
const GLX_RGBA_BIT: c_int = 0x1;

struct WglCtx {
    hwnd: usize,
    dpy: usize,
    xwin: u64,
    glx_ctx: usize,
}

#[derive(Default)]
struct WglState {
    next_id: usize,
    contexts: HashMap<usize, WglCtx>,
    hwnd_to_ctx: HashMap<usize, usize>,
}

fn wgl_state() -> &'static Mutex<WglState> {
    static ST: OnceLock<Mutex<WglState>> = OnceLock::new();
    ST.get_or_init(|| Mutex::new(WglState::default()))
}

thread_local! {
    // (hglrc, hdc, dpy, xwin)
    static CURRENT_GL: Cell<(usize, usize, usize, u64)> = const { Cell::new((0, 0, 0, 0)) };
}

static CURRENT_SWAP_INTERVAL: AtomicI32 = AtomicI32::new(1);

fn vsync_override() -> Option<c_int> {
    static OVR: OnceLock<Option<c_int>> = OnceLock::new();
    *OVR.get_or_init(|| match std::env::var("VERDIGRIS_VSYNC").as_deref() {
        Ok("0") | Ok("off") | Ok("false") => Some(0),
        Ok("1") | Ok("on") | Ok("true") => Some(1),
        _ => None,
    })
}

fn apply_swap_interval(dpy: usize, xwin: u64, interval: c_int) {
    let eff = vsync_override().unwrap_or(interval);
    CURRENT_SWAP_INTERVAL.store(eff, Ordering::Relaxed);
    if let Some(lib) = gl_lib() {
        if let Some(f) = lib.glx_swap_interval_ext {
            if dpy != 0 && xwin != 0 {
                unsafe { f(dpy as *mut c_void, xwin, eff) };
                return;
            }
        }
        if let Some(f) = lib.glx_swap_interval_mesa {
            unsafe { f(eff) };
            return;
        }
        if let Some(f) = lib.glx_swap_interval_sgi {
            unsafe { f(eff.max(1)) };
        }
    }
}

type Win64DebugProc = unsafe extern "win64" fn(u32, u32, u32, u32, i32, *const c_char, *const c_void);
static DEBUG_CALLBACK_STATE: OnceLock<Mutex<Option<(Win64DebugProc, usize)>>> = OnceLock::new();

unsafe extern "C" fn gl_debug_trampoline(
    source: u32,
    ty: u32,
    id: u32,
    severity: u32,
    length: i32,
    message: *const c_char,
    _user_param: *const c_void,
) {
    let slot = DEBUG_CALLBACK_STATE.get_or_init(|| Mutex::new(None));
    let cb = *slot.lock().unwrap();
    if let Some((win_cb, user_param)) = cb {
        unsafe { win_cb(source, ty, id, severity, length, message, user_param as *const c_void) };
    }
}

#[allow(non_snake_case)]
pub extern "win64" fn w_gl_debug_message_callback(
    callback: *const c_void,
    user_param: *const c_void,
) {
    let slot = DEBUG_CALLBACK_STATE.get_or_init(|| Mutex::new(None));
    if callback.is_null() {
        *slot.lock().unwrap() = None;
    } else {
        // SAFETY: Windows caller passes a valid GLDEBUGPROC with `extern "win64"` ABI.
        let win_cb: Win64DebugProc = unsafe { std::mem::transmute(callback) };
        *slot.lock().unwrap() = Some((win_cb, user_param as usize));
    }
    static FP: AtomicUsize = AtomicUsize::new(0);
    let addr = match FP.load(Ordering::Relaxed) {
        0 => {
            let p = resolve_cached(&FP, "glDebugMessageCallback");
            if p == 0 {
                resolve_cached(&FP, "glDebugMessageCallbackARB")
            } else {
                p
            }
        }
        1 => 0,
        p => p,
    };
    if addr != 0 {
        type GlDebugMsgCbFn = unsafe extern "C" fn(
            Option<unsafe extern "C" fn(u32, u32, u32, u32, i32, *const c_char, *const c_void)>,
            *const c_void,
        );
        let f: GlDebugMsgCbFn = unsafe { std::mem::transmute(addr) };
        let sys_cb = if callback.is_null() {
            None
        } else {
            Some(gl_debug_trampoline as unsafe extern "C" fn(u32, u32, u32, u32, i32, *const c_char, *const c_void))
        };
        unsafe { f(sys_cb, std::ptr::null()) };
    }
}

unsafe fn find_matching_fbconfig(
    lib: &GlLib,
    dpy: *mut c_void,
    screen: c_int,
    visual_id: u64,
) -> *mut c_void {
    let (Some(get_fbs), Some(get_attr)) = (lib.glx_get_fb_configs, lib.glx_get_fb_config_attrib) else {
        return std::ptr::null_mut();
    };
    let mut nfb = 0;
    let fbs = unsafe { get_fbs(dpy, screen, &mut nfb) };
    if fbs.is_null() || nfb <= 0 {
        return std::ptr::null_mut();
    }
    let mut best: *mut c_void = std::ptr::null_mut();
    let mut best_score = -1i64;
    for i in 0..nfb as isize {
        let fb = unsafe { *fbs.offset(i) };
        let (mut vid, mut rt, mut dt, mut db, mut dep, mut sten) = (0, 0, 0, 0, 0, 0);
        unsafe {
            get_attr(dpy, fb, GLX_VISUAL_ID, &mut vid);
            if visual_id != 0 && vid as u64 != visual_id {
                continue;
            }
            get_attr(dpy, fb, GLX_RENDER_TYPE, &mut rt);
            get_attr(dpy, fb, GLX_DRAWABLE_TYPE, &mut dt);
            if (rt & GLX_RGBA_BIT) == 0 || (dt & GLX_WINDOW_BIT) == 0 {
                continue;
            }
            get_attr(dpy, fb, GLX_DOUBLEBUFFER, &mut db);
            get_attr(dpy, fb, GLX_DEPTH_SIZE, &mut dep);
            get_attr(dpy, fb, GLX_STENCIL_SIZE, &mut sten);
        }
        let score = (if db != 0 { 10000 } else { 0 })
            + (if dep >= 24 { 1000 } else { dep as i64 * 10 })
            + (sten as i64);
        if score > best_score {
            best_score = score;
            best = fb;
        }
    }
    if let Some(xf) = lib.x_free {
        unsafe { xf(fbs.cast()) };
    }
    best
}

fn create_glx_context_inner(hwnd: usize, share_hglrc: usize, attribs: *const c_int) -> (usize, u64, usize) {
    if display::is_headless() {
        return (0, 0, 0);
    }
    let Some((dpy, xwin, screen, visual_id, _, _)) = user::native_x11_window_info(hwnd) else {
        return (0, 0, 0);
    };
    let Some(lib) = gl_lib() else {
        return (dpy as usize, xwin, 0);
    };
    let share_ptr = if share_hglrc != 0 {
        wgl_state()
            .lock()
            .unwrap()
            .contexts
            .get(&share_hglrc)
            .map_or(std::ptr::null_mut(), |c| c.glx_ctx as *mut c_void)
    } else {
        std::ptr::null_mut()
    };

    let mut glx_ctx: *mut c_void = std::ptr::null_mut();
    let fb = unsafe { find_matching_fbconfig(lib, dpy, screen, visual_id) };
    if !fb.is_null() {
        if let Some(create_attribs) = lib.glx_create_context_attribs_arb {
            let mut glx_attrs: Vec<c_int> = Vec::with_capacity(16);
            if !attribs.is_null() {
                for idx in 0..64 {
                    let k = unsafe { *attribs.add(idx * 2) };
                    if k == 0 {
                        break;
                    }
                    let v = unsafe { *attribs.add(idx * 2 + 1) };
                    match k {
                        0x2091 | 0x2092 | 0x2094 | 0x9126 => {
                            glx_attrs.push(k);
                            glx_attrs.push(v);
                        }
                        _ => {}
                    }
                }
            }
            glx_attrs.push(0);
            glx_ctx = unsafe { create_attribs(dpy, fb, share_ptr, 1, glx_attrs.as_ptr()) };
        }
        if glx_ctx.is_null() {
            if let Some(create_new) = lib.glx_create_new_context {
                glx_ctx = unsafe { create_new(dpy, fb, 0x8014 /* GLX_RGBA_TYPE */, share_ptr, 1) };
            }
        }
    }
    if glx_ctx.is_null() {
        let vis_attrs = [4, 5, 12, 24, 0]; // GLX_RGBA, GLX_DOUBLEBUFFER, GLX_DEPTH_SIZE=24
        let vis = unsafe { (lib.glx_choose_visual)(dpy, screen, vis_attrs.as_ptr()) };
        if !vis.is_null() {
            glx_ctx = unsafe { (lib.glx_create_context)(dpy, vis, share_ptr, 1) };
            if let Some(xf) = lib.x_free {
                unsafe { xf(vis) };
            }
        }
    }
    (dpy as usize, xwin, glx_ctx as usize)
}

#[allow(non_snake_case)]
pub extern "win64" fn wgl_create_context(hdc: usize) -> usize {
    wgl_create_context_attribs_arb(hdc, 0, std::ptr::null())
}

#[allow(non_snake_case)]
pub extern "win64" fn wgl_create_context_attribs_arb(
    hdc: usize,
    share: usize,
    attribs: *const c_int,
) -> usize {
    let Some(hwnd) = gdi::dc_hwnd(hdc) else {
        return 0;
    };
    let (dpy, xwin, glx_ctx) = create_glx_context_inner(hwnd, share, attribs);
    let mut st = wgl_state().lock().unwrap();
    st.next_id += 1;
    let hglrc = 0x7000_0000 + st.next_id;
    st.hwnd_to_ctx.insert(hwnd, hglrc);
    st.contexts.insert(
        hglrc,
        WglCtx {
            hwnd,
            dpy,
            xwin,
            glx_ctx,
        },
    );
    hglrc
}

#[allow(non_snake_case)]
pub extern "win64" fn wgl_make_current(hdc: usize, hglrc: usize) -> i32 {
    if hglrc == 0 {
        let prev = CURRENT_GL.get();
        if prev.2 != 0 {
            if let Some(lib) = gl_lib() {
                unsafe { (lib.glx_make_current)(prev.2 as *mut c_void, 0, std::ptr::null_mut()) };
            }
        }
        CURRENT_GL.set((0, 0, 0, 0));
        return 1;
    }
    let ctx_info = {
        let st = wgl_state().lock().unwrap();
        st.contexts.get(&hglrc).map(|c| (c.hwnd, c.dpy, c.xwin, c.glx_ctx))
    };
    let Some((ctx_hwnd, mut dpy, mut xwin, glx_ctx)) = ctx_info else {
        return 0;
    };
    if !display::is_headless() {
        let target_hwnd = gdi::dc_hwnd(hdc).unwrap_or(ctx_hwnd);
        if target_hwnd != ctx_hwnd || dpy == 0 {
            if let Some((d, w)) = user::native_x11_window(target_hwnd) {
                dpy = d as usize;
                xwin = w;
            }
        }
        if glx_ctx != 0 && dpy != 0 {
            if let Some(lib) = gl_lib() {
                let ok = unsafe { (lib.glx_make_current)(dpy as *mut c_void, xwin, glx_ctx as *mut c_void) };
                if ok == 0 {
                    return 0;
                }
                if vsync_override().is_some() {
                    apply_swap_interval(dpy, xwin, CURRENT_SWAP_INTERVAL.load(Ordering::Relaxed));
                }
            }
        }
    }
    CURRENT_GL.set((hglrc, hdc, dpy, xwin));
    1
}

#[allow(non_snake_case)]
pub extern "win64" fn wgl_delete_context(hglrc: usize) -> i32 {
    if CURRENT_GL.get().0 == hglrc {
        let _ = wgl_make_current(0, 0);
    }
    let ctx = wgl_state().lock().unwrap().contexts.remove(&hglrc);
    if let Some(c) = ctx {
        if c.glx_ctx != 0 && c.dpy != 0 {
            if let Some(lib) = gl_lib() {
                unsafe { (lib.glx_destroy_context)(c.dpy as *mut c_void, c.glx_ctx as *mut c_void) };
            }
        }
    }
    1
}

pub extern "win64" fn wgl_share_lists(_hglrc1: usize, _hglrc2: usize) -> i32 {
    1
}

pub extern "win64" fn wgl_get_current_context() -> usize {
    CURRENT_GL.get().0
}

pub extern "win64" fn wgl_get_current_dc() -> usize {
    CURRENT_GL.get().1
}

#[allow(non_snake_case)]
pub extern "win64" fn wgl_swap_interval_ext(interval: c_int) -> i32 {
    let (_, _, dpy, xwin) = CURRENT_GL.get();
    apply_swap_interval(dpy, xwin, interval);
    1
}

#[allow(non_snake_case)]
pub extern "win64" fn wgl_get_swap_interval_ext() -> c_int {
    CURRENT_SWAP_INTERVAL.load(Ordering::Relaxed)
}

#[allow(non_snake_case)]
pub extern "win64" fn wgl_make_context_current_arb(
    h_draw_dc: usize,
    _h_read_dc: usize,
    hglrc: usize,
) -> i32 {
    wgl_make_current(h_draw_dc, hglrc)
}

#[allow(non_snake_case)]
pub extern "win64" fn wgl_get_current_read_dc_arb() -> usize {
    CURRENT_GL.get().1
}

const WGL_EXT_STR: &[u8] = b"WGL_ARB_multisample WGL_ARB_extensions_string WGL_EXT_extensions_string WGL_ARB_pixel_format WGL_ARB_pixel_format_float WGL_ARB_framebuffer_sRGB WGL_ARB_create_context WGL_ARB_create_context_profile WGL_ARB_make_current_read WGL_EXT_swap_control WGL_EXT_swap_control_tear WGL_ARB_context_flush_control\0";

fn wgl_pixel_format_attr_val(attr: c_int) -> c_int {
    match attr {
        0x2000 => 1,      // WGL_NUMBER_PIXEL_FORMATS_ARB
        0x2001 => 1,      // WGL_DRAW_TO_WINDOW_ARB
        0x2003 => 0x2027, // WGL_ACCELERATION_ARB -> WGL_FULL_ACCELERATION_ARB
        0x2007 => 0x2029, // WGL_SWAP_METHOD_ARB -> WGL_SWAP_UNDEFINED_ARB
        0x200A => 0,      // WGL_TRANSPARENT_ARB
        0x2010 => 1,      // WGL_SUPPORT_OPENGL_ARB
        0x2011 => 1,      // WGL_DOUBLE_BUFFER_ARB
        0x2012 => 0,      // WGL_STEREO_ARB
        0x2013 => 0x202B, // WGL_PIXEL_TYPE_ARB -> WGL_TYPE_RGBA_ARB
        0x2014 => 32,     // WGL_COLOR_BITS_ARB
        0x2015 => 8,      // WGL_RED_BITS_ARB
        0x2016 => 16,     // WGL_RED_SHIFT_ARB
        0x2017 => 8,      // WGL_GREEN_BITS_ARB
        0x2018 => 8,      // WGL_GREEN_SHIFT_ARB
        0x2019 => 8,      // WGL_BLUE_BITS_ARB
        0x201A => 0,      // WGL_BLUE_SHIFT_ARB
        0x201B => 8,      // WGL_ALPHA_BITS_ARB
        0x201C => 24,     // WGL_ALPHA_SHIFT_ARB
        0x201D => 0,      // WGL_ACCUM_BITS_ARB
        0x2022 => 24,     // WGL_DEPTH_BITS_ARB
        0x2023 => 8,      // WGL_STENCIL_BITS_ARB
        0x2024 => 0,      // WGL_AUX_BUFFERS_ARB
        0x2041 => 0,      // WGL_SAMPLE_BUFFERS_ARB
        0x2042 => 0,      // WGL_SAMPLES_ARB
        0x20A9 => 1,      // WGL_FRAMEBUFFER_SRGB_CAPABLE_ARB
        _ => 0,
    }
}

#[allow(non_snake_case)]
pub extern "win64" fn wgl_get_extensions_string_arb(_hdc: usize) -> *const c_char {
    WGL_EXT_STR.as_ptr() as *const c_char
}

#[allow(non_snake_case)]
pub extern "win64" fn wgl_get_extensions_string_ext() -> *const c_char {
    WGL_EXT_STR.as_ptr() as *const c_char
}

/// # Safety
/// `pi_attribs` and `pi_values` point to arrays of at least `n_attribs` ints.
#[allow(non_snake_case)]
pub unsafe extern "win64" fn wgl_get_pixel_format_attribiv_arb(
    _hdc: usize,
    _pixel_format: c_int,
    _layer_plane: c_int,
    n_attribs: u32,
    pi_attribs: *const c_int,
    pi_values: *mut c_int,
) -> i32 {
    if pi_attribs.is_null() || pi_values.is_null() {
        return 0;
    }
    for i in 0..n_attribs as usize {
        let attr = unsafe { *pi_attribs.add(i) };
        unsafe { *pi_values.add(i) = wgl_pixel_format_attr_val(attr) };
    }
    1
}

/// # Safety
/// `pi_attribs` and `pf_values` point to arrays of at least `n_attribs` elements.
#[allow(non_snake_case)]
pub unsafe extern "win64" fn wgl_get_pixel_format_attribfv_arb(
    _hdc: usize,
    _pixel_format: c_int,
    _layer_plane: c_int,
    n_attribs: u32,
    pi_attribs: *const c_int,
    pf_values: *mut f32,
) -> i32 {
    if pi_attribs.is_null() || pf_values.is_null() {
        return 0;
    }
    for i in 0..n_attribs as usize {
        let attr = unsafe { *pi_attribs.add(i) };
        unsafe { *pf_values.add(i) = wgl_pixel_format_attr_val(attr) as f32 };
    }
    1
}

/// # Safety
/// Caller supplies valid output pointers when non-null.
#[allow(non_snake_case)]
pub unsafe extern "win64" fn wgl_choose_pixel_format_arb(
    _hdc: usize,
    _pi_attrib_i_list: *const c_int,
    _pf_attrib_f_list: *const f32,
    n_max_formats: u32,
    pi_formats: *mut c_int,
    pn_num_formats: *mut u32,
) -> i32 {
    if !pi_formats.is_null() && n_max_formats > 0 {
        unsafe { pi_formats.write_unaligned(1) };
    }
    if !pn_num_formats.is_null() {
        unsafe { pn_num_formats.write_unaligned(if n_max_formats > 0 { 1 } else { 0 }) };
    }
    1
}

fn capture_gl_screenshot(hwnd: usize) {
    let Some((w, h)) = user::window_size(hwnd) else {
        return;
    };
    if w == 0 || h == 0 {
        return;
    }
    let mut raw = vec![0u8; (w as usize) * (h as usize) * 4];
    unsafe { w_glReadPixels(0, 0, w as i32, h as i32, 0x1908, 0x1401, raw.as_mut_ptr().cast()) };
    let stride = (w as usize) * 4;
    let mut top_down = vec![0u8; raw.len()];
    for y in 0..h as usize {
        let src_y = (h as usize - 1) - y;
        top_down[y * stride..(y + 1) * stride].copy_from_slice(&raw[src_y * stride..(src_y + 1) * stride]);
    }
    display::record_rgba_frame(w, h, &top_down);
}

#[inline]
pub fn try_swap_buffers_fast(hdc: usize) -> bool {
    let cur = CURRENT_GL.get();
    if cur.0 != 0 && cur.1 == hdc && cur.2 != 0 && cur.3 != 0 && !display::should_capture_screenshot_now() {
        if let Some(lib) = gl_lib() {
            unsafe { (lib.glx_swap_buffers)(cur.2 as *mut c_void, cur.3) };
            display::notify_frame_presented();
            return true;
        }
    }
    false
}

pub fn try_swap_buffers(hwnd: usize) -> bool {
    let cur = CURRENT_GL.get();
    let (dpy, xwin) = if cur.0 != 0 && cur.2 != 0 && cur.3 != 0 {
        (cur.2, cur.3)
    } else {
        let st = wgl_state().lock().unwrap();
        let Some(&hglrc) = st.hwnd_to_ctx.get(&hwnd) else {
            return false;
        };
        let Some(c) = st.contexts.get(&hglrc) else {
            return false;
        };
        if c.glx_ctx == 0 {
            return false;
        }
        (c.dpy, c.xwin)
    };
    if dpy == 0 || xwin == 0 {
        return false;
    }
    if display::should_capture_screenshot_now() {
        capture_gl_screenshot(hwnd);
    }
    if let Some(lib) = gl_lib() {
        unsafe { (lib.glx_swap_buffers)(dpy as *mut c_void, xwin) };
        display::notify_frame_presented();
        return true;
    }
    false
}

gl_table! {
    (w_glAccum, "glAccum", (a0: u32, a1: f32)),
    (w_glActiveTexture, "glActiveTexture", (a0: u32)),
    (w_glAlphaFunc, "glAlphaFunc", (a0: u32, a1: f32)),
    (w_glAreTexturesResident, "glAreTexturesResident", (a0: i32, a1: *const c_void, a2: *mut c_void) -> u8),
    (w_glArrayElement, "glArrayElement", (a0: i32)),
    (w_glAttachShader, "glAttachShader", (a0: u32, a1: u32)),
    (w_glBegin, "glBegin", (a0: u32)),
    (w_glBeginConditionalRender, "glBeginConditionalRender", (a0: u32, a1: u32)),
    (w_glBeginQuery, "glBeginQuery", (a0: u32, a1: u32)),
    (w_glBeginTransformFeedback, "glBeginTransformFeedback", (a0: u32)),
    (w_glBindAttribLocation, "glBindAttribLocation", (a0: u32, a1: u32, a2: *const i8)),
    (w_glBindBuffer, "glBindBuffer", (a0: u32, a1: u32)),
    (w_glBindBufferBase, "glBindBufferBase", (a0: u32, a1: u32, a2: u32)),
    (w_glBindBufferRange, "glBindBufferRange", (a0: u32, a1: u32, a2: u32, a3: isize, a4: isize)),
    (w_glBindFragDataLocation, "glBindFragDataLocation", (a0: u32, a1: u32, a2: *const i8)),
    (w_glBindFragDataLocationIndexed, "glBindFragDataLocationIndexed", (a0: u32, a1: u32, a2: u32, a3: *const i8)),
    (w_glBindFramebuffer, "glBindFramebuffer", (a0: u32, a1: u32)),
    (w_glBindRenderbuffer, "glBindRenderbuffer", (a0: u32, a1: u32)),
    (w_glBindSampler, "glBindSampler", (a0: u32, a1: u32)),
    (w_glBindTexture, "glBindTexture", (a0: u32, a1: u32)),
    (w_glBindVertexArray, "glBindVertexArray", (a0: u32)),
    (w_glBitmap, "glBitmap", (a0: i32, a1: i32, a2: f32, a3: f32, a4: f32, a5: f32, a6: *const u8)),
    (w_glBlendColor, "glBlendColor", (a0: f32, a1: f32, a2: f32, a3: f32)),
    (w_glBlendEquation, "glBlendEquation", (a0: u32)),
    (w_glBlendEquationSeparate, "glBlendEquationSeparate", (a0: u32, a1: u32)),
    (w_glBlendFunc, "glBlendFunc", (a0: u32, a1: u32)),
    (w_glBlendFuncSeparate, "glBlendFuncSeparate", (a0: u32, a1: u32, a2: u32, a3: u32)),
    (w_glBlitFramebuffer, "glBlitFramebuffer", (a0: i32, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32, a7: i32, a8: u32, a9: u32)),
    (w_glBufferData, "glBufferData", (a0: u32, a1: isize, a2: *const c_void, a3: u32)),
    (w_glBufferSubData, "glBufferSubData", (a0: u32, a1: isize, a2: isize, a3: *const c_void)),
    (w_glCallList, "glCallList", (a0: u32)),
    (w_glCallLists, "glCallLists", (a0: i32, a1: u32, a2: *const c_void)),
    (w_glCheckFramebufferStatus, "glCheckFramebufferStatus", (a0: u32) -> u32),
    (w_glClampColor, "glClampColor", (a0: u32, a1: u32)),
    (w_glClear, "glClear", (a0: u32)),
    (w_glClearAccum, "glClearAccum", (a0: f32, a1: f32, a2: f32, a3: f32)),
    (w_glClearBufferfi, "glClearBufferfi", (a0: u32, a1: i32, a2: f32, a3: i32)),
    (w_glClearBufferfv, "glClearBufferfv", (a0: u32, a1: i32, a2: *const c_void)),
    (w_glClearBufferiv, "glClearBufferiv", (a0: u32, a1: i32, a2: *const c_void)),
    (w_glClearBufferuiv, "glClearBufferuiv", (a0: u32, a1: i32, a2: *const c_void)),
    (w_glClearColor, "glClearColor", (a0: f32, a1: f32, a2: f32, a3: f32)),
    (w_glClearDepth, "glClearDepth", (a0: f64)),
    (w_glClearIndex, "glClearIndex", (a0: f32)),
    (w_glClearStencil, "glClearStencil", (a0: i32)),
    (w_glClientActiveTexture, "glClientActiveTexture", (a0: u32)),
    (w_glClientWaitSync, "glClientWaitSync", (a0: *mut c_void, a1: u32, a2: u64) -> u32),
    (w_glClipPlane, "glClipPlane", (a0: u32, a1: *const c_void)),
    (w_glColor3b, "glColor3b", (a0: i8, a1: i8, a2: i8)),
    (w_glColor3bv, "glColor3bv", (a0: *const c_void)),
    (w_glColor3d, "glColor3d", (a0: f64, a1: f64, a2: f64)),
    (w_glColor3dv, "glColor3dv", (a0: *const c_void)),
    (w_glColor3f, "glColor3f", (a0: f32, a1: f32, a2: f32)),
    (w_glColor3fv, "glColor3fv", (a0: *const c_void)),
    (w_glColor3i, "glColor3i", (a0: i32, a1: i32, a2: i32)),
    (w_glColor3iv, "glColor3iv", (a0: *const c_void)),
    (w_glColor3s, "glColor3s", (a0: i16, a1: i16, a2: i16)),
    (w_glColor3sv, "glColor3sv", (a0: *const c_void)),
    (w_glColor3ub, "glColor3ub", (a0: u8, a1: u8, a2: u8)),
    (w_glColor3ubv, "glColor3ubv", (a0: *const u8)),
    (w_glColor3ui, "glColor3ui", (a0: u32, a1: u32, a2: u32)),
    (w_glColor3uiv, "glColor3uiv", (a0: *const c_void)),
    (w_glColor3us, "glColor3us", (a0: u16, a1: u16, a2: u16)),
    (w_glColor3usv, "glColor3usv", (a0: *const c_void)),
    (w_glColor4b, "glColor4b", (a0: i8, a1: i8, a2: i8, a3: i8)),
    (w_glColor4bv, "glColor4bv", (a0: *const c_void)),
    (w_glColor4d, "glColor4d", (a0: f64, a1: f64, a2: f64, a3: f64)),
    (w_glColor4dv, "glColor4dv", (a0: *const c_void)),
    (w_glColor4f, "glColor4f", (a0: f32, a1: f32, a2: f32, a3: f32)),
    (w_glColor4fv, "glColor4fv", (a0: *const c_void)),
    (w_glColor4i, "glColor4i", (a0: i32, a1: i32, a2: i32, a3: i32)),
    (w_glColor4iv, "glColor4iv", (a0: *const c_void)),
    (w_glColor4s, "glColor4s", (a0: i16, a1: i16, a2: i16, a3: i16)),
    (w_glColor4sv, "glColor4sv", (a0: *const c_void)),
    (w_glColor4ub, "glColor4ub", (a0: u8, a1: u8, a2: u8, a3: u8)),
    (w_glColor4ubv, "glColor4ubv", (a0: *const u8)),
    (w_glColor4ui, "glColor4ui", (a0: u32, a1: u32, a2: u32, a3: u32)),
    (w_glColor4uiv, "glColor4uiv", (a0: *const c_void)),
    (w_glColor4us, "glColor4us", (a0: u16, a1: u16, a2: u16, a3: u16)),
    (w_glColor4usv, "glColor4usv", (a0: *const c_void)),
    (w_glColorMask, "glColorMask", (a0: u8, a1: u8, a2: u8, a3: u8)),
    (w_glColorMaski, "glColorMaski", (a0: u32, a1: u8, a2: u8, a3: u8, a4: u8)),
    (w_glColorMaterial, "glColorMaterial", (a0: u32, a1: u32)),
    (w_glColorP3ui, "glColorP3ui", (a0: u32, a1: u32)),
    (w_glColorP3uiv, "glColorP3uiv", (a0: u32, a1: *const c_void)),
    (w_glColorP4ui, "glColorP4ui", (a0: u32, a1: u32)),
    (w_glColorP4uiv, "glColorP4uiv", (a0: u32, a1: *const c_void)),
    (w_glColorPointer, "glColorPointer", (a0: i32, a1: u32, a2: i32, a3: *const c_void)),
    (w_glCompileShader, "glCompileShader", (a0: u32)),
    (w_glCompressedTexImage1D, "glCompressedTexImage1D", (a0: u32, a1: i32, a2: u32, a3: i32, a4: i32, a5: i32, a6: *const c_void)),
    (w_glCompressedTexImage2D, "glCompressedTexImage2D", (a0: u32, a1: i32, a2: u32, a3: i32, a4: i32, a5: i32, a6: i32, a7: *const c_void)),
    (w_glCompressedTexImage3D, "glCompressedTexImage3D", (a0: u32, a1: i32, a2: u32, a3: i32, a4: i32, a5: i32, a6: i32, a7: i32, a8: *const c_void)),
    (w_glCompressedTexSubImage1D, "glCompressedTexSubImage1D", (a0: u32, a1: i32, a2: i32, a3: i32, a4: u32, a5: i32, a6: *const c_void)),
    (w_glCompressedTexSubImage2D, "glCompressedTexSubImage2D", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: u32, a7: i32, a8: *const c_void)),
    (w_glCompressedTexSubImage3D, "glCompressedTexSubImage3D", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32, a7: i32, a8: u32, a9: i32, a10: *const c_void)),
    (w_glCopyBufferSubData, "glCopyBufferSubData", (a0: u32, a1: u32, a2: isize, a3: isize, a4: isize)),
    (w_glCopyPixels, "glCopyPixels", (a0: i32, a1: i32, a2: i32, a3: i32, a4: u32)),
    (w_glCopyTexImage1D, "glCopyTexImage1D", (a0: u32, a1: i32, a2: u32, a3: i32, a4: i32, a5: i32, a6: i32)),
    (w_glCopyTexImage2D, "glCopyTexImage2D", (a0: u32, a1: i32, a2: u32, a3: i32, a4: i32, a5: i32, a6: i32, a7: i32)),
    (w_glCopyTexSubImage1D, "glCopyTexSubImage1D", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32)),
    (w_glCopyTexSubImage2D, "glCopyTexSubImage2D", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32, a7: i32)),
    (w_glCopyTexSubImage3D, "glCopyTexSubImage3D", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32, a7: i32, a8: i32)),
    (w_glCreateProgram, "glCreateProgram", () -> u32),
    (w_glCreateShader, "glCreateShader", (a0: u32) -> u32),
    (w_glCullFace, "glCullFace", (a0: u32)),
    (w_glDeleteBuffers, "glDeleteBuffers", (a0: i32, a1: *const c_void)),
    (w_glDeleteFramebuffers, "glDeleteFramebuffers", (a0: i32, a1: *const c_void)),
    (w_glDeleteLists, "glDeleteLists", (a0: u32, a1: i32)),
    (w_glDeleteProgram, "glDeleteProgram", (a0: u32)),
    (w_glDeleteQueries, "glDeleteQueries", (a0: i32, a1: *const c_void)),
    (w_glDeleteRenderbuffers, "glDeleteRenderbuffers", (a0: i32, a1: *const c_void)),
    (w_glDeleteSamplers, "glDeleteSamplers", (a0: i32, a1: *const c_void)),
    (w_glDeleteShader, "glDeleteShader", (a0: u32)),
    (w_glDeleteSync, "glDeleteSync", (a0: *mut c_void)),
    (w_glDeleteTextures, "glDeleteTextures", (a0: i32, a1: *const c_void)),
    (w_glDeleteVertexArrays, "glDeleteVertexArrays", (a0: i32, a1: *const c_void)),
    (w_glDepthFunc, "glDepthFunc", (a0: u32)),
    (w_glDepthMask, "glDepthMask", (a0: u8)),
    (w_glDepthRange, "glDepthRange", (a0: f64, a1: f64)),
    (w_glDetachShader, "glDetachShader", (a0: u32, a1: u32)),
    (w_glDisable, "glDisable", (a0: u32)),
    (w_glDisableClientState, "glDisableClientState", (a0: u32)),
    (w_glDisableVertexAttribArray, "glDisableVertexAttribArray", (a0: u32)),
    (w_glDisablei, "glDisablei", (a0: u32, a1: u32)),
    (w_glDrawArrays, "glDrawArrays", (a0: u32, a1: i32, a2: i32)),
    (w_glDrawArraysInstanced, "glDrawArraysInstanced", (a0: u32, a1: i32, a2: i32, a3: i32)),
    (w_glDrawBuffer, "glDrawBuffer", (a0: u32)),
    (w_glDrawBuffers, "glDrawBuffers", (a0: i32, a1: *const c_void)),
    (w_glDrawElements, "glDrawElements", (a0: u32, a1: i32, a2: u32, a3: *const c_void)),
    (w_glDrawElementsBaseVertex, "glDrawElementsBaseVertex", (a0: u32, a1: i32, a2: u32, a3: *const c_void, a4: i32)),
    (w_glDrawElementsInstanced, "glDrawElementsInstanced", (a0: u32, a1: i32, a2: u32, a3: *const c_void, a4: i32)),
    (w_glDrawElementsInstancedBaseVertex, "glDrawElementsInstancedBaseVertex", (a0: u32, a1: i32, a2: u32, a3: *const c_void, a4: i32, a5: i32)),
    (w_glDrawPixels, "glDrawPixels", (a0: i32, a1: i32, a2: u32, a3: u32, a4: *const c_void)),
    (w_glDrawRangeElements, "glDrawRangeElements", (a0: u32, a1: u32, a2: u32, a3: i32, a4: u32, a5: *const c_void)),
    (w_glDrawRangeElementsBaseVertex, "glDrawRangeElementsBaseVertex", (a0: u32, a1: u32, a2: u32, a3: i32, a4: u32, a5: *const c_void, a6: i32)),
    (w_glEdgeFlag, "glEdgeFlag", (a0: u8)),
    (w_glEdgeFlagPointer, "glEdgeFlagPointer", (a0: i32, a1: *const c_void)),
    (w_glEdgeFlagv, "glEdgeFlagv", (a0: *const c_void)),
    (w_glEnable, "glEnable", (a0: u32)),
    (w_glEnableClientState, "glEnableClientState", (a0: u32)),
    (w_glEnableVertexAttribArray, "glEnableVertexAttribArray", (a0: u32)),
    (w_glEnablei, "glEnablei", (a0: u32, a1: u32)),
    (w_glEnd, "glEnd", ()),
    (w_glEndConditionalRender, "glEndConditionalRender", ()),
    (w_glEndList, "glEndList", ()),
    (w_glEndQuery, "glEndQuery", (a0: u32)),
    (w_glEndTransformFeedback, "glEndTransformFeedback", ()),
    (w_glEvalCoord1d, "glEvalCoord1d", (a0: f64)),
    (w_glEvalCoord1dv, "glEvalCoord1dv", (a0: *const c_void)),
    (w_glEvalCoord1f, "glEvalCoord1f", (a0: f32)),
    (w_glEvalCoord1fv, "glEvalCoord1fv", (a0: *const c_void)),
    (w_glEvalCoord2d, "glEvalCoord2d", (a0: f64, a1: f64)),
    (w_glEvalCoord2dv, "glEvalCoord2dv", (a0: *const c_void)),
    (w_glEvalCoord2f, "glEvalCoord2f", (a0: f32, a1: f32)),
    (w_glEvalCoord2fv, "glEvalCoord2fv", (a0: *const c_void)),
    (w_glEvalMesh1, "glEvalMesh1", (a0: u32, a1: i32, a2: i32)),
    (w_glEvalMesh2, "glEvalMesh2", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32)),
    (w_glEvalPoint1, "glEvalPoint1", (a0: i32)),
    (w_glEvalPoint2, "glEvalPoint2", (a0: i32, a1: i32)),
    (w_glFeedbackBuffer, "glFeedbackBuffer", (a0: i32, a1: u32, a2: *mut c_void)),
    (w_glFenceSync, "glFenceSync", (a0: u32, a1: u32) -> *mut c_void),
    (w_glFinish, "glFinish", ()),
    (w_glFlush, "glFlush", ()),
    (w_glFlushMappedBufferRange, "glFlushMappedBufferRange", (a0: u32, a1: isize, a2: isize)),
    (w_glFogCoordPointer, "glFogCoordPointer", (a0: u32, a1: i32, a2: *const c_void)),
    (w_glFogCoordd, "glFogCoordd", (a0: f64)),
    (w_glFogCoorddv, "glFogCoorddv", (a0: *const c_void)),
    (w_glFogCoordf, "glFogCoordf", (a0: f32)),
    (w_glFogCoordfv, "glFogCoordfv", (a0: *const c_void)),
    (w_glFogf, "glFogf", (a0: u32, a1: f32)),
    (w_glFogfv, "glFogfv", (a0: u32, a1: *const c_void)),
    (w_glFogi, "glFogi", (a0: u32, a1: i32)),
    (w_glFogiv, "glFogiv", (a0: u32, a1: *const c_void)),
    (w_glFramebufferRenderbuffer, "glFramebufferRenderbuffer", (a0: u32, a1: u32, a2: u32, a3: u32)),
    (w_glFramebufferTexture, "glFramebufferTexture", (a0: u32, a1: u32, a2: u32, a3: i32)),
    (w_glFramebufferTexture1D, "glFramebufferTexture1D", (a0: u32, a1: u32, a2: u32, a3: u32, a4: i32)),
    (w_glFramebufferTexture2D, "glFramebufferTexture2D", (a0: u32, a1: u32, a2: u32, a3: u32, a4: i32)),
    (w_glFramebufferTexture3D, "glFramebufferTexture3D", (a0: u32, a1: u32, a2: u32, a3: u32, a4: i32, a5: i32)),
    (w_glFramebufferTextureLayer, "glFramebufferTextureLayer", (a0: u32, a1: u32, a2: u32, a3: i32, a4: i32)),
    (w_glFrontFace, "glFrontFace", (a0: u32)),
    (w_glFrustum, "glFrustum", (a0: f64, a1: f64, a2: f64, a3: f64, a4: f64, a5: f64)),
    (w_glGenBuffers, "glGenBuffers", (a0: i32, a1: *mut c_void)),
    (w_glGenFramebuffers, "glGenFramebuffers", (a0: i32, a1: *mut c_void)),
    (w_glGenLists, "glGenLists", (a0: i32) -> u32),
    (w_glGenQueries, "glGenQueries", (a0: i32, a1: *mut c_void)),
    (w_glGenRenderbuffers, "glGenRenderbuffers", (a0: i32, a1: *mut c_void)),
    (w_glGenSamplers, "glGenSamplers", (a0: i32, a1: *mut c_void)),
    (w_glGenTextures, "glGenTextures", (a0: i32, a1: *mut c_void)),
    (w_glGenVertexArrays, "glGenVertexArrays", (a0: i32, a1: *mut c_void)),
    (w_glGenerateMipmap, "glGenerateMipmap", (a0: u32)),
    (w_glGetActiveAttrib, "glGetActiveAttrib", (a0: u32, a1: u32, a2: i32, a3: *mut c_void, a4: *mut c_void, a5: *mut c_void, a6: *mut i8)),
    (w_glGetActiveUniform, "glGetActiveUniform", (a0: u32, a1: u32, a2: i32, a3: *mut c_void, a4: *mut c_void, a5: *mut c_void, a6: *mut i8)),
    (w_glGetActiveUniformBlockName, "glGetActiveUniformBlockName", (a0: u32, a1: u32, a2: i32, a3: *mut c_void, a4: *mut i8)),
    (w_glGetActiveUniformBlockiv, "glGetActiveUniformBlockiv", (a0: u32, a1: u32, a2: u32, a3: *mut c_void)),
    (w_glGetActiveUniformName, "glGetActiveUniformName", (a0: u32, a1: u32, a2: i32, a3: *mut c_void, a4: *mut i8)),
    (w_glGetActiveUniformsiv, "glGetActiveUniformsiv", (a0: u32, a1: i32, a2: *const c_void, a3: u32, a4: *mut c_void)),
    (w_glGetAttachedShaders, "glGetAttachedShaders", (a0: u32, a1: i32, a2: *mut c_void, a3: *mut c_void)),
    (w_glGetAttribLocation, "glGetAttribLocation", (a0: u32, a1: *const i8) -> i32),
    (w_glGetBooleani_v, "glGetBooleani_v", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetBooleanv, "glGetBooleanv", (a0: u32, a1: *mut c_void)),
    (w_glGetBufferParameteri64v, "glGetBufferParameteri64v", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetBufferParameteriv, "glGetBufferParameteriv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetBufferPointerv, "glGetBufferPointerv", (a0: u32, a1: u32, a2: *const *const c_void)),
    (w_glGetBufferSubData, "glGetBufferSubData", (a0: u32, a1: isize, a2: isize, a3: *mut c_void)),
    (w_glGetClipPlane, "glGetClipPlane", (a0: u32, a1: *mut c_void)),
    (w_glGetCompressedTexImage, "glGetCompressedTexImage", (a0: u32, a1: i32, a2: *mut c_void)),
    (w_glGetDoublev, "glGetDoublev", (a0: u32, a1: *mut c_void)),
    (w_glGetError, "glGetError", () -> u32),
    (w_glGetFloatv, "glGetFloatv", (a0: u32, a1: *mut c_void)),
    (w_glGetFragDataIndex, "glGetFragDataIndex", (a0: u32, a1: *const i8) -> i32),
    (w_glGetFragDataLocation, "glGetFragDataLocation", (a0: u32, a1: *const i8) -> i32),
    (w_glGetFramebufferAttachmentParameteriv, "glGetFramebufferAttachmentParameteriv", (a0: u32, a1: u32, a2: u32, a3: *mut c_void)),
    (w_glGetInteger64i_v, "glGetInteger64i_v", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetInteger64v, "glGetInteger64v", (a0: u32, a1: *mut c_void)),
    (w_glGetIntegeri_v, "glGetIntegeri_v", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetIntegerv, "glGetIntegerv", (a0: u32, a1: *mut c_void)),
    (w_glGetLightfv, "glGetLightfv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetLightiv, "glGetLightiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetMapdv, "glGetMapdv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetMapfv, "glGetMapfv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetMapiv, "glGetMapiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetMaterialfv, "glGetMaterialfv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetMaterialiv, "glGetMaterialiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetMultisamplefv, "glGetMultisamplefv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetPixelMapfv, "glGetPixelMapfv", (a0: u32, a1: *mut c_void)),
    (w_glGetPixelMapuiv, "glGetPixelMapuiv", (a0: u32, a1: *mut c_void)),
    (w_glGetPixelMapusv, "glGetPixelMapusv", (a0: u32, a1: *mut c_void)),
    (w_glGetPointerv, "glGetPointerv", (a0: u32, a1: *const *const c_void)),
    (w_glGetPolygonStipple, "glGetPolygonStipple", (a0: *mut u8)),
    (w_glGetProgramInfoLog, "glGetProgramInfoLog", (a0: u32, a1: i32, a2: *mut c_void, a3: *mut i8)),
    (w_glGetProgramiv, "glGetProgramiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetQueryObjecti64v, "glGetQueryObjecti64v", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetQueryObjectiv, "glGetQueryObjectiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetQueryObjectui64v, "glGetQueryObjectui64v", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetQueryObjectuiv, "glGetQueryObjectuiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetQueryiv, "glGetQueryiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetRenderbufferParameteriv, "glGetRenderbufferParameteriv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetSamplerParameterIiv, "glGetSamplerParameterIiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetSamplerParameterIuiv, "glGetSamplerParameterIuiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetSamplerParameterfv, "glGetSamplerParameterfv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetSamplerParameteriv, "glGetSamplerParameteriv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetShaderInfoLog, "glGetShaderInfoLog", (a0: u32, a1: i32, a2: *mut c_void, a3: *mut i8)),
    (w_glGetShaderSource, "glGetShaderSource", (a0: u32, a1: i32, a2: *mut c_void, a3: *mut i8)),
    (w_glGetShaderiv, "glGetShaderiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetString, "glGetString", (a0: u32) -> *const u8),
    (w_glGetStringi, "glGetStringi", (a0: u32, a1: u32) -> *const u8),
    (w_glGetSynciv, "glGetSynciv", (a0: *mut c_void, a1: u32, a2: i32, a3: *mut c_void, a4: *mut c_void)),
    (w_glGetTexEnvfv, "glGetTexEnvfv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetTexEnviv, "glGetTexEnviv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetTexGendv, "glGetTexGendv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetTexGenfv, "glGetTexGenfv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetTexGeniv, "glGetTexGeniv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetTexImage, "glGetTexImage", (a0: u32, a1: i32, a2: u32, a3: u32, a4: *mut c_void)),
    (w_glGetTexLevelParameterfv, "glGetTexLevelParameterfv", (a0: u32, a1: i32, a2: u32, a3: *mut c_void)),
    (w_glGetTexLevelParameteriv, "glGetTexLevelParameteriv", (a0: u32, a1: i32, a2: u32, a3: *mut c_void)),
    (w_glGetTexParameterIiv, "glGetTexParameterIiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetTexParameterIuiv, "glGetTexParameterIuiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetTexParameterfv, "glGetTexParameterfv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetTexParameteriv, "glGetTexParameteriv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetTransformFeedbackVarying, "glGetTransformFeedbackVarying", (a0: u32, a1: u32, a2: i32, a3: *mut c_void, a4: *mut c_void, a5: *mut c_void, a6: *mut i8)),
    (w_glGetUniformBlockIndex, "glGetUniformBlockIndex", (a0: u32, a1: *const i8) -> u32),
    (w_glGetUniformIndices, "glGetUniformIndices", (a0: u32, a1: i32, a2: *const *const i8, a3: *mut c_void)),
    (w_glGetUniformLocation, "glGetUniformLocation", (a0: u32, a1: *const i8) -> i32),
    (w_glGetUniformfv, "glGetUniformfv", (a0: u32, a1: i32, a2: *mut c_void)),
    (w_glGetUniformiv, "glGetUniformiv", (a0: u32, a1: i32, a2: *mut c_void)),
    (w_glGetUniformuiv, "glGetUniformuiv", (a0: u32, a1: i32, a2: *mut c_void)),
    (w_glGetVertexAttribIiv, "glGetVertexAttribIiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetVertexAttribIuiv, "glGetVertexAttribIuiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetVertexAttribPointerv, "glGetVertexAttribPointerv", (a0: u32, a1: u32, a2: *const *const c_void)),
    (w_glGetVertexAttribdv, "glGetVertexAttribdv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetVertexAttribfv, "glGetVertexAttribfv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glGetVertexAttribiv, "glGetVertexAttribiv", (a0: u32, a1: u32, a2: *mut c_void)),
    (w_glHint, "glHint", (a0: u32, a1: u32)),
    (w_glIndexMask, "glIndexMask", (a0: u32)),
    (w_glIndexPointer, "glIndexPointer", (a0: u32, a1: i32, a2: *const c_void)),
    (w_glIndexd, "glIndexd", (a0: f64)),
    (w_glIndexdv, "glIndexdv", (a0: *const c_void)),
    (w_glIndexf, "glIndexf", (a0: f32)),
    (w_glIndexfv, "glIndexfv", (a0: *const c_void)),
    (w_glIndexi, "glIndexi", (a0: i32)),
    (w_glIndexiv, "glIndexiv", (a0: *const c_void)),
    (w_glIndexs, "glIndexs", (a0: i16)),
    (w_glIndexsv, "glIndexsv", (a0: *const c_void)),
    (w_glIndexub, "glIndexub", (a0: u8)),
    (w_glIndexubv, "glIndexubv", (a0: *const u8)),
    (w_glInitNames, "glInitNames", ()),
    (w_glInterleavedArrays, "glInterleavedArrays", (a0: u32, a1: i32, a2: *const c_void)),
    (w_glIsBuffer, "glIsBuffer", (a0: u32) -> u8),
    (w_glIsEnabled, "glIsEnabled", (a0: u32) -> u8),
    (w_glIsEnabledi, "glIsEnabledi", (a0: u32, a1: u32) -> u8),
    (w_glIsFramebuffer, "glIsFramebuffer", (a0: u32) -> u8),
    (w_glIsList, "glIsList", (a0: u32) -> u8),
    (w_glIsProgram, "glIsProgram", (a0: u32) -> u8),
    (w_glIsQuery, "glIsQuery", (a0: u32) -> u8),
    (w_glIsRenderbuffer, "glIsRenderbuffer", (a0: u32) -> u8),
    (w_glIsSampler, "glIsSampler", (a0: u32) -> u8),
    (w_glIsShader, "glIsShader", (a0: u32) -> u8),
    (w_glIsSync, "glIsSync", (a0: *mut c_void) -> u8),
    (w_glIsTexture, "glIsTexture", (a0: u32) -> u8),
    (w_glIsVertexArray, "glIsVertexArray", (a0: u32) -> u8),
    (w_glLightModelf, "glLightModelf", (a0: u32, a1: f32)),
    (w_glLightModelfv, "glLightModelfv", (a0: u32, a1: *const c_void)),
    (w_glLightModeli, "glLightModeli", (a0: u32, a1: i32)),
    (w_glLightModeliv, "glLightModeliv", (a0: u32, a1: *const c_void)),
    (w_glLightf, "glLightf", (a0: u32, a1: u32, a2: f32)),
    (w_glLightfv, "glLightfv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glLighti, "glLighti", (a0: u32, a1: u32, a2: i32)),
    (w_glLightiv, "glLightiv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glLineStipple, "glLineStipple", (a0: i32, a1: u16)),
    (w_glLineWidth, "glLineWidth", (a0: f32)),
    (w_glLinkProgram, "glLinkProgram", (a0: u32)),
    (w_glListBase, "glListBase", (a0: u32)),
    (w_glLoadIdentity, "glLoadIdentity", ()),
    (w_glLoadMatrixd, "glLoadMatrixd", (a0: *const c_void)),
    (w_glLoadMatrixf, "glLoadMatrixf", (a0: *const c_void)),
    (w_glLoadName, "glLoadName", (a0: u32)),
    (w_glLoadTransposeMatrixd, "glLoadTransposeMatrixd", (a0: *const c_void)),
    (w_glLoadTransposeMatrixf, "glLoadTransposeMatrixf", (a0: *const c_void)),
    (w_glLogicOp, "glLogicOp", (a0: u32)),
    (w_glMap1d, "glMap1d", (a0: u32, a1: f64, a2: f64, a3: i32, a4: i32, a5: *const c_void)),
    (w_glMap1f, "glMap1f", (a0: u32, a1: f32, a2: f32, a3: i32, a4: i32, a5: *const c_void)),
    (w_glMap2d, "glMap2d", (a0: u32, a1: f64, a2: f64, a3: i32, a4: i32, a5: f64, a6: f64, a7: i32, a8: i32, a9: *const c_void)),
    (w_glMap2f, "glMap2f", (a0: u32, a1: f32, a2: f32, a3: i32, a4: i32, a5: f32, a6: f32, a7: i32, a8: i32, a9: *const c_void)),
    (w_glMapBuffer, "glMapBuffer", (a0: u32, a1: u32) -> *mut c_void),
    (w_glMapBufferRange, "glMapBufferRange", (a0: u32, a1: isize, a2: isize, a3: u32) -> *mut c_void),
    (w_glMapGrid1d, "glMapGrid1d", (a0: i32, a1: f64, a2: f64)),
    (w_glMapGrid1f, "glMapGrid1f", (a0: i32, a1: f32, a2: f32)),
    (w_glMapGrid2d, "glMapGrid2d", (a0: i32, a1: f64, a2: f64, a3: i32, a4: f64, a5: f64)),
    (w_glMapGrid2f, "glMapGrid2f", (a0: i32, a1: f32, a2: f32, a3: i32, a4: f32, a5: f32)),
    (w_glMaterialf, "glMaterialf", (a0: u32, a1: u32, a2: f32)),
    (w_glMaterialfv, "glMaterialfv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glMateriali, "glMateriali", (a0: u32, a1: u32, a2: i32)),
    (w_glMaterialiv, "glMaterialiv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glMatrixMode, "glMatrixMode", (a0: u32)),
    (w_glMultMatrixd, "glMultMatrixd", (a0: *const c_void)),
    (w_glMultMatrixf, "glMultMatrixf", (a0: *const c_void)),
    (w_glMultTransposeMatrixd, "glMultTransposeMatrixd", (a0: *const c_void)),
    (w_glMultTransposeMatrixf, "glMultTransposeMatrixf", (a0: *const c_void)),
    (w_glMultiDrawArrays, "glMultiDrawArrays", (a0: u32, a1: *const c_void, a2: *const c_void, a3: i32)),
    (w_glMultiDrawElements, "glMultiDrawElements", (a0: u32, a1: *const c_void, a2: u32, a3: *const *const c_void, a4: i32)),
    (w_glMultiDrawElementsBaseVertex, "glMultiDrawElementsBaseVertex", (a0: u32, a1: *const c_void, a2: u32, a3: *const *const c_void, a4: i32, a5: *const c_void)),
    (w_glMultiTexCoord1d, "glMultiTexCoord1d", (a0: u32, a1: f64)),
    (w_glMultiTexCoord1dv, "glMultiTexCoord1dv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord1f, "glMultiTexCoord1f", (a0: u32, a1: f32)),
    (w_glMultiTexCoord1fv, "glMultiTexCoord1fv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord1i, "glMultiTexCoord1i", (a0: u32, a1: i32)),
    (w_glMultiTexCoord1iv, "glMultiTexCoord1iv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord1s, "glMultiTexCoord1s", (a0: u32, a1: i16)),
    (w_glMultiTexCoord1sv, "glMultiTexCoord1sv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord2d, "glMultiTexCoord2d", (a0: u32, a1: f64, a2: f64)),
    (w_glMultiTexCoord2dv, "glMultiTexCoord2dv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord2f, "glMultiTexCoord2f", (a0: u32, a1: f32, a2: f32)),
    (w_glMultiTexCoord2fv, "glMultiTexCoord2fv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord2i, "glMultiTexCoord2i", (a0: u32, a1: i32, a2: i32)),
    (w_glMultiTexCoord2iv, "glMultiTexCoord2iv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord2s, "glMultiTexCoord2s", (a0: u32, a1: i16, a2: i16)),
    (w_glMultiTexCoord2sv, "glMultiTexCoord2sv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord3d, "glMultiTexCoord3d", (a0: u32, a1: f64, a2: f64, a3: f64)),
    (w_glMultiTexCoord3dv, "glMultiTexCoord3dv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord3f, "glMultiTexCoord3f", (a0: u32, a1: f32, a2: f32, a3: f32)),
    (w_glMultiTexCoord3fv, "glMultiTexCoord3fv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord3i, "glMultiTexCoord3i", (a0: u32, a1: i32, a2: i32, a3: i32)),
    (w_glMultiTexCoord3iv, "glMultiTexCoord3iv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord3s, "glMultiTexCoord3s", (a0: u32, a1: i16, a2: i16, a3: i16)),
    (w_glMultiTexCoord3sv, "glMultiTexCoord3sv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord4d, "glMultiTexCoord4d", (a0: u32, a1: f64, a2: f64, a3: f64, a4: f64)),
    (w_glMultiTexCoord4dv, "glMultiTexCoord4dv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord4f, "glMultiTexCoord4f", (a0: u32, a1: f32, a2: f32, a3: f32, a4: f32)),
    (w_glMultiTexCoord4fv, "glMultiTexCoord4fv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord4i, "glMultiTexCoord4i", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32)),
    (w_glMultiTexCoord4iv, "glMultiTexCoord4iv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoord4s, "glMultiTexCoord4s", (a0: u32, a1: i16, a2: i16, a3: i16, a4: i16)),
    (w_glMultiTexCoord4sv, "glMultiTexCoord4sv", (a0: u32, a1: *const c_void)),
    (w_glMultiTexCoordP1ui, "glMultiTexCoordP1ui", (a0: u32, a1: u32, a2: u32)),
    (w_glMultiTexCoordP1uiv, "glMultiTexCoordP1uiv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glMultiTexCoordP2ui, "glMultiTexCoordP2ui", (a0: u32, a1: u32, a2: u32)),
    (w_glMultiTexCoordP2uiv, "glMultiTexCoordP2uiv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glMultiTexCoordP3ui, "glMultiTexCoordP3ui", (a0: u32, a1: u32, a2: u32)),
    (w_glMultiTexCoordP3uiv, "glMultiTexCoordP3uiv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glMultiTexCoordP4ui, "glMultiTexCoordP4ui", (a0: u32, a1: u32, a2: u32)),
    (w_glMultiTexCoordP4uiv, "glMultiTexCoordP4uiv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glNewList, "glNewList", (a0: u32, a1: u32)),
    (w_glNormal3b, "glNormal3b", (a0: i8, a1: i8, a2: i8)),
    (w_glNormal3bv, "glNormal3bv", (a0: *const c_void)),
    (w_glNormal3d, "glNormal3d", (a0: f64, a1: f64, a2: f64)),
    (w_glNormal3dv, "glNormal3dv", (a0: *const c_void)),
    (w_glNormal3f, "glNormal3f", (a0: f32, a1: f32, a2: f32)),
    (w_glNormal3fv, "glNormal3fv", (a0: *const c_void)),
    (w_glNormal3i, "glNormal3i", (a0: i32, a1: i32, a2: i32)),
    (w_glNormal3iv, "glNormal3iv", (a0: *const c_void)),
    (w_glNormal3s, "glNormal3s", (a0: i16, a1: i16, a2: i16)),
    (w_glNormal3sv, "glNormal3sv", (a0: *const c_void)),
    (w_glNormalP3ui, "glNormalP3ui", (a0: u32, a1: u32)),
    (w_glNormalP3uiv, "glNormalP3uiv", (a0: u32, a1: *const c_void)),
    (w_glNormalPointer, "glNormalPointer", (a0: u32, a1: i32, a2: *const c_void)),
    (w_glOrtho, "glOrtho", (a0: f64, a1: f64, a2: f64, a3: f64, a4: f64, a5: f64)),
    (w_glPassThrough, "glPassThrough", (a0: f32)),
    (w_glPixelMapfv, "glPixelMapfv", (a0: u32, a1: i32, a2: *const c_void)),
    (w_glPixelMapuiv, "glPixelMapuiv", (a0: u32, a1: i32, a2: *const c_void)),
    (w_glPixelMapusv, "glPixelMapusv", (a0: u32, a1: i32, a2: *const c_void)),
    (w_glPixelStoref, "glPixelStoref", (a0: u32, a1: f32)),
    (w_glPixelStorei, "glPixelStorei", (a0: u32, a1: i32)),
    (w_glPixelTransferf, "glPixelTransferf", (a0: u32, a1: f32)),
    (w_glPixelTransferi, "glPixelTransferi", (a0: u32, a1: i32)),
    (w_glPixelZoom, "glPixelZoom", (a0: f32, a1: f32)),
    (w_glPointParameterf, "glPointParameterf", (a0: u32, a1: f32)),
    (w_glPointParameterfv, "glPointParameterfv", (a0: u32, a1: *const c_void)),
    (w_glPointParameteri, "glPointParameteri", (a0: u32, a1: i32)),
    (w_glPointParameteriv, "glPointParameteriv", (a0: u32, a1: *const c_void)),
    (w_glPointSize, "glPointSize", (a0: f32)),
    (w_glPolygonMode, "glPolygonMode", (a0: u32, a1: u32)),
    (w_glPolygonOffset, "glPolygonOffset", (a0: f32, a1: f32)),
    (w_glPolygonStipple, "glPolygonStipple", (a0: *const u8)),
    (w_glPopAttrib, "glPopAttrib", ()),
    (w_glPopClientAttrib, "glPopClientAttrib", ()),
    (w_glPopMatrix, "glPopMatrix", ()),
    (w_glPopName, "glPopName", ()),
    (w_glPrimitiveRestartIndex, "glPrimitiveRestartIndex", (a0: u32)),
    (w_glPrioritizeTextures, "glPrioritizeTextures", (a0: i32, a1: *const c_void, a2: *const c_void)),
    (w_glProvokingVertex, "glProvokingVertex", (a0: u32)),
    (w_glPushAttrib, "glPushAttrib", (a0: u32)),
    (w_glPushClientAttrib, "glPushClientAttrib", (a0: u32)),
    (w_glPushMatrix, "glPushMatrix", ()),
    (w_glPushName, "glPushName", (a0: u32)),
    (w_glQueryCounter, "glQueryCounter", (a0: u32, a1: u32)),
    (w_glRasterPos2d, "glRasterPos2d", (a0: f64, a1: f64)),
    (w_glRasterPos2dv, "glRasterPos2dv", (a0: *const c_void)),
    (w_glRasterPos2f, "glRasterPos2f", (a0: f32, a1: f32)),
    (w_glRasterPos2fv, "glRasterPos2fv", (a0: *const c_void)),
    (w_glRasterPos2i, "glRasterPos2i", (a0: i32, a1: i32)),
    (w_glRasterPos2iv, "glRasterPos2iv", (a0: *const c_void)),
    (w_glRasterPos2s, "glRasterPos2s", (a0: i16, a1: i16)),
    (w_glRasterPos2sv, "glRasterPos2sv", (a0: *const c_void)),
    (w_glRasterPos3d, "glRasterPos3d", (a0: f64, a1: f64, a2: f64)),
    (w_glRasterPos3dv, "glRasterPos3dv", (a0: *const c_void)),
    (w_glRasterPos3f, "glRasterPos3f", (a0: f32, a1: f32, a2: f32)),
    (w_glRasterPos3fv, "glRasterPos3fv", (a0: *const c_void)),
    (w_glRasterPos3i, "glRasterPos3i", (a0: i32, a1: i32, a2: i32)),
    (w_glRasterPos3iv, "glRasterPos3iv", (a0: *const c_void)),
    (w_glRasterPos3s, "glRasterPos3s", (a0: i16, a1: i16, a2: i16)),
    (w_glRasterPos3sv, "glRasterPos3sv", (a0: *const c_void)),
    (w_glRasterPos4d, "glRasterPos4d", (a0: f64, a1: f64, a2: f64, a3: f64)),
    (w_glRasterPos4dv, "glRasterPos4dv", (a0: *const c_void)),
    (w_glRasterPos4f, "glRasterPos4f", (a0: f32, a1: f32, a2: f32, a3: f32)),
    (w_glRasterPos4fv, "glRasterPos4fv", (a0: *const c_void)),
    (w_glRasterPos4i, "glRasterPos4i", (a0: i32, a1: i32, a2: i32, a3: i32)),
    (w_glRasterPos4iv, "glRasterPos4iv", (a0: *const c_void)),
    (w_glRasterPos4s, "glRasterPos4s", (a0: i16, a1: i16, a2: i16, a3: i16)),
    (w_glRasterPos4sv, "glRasterPos4sv", (a0: *const c_void)),
    (w_glReadBuffer, "glReadBuffer", (a0: u32)),
    (w_glReadPixels, "glReadPixels", (a0: i32, a1: i32, a2: i32, a3: i32, a4: u32, a5: u32, a6: *mut c_void)),
    (w_glRectd, "glRectd", (a0: f64, a1: f64, a2: f64, a3: f64)),
    (w_glRectdv, "glRectdv", (a0: *const c_void, a1: *const c_void)),
    (w_glRectf, "glRectf", (a0: f32, a1: f32, a2: f32, a3: f32)),
    (w_glRectfv, "glRectfv", (a0: *const c_void, a1: *const c_void)),
    (w_glRecti, "glRecti", (a0: i32, a1: i32, a2: i32, a3: i32)),
    (w_glRectiv, "glRectiv", (a0: *const c_void, a1: *const c_void)),
    (w_glRects, "glRects", (a0: i16, a1: i16, a2: i16, a3: i16)),
    (w_glRectsv, "glRectsv", (a0: *const c_void, a1: *const c_void)),
    (w_glRenderMode, "glRenderMode", (a0: u32) -> i32),
    (w_glRenderbufferStorage, "glRenderbufferStorage", (a0: u32, a1: u32, a2: i32, a3: i32)),
    (w_glRenderbufferStorageMultisample, "glRenderbufferStorageMultisample", (a0: u32, a1: i32, a2: u32, a3: i32, a4: i32)),
    (w_glRotated, "glRotated", (a0: f64, a1: f64, a2: f64, a3: f64)),
    (w_glRotatef, "glRotatef", (a0: f32, a1: f32, a2: f32, a3: f32)),
    (w_glSampleCoverage, "glSampleCoverage", (a0: f32, a1: u8)),
    (w_glSampleMaski, "glSampleMaski", (a0: u32, a1: u32)),
    (w_glSamplerParameterIiv, "glSamplerParameterIiv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glSamplerParameterIuiv, "glSamplerParameterIuiv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glSamplerParameterf, "glSamplerParameterf", (a0: u32, a1: u32, a2: f32)),
    (w_glSamplerParameterfv, "glSamplerParameterfv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glSamplerParameteri, "glSamplerParameteri", (a0: u32, a1: u32, a2: i32)),
    (w_glSamplerParameteriv, "glSamplerParameteriv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glScaled, "glScaled", (a0: f64, a1: f64, a2: f64)),
    (w_glScalef, "glScalef", (a0: f32, a1: f32, a2: f32)),
    (w_glScissor, "glScissor", (a0: i32, a1: i32, a2: i32, a3: i32)),
    (w_glSecondaryColor3b, "glSecondaryColor3b", (a0: i8, a1: i8, a2: i8)),
    (w_glSecondaryColor3bv, "glSecondaryColor3bv", (a0: *const c_void)),
    (w_glSecondaryColor3d, "glSecondaryColor3d", (a0: f64, a1: f64, a2: f64)),
    (w_glSecondaryColor3dv, "glSecondaryColor3dv", (a0: *const c_void)),
    (w_glSecondaryColor3f, "glSecondaryColor3f", (a0: f32, a1: f32, a2: f32)),
    (w_glSecondaryColor3fv, "glSecondaryColor3fv", (a0: *const c_void)),
    (w_glSecondaryColor3i, "glSecondaryColor3i", (a0: i32, a1: i32, a2: i32)),
    (w_glSecondaryColor3iv, "glSecondaryColor3iv", (a0: *const c_void)),
    (w_glSecondaryColor3s, "glSecondaryColor3s", (a0: i16, a1: i16, a2: i16)),
    (w_glSecondaryColor3sv, "glSecondaryColor3sv", (a0: *const c_void)),
    (w_glSecondaryColor3ub, "glSecondaryColor3ub", (a0: u8, a1: u8, a2: u8)),
    (w_glSecondaryColor3ubv, "glSecondaryColor3ubv", (a0: *const u8)),
    (w_glSecondaryColor3ui, "glSecondaryColor3ui", (a0: u32, a1: u32, a2: u32)),
    (w_glSecondaryColor3uiv, "glSecondaryColor3uiv", (a0: *const c_void)),
    (w_glSecondaryColor3us, "glSecondaryColor3us", (a0: u16, a1: u16, a2: u16)),
    (w_glSecondaryColor3usv, "glSecondaryColor3usv", (a0: *const c_void)),
    (w_glSecondaryColorP3ui, "glSecondaryColorP3ui", (a0: u32, a1: u32)),
    (w_glSecondaryColorP3uiv, "glSecondaryColorP3uiv", (a0: u32, a1: *const c_void)),
    (w_glSecondaryColorPointer, "glSecondaryColorPointer", (a0: i32, a1: u32, a2: i32, a3: *const c_void)),
    (w_glSelectBuffer, "glSelectBuffer", (a0: i32, a1: *mut c_void)),
    (w_glShadeModel, "glShadeModel", (a0: u32)),
    (w_glShaderSource, "glShaderSource", (a0: u32, a1: i32, a2: *const *const i8, a3: *const c_void)),
    (w_glStencilFunc, "glStencilFunc", (a0: u32, a1: i32, a2: u32)),
    (w_glStencilFuncSeparate, "glStencilFuncSeparate", (a0: u32, a1: u32, a2: i32, a3: u32)),
    (w_glStencilMask, "glStencilMask", (a0: u32)),
    (w_glStencilMaskSeparate, "glStencilMaskSeparate", (a0: u32, a1: u32)),
    (w_glStencilOp, "glStencilOp", (a0: u32, a1: u32, a2: u32)),
    (w_glStencilOpSeparate, "glStencilOpSeparate", (a0: u32, a1: u32, a2: u32, a3: u32)),
    (w_glTexBuffer, "glTexBuffer", (a0: u32, a1: u32, a2: u32)),
    (w_glTexCoord1d, "glTexCoord1d", (a0: f64)),
    (w_glTexCoord1dv, "glTexCoord1dv", (a0: *const c_void)),
    (w_glTexCoord1f, "glTexCoord1f", (a0: f32)),
    (w_glTexCoord1fv, "glTexCoord1fv", (a0: *const c_void)),
    (w_glTexCoord1i, "glTexCoord1i", (a0: i32)),
    (w_glTexCoord1iv, "glTexCoord1iv", (a0: *const c_void)),
    (w_glTexCoord1s, "glTexCoord1s", (a0: i16)),
    (w_glTexCoord1sv, "glTexCoord1sv", (a0: *const c_void)),
    (w_glTexCoord2d, "glTexCoord2d", (a0: f64, a1: f64)),
    (w_glTexCoord2dv, "glTexCoord2dv", (a0: *const c_void)),
    (w_glTexCoord2f, "glTexCoord2f", (a0: f32, a1: f32)),
    (w_glTexCoord2fv, "glTexCoord2fv", (a0: *const c_void)),
    (w_glTexCoord2i, "glTexCoord2i", (a0: i32, a1: i32)),
    (w_glTexCoord2iv, "glTexCoord2iv", (a0: *const c_void)),
    (w_glTexCoord2s, "glTexCoord2s", (a0: i16, a1: i16)),
    (w_glTexCoord2sv, "glTexCoord2sv", (a0: *const c_void)),
    (w_glTexCoord3d, "glTexCoord3d", (a0: f64, a1: f64, a2: f64)),
    (w_glTexCoord3dv, "glTexCoord3dv", (a0: *const c_void)),
    (w_glTexCoord3f, "glTexCoord3f", (a0: f32, a1: f32, a2: f32)),
    (w_glTexCoord3fv, "glTexCoord3fv", (a0: *const c_void)),
    (w_glTexCoord3i, "glTexCoord3i", (a0: i32, a1: i32, a2: i32)),
    (w_glTexCoord3iv, "glTexCoord3iv", (a0: *const c_void)),
    (w_glTexCoord3s, "glTexCoord3s", (a0: i16, a1: i16, a2: i16)),
    (w_glTexCoord3sv, "glTexCoord3sv", (a0: *const c_void)),
    (w_glTexCoord4d, "glTexCoord4d", (a0: f64, a1: f64, a2: f64, a3: f64)),
    (w_glTexCoord4dv, "glTexCoord4dv", (a0: *const c_void)),
    (w_glTexCoord4f, "glTexCoord4f", (a0: f32, a1: f32, a2: f32, a3: f32)),
    (w_glTexCoord4fv, "glTexCoord4fv", (a0: *const c_void)),
    (w_glTexCoord4i, "glTexCoord4i", (a0: i32, a1: i32, a2: i32, a3: i32)),
    (w_glTexCoord4iv, "glTexCoord4iv", (a0: *const c_void)),
    (w_glTexCoord4s, "glTexCoord4s", (a0: i16, a1: i16, a2: i16, a3: i16)),
    (w_glTexCoord4sv, "glTexCoord4sv", (a0: *const c_void)),
    (w_glTexCoordP1ui, "glTexCoordP1ui", (a0: u32, a1: u32)),
    (w_glTexCoordP1uiv, "glTexCoordP1uiv", (a0: u32, a1: *const c_void)),
    (w_glTexCoordP2ui, "glTexCoordP2ui", (a0: u32, a1: u32)),
    (w_glTexCoordP2uiv, "glTexCoordP2uiv", (a0: u32, a1: *const c_void)),
    (w_glTexCoordP3ui, "glTexCoordP3ui", (a0: u32, a1: u32)),
    (w_glTexCoordP3uiv, "glTexCoordP3uiv", (a0: u32, a1: *const c_void)),
    (w_glTexCoordP4ui, "glTexCoordP4ui", (a0: u32, a1: u32)),
    (w_glTexCoordP4uiv, "glTexCoordP4uiv", (a0: u32, a1: *const c_void)),
    (w_glTexCoordPointer, "glTexCoordPointer", (a0: i32, a1: u32, a2: i32, a3: *const c_void)),
    (w_glTexEnvf, "glTexEnvf", (a0: u32, a1: u32, a2: f32)),
    (w_glTexEnvfv, "glTexEnvfv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glTexEnvi, "glTexEnvi", (a0: u32, a1: u32, a2: i32)),
    (w_glTexEnviv, "glTexEnviv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glTexGend, "glTexGend", (a0: u32, a1: u32, a2: f64)),
    (w_glTexGendv, "glTexGendv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glTexGenf, "glTexGenf", (a0: u32, a1: u32, a2: f32)),
    (w_glTexGenfv, "glTexGenfv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glTexGeni, "glTexGeni", (a0: u32, a1: u32, a2: i32)),
    (w_glTexGeniv, "glTexGeniv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glTexImage1D, "glTexImage1D", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32, a5: u32, a6: u32, a7: *const c_void)),
    (w_glTexImage2D, "glTexImage2D", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: u32, a7: u32, a8: *const c_void)),
    (w_glTexImage2DMultisample, "glTexImage2DMultisample", (a0: u32, a1: i32, a2: u32, a3: i32, a4: i32, a5: u8)),
    (w_glTexImage3D, "glTexImage3D", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32, a7: u32, a8: u32, a9: *const c_void)),
    (w_glTexImage3DMultisample, "glTexImage3DMultisample", (a0: u32, a1: i32, a2: u32, a3: i32, a4: i32, a5: i32, a6: u8)),
    (w_glTexParameterIiv, "glTexParameterIiv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glTexParameterIuiv, "glTexParameterIuiv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glTexParameterf, "glTexParameterf", (a0: u32, a1: u32, a2: f32)),
    (w_glTexParameterfv, "glTexParameterfv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glTexParameteri, "glTexParameteri", (a0: u32, a1: u32, a2: i32)),
    (w_glTexParameteriv, "glTexParameteriv", (a0: u32, a1: u32, a2: *const c_void)),
    (w_glTexSubImage1D, "glTexSubImage1D", (a0: u32, a1: i32, a2: i32, a3: i32, a4: u32, a5: u32, a6: *const c_void)),
    (w_glTexSubImage2D, "glTexSubImage2D", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: u32, a7: u32, a8: *const c_void)),
    (w_glTexSubImage3D, "glTexSubImage3D", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32, a5: i32, a6: i32, a7: i32, a8: u32, a9: u32, a10: *const c_void)),
    (w_glTransformFeedbackVaryings, "glTransformFeedbackVaryings", (a0: u32, a1: i32, a2: *const *const i8, a3: u32)),
    (w_glTranslated, "glTranslated", (a0: f64, a1: f64, a2: f64)),
    (w_glTranslatef, "glTranslatef", (a0: f32, a1: f32, a2: f32)),
    (w_glUniform1f, "glUniform1f", (a0: i32, a1: f32)),
    (w_glUniform1fv, "glUniform1fv", (a0: i32, a1: i32, a2: *const c_void)),
    (w_glUniform1i, "glUniform1i", (a0: i32, a1: i32)),
    (w_glUniform1iv, "glUniform1iv", (a0: i32, a1: i32, a2: *const c_void)),
    (w_glUniform1ui, "glUniform1ui", (a0: i32, a1: u32)),
    (w_glUniform1uiv, "glUniform1uiv", (a0: i32, a1: i32, a2: *const c_void)),
    (w_glUniform2f, "glUniform2f", (a0: i32, a1: f32, a2: f32)),
    (w_glUniform2fv, "glUniform2fv", (a0: i32, a1: i32, a2: *const c_void)),
    (w_glUniform2i, "glUniform2i", (a0: i32, a1: i32, a2: i32)),
    (w_glUniform2iv, "glUniform2iv", (a0: i32, a1: i32, a2: *const c_void)),
    (w_glUniform2ui, "glUniform2ui", (a0: i32, a1: u32, a2: u32)),
    (w_glUniform2uiv, "glUniform2uiv", (a0: i32, a1: i32, a2: *const c_void)),
    (w_glUniform3f, "glUniform3f", (a0: i32, a1: f32, a2: f32, a3: f32)),
    (w_glUniform3fv, "glUniform3fv", (a0: i32, a1: i32, a2: *const c_void)),
    (w_glUniform3i, "glUniform3i", (a0: i32, a1: i32, a2: i32, a3: i32)),
    (w_glUniform3iv, "glUniform3iv", (a0: i32, a1: i32, a2: *const c_void)),
    (w_glUniform3ui, "glUniform3ui", (a0: i32, a1: u32, a2: u32, a3: u32)),
    (w_glUniform3uiv, "glUniform3uiv", (a0: i32, a1: i32, a2: *const c_void)),
    (w_glUniform4f, "glUniform4f", (a0: i32, a1: f32, a2: f32, a3: f32, a4: f32)),
    (w_glUniform4fv, "glUniform4fv", (a0: i32, a1: i32, a2: *const c_void)),
    (w_glUniform4i, "glUniform4i", (a0: i32, a1: i32, a2: i32, a3: i32, a4: i32)),
    (w_glUniform4iv, "glUniform4iv", (a0: i32, a1: i32, a2: *const c_void)),
    (w_glUniform4ui, "glUniform4ui", (a0: i32, a1: u32, a2: u32, a3: u32, a4: u32)),
    (w_glUniform4uiv, "glUniform4uiv", (a0: i32, a1: i32, a2: *const c_void)),
    (w_glUniformBlockBinding, "glUniformBlockBinding", (a0: u32, a1: u32, a2: u32)),
    (w_glUniformMatrix2fv, "glUniformMatrix2fv", (a0: i32, a1: i32, a2: u8, a3: *const c_void)),
    (w_glUniformMatrix2x3fv, "glUniformMatrix2x3fv", (a0: i32, a1: i32, a2: u8, a3: *const c_void)),
    (w_glUniformMatrix2x4fv, "glUniformMatrix2x4fv", (a0: i32, a1: i32, a2: u8, a3: *const c_void)),
    (w_glUniformMatrix3fv, "glUniformMatrix3fv", (a0: i32, a1: i32, a2: u8, a3: *const c_void)),
    (w_glUniformMatrix3x2fv, "glUniformMatrix3x2fv", (a0: i32, a1: i32, a2: u8, a3: *const c_void)),
    (w_glUniformMatrix3x4fv, "glUniformMatrix3x4fv", (a0: i32, a1: i32, a2: u8, a3: *const c_void)),
    (w_glUniformMatrix4fv, "glUniformMatrix4fv", (a0: i32, a1: i32, a2: u8, a3: *const c_void)),
    (w_glUniformMatrix4x2fv, "glUniformMatrix4x2fv", (a0: i32, a1: i32, a2: u8, a3: *const c_void)),
    (w_glUniformMatrix4x3fv, "glUniformMatrix4x3fv", (a0: i32, a1: i32, a2: u8, a3: *const c_void)),
    (w_glUnmapBuffer, "glUnmapBuffer", (a0: u32) -> u8),
    (w_glUseProgram, "glUseProgram", (a0: u32)),
    (w_glValidateProgram, "glValidateProgram", (a0: u32)),
    (w_glVertex2d, "glVertex2d", (a0: f64, a1: f64)),
    (w_glVertex2dv, "glVertex2dv", (a0: *const c_void)),
    (w_glVertex2f, "glVertex2f", (a0: f32, a1: f32)),
    (w_glVertex2fv, "glVertex2fv", (a0: *const c_void)),
    (w_glVertex2i, "glVertex2i", (a0: i32, a1: i32)),
    (w_glVertex2iv, "glVertex2iv", (a0: *const c_void)),
    (w_glVertex2s, "glVertex2s", (a0: i16, a1: i16)),
    (w_glVertex2sv, "glVertex2sv", (a0: *const c_void)),
    (w_glVertex3d, "glVertex3d", (a0: f64, a1: f64, a2: f64)),
    (w_glVertex3dv, "glVertex3dv", (a0: *const c_void)),
    (w_glVertex3f, "glVertex3f", (a0: f32, a1: f32, a2: f32)),
    (w_glVertex3fv, "glVertex3fv", (a0: *const c_void)),
    (w_glVertex3i, "glVertex3i", (a0: i32, a1: i32, a2: i32)),
    (w_glVertex3iv, "glVertex3iv", (a0: *const c_void)),
    (w_glVertex3s, "glVertex3s", (a0: i16, a1: i16, a2: i16)),
    (w_glVertex3sv, "glVertex3sv", (a0: *const c_void)),
    (w_glVertex4d, "glVertex4d", (a0: f64, a1: f64, a2: f64, a3: f64)),
    (w_glVertex4dv, "glVertex4dv", (a0: *const c_void)),
    (w_glVertex4f, "glVertex4f", (a0: f32, a1: f32, a2: f32, a3: f32)),
    (w_glVertex4fv, "glVertex4fv", (a0: *const c_void)),
    (w_glVertex4i, "glVertex4i", (a0: i32, a1: i32, a2: i32, a3: i32)),
    (w_glVertex4iv, "glVertex4iv", (a0: *const c_void)),
    (w_glVertex4s, "glVertex4s", (a0: i16, a1: i16, a2: i16, a3: i16)),
    (w_glVertex4sv, "glVertex4sv", (a0: *const c_void)),
    (w_glVertexAttrib1d, "glVertexAttrib1d", (a0: u32, a1: f64)),
    (w_glVertexAttrib1dv, "glVertexAttrib1dv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib1f, "glVertexAttrib1f", (a0: u32, a1: f32)),
    (w_glVertexAttrib1fv, "glVertexAttrib1fv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib1s, "glVertexAttrib1s", (a0: u32, a1: i16)),
    (w_glVertexAttrib1sv, "glVertexAttrib1sv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib2d, "glVertexAttrib2d", (a0: u32, a1: f64, a2: f64)),
    (w_glVertexAttrib2dv, "glVertexAttrib2dv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib2f, "glVertexAttrib2f", (a0: u32, a1: f32, a2: f32)),
    (w_glVertexAttrib2fv, "glVertexAttrib2fv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib2s, "glVertexAttrib2s", (a0: u32, a1: i16, a2: i16)),
    (w_glVertexAttrib2sv, "glVertexAttrib2sv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib3d, "glVertexAttrib3d", (a0: u32, a1: f64, a2: f64, a3: f64)),
    (w_glVertexAttrib3dv, "glVertexAttrib3dv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib3f, "glVertexAttrib3f", (a0: u32, a1: f32, a2: f32, a3: f32)),
    (w_glVertexAttrib3fv, "glVertexAttrib3fv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib3s, "glVertexAttrib3s", (a0: u32, a1: i16, a2: i16, a3: i16)),
    (w_glVertexAttrib3sv, "glVertexAttrib3sv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib4Nbv, "glVertexAttrib4Nbv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib4Niv, "glVertexAttrib4Niv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib4Nsv, "glVertexAttrib4Nsv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib4Nub, "glVertexAttrib4Nub", (a0: u32, a1: u8, a2: u8, a3: u8, a4: u8)),
    (w_glVertexAttrib4Nubv, "glVertexAttrib4Nubv", (a0: u32, a1: *const u8)),
    (w_glVertexAttrib4Nuiv, "glVertexAttrib4Nuiv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib4Nusv, "glVertexAttrib4Nusv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib4bv, "glVertexAttrib4bv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib4d, "glVertexAttrib4d", (a0: u32, a1: f64, a2: f64, a3: f64, a4: f64)),
    (w_glVertexAttrib4dv, "glVertexAttrib4dv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib4f, "glVertexAttrib4f", (a0: u32, a1: f32, a2: f32, a3: f32, a4: f32)),
    (w_glVertexAttrib4fv, "glVertexAttrib4fv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib4iv, "glVertexAttrib4iv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib4s, "glVertexAttrib4s", (a0: u32, a1: i16, a2: i16, a3: i16, a4: i16)),
    (w_glVertexAttrib4sv, "glVertexAttrib4sv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib4ubv, "glVertexAttrib4ubv", (a0: u32, a1: *const u8)),
    (w_glVertexAttrib4uiv, "glVertexAttrib4uiv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttrib4usv, "glVertexAttrib4usv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttribDivisor, "glVertexAttribDivisor", (a0: u32, a1: u32)),
    (w_glVertexAttribI1i, "glVertexAttribI1i", (a0: u32, a1: i32)),
    (w_glVertexAttribI1iv, "glVertexAttribI1iv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttribI1ui, "glVertexAttribI1ui", (a0: u32, a1: u32)),
    (w_glVertexAttribI1uiv, "glVertexAttribI1uiv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttribI2i, "glVertexAttribI2i", (a0: u32, a1: i32, a2: i32)),
    (w_glVertexAttribI2iv, "glVertexAttribI2iv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttribI2ui, "glVertexAttribI2ui", (a0: u32, a1: u32, a2: u32)),
    (w_glVertexAttribI2uiv, "glVertexAttribI2uiv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttribI3i, "glVertexAttribI3i", (a0: u32, a1: i32, a2: i32, a3: i32)),
    (w_glVertexAttribI3iv, "glVertexAttribI3iv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttribI3ui, "glVertexAttribI3ui", (a0: u32, a1: u32, a2: u32, a3: u32)),
    (w_glVertexAttribI3uiv, "glVertexAttribI3uiv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttribI4bv, "glVertexAttribI4bv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttribI4i, "glVertexAttribI4i", (a0: u32, a1: i32, a2: i32, a3: i32, a4: i32)),
    (w_glVertexAttribI4iv, "glVertexAttribI4iv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttribI4sv, "glVertexAttribI4sv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttribI4ubv, "glVertexAttribI4ubv", (a0: u32, a1: *const u8)),
    (w_glVertexAttribI4ui, "glVertexAttribI4ui", (a0: u32, a1: u32, a2: u32, a3: u32, a4: u32)),
    (w_glVertexAttribI4uiv, "glVertexAttribI4uiv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttribI4usv, "glVertexAttribI4usv", (a0: u32, a1: *const c_void)),
    (w_glVertexAttribIPointer, "glVertexAttribIPointer", (a0: u32, a1: i32, a2: u32, a3: i32, a4: *const c_void)),
    (w_glVertexAttribP1ui, "glVertexAttribP1ui", (a0: u32, a1: u32, a2: u8, a3: u32)),
    (w_glVertexAttribP1uiv, "glVertexAttribP1uiv", (a0: u32, a1: u32, a2: u8, a3: *const c_void)),
    (w_glVertexAttribP2ui, "glVertexAttribP2ui", (a0: u32, a1: u32, a2: u8, a3: u32)),
    (w_glVertexAttribP2uiv, "glVertexAttribP2uiv", (a0: u32, a1: u32, a2: u8, a3: *const c_void)),
    (w_glVertexAttribP3ui, "glVertexAttribP3ui", (a0: u32, a1: u32, a2: u8, a3: u32)),
    (w_glVertexAttribP3uiv, "glVertexAttribP3uiv", (a0: u32, a1: u32, a2: u8, a3: *const c_void)),
    (w_glVertexAttribP4ui, "glVertexAttribP4ui", (a0: u32, a1: u32, a2: u8, a3: u32)),
    (w_glVertexAttribP4uiv, "glVertexAttribP4uiv", (a0: u32, a1: u32, a2: u8, a3: *const c_void)),
    (w_glVertexAttribPointer, "glVertexAttribPointer", (a0: u32, a1: i32, a2: u32, a3: u8, a4: i32, a5: *const c_void)),
    (w_glVertexP2ui, "glVertexP2ui", (a0: u32, a1: u32)),
    (w_glVertexP2uiv, "glVertexP2uiv", (a0: u32, a1: *const c_void)),
    (w_glVertexP3ui, "glVertexP3ui", (a0: u32, a1: u32)),
    (w_glVertexP3uiv, "glVertexP3uiv", (a0: u32, a1: *const c_void)),
    (w_glVertexP4ui, "glVertexP4ui", (a0: u32, a1: u32)),
    (w_glVertexP4uiv, "glVertexP4uiv", (a0: u32, a1: *const c_void)),
    (w_glVertexPointer, "glVertexPointer", (a0: i32, a1: u32, a2: i32, a3: *const c_void)),
    (w_glViewport, "glViewport", (a0: i32, a1: i32, a2: i32, a3: i32)),
    (w_glWaitSync, "glWaitSync", (a0: *mut c_void, a1: u32, a2: u64)),
    (w_glWindowPos2d, "glWindowPos2d", (a0: f64, a1: f64)),
    (w_glWindowPos2dv, "glWindowPos2dv", (a0: *const c_void)),
    (w_glWindowPos2f, "glWindowPos2f", (a0: f32, a1: f32)),
    (w_glWindowPos2fv, "glWindowPos2fv", (a0: *const c_void)),
    (w_glWindowPos2i, "glWindowPos2i", (a0: i32, a1: i32)),
    (w_glWindowPos2iv, "glWindowPos2iv", (a0: *const c_void)),
    (w_glWindowPos2s, "glWindowPos2s", (a0: i16, a1: i16)),
    (w_glWindowPos2sv, "glWindowPos2sv", (a0: *const c_void)),
    (w_glWindowPos3d, "glWindowPos3d", (a0: f64, a1: f64, a2: f64)),
    (w_glWindowPos3dv, "glWindowPos3dv", (a0: *const c_void)),
    (w_glWindowPos3f, "glWindowPos3f", (a0: f32, a1: f32, a2: f32)),
    (w_glWindowPos3fv, "glWindowPos3fv", (a0: *const c_void)),
    (w_glWindowPos3i, "glWindowPos3i", (a0: i32, a1: i32, a2: i32)),
    (w_glWindowPos3iv, "glWindowPos3iv", (a0: *const c_void)),
    (w_glWindowPos3s, "glWindowPos3s", (a0: i16, a1: i16, a2: i16)),
    (w_glWindowPos3sv, "glWindowPos3sv", (a0: *const c_void)),
}

fn wgl_entries() -> Vec<(&'static str, usize)> {
    vec![
        ("wglCreateContext", wgl_create_context as *const () as usize),
        ("wglCreateContextAttribsARB", wgl_create_context_attribs_arb as *const () as usize),
        ("wglMakeCurrent", wgl_make_current as *const () as usize),
        ("wglMakeContextCurrentARB", wgl_make_context_current_arb as *const () as usize),
        ("wglDeleteContext", wgl_delete_context as *const () as usize),
        ("wglShareLists", wgl_share_lists as *const () as usize),
        ("wglGetCurrentContext", wgl_get_current_context as *const () as usize),
        ("wglGetCurrentDC", wgl_get_current_dc as *const () as usize),
        ("wglGetCurrentReadDCARB", wgl_get_current_read_dc_arb as *const () as usize),
        ("wglGetProcAddress", wgl_get_proc_address as *const () as usize),
        ("wglSwapIntervalEXT", wgl_swap_interval_ext as *const () as usize),
        ("wglGetSwapIntervalEXT", wgl_get_swap_interval_ext as *const () as usize),
        ("wglGetExtensionsStringARB", wgl_get_extensions_string_arb as *const () as usize),
        ("wglGetExtensionsStringEXT", wgl_get_extensions_string_ext as *const () as usize),
        ("wglGetPixelFormatAttribivARB", wgl_get_pixel_format_attribiv_arb as *const () as usize),
        ("wglGetPixelFormatAttribfvARB", wgl_get_pixel_format_attribfv_arb as *const () as usize),
        ("wglChoosePixelFormatARB", wgl_choose_pixel_format_arb as *const () as usize),
        ("glDebugMessageCallback", w_gl_debug_message_callback as *const () as usize),
        ("glDebugMessageCallbackARB", w_gl_debug_message_callback as *const () as usize),
    ]
}

fn proc_map() -> &'static HashMap<&'static str, usize> {
    static MAP: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut m = HashMap::with_capacity(820);
        for (k, v) in gl_proc_entries() {
            m.insert(k, v);
        }
        for (k, v) in wgl_entries() {
            m.insert(k, v);
        }
        // Common ARB / EXT aliases
        m.insert("glActiveTextureARB", w_glActiveTexture as *const () as usize);
        m.insert("glGenBuffersARB", w_glGenBuffers as *const () as usize);
        m.insert("glBindBufferARB", w_glBindBuffer as *const () as usize);
        m.insert("glBufferDataARB", w_glBufferData as *const () as usize);
        m.insert("glBufferSubDataARB", w_glBufferSubData as *const () as usize);
        m.insert("glDeleteBuffersARB", w_glDeleteBuffers as *const () as usize);
        m.insert("glBindVertexArrayARB", w_glBindVertexArray as *const () as usize);
        m.insert("glGenVertexArraysARB", w_glGenVertexArrays as *const () as usize);
        m.insert("glDeleteVertexArraysARB", w_glDeleteVertexArrays as *const () as usize);
        m.insert("glGenFramebuffersEXT", w_glGenFramebuffers as *const () as usize);
        m.insert("glBindFramebufferEXT", w_glBindFramebuffer as *const () as usize);
        m.insert("glFramebufferTexture2DEXT", w_glFramebufferTexture2D as *const () as usize);
        m.insert("glCheckFramebufferStatusEXT", w_glCheckFramebufferStatus as *const () as usize);
        m.insert("glDeleteFramebuffersEXT", w_glDeleteFramebuffers as *const () as usize);
        m.insert("glGenRenderbuffersEXT", w_glGenRenderbuffers as *const () as usize);
        m.insert("glBindRenderbufferEXT", w_glBindRenderbuffer as *const () as usize);
        m.insert("glRenderbufferStorageEXT", w_glRenderbufferStorage as *const () as usize);
        m.insert("glFramebufferRenderbufferEXT", w_glFramebufferRenderbuffer as *const () as usize);
        m.insert("glDeleteRenderbuffersEXT", w_glDeleteRenderbuffers as *const () as usize);
        m.insert("glBlitFramebufferEXT", w_glBlitFramebuffer as *const () as usize);
        m.insert("glGenerateMipmapEXT", w_glGenerateMipmap as *const () as usize);
        m
    })
}

#[allow(non_snake_case)]
pub extern "win64" fn wgl_get_proc_address(name_ptr: *const u8) -> usize {
    let Some(name) = (unsafe { k32::cstr_to_string(name_ptr) }) else {
        return 0;
    };
    proc_map().get(name.as_str()).copied().unwrap_or(0)
}

pub fn exports() -> Vec<Export> {
    let mut out = Vec::with_capacity(800);
    for (n, a) in wgl_entries() {
        out.push(Export::named("opengl32.dll", n, a));
    }
    for (n, a) in gl_proc_entries() {
        out.push(Export::named("opengl32.dll", n, a));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wgl_get_proc_address_resolves_core_and_wgl_extensions() {
        assert_ne!(wgl_get_proc_address(c"glCreateShader".as_ptr().cast()), 0);
        assert_ne!(wgl_get_proc_address(c"glGenBuffersARB".as_ptr().cast()), 0);
        assert_ne!(wgl_get_proc_address(c"glActiveTextureARB".as_ptr().cast()), 0);
        assert_ne!(wgl_get_proc_address(c"glDebugMessageCallback".as_ptr().cast()), 0);
        assert_ne!(wgl_get_proc_address(c"wglCreateContextAttribsARB".as_ptr().cast()), 0);
        assert_ne!(wgl_get_proc_address(c"wglSwapIntervalEXT".as_ptr().cast()), 0);
        assert_ne!(wgl_get_proc_address(c"wglGetSwapIntervalEXT".as_ptr().cast()), 0);
        assert_ne!(wgl_get_proc_address(c"wglGetPixelFormatAttribfvARB".as_ptr().cast()), 0);
        assert_ne!(wgl_get_proc_address(c"wglMakeContextCurrentARB".as_ptr().cast()), 0);
        assert_ne!(wgl_get_proc_address(c"wglGetCurrentReadDCARB".as_ptr().cast()), 0);
        assert_eq!(wgl_get_proc_address(c"glDoesNotExist123".as_ptr().cast()), 0);
    }
}
