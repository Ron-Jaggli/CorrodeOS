//! user32.dll: windows, classes, message loops, input, timers, monitors,
//! and framebuffer presentation onto `display.rs`. Thread-safe and re-entrancy
//! safe (`GUI` mutex is always dropped before calling `WndProc` or `display`).

use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

use crate::display::{self, DisplayEvent};
use crate::gdi::{self, Rect, Surf};
use crate::k32::{self, set_last_error};
use crate::process::now_ns;

type Hwnd = usize;
type Wparam = usize;
type Lparam = isize;
type Lresult = isize;
type Bool = i32;
type Proc = extern "win64" fn(Hwnd, u32, Wparam, Lparam) -> Lresult;

const WINDOW_SLOTS: usize = 32;
const HWND_BASE: usize = 0x0001_0000;
const HWND_STEP: usize = 0x10;
const DESKTOP: usize = 0x0001_ff00;

const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;
const ERROR_CANNOT_FIND_WND_CLASS: u32 = 1407;
const ERROR_INVALID_WINDOW_HANDLE: u32 = 1400;
const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;
const ERROR_CALL_NOT_IMPLEMENTED: u32 = 120;

const WM_NULL: u32 = 0x0000;
const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_ACTIVATE: u32 = 0x0006;
const WM_SETFOCUS: u32 = 0x0007;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_SETTEXT: u32 = 0x000c;
const WM_GETTEXT: u32 = 0x000d;
const WM_GETTEXTLENGTH: u32 = 0x000e;
const WM_PAINT: u32 = 0x000f;
const WM_CLOSE: u32 = 0x0010;
const WM_QUIT: u32 = 0x0012;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SHOWWINDOW: u32 = 0x0018;
const WM_SETCURSOR: u32 = 0x0020;
const WM_MOUSEACTIVATE: u32 = 0x0021;
const WM_NCCREATE: u32 = 0x0081;
const WM_NCDESTROY: u32 = 0x0082;
const WM_NCHITTEST: u32 = 0x0084;
const WM_NCACTIVATE: u32 = 0x0086;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_CHAR: u32 = 0x0102;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_SYSKEYUP: u32 = 0x0105;
const WM_SYSCOMMAND: u32 = 0x0112;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_MOUSEWHEEL: u32 = 0x020a;

const WS_VISIBLE: u32 = 0x1000_0000;
const WS_CHILD: u32 = 0x4000_0000;
const WS_THICKFRAME: u32 = 0x0004_0000;
const CS_DBLCLKS: u32 = 0x0008;
const CW_USEDEFAULT: i32 = i32::MIN;

struct Class {
    name: String,
    proc: usize,
    style: u32,
    background: usize,
    window_extra: usize,
}

struct Win {
    class: usize,
    proc: usize,
    style: u32,
    ex_style: u32,
    title: String,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    display_id: Option<u64>,
    pixels: Vec<u32>,
    shown: bool,
    invalid: Rect,
    erase: bool,
    user_data: isize,
    id: isize,
    extra: Vec<u8>,
    enabled: bool,
    last_press: Option<(u64, i32, i32, u8)>,
    props: HashMap<String, usize>,
    alpha: u8,
}

impl Win {
    fn surf(&mut self) -> Surf {
        let need = (self.width.max(1) as usize) * (self.height.max(1) as usize);
        if self.pixels.len() != need {
            self.pixels.resize(need, 0);
        }
        Surf {
            base: self.pixels.as_mut_ptr(),
            stride: self.width as isize,
            width: self.width,
            height: self.height,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Msg {
    hwnd: Hwnd,
    message: u32,
    wparam: Wparam,
    lparam: Lparam,
    time: u32,
    x: i32,
    y: i32,
}

struct Timer {
    hwnd: Hwnd,
    id: usize,
    every: u64,
    next: u64,
    proc: usize,
}

struct Gui {
    classes: Vec<Class>,
    windows: Vec<Option<Win>>,
    queue: VecDeque<Msg>,
    timers: Vec<Timer>,
    quit: Option<i32>,
    focus: Hwnd,
    capture: Hwnd,
    active: Hwnd,
    keys: [bool; 256],
    held: u8,
    mouse: (i32, i32),
    typed: Option<(Hwnd, u32)>,
    screen: (i32, i32),
    cursors: i32,
    next_timer: usize,
    clipboard: Option<usize>,
}

static GUI: OnceLock<Mutex<Gui>> = OnceLock::new();
static MSG_WAKE: OnceLock<(Mutex<u64>, Condvar)> = OnceLock::new();

fn gui_lock() -> std::sync::MutexGuard<'static, Gui> {
    GUI.get_or_init(|| {
        let mut windows = Vec::with_capacity(WINDOW_SLOTS);
        for _ in 0..WINDOW_SLOTS {
            windows.push(None);
        }
        Mutex::new(Gui {
            classes: Vec::new(),
            windows,
            queue: VecDeque::new(),
            timers: Vec::new(),
            quit: None,
            focus: 0,
            capture: 0,
            active: 0,
            keys: [false; 256],
            held: 0,
            mouse: (0, 0),
            typed: None,
            screen: display::screen_size(),
            cursors: 0,
            next_timer: 0x1000,
            clipboard: None,
        })
    })
    .lock()
    .unwrap()
}

fn msg_wake() -> &'static (Mutex<u64>, Condvar) {
    MSG_WAKE.get_or_init(|| (Mutex::new(0), Condvar::new()))
}

fn wake_message_loop() {
    let (lock, cv) = msg_wake();
    let mut seq = lock.lock().unwrap();
    *seq = seq.wrapping_add(1);
    cv.notify_all();
}

fn index_of(hwnd: Hwnd) -> Option<usize> {
    let offset = hwnd.checked_sub(HWND_BASE)?;
    (offset % HWND_STEP == 0 && offset / HWND_STEP < WINDOW_SLOTS).then_some(offset / HWND_STEP)
}

fn handle_of(index: usize) -> Hwnd {
    HWND_BASE + index * HWND_STEP
}

impl Gui {
    fn win(&mut self, hwnd: Hwnd) -> Option<&mut Win> {
        let idx = index_of(hwnd)?;
        self.windows.get_mut(idx)?.as_mut()
    }

    fn find_by_display(&self, display_id: u64) -> Option<Hwnd> {
        for (i, w) in self.windows.iter().enumerate() {
            if let Some(win) = w {
                if win.display_id == Some(display_id) {
                    return Some(handle_of(i));
                }
            }
        }
        None
    }
}

fn no_window() -> Bool {
    set_last_error(ERROR_INVALID_WINDOW_HANDLE);
    0
}

fn pack(x: i32, y: i32) -> Lparam {
    (((y as u16 as u32) << 16) | x as u16 as u32) as i32 as Lparam
}

fn now_ms() -> u32 {
    (now_ns() / 1_000_000) as u32
}

// ---------------------------------------------------------------- cross-module helpers for gfx

pub fn window_size(hwnd: Hwnd) -> Option<(u32, u32)> {
    let mut g = gui_lock();
    g.win(hwnd).map(|w| (w.width.max(1) as u32, w.height.max(1) as u32))
}

pub fn ensure_open(hwnd: Hwnd) -> bool {
    let create_info = {
        let mut g = gui_lock();
        let Some(w) = g.win(hwnd) else {
            return false;
        };
        if w.display_id.is_some() {
            return true;
        }
        let resizable = w.style & WS_THICKFRAME != 0;
        (w.title.clone(), w.width.max(1), w.height.max(1), resizable, w.shown)
    };
    let disp_id = display::create_window_with_visibility(
        &create_info.0,
        create_info.1,
        create_info.2,
        create_info.3,
        create_info.4,
    );
    let mut g = gui_lock();
    if let Some(w) = g.win(hwnd) {
        if w.display_id.is_none() {
            w.display_id = Some(disp_id);
        } else {
            drop(g);
            display::destroy_window(disp_id);
        }
        true
    } else {
        drop(g);
        display::destroy_window(disp_id);
        false
    }
}

pub fn native_x11_window(hwnd: Hwnd) -> Option<(*mut c_void, u64)> {
    if !ensure_open(hwnd) {
        return None;
    }
    let disp_id = {
        let mut g = gui_lock();
        g.win(hwnd).and_then(|w| w.display_id)
    }?;
    display::native_x11_window(disp_id)
}

pub fn native_x11_window_info(hwnd: Hwnd) -> Option<(*mut c_void, u64, i32, u64, i32, i32)> {
    if !ensure_open(hwnd) {
        return None;
    }
    let disp_id = {
        let mut g = gui_lock();
        g.win(hwnd).and_then(|w| w.display_id)
    }?;
    display::native_x11_window_info(disp_id)
}

pub fn present_rgba(hwnd: Hwnd, width: u32, height: u32, rgba: &[u8]) {
    if width == 0 || height == 0 || rgba.len() < (width as usize) * (height as usize) * 4 {
        return;
    }
    let _ = ensure_open(hwnd);
    let disp_id;
    let frame;
    let w_i = width as i32;
    let h_i = height as i32;
    {
        let mut g = gui_lock();
        let Some(win) = g.win(hwnd) else {
            return;
        };
        let need = (width as usize) * (height as usize);
        if win.width != w_i || win.height != h_i || win.pixels.len() != need {
            win.width = w_i;
            win.height = h_i;
            win.pixels.resize(need, 0);
            let surf = win.surf();
            drop(g);
            gdi::retarget(hwnd, surf);
            let mut g2 = gui_lock();
            let Some(win2) = g2.win(hwnd) else { return };
            for (dst, px) in win2.pixels.iter_mut().zip(rgba.as_chunks::<4>().0.iter()) {
                *dst = (u32::from(px[0]) << 16) | (u32::from(px[1]) << 8) | u32::from(px[2]);
            }
            disp_id = win2.display_id.unwrap_or(0);
            frame = win2.pixels.clone();
        } else {
            for (dst, px) in win.pixels.iter_mut().zip(rgba.as_chunks::<4>().0.iter()) {
                *dst = (u32::from(px[0]) << 16) | (u32::from(px[1]) << 8) | u32::from(px[2]);
            }
            disp_id = win.display_id.unwrap_or(0);
            frame = win.pixels.clone();
        }
    }
    if disp_id != 0 {
        display::present(disp_id, w_i, h_i, &frame);
    }
}

pub fn commit_window_full(hwnd: Hwnd) {
    commit(hwnd, Rect::new(0, 0, i32::MAX, i32::MAX));
}

// ---------------------------------------------------------------- calls into the program

fn send(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult {
    let proc = {
        let mut g = gui_lock();
        g.win(hwnd).map(|w| w.proc)
    };
    let Some(proc) = proc else {
        return 0;
    };
    call_proc(proc, hwnd, message, wparam, lparam)
}

fn call_proc(proc: usize, hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult {
    if proc == 0 {
        return 0;
    }
    // SAFETY: Windows WndProc pointer registered by program.
    let proc: Proc = unsafe { std::mem::transmute(proc) };
    proc(hwnd, message, wparam, lparam)
}

// ---------------------------------------------------------------- classes

unsafe fn class_name(name: *const u16, narrow: bool) -> Option<String> {
    if (name as usize) < 0x10000 {
        let index = (name as usize).checked_sub(0xc000)?;
        let g = gui_lock();
        return g.classes.get(index).map(|c| c.name.clone());
    }
    // SAFETY: caller's promise.
    Some(unsafe {
        if narrow {
            gdi::narrow(name as *const u8, -1)
        } else {
            gdi::wide(name, -1)
        }
    })
}

fn register(style: u32, proc: usize, window_extra: i32, background: usize, name: Option<String>) -> u16 {
    let Some(name) = name.filter(|n| !n.is_empty()) else {
        set_last_error(ERROR_CANNOT_FIND_WND_CLASS);
        return 0;
    };
    let mut g = gui_lock();
    if g.classes.iter().any(|c| c.name.eq_ignore_ascii_case(&name)) {
        set_last_error(ERROR_CLASS_ALREADY_EXISTS);
        return 0;
    }
    g.classes.push(Class {
        name,
        proc,
        style,
        background,
        window_extra: window_extra.clamp(0, 4096) as usize,
    });
    (0xc000 + g.classes.len() - 1) as u16
}

unsafe fn read_class(wc: *const u8, ex: bool, narrow: bool) -> u16 {
    if wc.is_null() {
        return 0;
    }
    let at = if ex { 4 } else { 0 };
    // SAFETY: caller's promise.
    let (style, proc, extra, background, name_ptr) = unsafe {
        (
            (wc.add(at) as *const u32).read_unaligned(),
            (wc.add(8) as *const usize).read_unaligned(),
            (wc.add(20) as *const i32).read_unaligned(),
            (wc.add(48) as *const usize).read_unaligned(),
            (wc.add(64) as *const *const u16).read_unaligned(),
        )
    };
    // SAFETY: caller's promise.
    let cname = unsafe { class_name(name_ptr, narrow) };
    register(style, proc, extra, background, cname)
}

/// # Safety
/// `wc` points at `WNDCLASSW`.
pub unsafe extern "win64" fn register_class_w(wc: *const u8) -> u16 {
    // SAFETY: caller's promise.
    unsafe { read_class(wc, false, false) }
}

/// # Safety
/// `wc` points at `WNDCLASSA`.
pub unsafe extern "win64" fn register_class_a(wc: *const u8) -> u16 {
    // SAFETY: caller's promise.
    unsafe { read_class(wc, false, true) }
}

/// # Safety
/// `wc` points at `WNDCLASSEXW`.
pub unsafe extern "win64" fn register_class_ex_w(wc: *const u8) -> u16 {
    // SAFETY: caller's promise.
    unsafe { read_class(wc, true, false) }
}

/// # Safety
/// `wc` points at `WNDCLASSEXA`.
pub unsafe extern "win64" fn register_class_ex_a(wc: *const u8) -> u16 {
    // SAFETY: caller's promise.
    unsafe { read_class(wc, true, true) }
}

/// # Safety
/// `name` is a class name or atom.
pub unsafe extern "win64" fn unregister_class_w(name: *const u16, _instance: usize) -> Bool {
    // SAFETY: caller's promise.
    let Some(name) = (unsafe { class_name(name, false) }) else {
        return 0;
    };
    let mut g = gui_lock();
    let Some(index) = g.classes.iter().position(|c| c.name.eq_ignore_ascii_case(&name)) else {
        return 0;
    };
    if g.windows.iter().flatten().any(|w| w.class == index) {
        return 0;
    }
    g.classes[index].name.clear();
    1
}

/// # Safety
/// `name` is a class name or atom.
pub unsafe extern "win64" fn unregister_class_a(name: *const u8, _instance: usize) -> Bool {
    // SAFETY: caller's promise.
    let Some(name) = (unsafe { class_name(name.cast(), true) }) else {
        return 0;
    };
    let mut g = gui_lock();
    let Some(index) = g.classes.iter().position(|c| c.name.eq_ignore_ascii_case(&name)) else {
        return 0;
    };
    if g.windows.iter().flatten().any(|w| w.class == index) {
        return 0;
    }
    g.classes[index].name.clear();
    1
}

// ---------------------------------------------------------------- creating windows

#[allow(clippy::too_many_arguments)]
unsafe fn create_window(
    ex_style: u32,
    class: *const u16,
    name: String,
    style: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    parent: Hwnd,
    menu: usize,
    instance: usize,
    param: usize,
    narrow: bool,
) -> Hwnd {
    // SAFETY: caller's promise.
    let Some(class_name) = (unsafe { class_name(class, narrow) }) else {
        set_last_error(ERROR_CANNOT_FIND_WND_CLASS);
        return 0;
    };
    let is_child = style & WS_CHILD != 0 || parent != 0;
    let (width, height) = if is_child {
        (
            if width == CW_USEDEFAULT || width <= 0 { 1 } else { width },
            if height == CW_USEDEFAULT || height <= 0 { 1 } else { height },
        )
    } else {
        (
            if width == CW_USEDEFAULT || width <= 0 { 640 } else { width },
            if height == CW_USEDEFAULT || height <= 0 { 400 } else { height },
        )
    };
    let hwnd = {
        let mut g = gui_lock();
        let class_idx = if let Some(idx) = g.classes.iter().position(|c| c.name.eq_ignore_ascii_case(&class_name)) {
            idx
        } else {
            let idx = g.classes.len();
            g.classes.push(Class {
                name: class_name.clone(),
                proc: def_window_proc_w as *const () as usize,
                style: 0,
                background: 0,
                window_extra: 64,
            });
            idx
        };
        let Some(index) = g.windows.iter().position(Option::is_none) else {
            set_last_error(ERROR_NOT_ENOUGH_MEMORY);
            return 0;
        };
        let proc = g.classes[class_idx].proc;
        let extra = g.classes[class_idx].window_extra;
        g.windows[index] = Some(Win {
            class: class_idx,
            proc,
            style,
            ex_style,
            title: name.clone(),
            x: if x == CW_USEDEFAULT { 0 } else { x },
            y: if y == CW_USEDEFAULT { 0 } else { y },
            width,
            height,
            display_id: None,
            pixels: vec![0; (width as usize) * (height as usize)],
            shown: false,
            invalid: Rect::EMPTY,
            erase: false,
            user_data: 0,
            id: menu as isize,
            extra: vec![0; extra],
            enabled: true,
            last_press: None,
            props: HashMap::new(),
            alpha: 255,
        });
        handle_of(index)
    };

    let name_units: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let class_units: Vec<u16> = class_name.encode_utf16().chain(Some(0)).collect();
    let mut creation = [0u8; 80];
    let put = |buf: &mut [u8; 80], at: usize, bytes: &[u8]| buf[at..at + bytes.len()].copy_from_slice(bytes);
    put(&mut creation, 0, &param.to_le_bytes());
    put(&mut creation, 8, &instance.to_le_bytes());
    put(&mut creation, 16, &menu.to_le_bytes());
    put(&mut creation, 32, &height.to_le_bytes());
    put(&mut creation, 36, &width.to_le_bytes());
    put(&mut creation, 40, &y.to_le_bytes());
    put(&mut creation, 44, &x.to_le_bytes());
    put(&mut creation, 48, &style.to_le_bytes());
    put(&mut creation, 56, &(name_units.as_ptr() as usize).to_le_bytes());
    put(&mut creation, 64, &(class_units.as_ptr() as usize).to_le_bytes());
    put(&mut creation, 72, &ex_style.to_le_bytes());
    let at = creation.as_ptr() as Lparam;
    if send(hwnd, WM_NCCREATE, 0, at) == 0 || send(hwnd, WM_CREATE, 0, at) == -1 {
        destroy(hwnd, false);
        return 0;
    }
    if gui_lock().win(hwnd).is_some() {
        send(hwnd, WM_SIZE, 0, pack(width, height));
    }
    if style & WS_VISIBLE != 0 && !is_child {
        show(hwnd, 5);
    }
    hwnd
}

/// # Safety
/// Same contract as Windows `CreateWindowExW`.
#[allow(clippy::too_many_arguments)]
pub unsafe extern "win64" fn create_window_ex_w(
    ex_style: u32,
    class: *const u16,
    name: *const u16,
    style: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    parent: Hwnd,
    menu: usize,
    instance: usize,
    param: usize,
) -> Hwnd {
    // SAFETY: caller's promise.
    unsafe {
        create_window(
            ex_style,
            class,
            gdi::wide(name, -1),
            style,
            x,
            y,
            width,
            height,
            parent,
            menu,
            instance,
            param,
            false,
        )
    }
}

/// # Safety
/// Same contract as Windows `CreateWindowExA`.
#[allow(clippy::too_many_arguments)]
pub unsafe extern "win64" fn create_window_ex_a(
    ex_style: u32,
    class: *const u8,
    name: *const u8,
    style: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    parent: Hwnd,
    menu: usize,
    instance: usize,
    param: usize,
) -> Hwnd {
    // SAFETY: caller's promise.
    unsafe {
        create_window(
            ex_style,
            class.cast(),
            gdi::narrow(name, -1),
            style,
            x,
            y,
            width,
            height,
            parent,
            menu,
            instance,
            param,
            true,
        )
    }
}

fn show(hwnd: Hwnd, command: i32) -> Bool {
    let (was, is_child) = {
        let mut g = gui_lock();
        let Some(w) = g.win(hwnd) else {
            return no_window();
        };
        let child = w.style & WS_CHILD != 0;
        let prev = w.shown;
        if child {
            w.shown = command != 0;
        }
        (prev, child)
    };
    if is_child {
        return was as Bool;
    }
    if command == 0 {
        let disp_id = {
            let mut g = gui_lock();
            if let Some(w) = g.win(hwnd) {
                w.shown = false;
                w.display_id
            } else {
                None
            }
        };
        if let Some(id) = disp_id {
            display::show_window(id, false);
        }
        if was {
            send(hwnd, WM_SHOWWINDOW, 0, 0);
        }
        return Bool::from(was);
    }
    if !was {
        ensure_open(hwnd);
        let disp_id = {
            let mut g = gui_lock();
            if let Some(w) = g.win(hwnd) {
                w.shown = true;
                w.invalid = Rect::new(0, 0, w.width, w.height);
                w.erase = true;
                w.display_id
            } else {
                None
            }
        };
        if let Some(id) = disp_id {
            display::show_window(id, true);
        }
        send(hwnd, WM_SHOWWINDOW, 1, 0);
    }
    Bool::from(was)
}

pub extern "win64" fn show_window(hwnd: Hwnd, command: i32) -> Bool {
    show(hwnd, command)
}

fn destroy(hwnd: Hwnd, tell: bool) -> Bool {
    let Some(index) = index_of(hwnd) else {
        return no_window();
    };
    if gui_lock().windows[index].is_none() {
        return no_window();
    }
    if tell {
        send(hwnd, WM_DESTROY, 0, 0);
        send(hwnd, WM_NCDESTROY, 0, 0);
    }
    let disp_id = {
        let mut g = gui_lock();
        g.timers.retain(|t| t.hwnd != hwnd);
        g.queue.retain(|m| m.hwnd != hwnd);
        if g.focus == hwnd {
            g.focus = 0;
        }
        if g.capture == hwnd {
            g.capture = 0;
        }
        if g.active == hwnd {
            g.active = 0;
        }
        g.windows[index].take().and_then(|w| w.display_id)
    };
    if let Some(id) = disp_id {
        display::destroy_window(id);
    }
    1
}

pub extern "win64" fn destroy_window(hwnd: Hwnd) -> Bool {
    destroy(hwnd, true)
}

// ---------------------------------------------------------------- messages & display events

fn translate_display_event(hwnd: Hwnd, event: DisplayEvent) {
    let time = now_ms();
    let mut retarget_surf: Option<Surf> = None;
    {
        let mut g = gui_lock();
        let modifiers = |g: &Gui| {
            (if g.keys[0x10] { 0x4 } else { 0 }) | (if g.keys[0x11] { 0x8 } else { 0 })
        };
        let post = |g: &mut Gui, message: u32, wparam: Wparam, lparam: Lparam| {
            g.queue.push_back(Msg {
                hwnd,
                message,
                wparam,
                lparam,
                time,
                x: g.mouse.0,
                y: g.mouse.1,
            });
        };
        match event {
            DisplayEvent::Key { vk, pressed, ch, repeat } => {
                if vk == 0 {
                    return;
                }
                g.keys[vk as usize & 0xff] = pressed;
                let alt = vk == 0x12;
                let message = match (pressed, alt) {
                    (true, false) => WM_KEYDOWN,
                    (false, false) => WM_KEYUP,
                    (true, true) => WM_SYSKEYDOWN,
                    (false, true) => WM_SYSKEYUP,
                };
                let mut lparam = 1isize;
                if repeat {
                    lparam |= 1 << 30;
                }
                if !pressed {
                    lparam |= 1 << 30 | 1 << 31;
                }
                post(&mut g, message, vk as usize, lparam);
                if pressed {
                    g.typed = ch.map(|c| (hwnd, c));
                }
            }
            DisplayEvent::Button { button, pressed, x, y } => {
                g.mouse = (x, y);
                let bit = match button {
                    1 => 1u8,
                    2 => 2,
                    _ => 4,
                };
                if pressed {
                    g.held |= bit;
                } else {
                    g.held &= !bit;
                }
                let wparam = ((if g.held & 1 != 0 { 1 } else { 0 })
                    | (if g.held & 2 != 0 { 2 } else { 0 })
                    | (if g.held & 4 != 0 { 16 } else { 0 })
                    | modifiers(&g)) as usize;
                let (down_msg, up_msg) = match button {
                    1 => (0x201u32, 0x202u32),
                    2 => (0x204, 0x205),
                    _ => (0x207, 0x208),
                };
                if pressed {
                    let double = g.win(hwnd).is_some_and(|w| {
                        let c_idx = w.class;
                        let dbl = w.last_press.is_some_and(|(at, px, py, b)| {
                            b == bit
                                && now_ns().saturating_sub(at) <= 500_000_000
                                && (px - x).abs() <= 4
                                && (py - y).abs() <= 4
                        });
                        let _ = c_idx;
                        dbl
                    });
                    let wants = {
                        let c_idx = g.win(hwnd).map(|w| w.class);
                        c_idx.is_some_and(|idx| g.classes[idx].style & CS_DBLCLKS != 0)
                    };
                    let is_dbl = double && wants;
                    if let Some(w) = g.win(hwnd) {
                        w.last_press = if is_dbl { None } else { Some((now_ns(), x, y, bit)) };
                    }
                    post(&mut g, if is_dbl { down_msg + 2 } else { down_msg }, wparam, pack(x, y));
                } else {
                    post(&mut g, up_msg, wparam, pack(x, y));
                }
            }
            DisplayEvent::Motion { x, y } => {
                g.mouse = (x, y);
                let wparam = ((if g.held & 1 != 0 { 1 } else { 0 })
                    | (if g.held & 2 != 0 { 2 } else { 0 })
                    | (if g.held & 4 != 0 { 16 } else { 0 })
                    | modifiers(&g)) as usize;
                post(&mut g, WM_MOUSEMOVE, wparam, pack(x, y));
            }
            DisplayEvent::Scroll { delta, x, y } => {
                g.mouse = (x, y);
                let d = (delta as i16 as u16) as usize;
                let wparam = (d << 16) | modifiers(&g) as usize;
                post(&mut g, WM_MOUSEWHEEL, wparam, pack(x, y));
            }
            DisplayEvent::Focus(focused) => {
                if focused {
                    g.focus = hwnd;
                    g.active = hwnd;
                    post(&mut g, WM_ACTIVATE, 1, 0);
                    post(&mut g, WM_SETFOCUS, 0, 0);
                } else {
                    if g.focus == hwnd {
                        g.focus = 0;
                    }
                    post(&mut g, WM_KILLFOCUS, 0, 0);
                    post(&mut g, WM_ACTIVATE, 0, 0);
                    g.keys = [false; 256];
                }
            }
            DisplayEvent::Expose => {
                if let Some(w) = g.win(hwnd) {
                    w.invalid = Rect::new(0, 0, w.width, w.height);
                }
            }
            DisplayEvent::Resize { width, height } => {
                if let Some(w) = g.win(hwnd) {
                    w.width = width;
                    w.height = height;
                    w.invalid = Rect::new(0, 0, width, height);
                    w.erase = true;
                    retarget_surf = Some(w.surf());
                }
                post(&mut g, WM_SIZE, 0, pack(width, height));
            }
            DisplayEvent::Close => {
                post(&mut g, WM_CLOSE, 0, 0);
            }
        }
    }
    if let Some(surf) = retarget_surf {
        gdi::retarget(hwnd, surf);
    }
}

fn collect() {
    let events = display::poll_events();
    if events.is_empty() {
        return;
    }
    for (disp_id, ev) in events {
        let hwnd = {
            let g = gui_lock();
            g.find_by_display(disp_id)
        };
        if let Some(h) = hwnd {
            translate_display_event(h, ev);
        }
    }
}

fn flush() {
    for (hwnd, dirty) in gdi::take_all_dirty() {
        commit(hwnd, dirty);
    }
}

fn commit(hwnd: Hwnd, rect: Rect) {
    if rect.is_empty() {
        return;
    }
    let snapshot = {
        let mut g = gui_lock();
        let Some(w) = g.win(hwnd) else {
            return;
        };
        let disp_id = w.display_id;
        disp_id.map(|id| (id, w.width, w.height, w.pixels.clone()))
    };
    if let Some((id, w, h, pixels)) = snapshot {
        display::present(id, w, h, &pixels);
    }
}

fn sleep_for_events(deadline_ns: u64) {
    flush();
    let now = now_ns();
    let wait_ns = deadline_ns.saturating_sub(now).min(10_000_000);
    if wait_ns == 0 {
        return;
    }
    let (lock, cv) = msg_wake();
    let guard = lock.lock().unwrap();
    let _ = cv.wait_timeout(guard, Duration::from_nanos(wait_ns)).unwrap();
}

fn matches_filter(msg: &Msg, hwnd: Hwnd, low: u32, high: u32) -> bool {
    (hwnd == 0 || msg.hwnd == hwnd) && (low == 0 && high == 0 || (low..=high).contains(&msg.message))
}

fn next_message(hwnd: Hwnd, low: u32, high: u32, remove: bool, wait: bool) -> Option<Msg> {
    loop {
        collect();
        let deadline = {
            let mut g = gui_lock();
            if let Some(at) = g.queue.iter().position(|m| matches_filter(m, hwnd, low, high)) {
                return if remove { g.queue.remove(at) } else { g.queue.get(at).copied() };
            }
            if let Some(code) = g.quit {
                if (low == 0 && high == 0) || (low..=high).contains(&WM_QUIT) {
                    if remove {
                        g.quit = None;
                    }
                    return Some(Msg {
                        hwnd: 0,
                        message: WM_QUIT,
                        wparam: code as usize,
                        lparam: 0,
                        time: now_ms(),
                        x: 0,
                        y: 0,
                    });
                }
            }
            let painting = (0..WINDOW_SLOTS).find(|index| {
                g.windows[*index]
                    .as_ref()
                    .is_some_and(|w| w.shown && !w.invalid.is_empty())
                    && (hwnd == 0 || handle_of(*index) == hwnd)
            });
            if let (Some(index), true) = (painting, (low == 0 && high == 0) || (low..=high).contains(&WM_PAINT)) {
                return Some(Msg {
                    hwnd: handle_of(index),
                    message: WM_PAINT,
                    wparam: 0,
                    lparam: 0,
                    time: now_ms(),
                    x: 0,
                    y: 0,
                });
            }
            if !g.timers.is_empty() {
                let now = now_ns();
                let due = g
                    .timers
                    .iter()
                    .position(|t| t.next <= now && (hwnd == 0 || t.hwnd == hwnd));
                if let (Some(at), true) = (due, (low == 0 && high == 0) || (low..=high).contains(&WM_TIMER)) {
                    let timer = &mut g.timers[at];
                    let msg = Msg {
                        hwnd: timer.hwnd,
                        message: WM_TIMER,
                        wparam: timer.id,
                        lparam: timer.proc as isize,
                        time: now_ms(),
                        x: 0,
                        y: 0,
                    };
                    if remove {
                        timer.next = now + timer.every;
                    }
                    return Some(msg);
                }
            }
            if !wait {
                drop(g);
                flush();
                return None;
            }
            g.timers.iter().map(|t| t.next).min().unwrap_or(u64::MAX)
        };
        sleep_for_events(deadline);
    }
}

unsafe fn write_msg(out: *mut u8, msg: &Msg) {
    // SAFETY: caller's promise.
    unsafe {
        (out as *mut usize).write_unaligned(msg.hwnd);
        (out.add(8) as *mut u32).write_unaligned(msg.message);
        (out.add(16) as *mut usize).write_unaligned(msg.wparam);
        (out.add(24) as *mut isize).write_unaligned(msg.lparam);
        (out.add(32) as *mut u32).write_unaligned(msg.time);
        (out.add(36) as *mut i32).write_unaligned(msg.x);
        (out.add(40) as *mut i32).write_unaligned(msg.y);
    }
}

unsafe fn read_msg(msg: *const u8) -> Msg {
    // SAFETY: caller's promise.
    unsafe {
        Msg {
            hwnd: (msg as *const usize).read_unaligned(),
            message: (msg.add(8) as *const u32).read_unaligned(),
            wparam: (msg.add(16) as *const usize).read_unaligned(),
            lparam: (msg.add(24) as *const isize).read_unaligned(),
            time: (msg.add(32) as *const u32).read_unaligned(),
            x: (msg.add(36) as *const i32).read_unaligned(),
            y: (msg.add(40) as *const i32).read_unaligned(),
        }
    }
}

/// # Safety
/// `out` points at a writable `MSG` (48 bytes).
pub unsafe extern "win64" fn get_message_w(out: *mut u8, hwnd: Hwnd, low: u32, high: u32) -> Bool {
    if out.is_null() {
        return -1;
    }
    match next_message(hwnd, low, high, true, true) {
        Some(msg) => {
            // SAFETY: caller's promise.
            unsafe { write_msg(out, &msg) };
            Bool::from(msg.message != WM_QUIT)
        }
        None => -1,
    }
}

/// # Safety
/// `out` points at a writable `MSG` (48 bytes).
pub unsafe extern "win64" fn peek_message_w(out: *mut u8, hwnd: Hwnd, low: u32, high: u32, flags: u32) -> Bool {
    if out.is_null() {
        return 0;
    }
    match next_message(hwnd, low, high, flags & 1 != 0, false) {
        Some(msg) => {
            // SAFETY: caller's promise.
            unsafe { write_msg(out, &msg) };
            1
        }
        None => 0,
    }
}

/// # Safety
/// `msg` points at a readable `MSG`.
pub unsafe extern "win64" fn translate_message(msg: *const u8) -> Bool {
    if msg.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    let msg = unsafe { read_msg(msg) };
    if !matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
        return 0;
    }
    let mut g = gui_lock();
    match g.typed.take() {
        Some((hwnd, ch)) if hwnd == msg.hwnd => {
            let message = if msg.message == WM_SYSKEYDOWN { WM_CHAR + 2 } else { WM_CHAR };
            g.queue.push_front(Msg {
                message,
                wparam: ch as usize,
                lparam: msg.lparam & 0x3fff_ffff,
                ..msg
            });
            1
        }
        _ => 0,
    }
}

/// # Safety
/// `msg` points at a readable `MSG`.
pub unsafe extern "win64" fn dispatch_message_w(msg: *const u8) -> Lresult {
    if msg.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    let msg = unsafe { read_msg(msg) };
    if msg.message == WM_TIMER && msg.lparam != 0 {
        return call_proc(msg.lparam as usize, msg.hwnd, WM_TIMER, msg.wparam, now_ms() as isize);
    }
    if msg.message == WM_PAINT && gui_lock().win(msg.hwnd).is_some() {
        return send(msg.hwnd, WM_PAINT, 0, 0);
    }
    send(msg.hwnd, msg.message, msg.wparam, msg.lparam)
}

pub extern "win64" fn post_message_w(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Bool {
    {
        let mut g = gui_lock();
        if hwnd != 0 && g.win(hwnd).is_none() {
            return no_window();
        }
        g.queue.push_back(Msg {
            hwnd,
            message,
            wparam,
            lparam,
            time: now_ms(),
            x: 0,
            y: 0,
        });
    }
    wake_message_loop();
    1
}

pub extern "win64" fn send_message_w(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult {
    send(hwnd, message, wparam, lparam)
}

pub extern "win64" fn post_quit_message(code: i32) {
    gui_lock().quit = Some(code);
    wake_message_loop();
}

pub extern "win64" fn call_window_proc_w(
    proc: usize,
    hwnd: Hwnd,
    message: u32,
    wparam: Wparam,
    lparam: Lparam,
) -> Lresult {
    call_proc(proc, hwnd, message, wparam, lparam)
}

pub extern "win64" fn def_window_proc_w(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult {
    match message {
        WM_CLOSE => {
            destroy(hwnd, true);
            0
        }
        WM_PAINT => {
            if let Some(w) = gui_lock().win(hwnd) {
                w.invalid = Rect::EMPTY;
            }
            0
        }
        WM_ERASEBKGND => {
            let info = {
                let mut g = gui_lock();
                let (width, height, class) = match g.win(hwnd) {
                    Some(w) => (w.width, w.height, w.class),
                    None => return 0,
                };
                let brush = g.classes[class].background;
                (brush, width, height)
            };
            if gdi::has_brush_pixel(info.0) {
                gdi::fill_rect(wparam, Rect::new(0, 0, info.1, info.2), info.0);
            }
            1
        }
        WM_NCCREATE | WM_NCACTIVATE | WM_MOUSEACTIVATE | WM_NCHITTEST => 1,
        WM_SETCURSOR | WM_SYSCOMMAND | WM_NULL => 0,
        WM_SETTEXT => {
            // SAFETY: caller's promise.
            let text = unsafe { gdi::wide(lparam as *const u16, -1) };
            set_text(hwnd, text);
            1
        }
        WM_GETTEXTLENGTH => gui_lock().win(hwnd).map_or(0, |w| w.title.encode_utf16().count() as isize),
        WM_GETTEXT => {
            let Some(title) = gui_lock().win(hwnd).map(|w| w.title.clone()) else {
                return 0;
            };
            // SAFETY: caller's promise.
            unsafe { copy_text(&title, lparam as *mut u16, wparam as i32) as isize }
        }
        _ => 0,
    }
}

pub extern "win64" fn def_window_proc_a(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult {
    match message {
        WM_SETTEXT => {
            // SAFETY: caller's promise.
            let text = unsafe { gdi::narrow(lparam as *const u8, -1) };
            set_text(hwnd, text);
            1
        }
        WM_GETTEXT => {
            let Some(title) = gui_lock().win(hwnd).map(|w| w.title.clone()) else {
                return 0;
            };
            let bytes = title.as_bytes();
            let room = wparam.saturating_sub(1);
            let len = bytes.len().min(room);
            if wparam > 0 && lparam != 0 {
                // SAFETY: caller's promise.
                unsafe {
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), lparam as *mut u8, len);
                    (lparam as *mut u8).add(len).write(0);
                }
            }
            len as isize
        }
        _ => def_window_proc_w(hwnd, message, wparam, lparam),
    }
}

unsafe fn copy_text(text: &str, out: *mut u16, room: i32) -> i32 {
    if out.is_null() || room <= 0 {
        return 0;
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let len = units.len().min(room as usize - 1);
    // SAFETY: caller's promise.
    unsafe {
        std::ptr::copy_nonoverlapping(units.as_ptr(), out, len);
        out.add(len).write(0);
    }
    len as i32
}

fn set_text(hwnd: Hwnd, text: String) {
    let disp_id = {
        let mut g = gui_lock();
        let Some(w) = g.win(hwnd) else {
            return;
        };
        w.title = text.clone();
        w.display_id
    };
    if let Some(id) = disp_id {
        display::set_title(id, &text);
    }
}

// ---------------------------------------------------------------- painting

/// # Safety
/// `ps` points at a writable `PAINTSTRUCT` (72 bytes).
pub unsafe extern "win64" fn begin_paint(hwnd: Hwnd, ps: *mut u8) -> usize {
    if ps.is_null() {
        return 0;
    }
    let (hdc, rect, erase) = {
        let mut g = gui_lock();
        let Some(this) = g.win(hwnd) else {
            return no_window() as usize;
        };
        let client = Rect::new(0, 0, this.width, this.height);
        let rect = this.invalid.intersect(&client);
        let surf = this.surf();
        let erase = std::mem::take(&mut this.erase);
        this.invalid = Rect::EMPTY;
        (gdi::window_dc(hwnd, surf, rect), rect, erase)
    };
    let mut erased = true;
    if erase && !rect.is_empty() {
        erased = send(hwnd, WM_ERASEBKGND, hdc, 0) != 0;
    }
    // SAFETY: caller's promise.
    unsafe {
        std::ptr::write_bytes(ps, 0, 72);
        (ps as *mut usize).write_unaligned(hdc);
        (ps.add(8) as *mut i32).write_unaligned(i32::from(!erased));
        (ps.add(12) as *mut Rect).write_unaligned(rect);
    }
    hdc
}

/// # Safety
/// `ps` points at `PAINTSTRUCT`.
pub unsafe extern "win64" fn end_paint(hwnd: Hwnd, ps: *const u8) -> Bool {
    if ps.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    let hdc = unsafe { (ps as *const usize).read_unaligned() };
    release(hwnd, hdc);
    1
}

fn release(hwnd: Hwnd, hdc: usize) -> Bool {
    match gdi::release_dc(hdc) {
        Some((_, dirty)) => {
            commit(hwnd, dirty);
            1
        }
        None => 0,
    }
}

pub extern "win64" fn get_dc(hwnd: Hwnd) -> usize {
    let mut g = gui_lock();
    if hwnd == 0 {
        let (width, height) = g.screen;
        return gdi::window_dc(
            0,
            Surf {
                base: std::ptr::null_mut(),
                stride: 0,
                width,
                height,
            },
            Rect::EMPTY,
        );
    }
    let Some(this) = g.win(hwnd) else {
        return no_window() as usize;
    };
    let client = Rect::new(0, 0, this.width, this.height);
    let surf = this.surf();
    gdi::window_dc(hwnd, surf, client)
}

pub extern "win64" fn release_dc(hwnd: Hwnd, hdc: usize) -> Bool {
    release(hwnd, hdc)
}

/// # Safety
/// `rect` is null or readable `RECT`.
pub unsafe extern "win64" fn invalidate_rect(hwnd: Hwnd, rect: *const Rect, erase: Bool) -> Bool {
    let mut g = gui_lock();
    let targets: Vec<Hwnd> = if hwnd == 0 {
        (0..WINDOW_SLOTS).map(handle_of).collect()
    } else {
        vec![hwnd]
    };
    for target in targets {
        let Some(this) = g.win(target) else {
            if hwnd != 0 {
                return no_window();
            }
            continue;
        };
        let client = Rect::new(0, 0, this.width, this.height);
        // SAFETY: caller's promise.
        let area = if rect.is_null() {
            client
        } else {
            unsafe { rect.read_unaligned() }.intersect(&client)
        };
        this.invalid = this.invalid.union(&area);
        this.erase |= erase != 0;
    }
    wake_message_loop();
    1
}

/// # Safety
/// `rect` is null or readable `RECT`.
pub unsafe extern "win64" fn validate_rect(hwnd: Hwnd, rect: *const Rect) -> Bool {
    let mut g = gui_lock();
    let Some(this) = g.win(hwnd) else {
        return no_window();
    };
    // SAFETY: caller's promise.
    let part = if rect.is_null() {
        None
    } else {
        Some(unsafe { rect.read_unaligned() })
    };
    if part.is_none_or(|p| p.intersect(&this.invalid) == this.invalid) {
        this.invalid = Rect::EMPTY;
    }
    1
}

pub extern "win64" fn update_window(hwnd: Hwnd) -> Bool {
    let should_paint = {
        let mut g = gui_lock();
        let Some(this) = g.win(hwnd) else {
            return no_window();
        };
        this.shown && !this.invalid.is_empty()
    };
    if should_paint {
        send(hwnd, WM_PAINT, 0, 0);
    }
    1
}

/// # Safety
/// `rect` is null or readable `RECT`.
pub unsafe extern "win64" fn redraw_window(hwnd: Hwnd, rect: *const Rect, _region: usize, flags: u32) -> Bool {
    if flags & 1 != 0 {
        // SAFETY: caller's promise.
        unsafe { invalidate_rect(hwnd, rect, Bool::from(flags & 4 != 0)) };
    }
    if flags & 0x100 != 0 {
        update_window(hwnd);
    }
    1
}

/// # Safety
/// `out` is null or writable `RECT`.
pub unsafe extern "win64" fn get_update_rect(hwnd: Hwnd, out: *mut Rect, _erase: Bool) -> Bool {
    let invalid = {
        let mut g = gui_lock();
        let Some(this) = g.win(hwnd) else {
            return no_window();
        };
        this.invalid
    };
    if !out.is_null() {
        // SAFETY: caller's promise.
        unsafe { out.write_unaligned(invalid) };
    }
    Bool::from(!invalid.is_empty())
}

/// # Safety
/// `rect` is readable `RECT`.
pub unsafe extern "win64" fn fill_rect(hdc: usize, rect: *const Rect, brush: usize) -> i32 {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    gdi::fill_rect(hdc, unsafe { rect.read_unaligned() }, brush) as i32
}

/// # Safety
/// `rect` is readable `RECT`.
pub unsafe extern "win64" fn frame_rect(hdc: usize, rect: *const Rect, brush: usize) -> i32 {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    gdi::frame_rect(hdc, unsafe { rect.read_unaligned() }, brush) as i32
}

/// # Safety
/// `text` and `rect` are valid pointers.
pub unsafe extern "win64" fn draw_text_w(
    hdc: usize,
    text: *const u16,
    count: i32,
    rect: *mut Rect,
    flags: u32,
) -> i32 {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    unsafe {
        let text = gdi::wide(text, count);
        let mut area = rect.read_unaligned();
        let height = gdi::draw_text(hdc, &text, &mut area, flags);
        if flags & 0x400 != 0 {
            rect.write_unaligned(area);
        }
        height
    }
}

/// # Safety
/// `text` and `rect` are valid pointers.
pub unsafe extern "win64" fn draw_text_a(
    hdc: usize,
    text: *const u8,
    count: i32,
    rect: *mut Rect,
    flags: u32,
) -> i32 {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    unsafe {
        let text = gdi::narrow(text, count);
        let mut area = rect.read_unaligned();
        let height = gdi::draw_text(hdc, &text, &mut area, flags);
        if flags & 0x400 != 0 {
            rect.write_unaligned(area);
        }
        height
    }
}

// ---------------------------------------------------------------- window attributes & geometry

/// # Safety
/// `out` is writable `RECT`.
pub unsafe extern "win64" fn get_client_rect(hwnd: Hwnd, out: *mut Rect) -> Bool {
    let (w, h) = {
        let mut g = gui_lock();
        let Some(this) = g.win(hwnd) else {
            return no_window();
        };
        (this.width, this.height)
    };
    if out.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    unsafe { out.write_unaligned(Rect::new(0, 0, w, h)) };
    1
}

/// # Safety
/// `out` is writable `RECT`.
pub unsafe extern "win64" fn get_window_rect(hwnd: Hwnd, out: *mut Rect) -> Bool {
    let (x, y, w, h) = {
        let mut g = gui_lock();
        let Some(this) = g.win(hwnd) else {
            return no_window();
        };
        (this.x, this.y, this.width, this.height)
    };
    if out.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    unsafe { out.write_unaligned(Rect::new(x, y, x + w, y + h)) };
    1
}

pub extern "win64" fn move_window(hwnd: Hwnd, x: i32, y: i32, width: i32, height: i32, _repaint: Bool) -> Bool {
    let (disp_id, surf, changed_size) = {
        let mut g = gui_lock();
        let Some(this) = g.win(hwnd) else {
            return no_window();
        };
        this.x = x;
        this.y = y;
        let w = width.max(1);
        let h = height.max(1);
        let resized = width > 0 && height > 0 && (this.width != w || this.height != h);
        if resized {
            this.width = w;
            this.height = h;
            let surf = this.surf();
            (this.display_id, Some(surf), true)
        } else {
            (this.display_id, None, false)
        }
    };
    if let Some(surf) = surf {
        gdi::retarget(hwnd, surf);
    }
    if let Some(id) = disp_id {
        if changed_size {
            display::move_resize_window(id, Some(x), Some(y), width, height);
            send(hwnd, WM_SIZE, 0, pack(width, height));
        }
    }
    1
}

pub extern "win64" fn set_window_pos(
    hwnd: Hwnd,
    _after: usize,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    flags: u32,
) -> Bool {
    let (cur_x, cur_y, cur_w, cur_h) = {
        let mut g = gui_lock();
        let Some(this) = g.win(hwnd) else {
            return no_window();
        };
        (this.x, this.y, this.width, this.height)
    };
    let nx = if flags & 2 != 0 { cur_x } else { x };
    let ny = if flags & 2 != 0 { cur_y } else { y };
    let nw = if flags & 1 != 0 { cur_w } else { width };
    let nh = if flags & 1 != 0 { cur_h } else { height };
    move_window(hwnd, nx, ny, nw, nh, 1)
}

pub extern "win64" fn is_window(hwnd: Hwnd) -> Bool {
    Bool::from(gui_lock().win(hwnd).is_some())
}

pub extern "win64" fn is_window_visible(hwnd: Hwnd) -> Bool {
    Bool::from(gui_lock().win(hwnd).is_some_and(|w| w.shown))
}

pub extern "win64" fn is_window_enabled(hwnd: Hwnd) -> Bool {
    Bool::from(gui_lock().win(hwnd).is_some_and(|w| w.enabled))
}

pub extern "win64" fn enable_window(hwnd: Hwnd, enable: Bool) -> Bool {
    match gui_lock().win(hwnd) {
        Some(w) => Bool::from(std::mem::replace(&mut w.enabled, enable != 0)) ^ 1,
        None => 0,
    }
}

pub extern "win64" fn get_parent(_hwnd: Hwnd) -> Hwnd {
    0
}

pub extern "win64" fn get_desktop_window() -> Hwnd {
    DESKTOP
}

pub extern "win64" fn zero() -> Bool {
    0
}

pub extern "win64" fn get_focus() -> Hwnd {
    gui_lock().focus
}

pub extern "win64" fn set_focus(hwnd: Hwnd) -> Hwnd {
    let mut g = gui_lock();
    if g.win(hwnd).is_none() {
        return 0;
    }
    std::mem::replace(&mut g.focus, hwnd)
}

pub extern "win64" fn get_active_window() -> Hwnd {
    gui_lock().active
}

pub extern "win64" fn set_active_window(hwnd: Hwnd) -> Hwnd {
    let mut g = gui_lock();
    if g.win(hwnd).is_none() {
        return 0;
    }
    std::mem::replace(&mut g.active, hwnd)
}

pub extern "win64" fn set_foreground_window(hwnd: Hwnd) -> Bool {
    Bool::from(gui_lock().win(hwnd).is_some())
}

pub extern "win64" fn set_capture(hwnd: Hwnd) -> Hwnd {
    std::mem::replace(&mut gui_lock().capture, hwnd)
}

pub extern "win64" fn release_capture() -> Bool {
    gui_lock().capture = 0;
    1
}

pub extern "win64" fn get_capture() -> Hwnd {
    gui_lock().capture
}

/// # Safety
/// `text` is zero-ended UTF-16.
pub unsafe extern "win64" fn set_window_text_w(hwnd: Hwnd, text: *const u16) -> Bool {
    if gui_lock().win(hwnd).is_none() {
        return no_window();
    }
    // SAFETY: caller's promise.
    set_text(hwnd, unsafe { gdi::wide(text, -1) });
    1
}

/// # Safety
/// `text` is zero-ended C string.
pub unsafe extern "win64" fn set_window_text_a(hwnd: Hwnd, text: *const u8) -> Bool {
    if gui_lock().win(hwnd).is_none() {
        return no_window();
    }
    // SAFETY: caller's promise.
    set_text(hwnd, unsafe { gdi::narrow(text, -1) });
    1
}

/// # Safety
/// `out` holds `room` UTF-16 units.
pub unsafe extern "win64" fn get_window_text_w(hwnd: Hwnd, out: *mut u16, room: i32) -> i32 {
    let Some(title) = gui_lock().win(hwnd).map(|w| w.title.clone()) else {
        return 0;
    };
    // SAFETY: caller's promise.
    unsafe { copy_text(&title, out, room) }
}

/// # Safety
/// `out` holds `room` bytes.
pub unsafe extern "win64" fn get_window_text_a(hwnd: Hwnd, out: *mut u8, room: i32) -> i32 {
    let Some(title) = gui_lock().win(hwnd).map(|w| w.title.clone()) else {
        return 0;
    };
    if out.is_null() || room <= 0 {
        return 0;
    }
    let bytes = title.as_bytes();
    let n = bytes.len().min(room as usize - 1);
    // SAFETY: caller's promise.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, n);
        out.add(n).write(0);
    }
    n as i32
}

pub extern "win64" fn get_window_text_length_w(hwnd: Hwnd) -> i32 {
    gui_lock()
        .win(hwnd)
        .map_or(0, |w| w.title.encode_utf16().count() as i32)
}

pub extern "win64" fn get_window_text_length_a(hwnd: Hwnd) -> i32 {
    gui_lock().win(hwnd).map_or(0, |w| w.title.len() as i32)
}

pub extern "win64" fn get_window_long_ptr(hwnd: Hwnd, index: i32) -> isize {
    let mut g = gui_lock();
    let Some(this) = g.win(hwnd) else {
        drop(g);
        no_window();
        return 0;
    };
    match index {
        -4 => this.proc as isize,
        -6 => unsafe { k32::get_module_handle_w(std::ptr::null()) as isize },
        -12 => this.id,
        -16 => this.style as isize,
        -20 => this.ex_style as isize,
        -21 => this.user_data,
        at if at >= 0 && at as usize + 8 <= this.extra.len() => {
            // SAFETY: inside extra bytes.
            unsafe { (this.extra.as_ptr().add(at as usize) as *const isize).read_unaligned() }
        }
        _ => 0,
    }
}

pub extern "win64" fn get_window_long(hwnd: Hwnd, index: i32) -> i32 {
    let mut g = gui_lock();
    if let Some(this) = g.win(hwnd) {
        if index >= 0 && index as usize + 4 <= this.extra.len() {
            // SAFETY: inside extra bytes.
            return unsafe { (this.extra.as_ptr().add(index as usize) as *const i32).read_unaligned() };
        }
    }
    drop(g);
    get_window_long_ptr(hwnd, index) as i32
}

pub extern "win64" fn set_window_long_ptr(hwnd: Hwnd, index: i32, value: isize) -> isize {
    let mut g = gui_lock();
    let Some(this) = g.win(hwnd) else {
        drop(g);
        no_window();
        return 0;
    };
    match index {
        -4 => std::mem::replace(&mut this.proc, value as usize) as isize,
        -12 => std::mem::replace(&mut this.id, value),
        -16 => std::mem::replace(&mut this.style, value as u32) as isize,
        -20 => std::mem::replace(&mut this.ex_style, value as u32) as isize,
        -21 => std::mem::replace(&mut this.user_data, value),
        at if at >= 0 && at as usize + 8 <= this.extra.len() => {
            // SAFETY: inside extra bytes.
            unsafe {
                let place = this.extra.as_mut_ptr().add(at as usize) as *mut isize;
                let old = place.read_unaligned();
                place.write_unaligned(value);
                old
            }
        }
        _ => 0,
    }
}

pub extern "win64" fn set_window_long(hwnd: Hwnd, index: i32, value: i32) -> i32 {
    {
        let mut g = gui_lock();
        if let Some(this) = g.win(hwnd) {
            if index >= 0 && index as usize + 4 <= this.extra.len() {
                // SAFETY: inside extra bytes.
                unsafe {
                    let place = this.extra.as_mut_ptr().add(index as usize) as *mut i32;
                    let old = place.read_unaligned();
                    place.write_unaligned(value);
                    return old;
                }
            }
        }
    }
    set_window_long_ptr(hwnd, index, value as isize) as i32
}

// ---------------------------------------------------------------- timers & input

pub extern "win64" fn set_timer(hwnd: Hwnd, id: usize, millis: u32, proc: usize) -> usize {
    let mut g = gui_lock();
    let id = if hwnd == 0 {
        g.next_timer += 1;
        g.next_timer
    } else {
        id
    };
    let every = u64::from(millis.max(10)) * 1_000_000;
    let next = now_ns() + every;
    match g.timers.iter_mut().find(|t| t.hwnd == hwnd && t.id == id) {
        Some(t) => (t.every, t.next, t.proc) = (every, next, proc),
        None => g.timers.push(Timer {
            hwnd,
            id,
            every,
            next,
            proc,
        }),
    }
    id
}

pub extern "win64" fn kill_timer(hwnd: Hwnd, id: usize) -> Bool {
    let mut g = gui_lock();
    let before = g.timers.len();
    g.timers.retain(|t| !(t.hwnd == hwnd && t.id == id));
    Bool::from(g.timers.len() != before)
}

pub extern "win64" fn get_key_state(vk: i32) -> i16 {
    let g = gui_lock();
    let vk = match vk {
        0xa0 | 0xa1 => 0x10,
        0xa2 | 0xa3 => 0x11,
        0xa4 | 0xa5 => 0x12,
        1 => return if g.held & 1 != 0 { -128 } else { 0 },
        2 => return if g.held & 2 != 0 { -128 } else { 0 },
        4 => return if g.held & 4 != 0 { -128 } else { 0 },
        other => other,
    };
    if g.keys.get(vk as usize & 0xff).copied().unwrap_or(false) {
        -128
    } else {
        0
    }
}

/// # Safety
/// `out` points at a writable `POINT` (8 bytes).
pub unsafe extern "win64" fn get_cursor_pos(out: *mut i32) -> Bool {
    if out.is_null() {
        return 0;
    }
    let (x, y) = gui_lock().mouse;
    // SAFETY: caller's promise.
    unsafe {
        out.write_unaligned(x);
        out.add(1).write_unaligned(y);
    }
    1
}

pub extern "win64" fn set_cursor_pos(x: i32, y: i32) -> Bool {
    gui_lock().mouse = (x, y);
    1
}

pub extern "win64" fn clip_cursor(_rect: *const Rect) -> Bool {
    1
}

pub extern "win64" fn convert_point(_hwnd: Hwnd, _point: *mut i32) -> Bool {
    1
}

pub extern "win64" fn get_message_time() -> i32 {
    now_ms() as i32
}

pub extern "win64" fn get_message_pos() -> i32 {
    let (x, y) = gui_lock().mouse;
    pack(x, y) as i32
}

pub extern "win64" fn get_double_click_time() -> u32 {
    500
}

pub extern "win64" fn some_handle(_instance: usize, _name: usize) -> usize {
    1
}

pub extern "win64" fn set_cursor(cursor: usize) -> usize {
    cursor
}

pub extern "win64" fn show_cursor(show: Bool) -> i32 {
    let mut g = gui_lock();
    g.cursors += if show != 0 { 1 } else { -1 };
    g.cursors
}

pub extern "win64" fn get_system_metrics(index: i32) -> i32 {
    let (width, height) = gui_lock().screen;
    match index {
        0 | 16 | 61 => width,
        1 | 17 | 62 => height,
        2 | 3 | 20 | 21 => 17,
        4 | 15 | 30 | 31 | 32 | 33 | 7 | 8 | 45 | 46 => 0,
        5 | 6 => 1,
        28 => 64,
        29 => 32,
        43 => 3,
        80 | 19 => 1,
        _ => 0,
    }
}

pub extern "win64" fn get_sys_color(index: i32) -> u32 {
    usize::try_from(index)
        .ok()
        .and_then(|i| gdi::SYSTEM_COLORS.get(i))
        .map_or(0, |c| gdi::colorref_of(*c))
}

pub extern "win64" fn get_sys_color_brush(index: i32) -> usize {
    usize::try_from(index)
        .ok()
        .filter(|i| *i < 31)
        .map_or(0, |i| i + 1)
}

pub extern "win64" fn adjust_window_rect(_rect: *mut Rect, _style: u32, _menu: Bool) -> Bool {
    1
}

pub extern "win64" fn adjust_window_rect_ex(_rect: *mut Rect, _style: u32, _menu: Bool, _ex_style: u32) -> Bool {
    1
}

pub extern "win64" fn adjust_window_rect_ex_for_dpi(
    _rect: *mut Rect,
    _style: u32,
    _menu: Bool,
    _ex_style: u32,
    _dpi: u32,
) -> Bool {
    1
}

// ---------------------------------------------------------------- monitors & display settings

const PRIMARY_MONITOR: usize = 0x10001;

pub extern "win64" fn monitor_from_window(_hwnd: Hwnd, _flags: u32) -> usize {
    PRIMARY_MONITOR
}

/// # Safety
/// `lpmi` points at `MONITORINFO` (40+ bytes) or `MONITORINFOEXW` (104+ bytes).
pub unsafe extern "win64" fn get_monitor_info_w(hmon: usize, lpmi: *mut u8) -> Bool {
    if hmon != PRIMARY_MONITOR || lpmi.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    let cb = unsafe { (lpmi as *const u32).read_unaligned() };
    if cb < 40 {
        return 0;
    }
    let (w, h) = gui_lock().screen;
    let r = Rect::new(0, 0, w, h);
    // SAFETY: caller's promise.
    unsafe {
        (lpmi.add(4) as *mut Rect).write_unaligned(r);
        (lpmi.add(20) as *mut Rect).write_unaligned(r);
        (lpmi.add(36) as *mut u32).write_unaligned(1); // MONITORINFOF_PRIMARY
        if cb >= 104 {
            let mut dev = [0u16; 32];
            for (i, u) in "\\\\.\\DISPLAY1".encode_utf16().enumerate() {
                dev[i] = u;
            }
            for (i, u) in dev.iter().enumerate() {
                (lpmi.add(40 + i * 2) as *mut u16).write_unaligned(*u);
            }
        }
    }
    1
}

/// # Safety
/// Same as `get_monitor_info_w`.
pub unsafe extern "win64" fn get_monitor_info_a(hmon: usize, lpmi: *mut u8) -> Bool {
    // SAFETY: same leading layout.
    unsafe { get_monitor_info_w(hmon, lpmi) }
}

/// # Safety
/// `enum_proc` is a valid `MONITORENUMPROC`.
pub unsafe extern "win64" fn enum_display_monitors(
    hdc: usize,
    _clip: *const Rect,
    enum_proc: usize,
    data: isize,
) -> Bool {
    if enum_proc == 0 {
        return 0;
    }
    let (w, h) = gui_lock().screen;
    let mut r = Rect::new(0, 0, w, h);
    type MonitorEnumProc = extern "win64" fn(usize, usize, *mut Rect, isize) -> Bool;
    let f: MonitorEnumProc = unsafe { std::mem::transmute(enum_proc) };
    f(PRIMARY_MONITOR, hdc, &mut r, data)
}

/// # Safety
/// `disp` points at writable `DISPLAY_DEVICEW` (840 bytes).
pub unsafe extern "win64" fn enum_display_devices_w(
    device: *const u16,
    dev_num: u32,
    disp: *mut u8,
    _flags: u32,
) -> Bool {
    if disp.is_null() || dev_num > 0 {
        return 0;
    }
    let cb = unsafe { (disp as *const u32).read_unaligned() };
    if cb < 840 {
        return 0;
    }
    let is_monitor = !device.is_null();
    let (name, desc, flags) = if is_monitor {
        ("\\\\.\\DISPLAY1\\Monitor0", "Generic PnP Monitor", 1u32)
    } else {
        ("\\\\.\\DISPLAY1", "Verdigris Display Adapter", 5u32)
    };
    unsafe {
        std::ptr::write_bytes(disp.add(4), 0, cb as usize - 4);
        let _ = k32::put_utf16(name, 32, disp.add(4).cast());
        let _ = k32::put_utf16(desc, 128, disp.add(68).cast());
        (disp.add(324) as *mut u32).write_unaligned(flags);
    }
    1
}

fn display_mode_valid(mode: u32) -> bool {
    mode == 0 || mode == u32::MAX || mode == u32::MAX - 1
}

/// # Safety
/// `devmode` points at `DEVMODEA`.
pub unsafe extern "win64" fn enum_display_settings_a(_dev: *const u8, mode: u32, devmode: *mut u8) -> Bool {
    if devmode.is_null() || !display_mode_valid(mode) {
        return 0;
    }
    let (w, h) = gui_lock().screen;
    // DEVMODEA: dmBitsPerPel at 104, dmPelsWidth at 108, dmPelsHeight at 112, dmDisplayFrequency at 120
    // SAFETY: caller's promise (`DEVMODEA` is 156 bytes).
    unsafe {
        (devmode.add(36) as *mut u16).write_unaligned(156);
        (devmode.add(40) as *mut u32).write_unaligned(0x005C_0000);
        (devmode.add(104) as *mut u32).write_unaligned(32);
        (devmode.add(108) as *mut u32).write_unaligned(w as u32);
        (devmode.add(112) as *mut u32).write_unaligned(h as u32);
        (devmode.add(120) as *mut u32).write_unaligned(60);
    }
    1
}

/// # Safety
/// `devmode` points at `DEVMODEW`.
pub unsafe extern "win64" fn enum_display_settings_w(_dev: *const u16, mode: u32, devmode: *mut u8) -> Bool {
    if devmode.is_null() || !display_mode_valid(mode) {
        return 0;
    }
    let (w, h) = gui_lock().screen;
    // DEVMODEW: dmSize at 68, dmFields at 72, dmBitsPerPel at 168, dmPelsWidth at 172, dmPelsHeight at 176, dmDisplayFrequency at 184
    // SAFETY: caller's promise (`DEVMODEW` is 220 bytes).
    unsafe {
        (devmode.add(68) as *mut u16).write_unaligned(220);
        (devmode.add(72) as *mut u32).write_unaligned(0x005C_0000);
        (devmode.add(168) as *mut u32).write_unaligned(32);
        (devmode.add(172) as *mut u32).write_unaligned(w as u32);
        (devmode.add(176) as *mut u32).write_unaligned(h as u32);
        (devmode.add(184) as *mut u32).write_unaligned(60);
    }
    1
}

/// # Safety
/// `devmode` points at `DEVMODEW`.
pub unsafe extern "win64" fn enum_display_settings_ex_w(
    dev: *const u16,
    mode: u32,
    devmode: *mut u8,
    _flags: u32,
) -> Bool {
    // SAFETY: caller's promise.
    unsafe { enum_display_settings_w(dev, mode, devmode) }
}

pub extern "win64" fn change_display_settings_ex_w(
    _dev: *const u16,
    _dm: *const u8,
    _hwnd: Hwnd,
    _flags: u32,
    _param: usize,
) -> i32 {
    0 // DISP_CHANGE_SUCCESSFUL
}

unsafe fn prop_key(key: usize, narrow: bool) -> Option<String> {
    if key == 0 {
        return None;
    }
    if key < 0x1_0000 {
        return Some(format!("#atom:{key:#x}"));
    }
    Some(unsafe {
        if narrow {
            gdi::narrow(key as *const u8, -1)
        } else {
            gdi::wide(key as *const u16, -1)
        }
    })
}

/// # Safety
/// `name` is an atom or valid C string.
pub unsafe extern "win64" fn get_prop_a(hwnd: Hwnd, name: *const u8) -> usize {
    let Some(k) = (unsafe { prop_key(name as usize, true) }) else { return 0 };
    gui_lock().win(hwnd).and_then(|w| w.props.get(&k).copied()).unwrap_or(0)
}

/// # Safety
/// `name` is an atom or valid UTF-16 string.
pub unsafe extern "win64" fn get_prop_w(hwnd: Hwnd, name: *const u16) -> usize {
    let Some(k) = (unsafe { prop_key(name as usize, false) }) else { return 0 };
    gui_lock().win(hwnd).and_then(|w| w.props.get(&k).copied()).unwrap_or(0)
}

/// # Safety
/// `name` is an atom or valid C string.
pub unsafe extern "win64" fn set_prop_a(hwnd: Hwnd, name: *const u8, data: usize) -> Bool {
    let Some(k) = (unsafe { prop_key(name as usize, true) }) else { return 0 };
    if let Some(w) = gui_lock().win(hwnd) {
        w.props.insert(k, data);
        1
    } else {
        0
    }
}

/// # Safety
/// `name` is an atom or valid UTF-16 string.
pub unsafe extern "win64" fn set_prop_w(hwnd: Hwnd, name: *const u16, data: usize) -> Bool {
    let Some(k) = (unsafe { prop_key(name as usize, false) }) else { return 0 };
    if let Some(w) = gui_lock().win(hwnd) {
        w.props.insert(k, data);
        1
    } else {
        0
    }
}

/// # Safety
/// `name` is an atom or valid UTF-16 string.
pub unsafe extern "win64" fn remove_prop_w(hwnd: Hwnd, name: *const u16) -> usize {
    let Some(k) = (unsafe { prop_key(name as usize, false) }) else { return 0 };
    gui_lock().win(hwnd).and_then(|w| w.props.remove(&k)).unwrap_or(0)
}

/// # Safety
/// `wp` points at `WINDOWPLACEMENT` (44 bytes).
pub unsafe extern "win64" fn get_window_placement(hwnd: Hwnd, wp: *mut u8) -> Bool {
    if wp.is_null() {
        return 0;
    }
    let mut g = gui_lock();
    let Some(w) = g.win(hwnd) else { return no_window() };
    let shown = if w.shown { 1u32 } else { 0u32 };
    let r = Rect::new(w.x, w.y, w.x + w.width, w.y + w.height);
    unsafe {
        std::ptr::write_bytes(wp, 0, 44);
        (wp as *mut u32).write_unaligned(44);
        (wp.add(8) as *mut u32).write_unaligned(shown);
        (wp.add(28) as *mut Rect).write_unaligned(r);
    }
    1
}

/// # Safety
/// `wp` points at readable `WINDOWPLACEMENT`.
pub unsafe extern "win64" fn set_window_placement(hwnd: Hwnd, wp: *const u8) -> Bool {
    if wp.is_null() {
        return 0;
    }
    let r = unsafe { (wp.add(28) as *const Rect).read_unaligned() };
    move_window(hwnd, r.left, r.top, (r.right - r.left).max(1), (r.bottom - r.top).max(1), 1);
    1
}

pub extern "win64" fn get_class_long_ptr_w(hwnd: Hwnd, index: i32) -> usize {
    let g = gui_lock();
    let Some(idx) = index_of(hwnd) else { return 0 };
    let Some(w) = g.windows.get(idx).and_then(Option::as_ref) else { return 0 };
    match index {
        -26 => g.classes.get(w.class).map_or(0, |c| c.style as usize),
        -10 => g.classes.get(w.class).map_or(0, |c| c.background),
        -24 => g.classes.get(w.class).map_or(0, |c| c.proc),
        _ => 0,
    }
}

/// # Safety
/// Pointer outputs are writable when non-null.
pub unsafe extern "win64" fn get_layered_window_attributes(
    hwnd: Hwnd,
    key: *mut u32,
    alpha: *mut u8,
    flags: *mut u32,
) -> Bool {
    let a = gui_lock().win(hwnd).map_or(255, |w| w.alpha);
    unsafe {
        if !key.is_null() { key.write_unaligned(0); }
        if !alpha.is_null() { alpha.write_unaligned(a); }
        if !flags.is_null() { flags.write_unaligned(2); }
    }
    1
}

pub extern "win64" fn set_layered_window_attributes(hwnd: Hwnd, _key: u32, alpha: u8, _flags: u32) -> Bool {
    if let Some(w) = gui_lock().win(hwnd) {
        w.alpha = alpha;
        1
    } else {
        0
    }
}

pub extern "win64" fn bring_window_to_top(hwnd: Hwnd) -> Bool {
    set_foreground_window(hwnd)
}

pub extern "win64" fn flash_window(_hwnd: Hwnd, _invert: Bool) -> Bool {
    1
}

pub extern "win64" fn window_from_point(_pt: u64) -> Hwnd {
    let g = gui_lock();
    if g.active != 0 {
        return g.active;
    }
    g.windows
        .iter()
        .enumerate()
        .find_map(|(i, w)| w.as_ref().map(|_| handle_of(i)))
        .unwrap_or(0)
}

/// # Safety
/// `pv` is valid for `action`.
pub unsafe extern "win64" fn system_parameters_info_w(
    action: u32,
    _param: u32,
    pv: *mut u8,
    _win_ini: u32,
) -> Bool {
    if action == 0x0030 && !pv.is_null() {
        // SPI_GETWORKAREA
        let (w, h) = gui_lock().screen;
        unsafe { (pv as *mut Rect).write_unaligned(Rect::new(0, 0, w, h)) };
    }
    1
}

pub extern "win64" fn create_icon_indirect(_info: *const u8) -> usize {
    1
}
pub extern "win64" fn destroy_icon(_icon: usize) -> Bool {
    1
}
pub extern "win64" fn load_image_w(
    _inst: usize,
    _name: usize,
    _kind: u32,
    _cx: i32,
    _cy: i32,
    _load: u32,
) -> usize {
    1
}

pub extern "win64" fn map_virtual_key_w(code: u32, map_type: u32) -> u32 {
    match map_type {
        0 | 1 | 3 => code,
        2 => match code {
            0x20..=0x5A => code,
            _ => 0,
        },
        _ => 0,
    }
}

/// # Safety
/// `buf` holds `cch` UTF-16 units.
#[allow(clippy::too_many_arguments)]
pub unsafe extern "win64" fn to_unicode(
    vk: u32,
    _scan: u32,
    key_state: *const u8,
    buf: *mut u16,
    cch: i32,
    _flags: u32,
) -> i32 {
    if buf.is_null() || cch <= 0 {
        return 0;
    }
    let shift = !key_state.is_null() && unsafe { *key_state.add(0x10) & 0x80 != 0 };
    let ch = match vk {
        0x41..=0x5A => {
            let v = vk as u8;
            Some(if shift { v } else { v.to_ascii_lowercase() } as u16)
        }
        0x30..=0x39 | 0x20 => Some(vk as u16),
        0x08 | 0x09 | 0x0D => Some(vk as u16),
        _ => None,
    };
    if let Some(u) = ch {
        unsafe { buf.write_unaligned(u) };
        1
    } else {
        0
    }
}

pub extern "win64" fn track_mouse_event(_lp_event_track: *mut u8) -> Bool {
    1
}

pub extern "win64" fn get_message_extra_info() -> isize {
    0
}

pub extern "win64" fn wait_message() -> Bool {
    sleep_for_events(now_ns() + 10_000_000);
    1
}

pub extern "win64" fn msg_wait_for_multiple_objects(
    count: u32,
    handles: *const isize,
    wait_all: Bool,
    millis: u32,
    _wake_mask: u32,
) -> u32 {
    if count > 0 && !handles.is_null() {
        return unsafe { crate::process::wait_for_multiple_objects(count, handles, wait_all, millis) };
    }
    {
        let g = gui_lock();
        if !g.queue.is_empty() || g.quit.is_some() || !g.timers.is_empty() {
            return 0;
        }
    }
    collect();
    if millis == u32::MAX {
        sleep_for_events(now_ns() + 10_000_000);
    } else if millis > 0 {
        sleep_for_events(now_ns() + u64::from(millis) * 1_000_000);
    }
    0
}

pub extern "win64" fn register_raw_input_devices(_devs: *const u8, _num: u32, _sz: u32) -> Bool {
    1
}

pub extern "win64" fn get_raw_input_data(
    _raw: usize,
    _cmd: u32,
    _data: *mut u8,
    size: *mut u32,
    _hdr_size: u32,
) -> u32 {
    if !size.is_null() {
        unsafe { size.write_unaligned(0) };
    }
    0
}

pub unsafe extern "win64" fn get_raw_input_device_list(
    _devs: *mut u8,
    num: *mut u32,
    _cb: u32,
) -> u32 {
    if !num.is_null() {
        unsafe { num.write_unaligned(0) };
    }
    0
}

pub extern "win64" fn get_raw_input_device_info_a(
    _dev: usize,
    _cmd: u32,
    _data: *mut u8,
    size: *mut u32,
) -> u32 {
    if !size.is_null() {
        unsafe { size.write_unaligned(0) };
    }
    0
}

pub extern "win64" fn register_device_notification_w(_rec: usize, _filter: *const u8, _flags: u32) -> usize {
    1
}
pub extern "win64" fn unregister_device_notification(_h: usize) -> Bool {
    1
}

pub extern "win64" fn open_clipboard(_hwnd: Hwnd) -> Bool {
    1
}
pub extern "win64" fn close_clipboard() -> Bool {
    1
}
pub extern "win64" fn empty_clipboard() -> Bool {
    let mut g = gui_lock();
    if let Some(old) = g.clipboard.take() {
        if old != 0 {
            unsafe { crate::process::release(old as *mut u8) };
        }
    }
    1
}
pub extern "win64" fn set_clipboard_data(_fmt: u32, mem: usize) -> usize {
    let mut g = gui_lock();
    g.clipboard = Some(mem);
    mem
}
pub extern "win64" fn get_clipboard_data(_fmt: u32) -> usize {
    gui_lock().clipboard.unwrap_or(0)
}

fn message_box(text: String, caption: String, kind: u32) -> i32 {
    let line = format!("MessageBox: {caption}: {text}\n");
    crate::console::write(1, line.as_bytes());
    match kind & 0xf {
        0 | 1 => 1,
        2 => 3,
        3 | 4 => 6,
        5 => 4,
        _ => 1,
    }
}

/// # Safety
/// `text` and `caption` are null or zero-ended UTF-16 strings.
pub unsafe extern "win64" fn message_box_w(_hwnd: Hwnd, text: *const u16, caption: *const u16, kind: u32) -> i32 {
    // SAFETY: caller's promise.
    unsafe { message_box(gdi::wide(text, -1), gdi::wide(caption, -1), kind) }
}

/// # Safety
/// `text` and `caption` are null or zero-ended C strings.
pub unsafe extern "win64" fn message_box_a(_hwnd: Hwnd, text: *const u8, caption: *const u8, kind: u32) -> i32 {
    // SAFETY: caller's promise.
    unsafe { message_box(gdi::narrow(text, -1), gdi::narrow(caption, -1), kind) }
}

// ---------------------------------------------------------------- rectangles

/// # Safety
/// `rect` is writable.
pub unsafe extern "win64" fn set_rect(rect: *mut Rect, left: i32, top: i32, right: i32, bottom: i32) -> Bool {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    unsafe { rect.write_unaligned(Rect::new(left, top, right, bottom)) };
    1
}

/// # Safety
/// `rect` is writable.
pub unsafe extern "win64" fn set_rect_empty(rect: *mut Rect) -> Bool {
    // SAFETY: caller's promise.
    unsafe { set_rect(rect, 0, 0, 0, 0) }
}

/// # Safety
/// `to` and `from` are valid RECT pointers.
pub unsafe extern "win64" fn copy_rect(to: *mut Rect, from: *const Rect) -> Bool {
    if to.is_null() || from.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    unsafe { to.write_unaligned(from.read_unaligned()) };
    1
}

/// # Safety
/// `rect` is valid.
pub unsafe extern "win64" fn offset_rect(rect: *mut Rect, dx: i32, dy: i32) -> Bool {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    unsafe {
        let r = rect.read_unaligned();
        rect.write_unaligned(Rect::new(r.left + dx, r.top + dy, r.right + dx, r.bottom + dy));
    }
    1
}

/// # Safety
/// `rect` is valid.
pub unsafe extern "win64" fn inflate_rect(rect: *mut Rect, dx: i32, dy: i32) -> Bool {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    unsafe {
        let r = rect.read_unaligned();
        rect.write_unaligned(Rect::new(r.left - dx, r.top - dy, r.right + dx, r.bottom + dy));
    }
    1
}

/// # Safety
/// `rect` is readable.
pub unsafe extern "win64" fn pt_in_rect(rect: *const Rect, point: u64) -> Bool {
    if rect.is_null() {
        return 0;
    }
    let (x, y) = (point as u32 as i32, (point >> 32) as u32 as i32);
    // SAFETY: caller's promise.
    let r = unsafe { rect.read_unaligned() };
    Bool::from(x >= r.left && x < r.right && y >= r.top && y < r.bottom)
}

/// # Safety
/// `rect` is readable.
pub unsafe extern "win64" fn is_rect_empty(rect: *const Rect) -> Bool {
    if rect.is_null() {
        return 1;
    }
    // SAFETY: caller's promise.
    Bool::from(unsafe { rect.read_unaligned() }.is_empty())
}

/// # Safety
/// `a` and `b` are readable.
pub unsafe extern "win64" fn equal_rect(a: *const Rect, b: *const Rect) -> Bool {
    if a.is_null() || b.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    Bool::from(unsafe { a.read_unaligned() == b.read_unaligned() })
}

/// # Safety
/// `out`, `a`, `b` are valid.
pub unsafe extern "win64" fn intersect_rect(out: *mut Rect, a: *const Rect, b: *const Rect) -> Bool {
    if out.is_null() || a.is_null() || b.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    unsafe {
        let r = a.read_unaligned().intersect(&b.read_unaligned());
        out.write_unaligned(r);
        Bool::from(!r.is_empty())
    }
}

/// # Safety
/// `out`, `a`, `b` are valid.
pub unsafe extern "win64" fn union_rect(out: *mut Rect, a: *const Rect, b: *const Rect) -> Bool {
    if out.is_null() || a.is_null() || b.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    unsafe {
        let r = a.read_unaligned().union(&b.read_unaligned());
        out.write_unaligned(r);
        Bool::from(!r.is_empty())
    }
}

pub extern "win64" fn set_process_dpi_aware() -> Bool {
    1
}

pub extern "win64" fn set_process_dpi_awareness_context(_ctx: isize) -> isize {
    1
}

pub extern "win64" fn get_dpi_for_window(_hwnd: Hwnd) -> u32 {
    96
}

pub extern "win64" fn get_system_metrics_for_dpi(index: i32, _dpi: u32) -> i32 {
    get_system_metrics(index)
}

pub extern "win64" fn enable_non_client_dpi_scaling(_hwnd: Hwnd) -> Bool {
    1
}

pub extern "win64" fn change_window_message_filter_ex(
    _hwnd: Hwnd,
    _msg: u32,
    _action: u32,
    _change: usize,
) -> Bool {
    1
}

pub extern "win64" fn get_dlg_item(_parent: Hwnd, id: i32) -> Hwnd {
    let g = gui_lock();
    for (idx, slot) in g.windows.iter().enumerate() {
        if let Some(w) = slot {
            if w.id == id as isize {
                return handle_of(idx);
            }
        }
    }
    0
}

unsafe fn skip_sz_or_ord(p: *const u16, end: *const u16) -> *const u16 {
    if p >= end {
        return end;
    }
    let first = p.read_unaligned();
    if first == 0 {
        p.add(1)
    } else if first == 0xFFFF {
        p.add(2).min(end)
    } else {
        let mut cur = p;
        while cur < end && cur.read_unaligned() != 0 {
            cur = cur.add(1);
        }
        cur.add(1).min(end)
    }
}

unsafe fn align4(p: *const u16) -> *const u16 {
    let addr = (p as usize + 3) & !3;
    addr as *const u16
}

unsafe fn parse_dlg_template(data: *const u8, size: usize) -> (u32, u32, i32, i32, Vec<(i32, i32, i32, i32, u32, isize)>) {
    if data.is_null() || size < 18 {
        return (0x10CF_0000, 0, 800, 600, Vec::new());
    }
    let end = data.add(size) as *const u16;
    let is_ex = (data.add(2) as *const u16).read_unaligned() == 0xFFFF;
    let (style, ex_style, count, cx, cy, mut cur): (u32, u32, usize, i32, i32, *const u16) = if is_ex && size >= 26 {
        let ex = (data.add(8) as *const u32).read_unaligned();
        let st = (data.add(12) as *const u32).read_unaligned();
        let cnt = (data.add(16) as *const u16).read_unaligned() as usize;
        let w = (data.add(22) as *const i16).read_unaligned() as i32;
        let h = (data.add(24) as *const i16).read_unaligned() as i32;
        (st, ex, cnt, (w * 3 / 2).max(320), (h * 3 / 2).max(200), data.add(26) as *const u16)
    } else {
        let st = (data as *const u32).read_unaligned();
        let ex = (data.add(4) as *const u32).read_unaligned();
        let cnt = (data.add(8) as *const u16).read_unaligned() as usize;
        let w = (data.add(14) as *const i16).read_unaligned() as i32;
        let h = (data.add(16) as *const i16).read_unaligned() as i32;
        (st, ex, cnt, (w * 3 / 2).max(320), (h * 3 / 2).max(200), data.add(18) as *const u16)
    };
    // menu, windowClass, title
    cur = skip_sz_or_ord(cur, end);
    cur = skip_sz_or_ord(cur, end);
    cur = skip_sz_or_ord(cur, end);
    // DS_SETFONT (0x40) | DS_SHELLFONT (0x48)
    if (style & 0x40) != 0 && cur < end {
        cur = cur.add(if is_ex { 3 } else { 1 }).min(end);
        cur = skip_sz_or_ord(cur, end);
    }
    let mut items = Vec::new();
    for _ in 0..count {
        cur = align4(cur);
        if is_ex {
            if (cur as *const u8).add(24) > (end as *const u8) { break; }
            let b = cur as *const u8;
            let ist = (b.add(8) as *const u32).read_unaligned();
            let ix = (b.add(12) as *const i16).read_unaligned() as i32;
            let iy = (b.add(14) as *const i16).read_unaligned() as i32;
            let iw = ((b.add(16) as *const i16).read_unaligned() as i32).max(1);
            let ih = ((b.add(18) as *const i16).read_unaligned() as i32).max(1);
            let iid = (b.add(20) as *const u32).read_unaligned() as i32 as isize;
            items.push((ix, iy, iw, ih, ist | WS_CHILD, iid));
            cur = b.add(24) as *const u16;
        } else {
            if (cur as *const u8).add(18) > (end as *const u8) { break; }
            let b = cur as *const u8;
            let ist = (b as *const u32).read_unaligned();
            let ix = (b.add(8) as *const i16).read_unaligned() as i32;
            let iy = (b.add(10) as *const i16).read_unaligned() as i32;
            let iw = ((b.add(12) as *const i16).read_unaligned() as i32).max(1);
            let ih = ((b.add(14) as *const i16).read_unaligned() as i32).max(1);
            let iid = (b.add(16) as *const i16).read_unaligned() as isize;
            items.push((ix, iy, iw, ih, ist | WS_CHILD, iid));
            cur = b.add(18) as *const u16;
        }
        cur = skip_sz_or_ord(cur, end); // windowClass
        cur = skip_sz_or_ord(cur, end); // title
        if cur < end {
            let extra = cur.read_unaligned() as usize;
            cur = ((cur.add(1) as *const u8).add(extra)) as *const u16;
        }
    }
    (style, ex_style, cx, cy, items)
}

pub unsafe extern "win64" fn create_dialog_param_w(
    h_inst: usize,
    template_name: *const u16,
    parent: Hwnd,
    dlg_proc: usize,
    init_param: Lparam,
) -> Hwnd {
    let hrsrc = crate::winextra::find_resource_w(h_inst, template_name as usize, 5);
    let (style, ex_style, width, height, items) = if hrsrc != 0 {
        let sz = crate::winextra::sizeof_resource(h_inst, hrsrc) as usize;
        let hmem = crate::winextra::load_resource(h_inst, hrsrc);
        let ptr = crate::winextra::lock_resource(hmem);
        unsafe { parse_dlg_template(ptr as *const u8, sz) }
    } else {
        (0x10CF_0000, 0, 800, 600, Vec::new())
    };

    let hwnd = {
        let mut g = gui_lock();
        let class_idx = if let Some(idx) = g.classes.iter().position(|c| c.name == "#32770") {
            idx
        } else {
            let idx = g.classes.len();
            g.classes.push(Class {
                name: "#32770".into(),
                proc: if dlg_proc != 0 { dlg_proc } else { def_window_proc_w as *const () as usize },
                style: 0,
                background: 0,
                window_extra: 64,
            });
            idx
        };
        let Some(index) = g.windows.iter().position(Option::is_none) else {
            return 0;
        };
        g.windows[index] = Some(Win {
            class: class_idx,
            proc: if dlg_proc != 0 { dlg_proc } else { def_window_proc_w as *const () as usize },
            style,
            ex_style,
            title: "Warframe".into(),
            x: 0,
            y: 0,
            width,
            height,
            display_id: None,
            pixels: vec![0; (width as usize) * (height as usize)],
            shown: false,
            invalid: Rect::EMPTY,
            erase: false,
            user_data: 0,
            id: 0,
            extra: vec![0; 64],
            enabled: true,
            last_press: None,
            props: HashMap::new(),
            alpha: 255,
        });
        let dlg_hwnd = handle_of(index);
        for (ix, iy, iw, ih, ist, iid) in items {
            if let Some(cidx) = g.windows.iter().position(Option::is_none) {
                g.windows[cidx] = Some(Win {
                    class: class_idx,
                    proc: def_window_proc_w as *const () as usize,
                    style: ist,
                    ex_style: 0,
                    title: String::new(),
                    x: ix,
                    y: iy,
                    width: iw,
                    height: ih,
                    display_id: None,
                    pixels: vec![0; (iw as usize) * (ih as usize)],
                    shown: true,
                    invalid: Rect::EMPTY,
                    erase: false,
                    user_data: 0,
                    id: iid,
                    extra: vec![0; 64],
                    enabled: true,
                    last_press: None,
                    props: HashMap::new(),
                    alpha: 255,
                });
            }
        }
        dlg_hwnd
    };

    let _ = parent;
    // WM_INITDIALOG = 0x0110
    send(hwnd, 0x0110, 0, init_param);
    if (style & WS_VISIBLE) != 0 {
        show(hwnd, 5);
    }
    hwnd
}
