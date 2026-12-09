//! user32: windows, messages and input, onto the window server
//! (`verdigris/DESIGN.md`, section 3).
//!
//! A top-level window is one window on the desktop, opened with
//! `window::OPEN` the first time the program shows it, and closed with
//! `window::DESTROY`. Its pixels are the surface the window server mapped
//! into this program, drawn in by `gdi.rs`; what changed is told to the
//! window server (`SYS_COMMIT`) when a device context is let go. The title
//! bar, the frame, the buttons and where the window sits are the desktop's:
//! to the program the window is its client area and nothing else, and its
//! screen coordinates are its own.
//!
//! Messages come from three places, as on Windows: those posted
//! (`PostMessage`, `PostQuitMessage`), those the window server told the
//! window of (a key, a click, the pointer, a resize, the close button),
//! and those made when the queue is otherwise empty: `WM_PAINT` for a
//! window with something to draw, `WM_TIMER` for a timer that is due. A
//! program waiting in `GetMessage` sleeps in the kernel until a window
//! hears something or the next timer is due; it never polls (but with
//! more than one window open it looks at each every ten milliseconds,
//! since a task can wait on one window at a time).
//!
//! Not here, and said so: child windows and the controls (`BUTTON`,
//! `EDIT`, ...), menus, dialogs, `MessageBox` as a window (it is logged and
//! answered with its first button), the clipboard, `WM_MOUSELEAVE`, more
//! than four top-level windows at once, anything about other programs'
//! windows.

use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;

use corrode_rt::abi::verdigris::{WINDOW, WINDOWS, WINDOW_SLOTS};
use corrode_rt::abi::window;
use corrode_rt::{call, delete, map_surface, now_ns, Message};

use crate::gdi::{self, Rect, Surf};
use crate::One;

type Hwnd = usize;
type Wparam = usize;
type Lparam = isize;
type Lresult = isize;
type Bool = i32;
type Proc = extern "win64" fn(Hwnd, u32, Wparam, Lparam) -> Lresult;

/// A window handle is this plus 16 for each of the program's windows.
const HWND_BASE: usize = 0x0001_0000;
const HWND_STEP: usize = 0x10;
/// The desktop window, which names no window of ours.
const DESKTOP: usize = 0x0001_ff00;

const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;
const ERROR_CANNOT_FIND_WND_CLASS: u32 = 1407;
const ERROR_INVALID_WINDOW_HANDLE: u32 = 1400;
const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;
const ERROR_CALL_NOT_IMPLEMENTED: u32 = 120;

// Window messages.
const WM_NULL: u32 = 0x0000;
const WM_CREATE: u32 = 0x0001;
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_ACTIVATE: u32 = 0x0006;
const WM_SETFOCUS: u32 = 0x0007;
const WM_KILLFOCUS: u32 = 0x0008;
const WM_PAINT: u32 = 0x000f;
const WM_CLOSE: u32 = 0x0010;
const WM_QUIT: u32 = 0x0012;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_SHOWWINDOW: u32 = 0x0018;
const WM_SETCURSOR: u32 = 0x0020;
const WM_MOUSEACTIVATE: u32 = 0x0021;
const WM_GETTEXT: u32 = 0x000d;
const WM_GETTEXTLENGTH: u32 = 0x000e;
const WM_SETTEXT: u32 = 0x000c;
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

// ---------------------------------------------------------------- state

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
    /// Where the window server's window is held and its number there, once
    /// shown.
    open: Option<(usize, u64)>,
    surf: Surf,
    shown: bool,
    invalid: Rect,
    erase: bool,
    user_data: isize,
    id: isize,
    extra: Vec<u8>,
    enabled: bool,
    /// The last press that could begin a double click: when, where, which.
    last_press: Option<(u64, i32, i32, u8)>,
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
    windows: [Option<Win>; WINDOW_SLOTS],
    queue: VecDeque<Msg>,
    timers: Vec<Timer>,
    quit: Option<i32>,
    focus: Hwnd,
    capture: Hwnd,
    active: Hwnd,
    keys: [bool; 256],
    held: u8,
    mouse: (i32, i32),
    /// The character the key just reported types, for `TranslateMessage`.
    typed: Option<(Hwnd, u32)>,
    screen: (i32, i32),
    cursors: i32,
    next_timer: usize,
}

static GUI: One<Gui> = One::new(Gui {
    classes: Vec::new(),
    windows: [const { None }; WINDOW_SLOTS],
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
    screen: (1024, 768),
    cursors: 0,
    next_timer: 0x1000,
});

fn gui() -> &'static mut Gui {
    // SAFETY: one thread. Nothing here holds a reference across a call into
    // the program's own code, which may call back in.
    unsafe { GUI.get() }
}

fn index_of(hwnd: Hwnd) -> Option<usize> {
    let offset = hwnd.checked_sub(HWND_BASE)?;
    (offset % HWND_STEP == 0 && offset / HWND_STEP < WINDOW_SLOTS).then_some(offset / HWND_STEP)
}

fn handle_of(index: usize) -> Hwnd {
    HWND_BASE + index * HWND_STEP
}

fn win(hwnd: Hwnd) -> Option<&'static mut Win> {
    gui().windows.get_mut(index_of(hwnd)?)?.as_mut()
}

/// The error for a handle that names no window of ours.
fn no_window() -> Bool {
    crate::set_last_error(ERROR_INVALID_WINDOW_HANDLE);
    0
}

fn pack(x: i32, y: i32) -> Lparam {
    (((y as u16 as u32) << 16) | x as u16 as u32) as i32 as Lparam
}

fn now_ms() -> u32 {
    (now_ns() / 1_000_000) as u32
}

// ---------------------------------------------------------------- calls into the program

fn send(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult {
    let Some(proc) = win(hwnd).map(|win| win.proc) else {
        return 0;
    };
    call_proc(proc, hwnd, message, wparam, lparam)
}

fn call_proc(proc: usize, hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult {
    if proc == 0 {
        return 0;
    }
    // SAFETY: the address the program gave as a window procedure: its own
    // code, called as Windows calls it.
    let proc: Proc = unsafe { core::mem::transmute(proc) };
    proc(hwnd, message, wparam, lparam)
}

// ---------------------------------------------------------------- classes

/// A class name, or the atom it was given as.
///
/// # Safety
/// `name` is a zero-ended string, or an atom (a value under 0x10000).
unsafe fn class_name(name: *const u16, narrow: bool) -> Option<String> {
    if (name as usize) < 0x10000 {
        let index = (name as usize).checked_sub(0xc000)?;
        return gui().classes.get(index).map(|class| class.name.clone());
    }
    // SAFETY: the caller's promise.
    Some(unsafe {
        if narrow {
            gdi::narrow(name as *const u8, -1)
        } else {
            gdi::wide(name, -1)
        }
    })
}

fn find_class(name: &str) -> Option<usize> {
    gui().classes.iter().position(|class| class.name.eq_ignore_ascii_case(name))
}

/// Register from a WNDCLASS's fields.
fn register(style: u32, proc: usize, window_extra: i32, background: usize, name: Option<String>) -> u16 {
    let Some(name) = name.filter(|name| !name.is_empty()) else {
        crate::set_last_error(ERROR_CANNOT_FIND_WND_CLASS);
        return 0;
    };
    if find_class(&name).is_some() {
        crate::set_last_error(ERROR_CLASS_ALREADY_EXISTS);
        return 0;
    }
    let classes = &mut gui().classes;
    classes.push(Class { name, proc, style, background, window_extra: window_extra.clamp(0, 4096) as usize });
    (0xc000 + classes.len() - 1) as u16
}

/// A WNDCLASS: style at 0, procedure at 8, window extra at 20, background
/// at 48, name at 64; the Ex form has a size first, so they are 4 on from
/// the style, and the name is at 64 as well.
unsafe fn read_class(wc: *const u8, ex: bool, narrow: bool) -> u16 {
    if wc.is_null() {
        return 0;
    }
    let at = if ex { 4 } else { 0 };
    // SAFETY: a WNDCLASS(EX) the program points at.
    unsafe {
        let style = (wc.add(at) as *const u32).read_unaligned();
        let proc = (wc.add(8) as *const usize).read_unaligned();
        let extra = (wc.add(20) as *const i32).read_unaligned();
        let background = (wc.add(48) as *const usize).read_unaligned();
        let name = (wc.add(64) as *const *const u16).read_unaligned();
        register(style, proc, extra, background, class_name(name, narrow))
    }
}

pub unsafe extern "win64" fn register_class_w(wc: *const u8) -> u16 {
    // SAFETY: as `read_class`.
    unsafe { read_class(wc, false, false) }
}

pub unsafe extern "win64" fn register_class_a(wc: *const u8) -> u16 {
    // SAFETY: as `read_class`.
    unsafe { read_class(wc, false, true) }
}

pub unsafe extern "win64" fn register_class_ex_w(wc: *const u8) -> u16 {
    // SAFETY: as `read_class`.
    unsafe { read_class(wc, true, false) }
}

pub unsafe extern "win64" fn register_class_ex_a(wc: *const u8) -> u16 {
    // SAFETY: as `read_class`.
    unsafe { read_class(wc, true, true) }
}

pub unsafe extern "win64" fn unregister_class_w(name: *const u16, _instance: usize) -> Bool {
    // SAFETY: a class name or atom, the program's own.
    let Some(name) = (unsafe { class_name(name, false) }) else {
        return 0;
    };
    let Some(index) = find_class(&name) else {
        return 0;
    };
    // The class stays in its place (an atom is its number); it only
    // stops having a name, and so being found.
    let used = gui().windows.iter().flatten().any(|win| win.class == index);
    if used {
        return 0;
    }
    gui().classes[index].name = String::new();
    1
}

// ---------------------------------------------------------------- creating windows

/// A window title for the desktop's title bar: the program's name, which
/// is also what the dock and the notifications call it by.
fn program_title() -> u64 {
    let mut buffer = [0u16; 260];
    // SAFETY: a buffer of 260 units.
    let len = unsafe { crate::system::get_module_file_name_w(0, buffer.as_mut_ptr(), 260) } as usize;
    let path = String::from_utf16_lossy(&buffer[..len.min(260)]);
    let name = path.rsplit(['\\', '/']).next().unwrap_or("");
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let mut bytes = [0u8; 8];
    for (slot, byte) in bytes.iter_mut().zip(stem.bytes().filter(|byte| (b' '..=b'~').contains(byte))) {
        *slot = byte;
    }
    u64::from_le_bytes(bytes)
}

/// Tell the window server what the title bar says after the program's name:
/// up to 24 bytes of ASCII.
fn set_subtitle(text: &str) {
    let mut bytes = [0u8; 24];
    for (slot, byte) in bytes.iter_mut().zip(text.chars().map(|c| if c.is_ascii() && !c.is_control() { c as u8 } else { b'?' })) {
        *slot = byte;
    }
    let word = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap_or([0; 8]));
    let _ = call(WINDOWS, Message::new(window::SUBTITLE, [word(0), word(8), word(16), 0]), None);
}

/// Open the desktop window behind a Windows window, if it has none yet.
/// What was asked for is clamped by the window server: the program is told
/// the size it got (`WM_SIZE`).
fn ensure_open(hwnd: Hwnd) -> bool {
    let Some(index) = index_of(hwnd) else {
        return false;
    };
    let Some(this) = gui().windows[index].as_mut() else {
        return false;
    };
    if this.open.is_some() {
        return true;
    }
    let slot = WINDOW + index;
    let flags = window::POINTER | if this.style & WS_THICKFRAME != 0 { window::RESIZABLE } else { 0 };
    let asked = Message::new(window::OPEN, [this.width as u64, this.height as u64, flags, program_title()]);
    let Ok(answer) = call(WINDOWS, asked, Some(slot)) else {
        return false;
    };
    let words = answer.message.words;
    if words[0] == 0 {
        return false;
    }
    let Ok(mapping) = map_surface(slot) else {
        return false;
    };
    let (old_w, old_h) = (this.width, this.height);
    this.width = words[0] as i32;
    this.height = words[1] as i32;
    this.open = Some((slot, words[2]));
    this.surf = Surf { base: mapping.address, stride: mapping.pitch as isize / 4, width: mapping.width as i32, height: mapping.height as i32 };
    let (screen_w, screen_h) = ((words[3] >> 32) as i32, words[3] as u32 as i32);
    if screen_w > 0 && screen_h > 0 {
        gui().screen = (screen_w, screen_h);
    }
    let title = this.title.clone();
    set_subtitle(&title);
    if (old_w, old_h) != (this.width, this.height) {
        let size = pack(this.width, this.height);
        send(hwnd, WM_SIZE, 0, size);
    }
    true
}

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
    // SAFETY: the program's own class name or atom.
    let Some(class_name) = (unsafe { class_name(class, narrow) }) else {
        crate::set_last_error(ERROR_CANNOT_FIND_WND_CLASS);
        return 0;
    };
    let Some(class) = find_class(&class_name) else {
        // The built-in controls are not here.
        crate::set_last_error(ERROR_CANNOT_FIND_WND_CLASS);
        return 0;
    };
    if style & WS_CHILD != 0 || parent != 0 {
        crate::set_last_error(ERROR_CALL_NOT_IMPLEMENTED);
        return 0;
    }
    let Some(index) = gui().windows.iter().position(Option::is_none) else {
        crate::set_last_error(ERROR_NOT_ENOUGH_MEMORY);
        return 0;
    };
    let (width, height) = (
        if width == CW_USEDEFAULT || width <= 0 { 640 } else { width },
        if height == CW_USEDEFAULT || height <= 0 { 400 } else { height },
    );
    let (proc, extra) = (gui().classes[class].proc, gui().classes[class].window_extra);
    gui().windows[index] = Some(Win {
        class,
        proc,
        style,
        ex_style,
        title: name.clone(),
        x: if x == CW_USEDEFAULT { 0 } else { x },
        y: if y == CW_USEDEFAULT { 0 } else { y },
        width,
        height,
        open: None,
        surf: Surf::NONE,
        shown: false,
        invalid: Rect::EMPTY,
        erase: false,
        user_data: 0,
        id: menu as isize,
        extra: alloc::vec![0; extra],
        enabled: true,
        last_press: None,
    });
    let hwnd = handle_of(index);
    // CREATESTRUCT: parameter at 0, instance at 8, menu at 16, parent at
    // 24, size and place at 32, style at 48, name at 56, class at 64,
    // extended style at 72.
    let name_units: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let class_units: Vec<u16> = class_name.encode_utf16().chain(Some(0)).collect();
    let mut creation = [0u8; 80];
    let put = |creation: &mut [u8; 80], at: usize, bytes: &[u8]| creation[at..at + bytes.len()].copy_from_slice(bytes);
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
    // Windows says what size the client is as the window is made.
    if win(hwnd).is_some() {
        send(hwnd, WM_SIZE, 0, pack(width, height));
    }
    if style & WS_VISIBLE != 0 {
        show(hwnd, 5);
    }
    hwnd
}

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
    // SAFETY: the program's own strings.
    unsafe { create_window(ex_style, class, gdi::wide(name, -1), style, x, y, width, height, parent, menu, instance, param, false) }
}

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
    // SAFETY: the program's own strings.
    unsafe {
        create_window(ex_style, class as *const u16, gdi::narrow(name, -1), style, x, y, width, height, parent, menu, instance, param, true)
    }
}

/// Show a window, as `ShowWindow`: whether it was shown before.
fn show(hwnd: Hwnd, command: i32) -> Bool {
    let Some(was) = win(hwnd).map(|win| win.shown) else {
        return no_window();
    };
    if command == 0 {
        // The desktop has no hiding a window; it is only not drawn to.
        if let Some(win) = win(hwnd) {
            win.shown = false;
        }
        if was {
            send(hwnd, WM_SHOWWINDOW, 0, 0);
        }
        return was as Bool;
    }
    if !was {
        ensure_open(hwnd);
        if let Some(win) = win(hwnd) {
            win.shown = true;
            win.invalid = Rect::new(0, 0, win.width, win.height);
            win.erase = true;
        }
        send(hwnd, WM_SHOWWINDOW, 1, 0);
    }
    was as Bool
}

pub extern "win64" fn show_window(hwnd: Hwnd, command: i32) -> Bool {
    show(hwnd, command)
}

/// Tear a window down: its program hears `WM_DESTROY` and `WM_NCDESTROY`,
/// and the desktop's window goes.
fn destroy(hwnd: Hwnd, tell: bool) -> Bool {
    let Some(index) = index_of(hwnd) else {
        return no_window();
    };
    if gui().windows[index].is_none() {
        return no_window();
    }
    if tell {
        send(hwnd, WM_DESTROY, 0, 0);
        send(hwnd, WM_NCDESTROY, 0, 0);
    }
    let gui = gui();
    gui.timers.retain(|timer| timer.hwnd != hwnd);
    gui.queue.retain(|msg| msg.hwnd != hwnd);
    for held in [&mut gui.focus, &mut gui.capture, &mut gui.active] {
        if *held == hwnd {
            *held = 0;
        }
    }
    if let Some(Win { open: Some((slot, number)), .. }) = gui.windows[index].take() {
        let _ = call(WINDOWS, Message::new(window::DESTROY, [number, 0, 0, 0]), None);
        let _ = delete(slot);
    }
    1
}

pub extern "win64" fn destroy_window(hwnd: Hwnd) -> Bool {
    destroy(hwnd, true)
}

// ---------------------------------------------------------------- messages

/// Turn what the window server told window `index` into messages.
fn translate(index: usize, label: u64, words: [u64; 4]) {
    let hwnd = handle_of(index);
    let time = now_ms();
    let gui = gui();
    let post = |gui: &mut Gui, message: u32, wparam: Wparam, lparam: Lparam| {
        gui.queue.push_back(Msg { hwnd, message, wparam, lparam, time, x: gui.mouse.0, y: gui.mouse.1 });
    };
    let modifiers = |gui: &Gui| {
        (if gui.keys[0x10] { 0x4 } else { 0 }) | (if gui.keys[0x11] { 0x8 } else { 0 })
    };
    match label {
        window::KEY => {
            let (key, pressed, ch, flags) = (words[0] as u8, words[1] != 0, words[2] as u32, words[3] as u8);
            let vk = virtual_key(key);
            if vk == 0 {
                return;
            }
            gui.keys[vk as usize] = pressed;
            // The two shifts, controls and alts are each one key to a program that asks
            // only for the generic one; the specific ones follow as well.
            let alt = flags & 4 != 0 || vk == 0x12;
            let message = match (pressed, alt) {
                (true, false) => WM_KEYDOWN,
                (false, false) => WM_KEYUP,
                (true, true) => WM_SYSKEYDOWN,
                (false, true) => WM_SYSKEYUP,
            };
            let extended = (key & 0x80 != 0) as isize;
            let mut lparam = 1 | ((key & 0x7f) as isize) << 16 | extended << 24;
            if alt {
                lparam |= 1 << 29;
            }
            if !pressed {
                lparam |= 1 << 30 | 1 << 31;
            }
            post(gui, message, vk as usize, lparam);
            // Remember what the key types, for TranslateMessage.
            let typed = match (pressed, key, ch) {
                (true, 0x1c | 0x80 | 0x9c, _) => Some(0x0d),
                (true, 0x0e, _) => Some(0x08),
                (true, 0x0f, _) => Some(0x09),
                (true, 0x01, _) => Some(0x1b),
                (true, _, ch) if ch != 0 && ch != 0x0a => Some(ch),
                _ => None,
            };
            gui.typed = typed.map(|ch| (hwnd, ch));
        }
        window::BUTTON => {
            let (x, y, held) = (words[0] as i64 as i32, words[1] as i64 as i32, words[2] as u8 & 7);
            gui.mouse = (x, y);
            let changed = held ^ gui.held;
            gui.held = held;
            let flags = |gui: &Gui, held: u8| {
                (if held & 1 != 0 { 0x1 } else { 0 })
                    | (if held & 2 != 0 { 0x2 } else { 0 })
                    | (if held & 4 != 0 { 0x10 } else { 0 })
                    | modifiers(gui)
            };
            let wparam = flags(gui, held) as usize;
            for (bit, down, up) in [(1u8, 0x201u32, 0x202u32), (2, 0x204, 0x205), (4, 0x207, 0x208)] {
                if changed & bit == 0 {
                    continue;
                }
                if held & bit != 0 {
                    // A second press at the same place soon enough is a
                    // double click, if the class takes them.
                    let wants = win(hwnd).is_some_and(|win| gui_class_style(win) & CS_DBLCLKS != 0);
                    let double = wants
                        && win(hwnd).and_then(|win| win.last_press).is_some_and(|(at, px, py, button)| {
                            button == bit && time_of(at) && (px - x).abs() <= 4 && (py - y).abs() <= 4
                        });
                    if let Some(win) = win(hwnd) {
                        win.last_press = if double { None } else { Some((now_ns(), x, y, bit)) };
                    }
                    post(gui, if double { down + 2 } else { down }, wparam, pack(x, y));
                } else {
                    post(gui, up, wparam, pack(x, y));
                }
            }
        }
        window::MOTION => {
            let (x, y, held) = (words[0] as i64 as i32, words[1] as i64 as i32, words[2] as u8 & 7);
            // `held` here is what is down now, a press included; whether a
            // button just went down is for the button event to say, against
            // what it last saw.
            gui.mouse = (x, y);
            let wparam = (if held & 1 != 0 { 0x1 } else { 0 })
                | (if held & 2 != 0 { 0x2 } else { 0 })
                | (if held & 4 != 0 { 0x10 } else { 0 })
                | modifiers(gui);
            post(gui, WM_MOUSEMOVE, wparam as usize, pack(x, y));
        }
        window::SCROLL => {
            let (notches, x, y) = (words[0] as i64 as i32, words[1] as i64 as i32, words[2] as i64 as i32);
            gui.mouse = (x, y);
            // Toward the person is positive here and down; Windows counts
            // the wheel turned away from the person as positive.
            let delta = (-notches * 120) as i16 as u16 as usize;
            post(gui, WM_MOUSEWHEEL, delta << 16 | modifiers(gui) as usize, pack(x, y));
        }
        window::FOCUS => {
            if words[0] != 0 {
                gui.focus = hwnd;
                gui.active = hwnd;
                post(gui, WM_ACTIVATE, 1, 0);
                post(gui, WM_SETFOCUS, 0, 0);
            } else {
                if gui.focus == hwnd {
                    gui.focus = 0;
                }
                post(gui, WM_KILLFOCUS, 0, 0);
                post(gui, WM_ACTIVATE, 0, 0);
                // Keys held when the keyboard went are no longer.
                gui.keys = [false; 256];
            }
        }
        window::RESIZE => {
            let (width, height) = (words[0] as i32, words[1] as i32);
            if let Some(this) = win(hwnd) {
                this.width = width;
                this.height = height;
                // The same mapping, its rows now `width` pixels apart.
                this.surf.stride = width as isize;
                this.surf.width = width;
                this.surf.height = height;
                this.invalid = Rect::new(0, 0, width, height);
                this.erase = true;
                gdi::retarget(hwnd, this.surf);
            }
            post(gui, WM_SIZE, 0, pack(width, height));
        }
        window::CLOSE => post(gui, WM_CLOSE, 0, 0),
        _ => {}
    }
}

fn gui_class_style(win: &Win) -> u32 {
    gui().classes.get(win.class).map_or(0, |class| class.style)
}

/// Whether `at` (a monotonic nanosecond) is within the double-click time.
fn time_of(at: u64) -> bool {
    now_ns().saturating_sub(at) <= 500_000_000
}

/// Take everything the windows have heard, without waiting.
fn collect() {
    for index in 0..WINDOW_SLOTS {
        loop {
            let Some(slot) = gui().windows[index].as_ref().and_then(|win| win.open).map(|(slot, _)| slot) else {
                break;
            };
            match corrode_rt::wait(slot, 0) {
                Ok(Some(event)) => translate(index, event.label, event.words),
                _ => break,
            }
        }
    }
}

/// Commit what contexts let go of late have drawn, so it is on the screen
/// before the program sleeps.
fn flush() {
    for (hwnd, dirty) in gdi::take_all_dirty() {
        commit(hwnd, dirty);
    }
}

fn commit(hwnd: Hwnd, rect: Rect) {
    let Some(Some((slot, _))) = win(hwnd).map(|win| win.open) else {
        return;
    };
    if !rect.is_empty() {
        let _ = corrode_rt::commit(slot, rect.left, rect.top, rect.width() as u32, rect.height() as u32);
    }
}

impl Rect {
    fn width(&self) -> i32 {
        self.right - self.left
    }

    fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Wait until a window hears something or `deadline` (a monotonic
/// nanosecond) comes.
fn sleep_for_events(deadline: u64) {
    flush();
    let open: Vec<usize> = gui().windows.iter().flatten().filter_map(|win| win.open.map(|(slot, _)| slot)).collect();
    match open.as_slice() {
        [] => corrode_rt::sleep_until(deadline.min(now_ns() + 50_000_000)),
        [slot] => {
            let index = slot - WINDOW;
            if let Ok(Some(event)) = corrode_rt::wait(*slot, deadline) {
                translate(index, event.label, event.words);
            }
        }
        // More than one: a task waits on one window at a time. Looked at in
        // turn, a hundredth of a second apart.
        _ => corrode_rt::sleep_until(deadline.min(now_ns() + 10_000_000)),
    }
}

fn matches_filter(msg: &Msg, hwnd: Hwnd, low: u32, high: u32) -> bool {
    (hwnd == 0 || msg.hwnd == hwnd) && (low == 0 && high == 0 || (low..=high).contains(&msg.message))
}

/// The next message for `hwnd` (any, if 0) between `low` and `high` (any,
/// if both 0). With `wait`, sleeps until there is one.
fn next_message(hwnd: Hwnd, low: u32, high: u32, remove: bool, wait: bool) -> Option<Msg> {
    loop {
        collect();
        let gui = gui();
        if let Some(at) = gui.queue.iter().position(|msg| matches_filter(msg, hwnd, low, high)) {
            return if remove { gui.queue.remove(at) } else { gui.queue.get(at).copied() };
        }
        if let Some(code) = gui.quit {
            if low == 0 && high == 0 || (low..=high).contains(&WM_QUIT) {
                if remove {
                    gui.quit = None;
                }
                return Some(Msg { hwnd: 0, message: WM_QUIT, wparam: code as usize, lparam: 0, time: now_ms(), x: 0, y: 0 });
            }
        }
        // Something to paint: only when nothing else is waiting.
        let painting = (0..WINDOW_SLOTS).find(|index| {
            gui.windows[*index].as_ref().is_some_and(|win| win.shown && !win.invalid.is_empty())
                && (hwnd == 0 || handle_of(*index) == hwnd)
        });
        if let (Some(index), true) = (painting, low == 0 && high == 0 || (low..=high).contains(&WM_PAINT)) {
            return Some(Msg { hwnd: handle_of(index), message: WM_PAINT, wparam: 0, lparam: 0, time: now_ms(), x: 0, y: 0 });
        }
        let now = now_ns();
        let due = gui.timers.iter().position(|timer| timer.next <= now && (hwnd == 0 || timer.hwnd == hwnd));
        if let (Some(at), true) = (due, low == 0 && high == 0 || (low..=high).contains(&WM_TIMER)) {
            let timer = &mut gui.timers[at];
            let msg = Msg { hwnd: timer.hwnd, message: WM_TIMER, wparam: timer.id, lparam: timer.proc as isize, time: now_ms(), x: 0, y: 0 };
            if remove {
                // Next time from now, so a program that falls behind is
                // not flooded with the ones it missed.
                timer.next = now + timer.every;
            }
            return Some(msg);
        }
        if !wait {
            flush();
            return None;
        }
        let deadline = gui.timers.iter().map(|timer| timer.next).min().unwrap_or(u64::MAX);
        sleep_for_events(deadline);
    }
}

fn write_msg(out: *mut u8, msg: &Msg) {
    // SAFETY: a MSG the program points at: window at 0, message at 8,
    // parameters at 16 and 24, time at 32, point at 36.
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

fn read_msg(msg: *const u8) -> Msg {
    // SAFETY: as `write_msg`.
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

pub extern "win64" fn get_message_w(out: *mut u8, hwnd: Hwnd, low: u32, high: u32) -> Bool {
    if out.is_null() {
        return -1;
    }
    match next_message(hwnd, low, high, true, true) {
        Some(msg) => {
            write_msg(out, &msg);
            (msg.message != WM_QUIT) as Bool
        }
        None => -1,
    }
}

pub extern "win64" fn peek_message_w(out: *mut u8, hwnd: Hwnd, low: u32, high: u32, flags: u32) -> Bool {
    if out.is_null() {
        return 0;
    }
    match next_message(hwnd, low, high, flags & 1 != 0, false) {
        Some(msg) => {
            write_msg(out, &msg);
            1
        }
        None => 0,
    }
}

pub extern "win64" fn translate_message(msg: *const u8) -> Bool {
    if msg.is_null() {
        return 0;
    }
    let msg = read_msg(msg);
    if !matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
        return 0;
    }
    let gui = gui();
    match gui.typed.take() {
        Some((hwnd, ch)) if hwnd == msg.hwnd => {
            // Before anything else waiting, as `TranslateMessage` puts it.
            let message = if msg.message == WM_SYSKEYDOWN { WM_CHAR + 2 } else { WM_CHAR };
            gui.queue.push_front(Msg { message, wparam: ch as usize, lparam: msg.lparam & 0x3fff_ffff, ..msg });
            1
        }
        _ => 0,
    }
}

pub extern "win64" fn dispatch_message_w(msg: *const u8) -> Lresult {
    if msg.is_null() {
        return 0;
    }
    let msg = read_msg(msg);
    if msg.message == WM_TIMER && msg.lparam != 0 {
        return call_proc(msg.lparam as usize, msg.hwnd, WM_TIMER, msg.wparam, now_ms() as isize);
    }
    if msg.message == WM_PAINT && win(msg.hwnd).is_some() {
        return send(msg.hwnd, WM_PAINT, 0, 0);
    }
    send(msg.hwnd, msg.message, msg.wparam, msg.lparam)
}

pub extern "win64" fn post_message_w(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Bool {
    if hwnd != 0 && win(hwnd).is_none() {
        return no_window();
    }
    gui().queue.push_back(Msg { hwnd, message, wparam, lparam, time: now_ms(), x: 0, y: 0 });
    1
}

pub extern "win64" fn send_message_w(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult {
    send(hwnd, message, wparam, lparam)
}

pub extern "win64" fn post_quit_message(code: i32) {
    gui().quit = Some(code);
}

pub extern "win64" fn call_window_proc_w(proc: usize, hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult {
    call_proc(proc, hwnd, message, wparam, lparam)
}

pub extern "win64" fn def_window_proc_w(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult {
    match message {
        WM_CLOSE => {
            destroy(hwnd, true);
            0
        }
        WM_PAINT => {
            // Nothing drawn, and so nothing left to draw.
            if let Some(win) = win(hwnd) {
                win.invalid = Rect::EMPTY;
            }
            0
        }
        WM_ERASEBKGND => {
            let Some(class) = win(hwnd).map(|win| win.class) else {
                return 0;
            };
            let (brush, width, height) = (gui().classes[class].background, win(hwnd).map_or(0, |w| w.width), win(hwnd).map_or(0, |w| w.height));
            if gdi::brush_pixel(brush).is_some() {
                gdi::fill_rect(wparam, Rect::new(0, 0, width, height), brush);
            }
            1
        }
        WM_NCCREATE | WM_NCACTIVATE | WM_MOUSEACTIVATE => 1,
        WM_NCHITTEST => 1,
        WM_SETCURSOR => 0,
        WM_SETTEXT => {
            // SAFETY: a zero-ended string the sender gave.
            let text = unsafe { gdi::wide(lparam as *const u16, -1) };
            set_text(hwnd, text);
            1
        }
        WM_GETTEXTLENGTH => win(hwnd).map_or(0, |win| win.title.encode_utf16().count() as isize),
        WM_GETTEXT => {
            let Some(title) = win(hwnd).map(|win| win.title.clone()) else {
                return 0;
            };
            // SAFETY: `wparam` units of the sender's buffer.
            unsafe { copy_text(&title, lparam as *mut u16, wparam as i32) as isize }
        }
        WM_SYSCOMMAND | WM_NULL => 0,
        _ => 0,
    }
}

pub extern "win64" fn def_window_proc_a(hwnd: Hwnd, message: u32, wparam: Wparam, lparam: Lparam) -> Lresult {
    // Text messages carry narrow text in this form; the rest are the same.
    match message {
        WM_SETTEXT => {
            // SAFETY: a zero-ended string the sender gave.
            let text = unsafe { gdi::narrow(lparam as *const u8, -1) };
            set_text(hwnd, text);
            1
        }
        WM_GETTEXT => {
            let Some(title) = win(hwnd).map(|win| win.title.clone()) else {
                return 0;
            };
            let bytes = title.as_bytes();
            let room = wparam.saturating_sub(1);
            let len = bytes.len().min(room);
            if wparam > 0 {
                // SAFETY: `wparam` bytes of the sender's buffer.
                unsafe {
                    core::ptr::copy_nonoverlapping(bytes.as_ptr(), lparam as *mut u8, len);
                    (lparam as *mut u8).add(len).write(0);
                }
            }
            len as isize
        }
        _ => def_window_proc_w(hwnd, message, wparam, lparam),
    }
}

/// Copy `text` into a buffer of `room` units, zero-ended: how many it took.
///
/// # Safety
/// `out` has room for `room` units.
unsafe fn copy_text(text: &str, out: *mut u16, room: i32) -> i32 {
    if out.is_null() || room <= 0 {
        return 0;
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let len = units.len().min(room as usize - 1);
    // SAFETY: the caller's promise.
    unsafe {
        core::ptr::copy_nonoverlapping(units.as_ptr(), out, len);
        out.add(len).write(0);
    }
    len as i32
}

fn set_text(hwnd: Hwnd, text: String) {
    let Some(win) = win(hwnd) else {
        return;
    };
    win.title = text.clone();
    if win.open.is_some() {
        set_subtitle(&text);
    }
}

// ---------------------------------------------------------------- painting

pub unsafe extern "win64" fn begin_paint(hwnd: Hwnd, ps: *mut u8) -> usize {
    let Some(this) = win(hwnd) else {
        no_window();
        return 0;
    };
    if ps.is_null() {
        return 0;
    }
    let client = Rect::new(0, 0, this.width, this.height);
    let rect = this.invalid.intersect(&client);
    let (surf, erase) = (this.surf, core::mem::take(&mut this.erase));
    this.invalid = Rect::EMPTY;
    let hdc = gdi::window_dc(hwnd, surf, rect);
    // The background is erased first when something asked for it; a program
    // that does not handle `WM_ERASEBKGND` has the class's brush put there.
    let mut erased = true;
    if erase && !rect.is_empty() {
        erased = send(hwnd, WM_ERASEBKGND, hdc, 0) != 0;
    }
    // PAINTSTRUCT: context at 0, erase at 8, the rectangle at 12.
    // SAFETY: a PAINTSTRUCT the program points at, 72 bytes.
    unsafe {
        core::ptr::write_bytes(ps, 0, 72);
        (ps as *mut usize).write_unaligned(hdc);
        (ps.add(8) as *mut i32).write_unaligned(!erased as i32);
        (ps.add(12) as *mut Rect).write_unaligned(rect);
    }
    hdc
}

pub unsafe extern "win64" fn end_paint(hwnd: Hwnd, ps: *const u8) -> Bool {
    if ps.is_null() {
        return 0;
    }
    // SAFETY: the PAINTSTRUCT `BeginPaint` filled.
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
    if hwnd == 0 {
        // The screen: its size, and nothing to draw in.
        let (width, height) = gui().screen;
        return gdi::window_dc(0, Surf { base: core::ptr::null_mut(), stride: 0, width, height }, Rect::EMPTY);
    }
    let Some(this) = win(hwnd) else {
        no_window();
        return 0;
    };
    let client = Rect::new(0, 0, this.width, this.height);
    gdi::window_dc(hwnd, this.surf, client)
}

pub extern "win64" fn release_dc(hwnd: Hwnd, hdc: usize) -> Bool {
    release(hwnd, hdc)
}

pub unsafe extern "win64" fn invalidate_rect(hwnd: Hwnd, rect: *const Rect, erase: Bool) -> Bool {
    let targets: Vec<Hwnd> = if hwnd == 0 {
        (0..WINDOW_SLOTS).map(handle_of).collect()
    } else {
        alloc::vec![hwnd]
    };
    for target in targets {
        let Some(this) = win(target) else {
            if hwnd != 0 {
                return no_window();
            }
            continue;
        };
        let client = Rect::new(0, 0, this.width, this.height);
        // SAFETY: a RECT the program points at, or null for all of it.
        let area = if rect.is_null() { client } else { unsafe { rect.read_unaligned() }.intersect(&client) };
        this.invalid = this.invalid.union(&area);
        this.erase |= erase != 0;
    }
    1
}

pub unsafe extern "win64" fn validate_rect(hwnd: Hwnd, rect: *const Rect) -> Bool {
    let Some(this) = win(hwnd) else {
        return no_window();
    };
    // A part cannot be taken out of one rectangle; all of it is, if the
    // part is all there was.
    // SAFETY: a RECT the program points at, or null for all of it.
    let part = if rect.is_null() { None } else { Some(unsafe { rect.read_unaligned() }) };
    if part.is_none_or(|part| part.intersect(&this.invalid) == this.invalid) {
        this.invalid = Rect::EMPTY;
    }
    1
}

pub extern "win64" fn update_window(hwnd: Hwnd) -> Bool {
    let Some(this) = win(hwnd) else {
        return no_window();
    };
    if this.shown && !this.invalid.is_empty() {
        send(hwnd, WM_PAINT, 0, 0);
    }
    1
}

pub unsafe extern "win64" fn redraw_window(hwnd: Hwnd, rect: *const Rect, _region: usize, flags: u32) -> Bool {
    // RDW_INVALIDATE (1), RDW_ERASE (4), RDW_UPDATENOW (0x100).
    if flags & 1 != 0 {
        // SAFETY: as `invalidate_rect`.
        unsafe { invalidate_rect(hwnd, rect, (flags & 4 != 0) as Bool) };
    }
    if flags & 0x100 != 0 {
        update_window(hwnd);
    }
    1
}

pub unsafe extern "win64" fn get_update_rect(hwnd: Hwnd, out: *mut Rect, _erase: Bool) -> Bool {
    let Some(this) = win(hwnd) else {
        return no_window();
    };
    if !out.is_null() {
        // SAFETY: a RECT the program points at.
        unsafe { out.write_unaligned(this.invalid) };
    }
    (!this.invalid.is_empty()) as Bool
}

pub unsafe extern "win64" fn fill_rect(hdc: usize, rect: *const Rect, brush: usize) -> i32 {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: a RECT the program points at.
    gdi::fill_rect(hdc, unsafe { rect.read_unaligned() }, brush) as i32
}

pub unsafe extern "win64" fn frame_rect(hdc: usize, rect: *const Rect, brush: usize) -> i32 {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: a RECT the program points at.
    gdi::frame_rect(hdc, unsafe { rect.read_unaligned() }, brush) as i32
}

pub unsafe extern "win64" fn draw_text_w(hdc: usize, text: *const u16, count: i32, rect: *mut Rect, flags: u32) -> i32 {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: the program's string and RECT.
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

pub unsafe extern "win64" fn draw_text_a(hdc: usize, text: *const u8, count: i32, rect: *mut Rect, flags: u32) -> i32 {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: the program's string and RECT.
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

// ---------------------------------------------------------------- the window, asked about

pub unsafe extern "win64" fn get_client_rect(hwnd: Hwnd, out: *mut Rect) -> Bool {
    let Some(this) = win(hwnd) else {
        return no_window();
    };
    if out.is_null() {
        return 0;
    }
    // SAFETY: a RECT the program points at.
    unsafe { out.write_unaligned(Rect::new(0, 0, this.width, this.height)) };
    1
}

pub unsafe extern "win64" fn get_window_rect(hwnd: Hwnd, out: *mut Rect) -> Bool {
    let Some(this) = win(hwnd) else {
        return no_window();
    };
    if out.is_null() {
        return 0;
    }
    // SAFETY: a RECT the program points at.
    unsafe { out.write_unaligned(Rect::new(this.x, this.y, this.x + this.width, this.y + this.height)) };
    1
}

/// Where the program is told the window is, and not more: the desktop puts
/// it, and the person moves it. A request for a size is not one the desktop
/// takes (only the person resizes a window), so it is answered as done and
/// the size stays what it is, which `WM_SIZE` says.
pub extern "win64" fn move_window(hwnd: Hwnd, x: i32, y: i32, _width: i32, _height: i32, _repaint: Bool) -> Bool {
    let Some(this) = win(hwnd) else {
        return no_window();
    };
    (this.x, this.y) = (x, y);
    1
}

pub extern "win64" fn set_window_pos(hwnd: Hwnd, _after: usize, x: i32, y: i32, _width: i32, _height: i32, flags: u32) -> Bool {
    // SWP_NOMOVE is 2.
    if flags & 2 != 0 {
        return win(hwnd).is_some() as Bool;
    }
    move_window(hwnd, x, y, 0, 0, 0)
}

pub extern "win64" fn is_window(hwnd: Hwnd) -> Bool {
    win(hwnd).is_some() as Bool
}

pub extern "win64" fn is_window_visible(hwnd: Hwnd) -> Bool {
    win(hwnd).is_some_and(|win| win.shown) as Bool
}

pub extern "win64" fn is_window_enabled(hwnd: Hwnd) -> Bool {
    win(hwnd).is_some_and(|win| win.enabled) as Bool
}

pub extern "win64" fn enable_window(hwnd: Hwnd, enable: Bool) -> Bool {
    match win(hwnd) {
        Some(win) => core::mem::replace(&mut win.enabled, enable != 0) as Bool ^ 1,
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
    gui().focus
}

pub extern "win64" fn set_focus(hwnd: Hwnd) -> Hwnd {
    if win(hwnd).is_none() {
        return 0;
    }
    core::mem::replace(&mut gui().focus, hwnd)
}

pub extern "win64" fn get_active_window() -> Hwnd {
    gui().active
}

pub extern "win64" fn set_active_window(hwnd: Hwnd) -> Hwnd {
    if win(hwnd).is_none() {
        return 0;
    }
    core::mem::replace(&mut gui().active, hwnd)
}

pub extern "win64" fn set_foreground_window(hwnd: Hwnd) -> Bool {
    win(hwnd).is_some() as Bool
}

pub extern "win64" fn set_capture(hwnd: Hwnd) -> Hwnd {
    core::mem::replace(&mut gui().capture, hwnd)
}

pub extern "win64" fn release_capture() -> Bool {
    gui().capture = 0;
    1
}

pub extern "win64" fn get_capture() -> Hwnd {
    gui().capture
}

pub extern "win64" fn set_window_text_w(hwnd: Hwnd, text: *const u16) -> Bool {
    if win(hwnd).is_none() {
        return no_window();
    }
    // SAFETY: the program's own string.
    set_text(hwnd, unsafe { gdi::wide(text, -1) });
    1
}

pub extern "win64" fn set_window_text_a(hwnd: Hwnd, text: *const u8) -> Bool {
    if win(hwnd).is_none() {
        return no_window();
    }
    // SAFETY: the program's own string.
    set_text(hwnd, unsafe { gdi::narrow(text, -1) });
    1
}

pub unsafe extern "win64" fn get_window_text_w(hwnd: Hwnd, out: *mut u16, room: i32) -> i32 {
    let Some(title) = win(hwnd).map(|win| win.title.clone()) else {
        return 0;
    };
    // SAFETY: the program's buffer of `room` units.
    unsafe { copy_text(&title, out, room) }
}

pub extern "win64" fn get_window_text_length_w(hwnd: Hwnd) -> i32 {
    win(hwnd).map_or(0, |win| win.title.encode_utf16().count() as i32)
}

pub extern "win64" fn get_window_long_ptr(hwnd: Hwnd, index: i32) -> isize {
    let Some(this) = win(hwnd) else {
        no_window();
        return 0;
    };
    match index {
        -4 => this.proc as isize,
        -6 => crate::system::get_module_handle(core::ptr::null()) as isize,
        -12 => this.id,
        -16 => this.style as isize,
        -20 => this.ex_style as isize,
        -21 => this.user_data,
        at if at >= 0 && at as usize + 8 <= this.extra.len() => {
            // SAFETY: inside the window's extra bytes.
            unsafe { (this.extra.as_ptr().add(at as usize) as *const isize).read_unaligned() }
        }
        _ => 0,
    }
}

pub extern "win64" fn get_window_long(hwnd: Hwnd, index: i32) -> i32 {
    let Some(this) = win(hwnd) else {
        no_window();
        return 0;
    };
    match index {
        at if at >= 0 && at as usize + 4 <= this.extra.len() => {
            // SAFETY: inside the window's extra bytes.
            unsafe { (this.extra.as_ptr().add(at as usize) as *const i32).read_unaligned() }
        }
        _ => get_window_long_ptr(hwnd, index) as i32,
    }
}

pub extern "win64" fn set_window_long_ptr(hwnd: Hwnd, index: i32, value: isize) -> isize {
    let Some(this) = win(hwnd) else {
        no_window();
        return 0;
    };
    match index {
        -4 => core::mem::replace(&mut this.proc, value as usize) as isize,
        -12 => core::mem::replace(&mut this.id, value),
        -16 => core::mem::replace(&mut this.style, value as u32) as isize,
        -20 => core::mem::replace(&mut this.ex_style, value as u32) as isize,
        -21 => core::mem::replace(&mut this.user_data, value),
        at if at >= 0 && at as usize + 8 <= this.extra.len() => {
            // SAFETY: inside the window's extra bytes.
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
    if let Some(this) = win(hwnd) {
        if index >= 0 && index as usize + 4 <= this.extra.len() {
            // SAFETY: inside the window's extra bytes.
            unsafe {
                let place = this.extra.as_mut_ptr().add(index as usize) as *mut i32;
                let old = place.read_unaligned();
                place.write_unaligned(value);
                return old;
            }
        }
    }
    set_window_long_ptr(hwnd, index, value as isize) as i32
}

// ---------------------------------------------------------------- timers

pub extern "win64" fn set_timer(hwnd: Hwnd, id: usize, millis: u32, proc: usize) -> usize {
    let gui = gui();
    let id = if hwnd == 0 {
        gui.next_timer += 1;
        gui.next_timer
    } else {
        id
    };
    // At least the shortest the scheduler can keep: ten milliseconds.
    let every = u64::from(millis.max(10)) * 1_000_000;
    let next = now_ns() + every;
    match gui.timers.iter_mut().find(|timer| timer.hwnd == hwnd && timer.id == id) {
        Some(timer) => (timer.every, timer.next, timer.proc) = (every, next, proc),
        None => gui.timers.push(Timer { hwnd, id, every, next, proc }),
    }
    id
}

pub extern "win64" fn kill_timer(hwnd: Hwnd, id: usize) -> Bool {
    let timers = &mut gui().timers;
    let before = timers.len();
    timers.retain(|timer| !(timer.hwnd == hwnd && timer.id == id));
    (timers.len() != before) as Bool
}

pub extern "win64" fn get_tick_count() -> u32 {
    now_ms()
}

pub extern "win64" fn get_tick_count64() -> u64 {
    now_ns() / 1_000_000
}

// ---------------------------------------------------------------- input state

/// The virtual-key code for a key by its set-1 scancode (the top bit says
/// it came after `0xE0`). 0 for a key Windows has no code for.
fn virtual_key(key: u8) -> u32 {
    let (extended, code) = (key & 0x80 != 0, key & 0x7f);
    match (extended, code) {
        (_, 0x01) => 0x1b,
        (_, 0x02..=0x0a) => 0x31 + (code - 0x02) as u32,
        (_, 0x0b) => 0x30,
        (_, 0x0c) => 0xbd,
        (_, 0x0d) => 0xbb,
        (_, 0x0e) => 0x08,
        (_, 0x0f) => 0x09,
        (_, 0x10..=0x19) => u32::from(b"QWERTYUIOP"[(code - 0x10) as usize]),
        (_, 0x1a) => 0xdb,
        (_, 0x1b) => 0xdd,
        (_, 0x1c) => 0x0d,
        (_, 0x1d) => 0x11,
        (_, 0x1e..=0x26) => u32::from(b"ASDFGHJKL"[(code - 0x1e) as usize]),
        (_, 0x27) => 0xba,
        (_, 0x28) => 0xde,
        (_, 0x29) => 0xc0,
        (_, 0x2a | 0x36) => 0x10,
        (_, 0x2b) => 0xdc,
        (_, 0x2c..=0x32) => u32::from(b"ZXCVBNM"[(code - 0x2c) as usize]),
        (_, 0x33) => 0xbc,
        (_, 0x34) => 0xbe,
        (true, 0x35) => 0x6f,
        (_, 0x35) => 0xbf,
        (_, 0x37) => 0x6a,
        (_, 0x38) => 0x12,
        (_, 0x39) => 0x20,
        (_, 0x3a) => 0x14,
        (_, 0x3b..=0x44) => 0x70 + (code - 0x3b) as u32,
        (_, 0x45) => 0x90,
        (_, 0x46) => 0x91,
        (true, 0x47) => 0x24,
        (true, 0x48) => 0x26,
        (true, 0x49) => 0x21,
        (true, 0x4b) => 0x25,
        (true, 0x4d) => 0x27,
        (true, 0x4f) => 0x23,
        (true, 0x50) => 0x28,
        (true, 0x51) => 0x22,
        (true, 0x52) => 0x2d,
        (true, 0x53) => 0x2e,
        (false, 0x47..=0x49) => 0x67 + (code - 0x47) as u32,
        (false, 0x4a) => 0x6d,
        (false, 0x4b..=0x4d) => 0x64 + (code - 0x4b) as u32,
        (false, 0x4e) => 0x6b,
        (false, 0x4f..=0x51) => 0x61 + (code - 0x4f) as u32,
        (false, 0x52) => 0x60,
        (false, 0x53) => 0x6e,
        (_, 0x57) => 0x7a,
        (_, 0x58) => 0x7b,
        _ => 0,
    }
}

pub extern "win64" fn get_key_state(vk: i32) -> i16 {
    let down = |vk: i32| gui().keys.get(vk as usize & 0xff).copied().unwrap_or(false);
    // The left and right keys of a pair are the one key here.
    let vk = match vk {
        0xa0 | 0xa1 => 0x10,
        0xa2 | 0xa3 => 0x11,
        0xa4 | 0xa5 => 0x12,
        // The buttons, from what the window server last said.
        1 => return if gui().held & 1 != 0 { -128 } else { 0 },
        2 => return if gui().held & 2 != 0 { -128 } else { 0 },
        4 => return if gui().held & 4 != 0 { -128 } else { 0 },
        other => other,
    };
    if down(vk) { -128 } else { 0 }
}

pub extern "win64" fn get_cursor_pos(out: *mut i32) -> Bool {
    if out.is_null() {
        return 0;
    }
    let (x, y) = gui().mouse;
    // SAFETY: a POINT the program points at.
    unsafe {
        out.write_unaligned(x);
        out.add(1).write_unaligned(y);
    }
    1
}

/// The screen and the window are the same place to the program: the desktop
/// does not say where it put the window.
pub extern "win64" fn convert_point(_hwnd: Hwnd, _point: *mut i32) -> Bool {
    1
}

pub extern "win64" fn get_message_time() -> i32 {
    now_ms() as i32
}

pub extern "win64" fn get_message_pos() -> i32 {
    let (x, y) = gui().mouse;
    pack(x, y) as i32
}

pub extern "win64" fn get_double_click_time() -> u32 {
    500
}

// ---------------------------------------------------------------- the rest

/// Handles for what has no object here: a cursor, an icon. Nonzero, so
/// that a program that checks it got one is satisfied; nothing is drawn.
pub extern "win64" fn some_handle(_instance: usize, _name: usize) -> usize {
    1
}

pub extern "win64" fn set_cursor(cursor: usize) -> usize {
    cursor
}

pub extern "win64" fn show_cursor(show: Bool) -> i32 {
    let gui = gui();
    gui.cursors += if show != 0 { 1 } else { -1 };
    gui.cursors
}

pub extern "win64" fn get_system_metrics(index: i32) -> i32 {
    let (width, height) = gui().screen;
    match index {
        // SM_CXSCREEN, SM_CYSCREEN.
        0 | 16 | 61 => width,
        1 | 17 | 62 => height,
        // Scroll bars.
        2 | 3 | 20 | 21 => 17,
        // The frame, caption and menu belong to the desktop, outside the
        // client area a program draws in.
        4 | 15 | 30 | 31 | 32 | 33 | 7 | 8 | 45 | 46 => 0,
        // Borders.
        5 | 6 => 1,
        // The smallest a window is.
        28 => 64,
        29 => 32,
        // Monitors, mice: one of each, with three buttons.
        43 => 3,
        80 => 1,
        19 => 1,
        _ => 0,
    }
}

pub extern "win64" fn get_sys_color(index: i32) -> u32 {
    usize::try_from(index)
        .ok()
        .and_then(|index| gdi::SYSTEM_COLORS.get(index))
        .map_or(0, |color| gdi::colorref_of(*color))
}

pub extern "win64" fn get_sys_color_brush(index: i32) -> usize {
    // A brush number, as window classes use: the colour plus one.
    usize::try_from(index).ok().filter(|index| *index < 31).map_or(0, |index| index + 1)
}

pub extern "win64" fn adjust_window_rect(_rect: *mut Rect, _style: u32, _menu: Bool) -> Bool {
    1
}

pub extern "win64" fn adjust_window_rect_ex(_rect: *mut Rect, _style: u32, _menu: Bool, _ex_style: u32) -> Bool {
    1
}

fn message_box(text: String, caption: String, kind: u32) -> i32 {
    let line = alloc::format!("MessageBox: {caption}: {text}\n");
    crate::write_out(1, line.as_bytes());
    // The button that would be pressed first: OK, Yes, Retry.
    match kind & 0xf {
        0 | 1 => 1,
        2 => 3,
        3 | 4 => 6,
        5 => 4,
        _ => 1,
    }
}

pub extern "win64" fn message_box_w(_hwnd: Hwnd, text: *const u16, caption: *const u16, kind: u32) -> i32 {
    // SAFETY: the program's own strings.
    unsafe { message_box(gdi::wide(text, -1), gdi::wide(caption, -1), kind) }
}

pub extern "win64" fn message_box_a(_hwnd: Hwnd, text: *const u8, caption: *const u8, kind: u32) -> i32 {
    // SAFETY: the program's own strings.
    unsafe { message_box(gdi::narrow(text, -1), gdi::narrow(caption, -1), kind) }
}

// Rectangles.

pub unsafe extern "win64" fn set_rect(rect: *mut Rect, left: i32, top: i32, right: i32, bottom: i32) -> Bool {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: a RECT the program points at.
    unsafe { rect.write_unaligned(Rect::new(left, top, right, bottom)) };
    1
}

pub unsafe extern "win64" fn set_rect_empty(rect: *mut Rect) -> Bool {
    // SAFETY: as `set_rect`.
    unsafe { set_rect(rect, 0, 0, 0, 0) }
}

pub unsafe extern "win64" fn copy_rect(to: *mut Rect, from: *const Rect) -> Bool {
    if to.is_null() || from.is_null() {
        return 0;
    }
    // SAFETY: RECTs the program points at.
    unsafe { to.write_unaligned(from.read_unaligned()) };
    1
}

pub unsafe extern "win64" fn offset_rect(rect: *mut Rect, dx: i32, dy: i32) -> Bool {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: a RECT the program points at.
    unsafe {
        let r = rect.read_unaligned();
        rect.write_unaligned(Rect::new(r.left + dx, r.top + dy, r.right + dx, r.bottom + dy));
    }
    1
}

pub unsafe extern "win64" fn inflate_rect(rect: *mut Rect, dx: i32, dy: i32) -> Bool {
    if rect.is_null() {
        return 0;
    }
    // SAFETY: a RECT the program points at.
    unsafe {
        let r = rect.read_unaligned();
        rect.write_unaligned(Rect::new(r.left - dx, r.top - dy, r.right + dx, r.bottom + dy));
    }
    1
}

/// `PtInRect` takes its point by value: two 32-bit numbers in one register.
pub unsafe extern "win64" fn pt_in_rect(rect: *const Rect, point: u64) -> Bool {
    if rect.is_null() {
        return 0;
    }
    let (x, y) = (point as u32 as i32, (point >> 32) as u32 as i32);
    // SAFETY: a RECT the program points at.
    let r = unsafe { rect.read_unaligned() };
    (x >= r.left && x < r.right && y >= r.top && y < r.bottom) as Bool
}

pub unsafe extern "win64" fn is_rect_empty(rect: *const Rect) -> Bool {
    if rect.is_null() {
        return 1;
    }
    // SAFETY: a RECT the program points at.
    unsafe { rect.read_unaligned() }.is_empty() as Bool
}

pub unsafe extern "win64" fn equal_rect(a: *const Rect, b: *const Rect) -> Bool {
    if a.is_null() || b.is_null() {
        return 0;
    }
    // SAFETY: RECTs the program points at.
    unsafe { a.read_unaligned() == b.read_unaligned() }.into()
}

pub unsafe extern "win64" fn intersect_rect(out: *mut Rect, a: *const Rect, b: *const Rect) -> Bool {
    if out.is_null() || a.is_null() || b.is_null() {
        return 0;
    }
    // SAFETY: RECTs the program points at.
    unsafe {
        let r = a.read_unaligned().intersect(&b.read_unaligned());
        out.write_unaligned(r);
        (!r.is_empty()) as Bool
    }
}

pub unsafe extern "win64" fn union_rect(out: *mut Rect, a: *const Rect, b: *const Rect) -> Bool {
    if out.is_null() || a.is_null() || b.is_null() {
        return 0;
    }
    // SAFETY: RECTs the program points at.
    unsafe {
        let r = a.read_unaligned().union(&b.read_unaligned());
        out.write_unaligned(r);
        (!r.is_empty()) as Bool
    }
}

/// Ensure desktop window backing `hwnd` is open and return its `Window`
/// capability slot (`verdigris::WINDOW + index`).
pub(crate) fn window_slot(hwnd: Hwnd) -> Option<usize> {
    if !ensure_open(hwnd) {
        return None;
    }
    win(hwnd).and_then(|w| w.open.map(|(slot, _)| slot))
}

/// Current pixel size of `hwnd`, opening it on the window server if needed.
pub(crate) fn window_size(hwnd: Hwnd) -> Option<(u32, u32)> {
    let _ = ensure_open(hwnd);
    win(hwnd).map(|w| (w.width.max(1) as u32, w.height.max(1) as u32))
}

/// Last known desktop screen resolution.
pub(crate) fn screen_size() -> (u32, u32) {
    let g = gui();
    (g.screen.0.max(1) as u32, g.screen.1.max(1) as u32)
}

/// Software-fallback presentation: convert RGBA8 pixels into the window's
/// `0x00RRGGBB` mapped surface and commit to the compositor.
pub(crate) fn present_rgba(hwnd: Hwnd, width: u32, height: u32, rgba: &[u8]) {
    if !ensure_open(hwnd) {
        return;
    }
    let Some(w) = win(hwnd) else {
        return;
    };
    let Some((slot, _)) = w.open else {
        return;
    };
    if w.surf.base.is_null() || w.surf.width <= 0 || w.surf.height <= 0 {
        return;
    }
    let copy_w = width.min(w.surf.width as u32);
    let copy_h = height.min(w.surf.height as u32);
    if copy_w == 0 || copy_h == 0 || rgba.len() < (width as usize * height as usize * 4) {
        return;
    }
    for y in 0..copy_h as usize {
        for x in 0..copy_w as usize {
            let s = (y * width as usize + x) * 4;
            let xrgb =
                ((rgba[s] as u32) << 16) | ((rgba[s + 1] as u32) << 8) | (rgba[s + 2] as u32);
            // SAFETY: `(x, y)` is within `0..copy_w` x `0..copy_h` inside `w.surf`.
            unsafe {
                w.surf
                    .base
                    .offset(y as isize * w.surf.stride + x as isize)
                    .write_volatile(xrgb);
            }
        }
    }
    let _ = corrode_rt::commit(slot, 0, 0, copy_w, copy_h);
}
