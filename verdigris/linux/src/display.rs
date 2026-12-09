//! Linux display backend (X11 via `dlopen("libX11.so.6")` or headless) and
//! pure-Rust PNG/PPM framebuffer screenshot capture (`--screenshot`).

use std::collections::{HashMap, VecDeque};
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::sys::SharedLib;

#[derive(Clone, Debug)]
pub enum DisplayEvent {
    Key { vk: u32, pressed: bool, ch: Option<u32>, repeat: bool },
    Button { button: u8, pressed: bool, x: i32, y: i32 },
    Motion { x: i32, y: i32 },
    Scroll { delta: i32, x: i32, y: i32 },
    Resize { width: i32, height: i32 },
    Focus(bool),
    Close,
    Expose,
}

type FrameSlot = (u32, u32, Vec<u32>);

static FORCE_HEADLESS: AtomicBool = AtomicBool::new(false);
static HAS_SCREENSHOT: AtomicBool = AtomicBool::new(false);
static SCREENSHOT_PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
static LATEST_FRAME: OnceLock<Mutex<Option<FrameSlot>>> = OnceLock::new();

static METRICS_ENABLED: AtomicBool = AtomicBool::new(false);
static FRAME_LIMIT: AtomicU64 = AtomicU64::new(0);
static FRAME_COUNT: AtomicU64 = AtomicU64::new(0);
static LAUNCH_START_NS: AtomicU64 = AtomicU64::new(0);
static FIRST_FRAME_NS: AtomicU64 = AtomicU64::new(0);

fn monotonic_ns() -> u64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64
}

pub fn init_clock() {
    let _ = monotonic_ns();
}

pub fn configure_metrics(metrics: bool, frame_limit: Option<u64>) {
    METRICS_ENABLED.store(metrics, Ordering::Relaxed);
    FRAME_LIMIT.store(frame_limit.unwrap_or(0), Ordering::Relaxed);
    LAUNCH_START_NS.store(monotonic_ns(), Ordering::Relaxed);
}

pub fn has_screenshot() -> bool {
    HAS_SCREENSHOT.load(Ordering::Relaxed)
}

pub fn should_capture_screenshot_now() -> bool {
    if !has_screenshot() {
        return false;
    }
    let limit = FRAME_LIMIT.load(Ordering::Relaxed);
    limit == 0 || FRAME_COUNT.load(Ordering::Relaxed) + 1 >= limit
}

pub fn record_rgba_frame(w: u32, h: u32, rgba_top_down: &[u8]) {
    if !has_screenshot() || w == 0 || h == 0 {
        return;
    }
    let need = (w as usize) * (h as usize);
    if rgba_top_down.len() < need * 4 {
        return;
    }
    let mut xrgb = Vec::with_capacity(need);
    for px in rgba_top_down[..need * 4].as_chunks::<4>().0 {
        xrgb.push((u32::from(px[0]) << 16) | (u32::from(px[1]) << 8) | u32::from(px[2]));
    }
    record_frame(w, h, &xrgb);
}

pub fn print_metrics_summary() {
    if !METRICS_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let now = monotonic_ns();
    let start = LAUNCH_START_NS.load(Ordering::Relaxed);
    let first = FIRST_FRAME_NS.load(Ordering::Relaxed);
    let frames = FRAME_COUNT.load(Ordering::Relaxed);
    let total_ms = now.saturating_sub(start) as f64 / 1_000_000.0;
    let ttff_ms = if first > 0 {
        first.saturating_sub(start) as f64 / 1_000_000.0
    } else {
        total_ms
    };
    let draw_s = if first > 0 && now > first && frames > 1 {
        (now - first) as f64 / 1_000_000_000.0
    } else {
        total_ms / 1000.0
    };
    let fps = if draw_s > 0.0 && frames > 1 {
        (frames - 1) as f64 / draw_s
    } else {
        0.0
    };
    eprintln!(
        "[verdigris-metrics] frames={frames} ttff_ms={ttff_ms:.2} total_ms={total_ms:.2} fps={fps:.2}"
    );
}

pub fn notify_frame_presented() {
    let n = FRAME_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    if n == 1 {
        FIRST_FRAME_NS.store(monotonic_ns(), Ordering::Relaxed);
    }
    let limit = FRAME_LIMIT.load(Ordering::Relaxed);
    if limit != 0 && n >= limit {
        flush_screenshot();
        print_metrics_summary();
        std::process::exit(0);
    }
}

pub fn configure(headless: bool, screenshot: Option<PathBuf>) {
    FORCE_HEADLESS.store(headless, Ordering::Relaxed);
    HAS_SCREENSHOT.store(screenshot.is_some(), Ordering::Relaxed);
    let _ = SCREENSHOT_PATH.set(screenshot);
}

pub fn is_headless() -> bool {
    FORCE_HEADLESS.load(Ordering::Relaxed)
}

pub fn flush_screenshot() {
    let Some(Some(path)) = SCREENSHOT_PATH.get() else {
        return;
    };
    let frame = LATEST_FRAME
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap()
        .clone();
    if let Some((w, h, pixels)) = frame {
        if w > 0 && h > 0 {
            let _ = save_framebuffer(path, w, h, &pixels);
        }
    }
}

fn record_frame(w: u32, h: u32, pixels: &[u32]) {
    let Some(Some(path)) = SCREENSHOT_PATH.get() else {
        return;
    };
    {
        let mut slot = LATEST_FRAME.get_or_init(|| Mutex::new(None)).lock().unwrap();
        *slot = Some((w, h, pixels.to_vec()));
    }
    if w > 0 && h > 0 {
        let _ = save_framebuffer(path, w, h, pixels);
    }
}

// ---------------------------------------------------------------- X11 FFI

type XDisplay = *mut c_void;
type XWindow = c_ulong;
type XAtom = c_ulong;
type XGc = *mut c_void;

// Verified X11 masks and event types on x86-64 Linux.
const EXPOSURE_MASK: i64 = 0x8000;
const KEY_PRESS_MASK: i64 = 0x1;
const KEY_RELEASE_MASK: i64 = 0x2;
const BUTTON_PRESS_MASK: i64 = 0x4;
const BUTTON_RELEASE_MASK: i64 = 0x8;
const POINTER_MOTION_MASK: i64 = 0x40;
const STRUCTURE_NOTIFY_MASK: i64 = 0x2_0000;
const FOCUS_CHANGE_MASK: i64 = 0x20_0000;

const EV_KEY_PRESS: i32 = 2;
const EV_KEY_RELEASE: i32 = 3;
const EV_BUTTON_PRESS: i32 = 4;
const EV_BUTTON_RELEASE: i32 = 5;
const EV_MOTION_NOTIFY: i32 = 6;
const EV_FOCUS_IN: i32 = 9;
const EV_FOCUS_OUT: i32 = 10;
const EV_EXPOSE: i32 = 12;
const EV_CONFIGURE_NOTIFY: i32 = 22;
const EV_CLIENT_MESSAGE: i32 = 33;

#[repr(C)]
struct XSizeHints {
    flags: i64,
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    min_width: c_int,
    min_height: c_int,
    max_width: c_int,
    max_height: c_int,
    width_inc: c_int,
    height_inc: c_int,
    min_aspect_x: c_int,
    min_aspect_y: c_int,
    max_aspect_x: c_int,
    max_aspect_y: c_int,
    base_width: c_int,
    base_height: c_int,
    win_gravity: c_int,
}

struct X11Api {
    _lib: SharedLib,
    dpy: XDisplay,
    screen: c_int,
    wm_delete: XAtom,
    x_default_root: unsafe extern "C" fn(XDisplay, c_int) -> XWindow,
    x_default_depth: unsafe extern "C" fn(XDisplay, c_int) -> c_int,
    x_default_visual: unsafe extern "C" fn(XDisplay, c_int) -> *mut c_void,
    x_create_simple_window:
        unsafe extern "C" fn(XDisplay, XWindow, c_int, c_int, c_uint, c_uint, c_uint, c_ulong, c_ulong) -> XWindow,
    x_destroy_window: unsafe extern "C" fn(XDisplay, XWindow) -> c_int,
    x_map_window: unsafe extern "C" fn(XDisplay, XWindow) -> c_int,
    x_unmap_window: unsafe extern "C" fn(XDisplay, XWindow) -> c_int,
    x_store_name: unsafe extern "C" fn(XDisplay, XWindow, *const c_char) -> c_int,
    x_select_input: unsafe extern "C" fn(XDisplay, XWindow, i64) -> c_int,
    x_set_wm_protocols: unsafe extern "C" fn(XDisplay, XWindow, *mut XAtom, c_int) -> c_int,
    x_set_wm_normal_hints: unsafe extern "C" fn(XDisplay, XWindow, *const XSizeHints),
    x_create_gc: unsafe extern "C" fn(XDisplay, XWindow, c_ulong, *const c_void) -> XGc,
    x_free_gc: unsafe extern "C" fn(XDisplay, XGc) -> c_int,
    x_create_image: unsafe extern "C" fn(
        XDisplay,
        *mut c_void,
        c_uint,
        c_int,
        c_int,
        *mut c_char,
        c_uint,
        c_uint,
        c_int,
        c_int,
    ) -> *mut u8,
    x_destroy_image: unsafe extern "C" fn(*mut u8) -> c_int,
    x_put_image:
        unsafe extern "C" fn(XDisplay, XWindow, XGc, *mut u8, c_int, c_int, c_int, c_int, c_uint, c_uint) -> c_int,
    x_pending: unsafe extern "C" fn(XDisplay) -> c_int,
    x_next_event: unsafe extern "C" fn(XDisplay, *mut u8) -> c_int,
    x_lookup_keysym: unsafe extern "C" fn(*mut u8, c_int) -> c_ulong,
    x_resize_window: unsafe extern "C" fn(XDisplay, XWindow, c_uint, c_uint) -> c_int,
    x_move_window: unsafe extern "C" fn(XDisplay, XWindow, c_int, c_int) -> c_int,
    x_flush: unsafe extern "C" fn(XDisplay) -> c_int,
    x_display_width: unsafe extern "C" fn(XDisplay, c_int) -> c_int,
    x_display_height: unsafe extern "C" fn(XDisplay, c_int) -> c_int,
    x_get_window_attributes: unsafe extern "C" fn(XDisplay, XWindow, *mut u8) -> c_int,
}

// SAFETY: `XInitThreads()` is called before `XOpenDisplay`, and all access is synchronized by `DISPLAY`.
unsafe impl Send for X11Api {}
// SAFETY: same as above.
unsafe impl Sync for X11Api {}

impl X11Api {
    fn try_open() -> Option<Self> {
        if is_headless() {
            return None;
        }
        if std::env::var_os("DISPLAY").is_none_or(|v| v.is_empty()) {
            return None;
        }
        let lib = SharedLib::open_any(&["libX11.so.6", "libX11.so"]).ok()?;
        // SAFETY: standard Xlib signatures.
        unsafe {
            let x_init_threads: unsafe extern "C" fn() -> c_int = lib.sym("XInitThreads")?;
            x_init_threads();
            let x_open_display: unsafe extern "C" fn(*const c_char) -> XDisplay = lib.sym("XOpenDisplay")?;
            let dpy = x_open_display(std::ptr::null());
            if dpy.is_null() {
                return None;
            }
            let x_default_screen: unsafe extern "C" fn(XDisplay) -> c_int = lib.sym("XDefaultScreen")?;
            let screen = x_default_screen(dpy);
            let x_intern_atom: unsafe extern "C" fn(XDisplay, *const c_char, c_int) -> XAtom =
                lib.sym("XInternAtom")?;
            let atom_name = CString::new("WM_DELETE_WINDOW").unwrap();
            let wm_delete = x_intern_atom(dpy, atom_name.as_ptr(), 0);
            Some(Self {
                x_default_root: lib.sym("XRootWindow")?,
                x_default_depth: lib.sym("XDefaultDepth")?,
                x_default_visual: lib.sym("XDefaultVisual")?,
                x_create_simple_window: lib.sym("XCreateSimpleWindow")?,
                x_destroy_window: lib.sym("XDestroyWindow")?,
                x_map_window: lib.sym("XMapWindow")?,
                x_unmap_window: lib.sym("XUnmapWindow")?,
                x_store_name: lib.sym("XStoreName")?,
                x_select_input: lib.sym("XSelectInput")?,
                x_set_wm_protocols: lib.sym("XSetWMProtocols")?,
                x_set_wm_normal_hints: lib.sym("XSetWMNormalHints")?,
                x_create_gc: lib.sym("XCreateGC")?,
                x_free_gc: lib.sym("XFreeGC")?,
                x_create_image: lib.sym("XCreateImage")?,
                x_destroy_image: lib.sym("XDestroyImage")?,
                x_put_image: lib.sym("XPutImage")?,
                x_pending: lib.sym("XPending")?,
                x_next_event: lib.sym("XNextEvent")?,
                x_lookup_keysym: lib.sym("XLookupKeysym")?,
                x_resize_window: lib.sym("XResizeWindow")?,
                x_move_window: lib.sym("XMoveWindow")?,
                x_flush: lib.sym("XFlush")?,
                x_display_width: lib.sym("XDisplayWidth")?,
                x_display_height: lib.sym("XDisplayHeight")?,
                x_get_window_attributes: lib.sym("XGetWindowAttributes")?,
                _lib: lib,
                dpy,
                screen,
                wm_delete,
            })
        }
    }
}

struct XWin {
    xwin: XWindow,
    gc: XGc,
    width: i32,
    height: i32,
}

struct HeadlessWin {
    width: i32,
    height: i32,
    _title: String,
    pixels: Vec<u32>,
}

struct DisplayState {
    x11: Option<X11Api>,
    next_id: u64,
    x_wins: HashMap<u64, XWin>,
    x_to_id: HashMap<XWindow, u64>,
    headless_wins: HashMap<u64, HeadlessWin>,
    pending_events: VecDeque<(u64, DisplayEvent)>,
}

// SAFETY: Access to X11 Display*/GC pointers is serialized behind DISPLAY Mutex and XInitThreads().
unsafe impl Send for DisplayState {}

static DISPLAY: OnceLock<Mutex<DisplayState>> = OnceLock::new();

fn display() -> &'static Mutex<DisplayState> {
    DISPLAY.get_or_init(|| {
        Mutex::new(DisplayState {
            x11: X11Api::try_open(),
            next_id: 1,
            x_wins: HashMap::new(),
            x_to_id: HashMap::new(),
            headless_wins: HashMap::new(),
            pending_events: VecDeque::new(),
        })
    })
}

pub fn screen_size() -> (i32, i32) {
    let d = display().lock().unwrap();
    if let Some(x11) = &d.x11 {
        // SAFETY: valid Display and screen.
        let (w, h) = unsafe {
            (
                (x11.x_display_width)(x11.dpy, x11.screen),
                (x11.x_display_height)(x11.dpy, x11.screen),
            )
        };
        if w > 0 && h > 0 {
            return (w, h);
        }
    }
    (1920, 1080)
}

pub fn create_window_with_visibility(
    title: &str,
    width: i32,
    height: i32,
    resizable: bool,
    visible: bool,
) -> u64 {
    let w = width.max(1);
    let h = height.max(1);
    let mut d = display().lock().unwrap();
    let id = d.next_id;
    d.next_id += 1;

    if let Some(x11) = &d.x11 {
        // SAFETY: valid X11 Display and screen.
        unsafe {
            let root = (x11.x_default_root)(x11.dpy, x11.screen);
            let xwin = (x11.x_create_simple_window)(x11.dpy, root, 0, 0, w as c_uint, h as c_uint, 0, 0, 0);
            let mut wm_del = x11.wm_delete;
            (x11.x_set_wm_protocols)(x11.dpy, xwin, &mut wm_del, 1);
            let mask = EXPOSURE_MASK
                | KEY_PRESS_MASK
                | KEY_RELEASE_MASK
                | BUTTON_PRESS_MASK
                | BUTTON_RELEASE_MASK
                | POINTER_MOTION_MASK
                | STRUCTURE_NOTIFY_MASK
                | FOCUS_CHANGE_MASK;
            (x11.x_select_input)(x11.dpy, xwin, mask);
            if !resizable {
                let hints = XSizeHints {
                    flags: (1 << 4) | (1 << 5), // PMinSize | PMaxSize
                    x: 0,
                    y: 0,
                    width: w,
                    height: h,
                    min_width: w,
                    min_height: h,
                    max_width: w,
                    max_height: h,
                    width_inc: 0,
                    height_inc: 0,
                    min_aspect_x: 0,
                    min_aspect_y: 0,
                    max_aspect_x: 0,
                    max_aspect_y: 0,
                    base_width: w,
                    base_height: h,
                    win_gravity: 0,
                };
                (x11.x_set_wm_normal_hints)(x11.dpy, xwin, &hints);
            }
            if let Ok(cname) = CString::new(title) {
                (x11.x_store_name)(x11.dpy, xwin, cname.as_ptr());
            }
            let gc = (x11.x_create_gc)(x11.dpy, xwin, 0, std::ptr::null());
            if visible {
                (x11.x_map_window)(x11.dpy, xwin);
            }
            (x11.x_flush)(x11.dpy);
            d.x_wins.insert(
                id,
                XWin {
                    xwin,
                    gc,
                    width: w,
                    height: h,
                },
            );
            d.x_to_id.insert(xwin, id);
        }
    } else {
        d.headless_wins.insert(
            id,
            HeadlessWin {
                width: w,
                height: h,
                _title: title.to_string(),
                pixels: vec![0; (w * h) as usize],
            },
        );
    }
    id
}

pub fn set_title(id: u64, title: &str) {
    let mut d = display().lock().unwrap();
    if let (Some(x11), Some(xw)) = (&d.x11, d.x_wins.get(&id)) {
        if let Ok(cname) = CString::new(title) {
            // SAFETY: valid Display and Window.
            unsafe {
                (x11.x_store_name)(x11.dpy, xw.xwin, cname.as_ptr());
                (x11.x_flush)(x11.dpy);
            }
        }
    } else if let Some(hw) = d.headless_wins.get_mut(&id) {
        hw._title = title.to_string();
    }
}

pub fn show_window(id: u64, visible: bool) {
    let d = display().lock().unwrap();
    if let (Some(x11), Some(xw)) = (&d.x11, d.x_wins.get(&id)) {
        // SAFETY: valid Display and Window.
        unsafe {
            if visible {
                (x11.x_map_window)(x11.dpy, xw.xwin);
            } else {
                (x11.x_unmap_window)(x11.dpy, xw.xwin);
            }
            (x11.x_flush)(x11.dpy);
        }
    }
}

pub fn move_resize_window(id: u64, x: Option<i32>, y: Option<i32>, width: i32, height: i32) {
    let w = width.max(1);
    let h = height.max(1);
    let mut d = display().lock().unwrap();
    if d.x11.is_some() {
        let win_info = d.x_wins.get_mut(&id).map(|xw| {
            xw.width = w;
            xw.height = h;
            xw.xwin
        });
        if let (Some(x11), Some(xwin)) = (&d.x11, win_info) {
            // SAFETY: valid Display and Window.
            unsafe {
                if let (Some(px), Some(py)) = (x, y) {
                    (x11.x_move_window)(x11.dpy, xwin, px, py);
                }
                (x11.x_resize_window)(x11.dpy, xwin, w as c_uint, h as c_uint);
                (x11.x_flush)(x11.dpy);
            }
        }
    } else if let Some(hw) = d.headless_wins.get_mut(&id) {
        hw.width = w;
        hw.height = h;
        hw.pixels.resize((w * h) as usize, 0);
    }
}

pub fn destroy_window(id: u64) {
    let mut d = display().lock().unwrap();
    if let Some(xw) = d.x_wins.remove(&id) {
        d.x_to_id.remove(&xw.xwin);
        if let Some(x11) = &d.x11 {
            // SAFETY: valid Display, GC, and Window.
            unsafe {
                (x11.x_free_gc)(x11.dpy, xw.gc);
                (x11.x_destroy_window)(x11.dpy, xw.xwin);
                (x11.x_flush)(x11.dpy);
            }
        }
    }
    d.headless_wins.remove(&id);
}

pub fn native_x11_window(id: u64) -> Option<(*mut c_void, u64)> {
    let d = display().lock().unwrap();
    let x11 = d.x11.as_ref()?;
    let xw = d.x_wins.get(&id)?;
    Some((x11.dpy, xw.xwin))
}

/// Return `(Display*, default VisualID)` for X11 Vulkan presentation checks.
pub fn default_x11_visual() -> Option<(*mut c_void, u64)> {
    let d = display().lock().unwrap();
    let x11 = d.x11.as_ref()?;
    // SAFETY: `Visual.visualid` sits at byte offset 8 on x86-64 Linux Xlib.
    let vis = unsafe { (x11.x_default_visual)(x11.dpy, x11.screen) as *const u8 };
    if vis.is_null() {
        return None;
    }
    let visual_id = unsafe { (vis.add(8) as *const u64).read_unaligned() };
    Some((x11.dpy, visual_id))
}

/// Return `(Display*, Window, screen, VisualID, width, height)` for GLX setup.
pub fn native_x11_window_info(id: u64) -> Option<(*mut c_void, u64, c_int, u64, i32, i32)> {
    let d = display().lock().unwrap();
    let x11 = d.x11.as_ref()?;
    let xw = d.x_wins.get(&id)?;
    let mut attrs = [0u8; 136];
    let mut visual_id = 0u64;
    // SAFETY: `XWindowAttributes` is 136 bytes on x86-64; `visual` ptr is at offset 24, `Visual.visualid` at offset 8.
    unsafe {
        if (x11.x_get_window_attributes)(x11.dpy, xw.xwin, attrs.as_mut_ptr()) != 0 {
            let vis_ptr = (attrs.as_ptr().add(24) as *const *const u8).read_unaligned();
            if !vis_ptr.is_null() {
                visual_id = (vis_ptr.add(8) as *const u64).read_unaligned();
            }
        }
    }
    Some((x11.dpy, xw.xwin, x11.screen, visual_id, xw.width, xw.height))
}

pub fn present(id: u64, width: i32, height: i32, pixels: &[u32]) {
    if width <= 0 || height <= 0 || pixels.len() < (width as usize) * (height as usize) {
        return;
    }
    record_frame(width as u32, height as u32, &pixels[..(width as usize) * (height as usize)]);
    let mut d = display().lock().unwrap();
    if d.x11.is_some() {
        let info = d.x_wins.get(&id).map(|xw| (xw.xwin, xw.gc));
        if let (Some(x11), Some((xwin, gc))) = (&d.x11, info) {
            // SAFETY: XCreateImage wraps `pixels`; `data` pointer at offset 16 is cleared
            // before calling `XDestroyImage` so X11 does not free Rust memory.
            unsafe {
                let visual = (x11.x_default_visual)(x11.dpy, x11.screen);
                let depth = (x11.x_default_depth)(x11.dpy, x11.screen);
                let img = (x11.x_create_image)(
                    x11.dpy,
                    visual,
                    depth as c_uint,
                    2, // ZPixmap
                    0,
                    pixels.as_ptr() as *mut c_char,
                    width as c_uint,
                    height as c_uint,
                    32,
                    width * 4,
                );
                if !img.is_null() {
                    (x11.x_put_image)(
                        x11.dpy,
                        xwin,
                        gc,
                        img,
                        0,
                        0,
                        0,
                        0,
                        width as c_uint,
                        height as c_uint,
                    );
                    (img.add(16) as *mut usize).write_unaligned(0);
                    (x11.x_destroy_image)(img);
                }
                (x11.x_flush)(x11.dpy);
            }
        }
    } else if let Some(hw) = d.headless_wins.get_mut(&id) {
        hw.width = width;
        hw.height = height;
        let len = (width as usize) * (height as usize);
        hw.pixels.resize(len, 0);
        hw.pixels.copy_from_slice(&pixels[..len]);
    }
    drop(d);
    notify_frame_presented();
}

fn keysym_to_vk(sym: u64) -> (u32, Option<u32>) {
    match sym {
        0xff08 => (0x08, Some(8)),   // VK_BACK
        0xff09 => (0x09, Some(9)),   // VK_TAB
        0xff0d => (0x0d, Some(13)),  // VK_RETURN
        0xff1b => (0x1b, Some(27)),  // VK_ESCAPE
        0x0020 => (0x20, Some(32)),  // VK_SPACE
        0xff50 => (0x24, None),      // VK_HOME
        0xff51 => (0x25, None),      // VK_LEFT
        0xff52 => (0x26, None),      // VK_UP
        0xff53 => (0x27, None),      // VK_RIGHT
        0xff54 => (0x28, None),      // VK_DOWN
        0xff55 => (0x21, None),      // VK_PRIOR
        0xff56 => (0x22, None),      // VK_NEXT
        0xff57 => (0x23, None),      // VK_END
        0xff63 => (0x2d, None),      // VK_INSERT
        0xffff => (0x2e, None),      // VK_DELETE
        0xffe1 | 0xffe2 => (0x10, None), // VK_SHIFT
        0xffe3 | 0xffe4 => (0x11, None), // VK_CONTROL
        0xffe9 | 0xffea => (0x12, None), // VK_MENU
        0xffbe..=0xffc9 => ((sym - 0xffbe + 0x70) as u32, None), // F1..F12
        0x30..=0x39 => (sym as u32, Some(sym as u32)),
        0x41..=0x5a => (sym as u32, Some(sym as u32)),
        0x61..=0x7a => ((sym - 0x20) as u32, Some(sym as u32)),
        0x21..=0x7e => (0xba, Some(sym as u32)),
        _ => (0, None),
    }
}

pub fn poll_events() -> Vec<(u64, DisplayEvent)> {
    let mut d = display().lock().unwrap();
    let pending_x11 = d
        .x11
        .as_ref()
        .is_some_and(|x11| unsafe { (x11.x_pending)(x11.dpy) } > 0);
    if d.pending_events.is_empty() && !pending_x11 {
        return Vec::new();
    }
    let mut out: Vec<(u64, DisplayEvent)> = d.pending_events.drain(..).collect();
    let mut ev_buf = [0u8; 192];
    while let Some(x11) = &d.x11 {
        // SAFETY: valid X11 Display.
        if unsafe { (x11.x_pending)(x11.dpy) } <= 0 {
            break;
        }
        // SAFETY: 192 bytes covers XEvent size on x86-64.
        unsafe { (x11.x_next_event)(x11.dpy, ev_buf.as_mut_ptr()) };
        let ev_type = i32::from_ne_bytes(ev_buf[0..4].try_into().unwrap());
        let xwin = c_ulong::from_ne_bytes(ev_buf[32..40].try_into().unwrap());
        let Some(&id) = d.x_to_id.get(&xwin) else { continue };
        match ev_type {
            EV_KEY_PRESS | EV_KEY_RELEASE => {
                let state = u32::from_ne_bytes(ev_buf[80..84].try_into().unwrap());
                let shift = state & 1 != 0;
                // SAFETY: `ev_buf` is an XKeyEvent.
                let sym = unsafe { (x11.x_lookup_keysym)(ev_buf.as_mut_ptr(), i32::from(shift)) };
                let (vk, ch) = keysym_to_vk(sym);
                out.push((
                    id,
                    DisplayEvent::Key {
                        vk,
                        pressed: ev_type == EV_KEY_PRESS,
                        ch: if ev_type == EV_KEY_PRESS { ch } else { None },
                        repeat: false,
                    },
                ));
            }
            EV_BUTTON_PRESS | EV_BUTTON_RELEASE => {
                let x = i32::from_ne_bytes(ev_buf[64..68].try_into().unwrap());
                let y = i32::from_ne_bytes(ev_buf[68..72].try_into().unwrap());
                let btn = u32::from_ne_bytes(ev_buf[84..88].try_into().unwrap());
                let pressed = ev_type == EV_BUTTON_PRESS;
                match btn {
                    1..=3 => out.push((
                        id,
                        DisplayEvent::Button {
                            button: btn as u8,
                            pressed,
                            x,
                            y,
                        },
                    )),
                    4 if pressed => out.push((id, DisplayEvent::Scroll { delta: 120, x, y })),
                    5 if pressed => out.push((id, DisplayEvent::Scroll { delta: -120, x, y })),
                    _ => {}
                }
            }
            EV_MOTION_NOTIFY => {
                let x = i32::from_ne_bytes(ev_buf[64..68].try_into().unwrap());
                let y = i32::from_ne_bytes(ev_buf[68..72].try_into().unwrap());
                out.push((id, DisplayEvent::Motion { x, y }));
            }
            EV_FOCUS_IN => out.push((id, DisplayEvent::Focus(true))),
            EV_FOCUS_OUT => out.push((id, DisplayEvent::Focus(false))),
            EV_EXPOSE => out.push((id, DisplayEvent::Expose)),
            EV_CONFIGURE_NOTIFY => {
                let w = i32::from_ne_bytes(ev_buf[56..60].try_into().unwrap());
                let h = i32::from_ne_bytes(ev_buf[60..64].try_into().unwrap());
                if let Some(xw) = d.x_wins.get_mut(&id) {
                    if w > 0 && h > 0 && (xw.width != w || xw.height != h) {
                        xw.width = w;
                        xw.height = h;
                        out.push((id, DisplayEvent::Resize { width: w, height: h }));
                    }
                }
            }
            EV_CLIENT_MESSAGE => {
                let msg_atom = c_ulong::from_ne_bytes(ev_buf[56..64].try_into().unwrap());
                if msg_atom == x11.wm_delete {
                    out.push((id, DisplayEvent::Close));
                }
            }
            _ => {}
        }
    }
    out
}

// ---------------------------------------------------------------- pure-Rust PNG / PPM screenshot writer

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in data {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn push_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(tag);
    out.extend_from_slice(payload);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Write a `0x00RRGGBB` framebuffer to disk as PNG (or PPM if path ends in `.ppm`).
pub fn save_framebuffer(path: &Path, width: u32, height: u32, xrgb: &[u32]) -> std::io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ppm")) {
        let mut out = format!("P6\n{width} {height}\n255\n").into_bytes();
        out.reserve((width * height * 3) as usize);
        for &p in xrgb.iter().take((width * height) as usize) {
            out.push(((p >> 16) & 0xff) as u8);
            out.push(((p >> 8) & 0xff) as u8);
            out.push((p & 0xff) as u8);
        }
        return std::fs::write(path, out);
    }

    // Build uncompressed RGBA scanlines for PNG (filter byte 0 per row).
    let row_bytes = 1 + (width as usize) * 4;
    let mut raw = Vec::with_capacity(row_bytes * height as usize);
    for y in 0..height as usize {
        raw.push(0);
        let row = &xrgb[y * width as usize..(y + 1) * width as usize];
        for &p in row {
            raw.push(((p >> 16) & 0xff) as u8);
            raw.push(((p >> 8) & 0xff) as u8);
            raw.push((p & 0xff) as u8);
            raw.push(0xff);
        }
    }

    // Wrap raw scanlines in zlib header + stored DEFLATE blocks.
    let mut zlib = Vec::with_capacity(raw.len() + 64);
    zlib.push(0x78);
    zlib.push(0x01);
    let mut at = 0usize;
    while at < raw.len() {
        let chunk_len = (raw.len() - at).min(65535);
        let last = at + chunk_len == raw.len();
        zlib.push(u8::from(last));
        let len16 = chunk_len as u16;
        zlib.extend_from_slice(&len16.to_le_bytes());
        zlib.extend_from_slice(&(!len16).to_le_bytes());
        zlib.extend_from_slice(&raw[at..at + chunk_len]);
        at += chunk_len;
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 128);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 6; // RGBA
    push_png_chunk(&mut png, b"IHDR", &ihdr);
    push_png_chunk(&mut png, b"IDAT", &zlib);
    push_png_chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, png)
}
