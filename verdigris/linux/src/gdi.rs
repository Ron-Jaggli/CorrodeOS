//! gdi32.dll (and msimg32 AlphaBlend + WGL pixel formats): device contexts,
//! software GDI drawing using `corrode-text`, bitmaps, DIB sections, and
//! window surface synchronization. Thread-safe via `Mutex<Gdi>`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use corrode_text::{Coverage, Style, Weight};

use crate::user;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const EMPTY: Rect = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };

    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    pub fn intersect(&self, other: &Rect) -> Rect {
        let r = Rect {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        if r.is_empty() { Rect::EMPTY } else { r }
    }

    pub fn union(&self, other: &Rect) -> Rect {
        if self.is_empty() {
            *other
        } else if other.is_empty() {
            *self
        } else {
            Rect {
                left: self.left.min(other.left),
                top: self.top.min(other.top),
                right: self.right.max(other.right),
                bottom: self.bottom.max(other.bottom),
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct Surf {
    pub base: *mut u32,
    pub stride: isize,
    pub width: i32,
    pub height: i32,
}

// SAFETY: `Surf` pointers refer to heap buffers synchronized by `GUI`/`GDI` mutexes.
unsafe impl Send for Surf {}
// SAFETY: same as above.
unsafe impl Sync for Surf {}

impl Surf {
    pub const NONE: Surf = Surf {
        base: std::ptr::null_mut(),
        stride: 0,
        width: 0,
        height: 0,
    };

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width, self.height)
    }

    /// # Safety
    /// `x`, `y` are inside the surface.
    unsafe fn at(&self, x: i32, y: i32) -> *mut u32 {
        // SAFETY: caller's promise.
        unsafe { self.base.offset(y as isize * self.stride + x as isize) }
    }
}

pub const fn pixel_of(colorref: u32) -> u32 {
    ((colorref & 0xff) << 16) | (colorref & 0xff00) | ((colorref >> 16) & 0xff)
}

pub const fn colorref_of(pixel: u32) -> u32 {
    pixel_of(pixel)
}

pub const SYSTEM_COLORS: [u32; 31] = [
    0xc8c8c8, 0x3a6ea5, 0x99b4d1, 0xbfcddb, 0xf0f0f0, 0xffffff, 0x646464, 0x000000, 0x000000, 0xffffff, 0xb4b4b4,
    0xf4f7fc, 0xababab, 0x3399ff, 0xffffff, 0xf0f0f0, 0xa0a0a0, 0x6d6d6d, 0x000000, 0xffffff, 0x696969, 0xe3e3e3,
    0x000000, 0xffffe1, 0x0066cc, 0x000000, 0xb9d1ea, 0xd7e4f2, 0x3399ff, 0xf0f0f0, 0xf0f0f0,
];

struct Bitmap {
    width: i32,
    height: i32,
    bits: Vec<u32>,
    flipped: bool,
}

impl Bitmap {
    fn surf(&mut self) -> Surf {
        if self.flipped {
            // SAFETY: last row inside `bits`.
            let base = unsafe {
                self.bits
                    .as_mut_ptr()
                    .add(self.bits.len().saturating_sub(self.width as usize))
            };
            Surf {
                base,
                stride: -(self.width as isize),
                width: self.width,
                height: self.height,
            }
        } else {
            Surf {
                base: self.bits.as_mut_ptr(),
                stride: self.width as isize,
                width: self.width,
                height: self.height,
            }
        }
    }
}

enum Object {
    Pen { color: u32, width: i32, null: bool },
    Brush { color: u32, null: bool },
    Font { px: u32, bold: bool },
    Bitmap(Bitmap),
    Free,
}

const DC_BASE: usize = 0x0040_0000;
const OBJECT_BASE: usize = 0x0020_0000;
const STOCK: usize = 20;

#[derive(Clone)]
struct Saved {
    text_color: u32,
    bk_color: u32,
    opaque: bool,
    align: u32,
    pen: usize,
    brush: usize,
    font: usize,
    bitmap: usize,
    clip: Rect,
}

pub struct Dc {
    pub hwnd: usize,
    surf: Surf,
    clip: Rect,
    text_color: u32,
    bk_color: u32,
    opaque: bool,
    align: u32,
    pen: usize,
    brush: usize,
    font: usize,
    bitmap: usize,
    pos: (i32, i32),
    pub dirty: Rect,
    saved: Vec<Saved>,
}

struct Gdi {
    objects: Vec<Object>,
    contexts: Vec<Option<Dc>>,
    pixel_formats: HashMap<usize, i32>,
}

static GDI: OnceLock<Mutex<Gdi>> = OnceLock::new();
static HAS_DIRTY: AtomicBool = AtomicBool::new(false);

fn gdi_lock() -> std::sync::MutexGuard<'static, Gdi> {
    let lock = GDI.get_or_init(|| {
        let grey = |level: u32| Object::Brush {
            color: level * 0x0001_0101,
            null: false,
        };
        let objects = vec![
            grey(0xff),
            grey(0xc0),
            grey(0x80),
            grey(0x40),
            grey(0x00),
            Object::Brush { color: 0, null: true },
            Object::Pen { color: 0xffffff, width: 1, null: false },
            Object::Pen { color: 0, width: 1, null: false },
            Object::Pen { color: 0, width: 1, null: true },
            Object::Free,
            Object::Font { px: 13, bold: false },
            Object::Font { px: 13, bold: false },
            Object::Font { px: 13, bold: false },
            Object::Font { px: 14, bold: false },
            Object::Font { px: 14, bold: false },
            Object::Free,
            Object::Font { px: 14, bold: false },
            Object::Font { px: 13, bold: false },
            Object::Brush { color: 0xffffff, null: false },
            Object::Pen { color: 0, width: 1, null: false },
        ];
        Mutex::new(Gdi {
            objects,
            contexts: Vec::new(),
            pixel_formats: HashMap::new(),
        })
    });
    lock.lock().unwrap()
}

fn object_handle(index: usize) -> usize {
    OBJECT_BASE + index * 8
}

fn object_index(objects: &[Object], handle: usize) -> Option<usize> {
    let index = handle.checked_sub(OBJECT_BASE)?;
    (index % 8 == 0)
        .then_some(index / 8)
        .filter(|index| *index < objects.len())
}

fn object_ref(objects: &[Object], handle: usize) -> Option<&Object> {
    let index = object_index(objects, handle)?;
    objects.get(index).filter(|o| !matches!(o, Object::Free))
}

fn add_object(g: &mut Gdi, object: Object) -> usize {
    if let Some(at) = g
        .objects
        .iter()
        .skip(STOCK)
        .position(|o| matches!(o, Object::Free))
    {
        g.objects[STOCK + at] = object;
        return object_handle(STOCK + at);
    }
    g.objects.push(object);
    object_handle(g.objects.len() - 1)
}

fn brush_pixel_with(objects: &[Object], brush: usize) -> Option<u32> {
    if (1..=32).contains(&brush) {
        return SYSTEM_COLORS.get(brush - 1).copied();
    }
    match object_ref(objects, brush) {
        Some(Object::Brush { color, null: false }) => Some(*color),
        _ => None,
    }
}

pub fn has_brush_pixel(brush: usize) -> bool {
    let g = gdi_lock();
    brush_pixel_with(&g.objects, brush).is_some()
}

fn context_idx(handle: usize) -> Option<usize> {
    let index = handle.checked_sub(DC_BASE)?;
    (index % 8 == 0).then_some(index / 8)
}

impl Gdi {
    fn split_ctx(&mut self, hdc: usize) -> Option<(&mut Dc, &mut [Object])> {
        let idx = context_idx(hdc)?;
        let dc = self.contexts.get_mut(idx)?.as_mut()?;
        Some((dc, &mut self.objects))
    }

    fn ctx(&mut self, hdc: usize) -> Option<&mut Dc> {
        let idx = context_idx(hdc)?;
        self.contexts.get_mut(idx)?.as_mut()
    }
}

fn add_context(g: &mut Gdi, dc: Dc) -> usize {
    let at = match g.contexts.iter().position(Option::is_none) {
        Some(at) => {
            g.contexts[at] = Some(dc);
            at
        }
        None => {
            g.contexts.push(Some(dc));
            g.contexts.len() - 1
        }
    };
    DC_BASE + at * 8
}

fn new_dc(hwnd: usize, surf: Surf, clip: Rect) -> Dc {
    Dc {
        hwnd,
        surf,
        clip: clip.intersect(&surf.bounds()),
        text_color: 0,
        bk_color: 0xffffff,
        opaque: true,
        align: 0,
        pen: object_handle(7),
        brush: object_handle(0),
        font: object_handle(17),
        bitmap: 0,
        pos: (0, 0),
        dirty: Rect::EMPTY,
        saved: Vec::new(),
    }
}

pub fn window_dc(hwnd: usize, surf: Surf, clip: Rect) -> usize {
    let mut g = gdi_lock();
    add_context(&mut g, new_dc(hwnd, surf, clip))
}

pub fn dc_hwnd(hdc: usize) -> Option<usize> {
    let mut g = gdi_lock();
    g.ctx(hdc).map(|dc| dc.hwnd)
}

pub fn release_dc(handle: usize) -> Option<(usize, Rect)> {
    let idx = context_idx(handle)?;
    let mut g = gdi_lock();
    let dc = g.contexts.get_mut(idx)?.take()?;
    Some((dc.hwnd, dc.dirty))
}

pub fn take_all_dirty() -> Vec<(usize, Rect)> {
    if !HAS_DIRTY.swap(false, Ordering::AcqRel) {
        return Vec::new();
    }
    let mut g = gdi_lock();
    g.contexts
        .iter_mut()
        .flatten()
        .filter(|dc| dc.hwnd != 0 && !dc.dirty.is_empty())
        .map(|dc| (dc.hwnd, std::mem::take(&mut dc.dirty)))
        .collect()
}

pub fn retarget(hwnd: usize, surf: Surf) {
    let mut g = gdi_lock();
    for dc in g.contexts.iter_mut().flatten().filter(|dc| dc.hwnd == hwnd) {
        dc.surf = surf;
        dc.clip = dc.clip.intersect(&surf.bounds());
    }
}

impl Dc {
    fn mark(&mut self, rect: Rect) {
        if !rect.is_empty() && self.hwnd != 0 {
            HAS_DIRTY.store(true, Ordering::Release);
        }
        self.dirty = self.dirty.union(&rect);
    }

    fn fill(&mut self, rect: Rect, color: u32) {
        if self.surf.base.is_null() {
            return;
        }
        let rect = rect.intersect(&self.clip);
        if rect.is_empty() {
            return;
        }
        let width = (rect.right - rect.left) as usize;
        for y in rect.top..rect.bottom {
            // SAFETY: clipped inside `self.surf`.
            let row = unsafe { std::slice::from_raw_parts_mut(self.surf.at(rect.left, y), width) };
            row.fill(color);
        }
        self.mark(rect);
    }

    fn plot(&mut self, x: i32, y: i32, color: u32) {
        if self.surf.base.is_null() {
            return;
        }
        if x >= self.clip.left && x < self.clip.right && y >= self.clip.top && y < self.clip.bottom {
            // SAFETY: inside clip and surface.
            unsafe { self.surf.at(x, y).write(color) };
            self.mark(Rect::new(x, y, x + 1, y + 1));
        }
    }

    fn read(&self, x: i32, y: i32) -> Option<u32> {
        if self.surf.base.is_null() {
            return None;
        }
        // SAFETY: inside clip and surface.
        (x >= self.clip.left && x < self.clip.right && y >= self.clip.top && y < self.clip.bottom)
            .then(|| unsafe { self.surf.at(x, y).read() & 0x00ff_ffff })
    }

    fn pen(&self, objects: &[Object]) -> Option<(u32, i32)> {
        match object_ref(objects, self.pen) {
            Some(Object::Pen { color, width, null: false }) => Some((*color, (*width).max(1))),
            _ => None,
        }
    }

    fn brush(&self, objects: &[Object]) -> Option<u32> {
        brush_pixel_with(objects, self.brush)
    }

    fn dot(&mut self, x: i32, y: i32, color: u32, width: i32) {
        if width <= 1 {
            self.plot(x, y, color);
        } else {
            let half = width / 2;
            self.fill(Rect::new(x - half, y - half, x - half + width, y - half + width), color);
        }
    }

    fn line(&mut self, from: (i32, i32), to: (i32, i32), color: u32, width: i32) {
        let (mut x, mut y) = from;
        let dx = (to.0 - x).abs();
        let dy = -(to.1 - y).abs();
        let (sx, sy) = (if x < to.0 { 1 } else { -1 }, if y < to.1 { 1 } else { -1 });
        let mut error = dx + dy;
        let mut steps = 0u32;
        loop {
            self.dot(x, y, color, width);
            if (x, y) == to || steps > 1 << 20 {
                break;
            }
            steps += 1;
            let twice = 2 * error;
            if twice >= dy {
                error += dy;
                x += sx;
            }
            if twice <= dx {
                error += dx;
                y += sy;
            }
        }
    }

    fn shape(&mut self, objects: &[Object], rect: Rect, cw: i32, ch: i32) {
        if rect.is_empty() || self.surf.base.is_null() {
            return;
        }
        let pen = self.pen(objects);
        let brush = self.brush(objects);
        let thick = pen.map_or(0, |(_, w)| w);
        let inner = Rect::new(rect.left + thick, rect.top + thick, rect.right - thick, rect.bottom - thick);
        let (icw, ich) = ((cw - 2 * thick).max(0), (ch - 2 * thick).max(0));
        let visible = rect.intersect(&self.clip);
        for y in visible.top..visible.bottom {
            for x in visible.left..visible.right {
                if !inside_round(rect, cw, ch, x, y) {
                    continue;
                }
                let color = match (pen, brush) {
                    (Some((pen, _)), _) if !inside_round(inner, icw, ich, x, y) => pen,
                    (_, Some(brush)) => brush,
                    _ => continue,
                };
                // SAFETY: inside clip and surface.
                unsafe { self.surf.at(x, y).write(color) };
            }
        }
        self.mark(visible);
    }

    fn polygon(&mut self, objects: &[Object], points: &[(i32, i32)]) {
        let Some(brush) = self.brush(objects) else {
            return self.outline(objects, points, true);
        };
        let (top, bottom) = points
            .iter()
            .fold((i32::MAX, i32::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
        let (top, bottom) = (top.max(self.clip.top), bottom.min(self.clip.bottom - 1));
        let mut crossings: Vec<i32> = Vec::new();
        for y in top..=bottom {
            crossings.clear();
            for (i, a) in points.iter().enumerate() {
                let b = points[(i + 1) % points.len()];
                let (lo, hi) = if a.1 < b.1 { (*a, b) } else { (b, *a) };
                if lo.1 != hi.1 && y >= lo.1 && y < hi.1 {
                    let t = (y - lo.1) as i64 * (hi.0 - lo.0) as i64 / (hi.1 - lo.1) as i64;
                    crossings.push(lo.0 + t as i32);
                }
            }
            crossings.sort_unstable();
            for pair in crossings.as_chunks::<2>().0 {
                self.fill(Rect::new(pair[0], y, pair[1], y + 1), brush);
            }
        }
        self.outline(objects, points, true);
    }

    fn outline(&mut self, objects: &[Object], points: &[(i32, i32)], close: bool) {
        let Some((color, width)) = self.pen(objects) else {
            return;
        };
        for pair in points.windows(2) {
            self.line(pair[0], pair[1], color, width);
        }
        if close && points.len() > 2 {
            self.line(points[points.len() - 1], points[0], color, width);
        }
    }

    fn style(&self, objects: &[Object]) -> Style {
        match object_ref(objects, self.font) {
            Some(Object::Font { px, bold }) => font_style(*px, *bold),
            _ => font_style(13, false),
        }
    }

    fn text(&mut self, objects: &[Object], mut x: i32, mut y: i32, text: &str) -> i32 {
        let style = self.style(objects);
        let (width, height, pad) = text_size(text, style);
        match self.align & 6 {
            2 => x -= width,
            6 => x -= width / 2,
            _ => {}
        }
        match self.align & 24 {
            8 => y -= height,
            24 => y -= height * 4 / 5,
            _ => {}
        }
        if self.opaque {
            self.fill(Rect::new(x, y, x + width, y + height), self.bk_color);
        }
        if text.is_empty() || self.surf.base.is_null() {
            return width;
        }
        let extent = corrode_text::measure(text, style);
        let mut coverage = vec![0u8; extent.area()];
        corrode_text::draw(text, style, &mut Coverage::new(&mut coverage, extent.width as usize));
        let (left, top) = (x - pad, y - pad);
        let color = self.text_color;
        let visible = Rect::new(left, top, left + extent.width as i32, top + extent.height as i32).intersect(&self.clip);
        for row in visible.top..visible.bottom {
            for column in visible.left..visible.right {
                let covered = coverage[(row - top) as usize * extent.width as usize + (column - left) as usize] as u32;
                if covered == 0 {
                    continue;
                }
                // SAFETY: inside clip and surface.
                unsafe {
                    let pixel = self.surf.at(column, row);
                    pixel.write(mix(color, pixel.read(), covered));
                }
            }
        }
        self.mark(visible);
        width
    }
}

fn inside_round(rect: Rect, cw: i32, ch: i32, x: i32, y: i32) -> bool {
    if x < rect.left || x >= rect.right || y < rect.top || y >= rect.bottom {
        return false;
    }
    let (w, h) = ((rect.right - rect.left) as i64, (rect.bottom - rect.top) as i64);
    let (a, b) = ((cw as i64).min(w), (ch as i64).min(h));
    if a <= 0 || b <= 0 {
        return true;
    }
    let (px, py) = (2 * (x - rect.left) as i64 + 1, 2 * (y - rect.top) as i64 + 1);
    let dx = if px < a { a - px } else if px > 2 * w - a { px - (2 * w - a) } else { 0 };
    let dy = if py < b { b - py } else if py > 2 * h - b { py - (2 * h - b) } else { 0 };
    dx * dx * b * b + dy * dy * a * a <= a * a * b * b
}

fn mix(color: u32, below: u32, covered: u32) -> u32 {
    let mut out = 0;
    for shift in [0u32, 8, 16] {
        let (s, d) = ((color >> shift) & 0xff, (below >> shift) & 0xff);
        out |= ((s * covered + d * (255 - covered) + 127) / 255).min(255) << shift;
    }
    out
}

fn font_px(height: i32) -> u32 {
    let px = if height < 0 { (-(height as i64) * 5 / 4) as u32 } else { height as u32 };
    px.clamp(6, 200)
}

fn font_style(px: u32, bold: bool) -> Style {
    Style::px(px).weight(if bold { Weight::Bold } else { Weight::Regular })
}

pub fn text_size(text: &str, style: Style) -> (i32, i32, i32) {
    let pad = corrode_text::measure("", style).width as i32 / 2;
    let extent = corrode_text::measure(text, style);
    (extent.width as i32 - 2 * pad, extent.height as i32 - 2 * pad, pad)
}

/// # Safety
/// `text` holds `len` units or ends with zero if `len < 0`.
pub unsafe fn wide(text: *const u16, len: i32) -> String {
    if text.is_null() {
        return String::new();
    }
    let units = if len < 0 {
        let mut n = 0;
        // SAFETY: caller's promise.
        while unsafe { text.add(n).read_unaligned() } != 0 && n < 1 << 20 {
            n += 1;
        }
        n
    } else {
        len as usize
    };
    // SAFETY: caller's promise.
    let slice = unsafe { std::slice::from_raw_parts(text, units) };
    char::decode_utf16(slice.iter().copied())
        .map(|c| c.unwrap_or('\u{fffd}'))
        .collect()
}

/// # Safety
/// `text` holds `len` bytes or ends with zero if `len < 0`.
pub unsafe fn narrow(text: *const u8, len: i32) -> String {
    if text.is_null() {
        return String::new();
    }
    let bytes = if len < 0 {
        let mut n = 0;
        // SAFETY: caller's promise.
        while unsafe { text.add(n).read() } != 0 && n < 1 << 20 {
            n += 1;
        }
        n
    } else {
        len as usize
    };
    // SAFETY: caller's promise.
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(text, bytes) }).into_owned()
}

// ---------------------------------------------------------------- exports

type Hdc = usize;
type Bool = i32;

pub extern "win64" fn get_stock_object(which: i32) -> usize {
    let g = gdi_lock();
    match usize::try_from(which) {
        Ok(which) if which < STOCK && !matches!(g.objects[which], Object::Free) => object_handle(which),
        _ => 0,
    }
}

pub extern "win64" fn create_solid_brush(color: u32) -> usize {
    let mut g = gdi_lock();
    add_object(&mut g, Object::Brush { color: pixel_of(color), null: false })
}

pub extern "win64" fn create_pen(style: i32, width: i32, color: u32) -> usize {
    let mut g = gdi_lock();
    add_object(
        &mut g,
        Object::Pen {
            color: pixel_of(color),
            width: width.max(1),
            null: style == 5,
        },
    )
}

#[allow(clippy::too_many_arguments)]
pub extern "win64" fn create_font_w(
    height: i32,
    _width: i32,
    _escapement: i32,
    _orientation: i32,
    weight: i32,
    _italic: u32,
    _underline: u32,
    _strike: u32,
    _charset: u32,
    _out_precision: u32,
    _clip_precision: u32,
    _quality: u32,
    _pitch_and_family: u32,
    _face: *const u16,
) -> usize {
    let px = if height == 0 { 13 } else { font_px(height) };
    let mut g = gdi_lock();
    add_object(
        &mut g,
        Object::Font {
            px,
            bold: weight >= 600,
        },
    )
}

#[allow(clippy::too_many_arguments)]
pub extern "win64" fn create_font_a(
    height: i32,
    width: i32,
    escapement: i32,
    orientation: i32,
    weight: i32,
    italic: u32,
    underline: u32,
    strike: u32,
    charset: u32,
    out_precision: u32,
    clip_precision: u32,
    quality: u32,
    pitch_and_family: u32,
    _face: *const u8,
) -> usize {
    create_font_w(
        height,
        width,
        escapement,
        orientation,
        weight,
        italic,
        underline,
        strike,
        charset,
        out_precision,
        clip_precision,
        quality,
        pitch_and_family,
        std::ptr::null(),
    )
}

/// # Safety
/// `logfont` is null or points at a `LOGFONT`.
pub unsafe extern "win64" fn create_font_indirect_w(logfont: *const u8) -> usize {
    if logfont.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    let (height, weight) = unsafe {
        (
            (logfont as *const i32).read_unaligned(),
            (logfont.add(16) as *const i32).read_unaligned(),
        )
    };
    create_font_w(height, 0, 0, 0, weight, 0, 0, 0, 0, 0, 0, 0, 0, std::ptr::null())
}

/// # Safety
/// `logfont` is null or points at a `LOGFONTA`.
pub unsafe extern "win64" fn create_font_indirect_a(logfont: *const u8) -> usize {
    // SAFETY: same leading fields.
    unsafe { create_font_indirect_w(logfont) }
}

pub extern "win64" fn create_compatible_dc(_hdc: Hdc) -> Hdc {
    let mut g = gdi_lock();
    let bitmap = add_object(
        &mut g,
        Object::Bitmap(Bitmap {
            width: 1,
            height: 1,
            bits: vec![0xffffff],
            flipped: false,
        }),
    );
    let mut dc = new_dc(0, Surf::NONE, Rect::EMPTY);
    dc.bitmap = bitmap;
    let idx = object_index(&g.objects, bitmap).unwrap();
    if let Object::Bitmap(bm) = &mut g.objects[idx] {
        dc.surf = bm.surf();
        dc.clip = dc.surf.bounds();
    }
    add_context(&mut g, dc)
}

pub extern "win64" fn create_compatible_bitmap(_hdc: Hdc, width: i32, height: i32) -> usize {
    if width <= 0 || height <= 0 || (width as i64) * (height as i64) > 1 << 26 {
        return 0;
    }
    let mut g = gdi_lock();
    add_object(
        &mut g,
        Object::Bitmap(Bitmap {
            width,
            height,
            bits: vec![0; (width as usize) * (height as usize)],
            flipped: false,
        }),
    )
}

/// # Safety
/// `info` points at `BITMAPINFOHEADER`; `bits` is null or writable.
pub unsafe extern "win64" fn create_dib_section(
    _hdc: Hdc,
    info: *const u8,
    _usage: u32,
    bits: *mut *mut u8,
    _section: usize,
    _offset: u32,
) -> usize {
    if info.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    let (width, height, count) = unsafe {
        (
            (info.add(4) as *const i32).read_unaligned(),
            (info.add(8) as *const i32).read_unaligned(),
            (info.add(14) as *const u16).read_unaligned(),
        )
    };
    if count != 32 || width <= 0 || height == 0 || (width as i64) * (height.unsigned_abs() as i64) > 1 << 26 {
        return 0;
    }
    let rows = height.unsigned_abs() as i32;
    let mut g = gdi_lock();
    let handle = add_object(
        &mut g,
        Object::Bitmap(Bitmap {
            width,
            height: rows,
            bits: vec![0; (width as usize) * (rows as usize)],
            flipped: height > 0,
        }),
    );
    if !bits.is_null() {
        if let Some(idx) = object_index(&g.objects, handle) {
            if let Object::Bitmap(bm) = &mut g.objects[idx] {
                // SAFETY: caller's promise.
                unsafe { bits.write(bm.bits.as_mut_ptr() as *mut u8) };
            }
        }
    }
    handle
}

pub extern "win64" fn select_object(hdc: Hdc, handle: usize) -> usize {
    let mut g = gdi_lock();
    let Some(c_idx) = context_idx(hdc) else {
        return 0;
    };
    if !matches!(g.contexts.get(c_idx), Some(Some(_))) {
        return 0;
    }
    if (1..=32).contains(&handle) {
        let dc = g.contexts[c_idx].as_mut().unwrap();
        return std::mem::replace(&mut dc.brush, handle);
    }
    let Some(o_idx) = object_index(&g.objects, handle) else {
        return 0;
    };
    let is_mem = g.contexts[c_idx].as_ref().unwrap().hwnd == 0;
    enum Kind {
        Pen,
        Brush,
        Font,
        Bitmap(Surf),
        Other,
    }
    let kind = match &mut g.objects[o_idx] {
        Object::Pen { .. } => Kind::Pen,
        Object::Brush { .. } => Kind::Brush,
        Object::Font { .. } => Kind::Font,
        Object::Bitmap(bm) if is_mem => Kind::Bitmap(bm.surf()),
        _ => Kind::Other,
    };
    let dc = g.contexts[c_idx].as_mut().unwrap();
    match kind {
        Kind::Pen => std::mem::replace(&mut dc.pen, handle),
        Kind::Brush => std::mem::replace(&mut dc.brush, handle),
        Kind::Font => std::mem::replace(&mut dc.font, handle),
        Kind::Bitmap(surf) => {
            dc.surf = surf;
            dc.clip = surf.bounds();
            std::mem::replace(&mut dc.bitmap, handle)
        }
        Kind::Other => 0,
    }
}

pub extern "win64" fn delete_object(handle: usize) -> Bool {
    let mut g = gdi_lock();
    match object_index(&g.objects, handle) {
        Some(index) if index >= STOCK && !matches!(g.objects[index], Object::Free) => {
            g.objects[index] = Object::Free;
            1
        }
        Some(_) => 1,
        None => 0,
    }
}

pub extern "win64" fn delete_dc(hdc: Hdc) -> Bool {
    release_dc(hdc).is_some() as Bool
}

pub extern "win64" fn set_text_color(hdc: Hdc, color: u32) -> u32 {
    let mut g = gdi_lock();
    g.ctx(hdc)
        .map_or(0xffff_ffff, |dc| colorref_of(std::mem::replace(&mut dc.text_color, pixel_of(color))))
}

pub extern "win64" fn get_text_color(hdc: Hdc) -> u32 {
    let mut g = gdi_lock();
    g.ctx(hdc).map_or(0xffff_ffff, |dc| colorref_of(dc.text_color))
}

pub extern "win64" fn set_bk_color(hdc: Hdc, color: u32) -> u32 {
    let mut g = gdi_lock();
    g.ctx(hdc)
        .map_or(0xffff_ffff, |dc| colorref_of(std::mem::replace(&mut dc.bk_color, pixel_of(color))))
}

pub extern "win64" fn get_bk_color(hdc: Hdc) -> u32 {
    let mut g = gdi_lock();
    g.ctx(hdc).map_or(0xffff_ffff, |dc| colorref_of(dc.bk_color))
}

pub extern "win64" fn set_bk_mode(hdc: Hdc, mode: i32) -> i32 {
    let mut g = gdi_lock();
    g.ctx(hdc).map_or(0, |dc| {
        if std::mem::replace(&mut dc.opaque, mode == 2) { 2 } else { 1 }
    })
}

pub extern "win64" fn get_bk_mode(hdc: Hdc) -> i32 {
    let mut g = gdi_lock();
    g.ctx(hdc).map_or(0, |dc| if dc.opaque { 2 } else { 1 })
}

pub extern "win64" fn set_text_align(hdc: Hdc, align: u32) -> u32 {
    let mut g = gdi_lock();
    g.ctx(hdc)
        .map_or(0xffff_ffff, |dc| std::mem::replace(&mut dc.align, align))
}

pub extern "win64" fn get_text_align(hdc: Hdc) -> u32 {
    let mut g = gdi_lock();
    g.ctx(hdc).map_or(0xffff_ffff, |dc| dc.align)
}

pub extern "win64" fn set_rop2(_hdc: Hdc, _mode: i32) -> i32 {
    13
}

/// # Safety
/// `text` holds `len` UTF-16 units.
pub unsafe extern "win64" fn text_out_w(hdc: Hdc, x: i32, y: i32, text: *const u16, len: i32) -> Bool {
    // SAFETY: caller's promise.
    let s = unsafe { wide(text, len.max(0)) };
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return 0;
    };
    dc.text(objs, x, y, &s);
    1
}

/// # Safety
/// `text` holds `len` bytes.
pub unsafe extern "win64" fn text_out_a(hdc: Hdc, x: i32, y: i32, text: *const u8, len: i32) -> Bool {
    // SAFETY: caller's promise.
    let s = unsafe { narrow(text, len.max(0)) };
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return 0;
    };
    dc.text(objs, x, y, &s);
    1
}

fn ext_text_out(hdc: Hdc, x: i32, y: i32, options: u32, rect: *const Rect, text: String) -> Bool {
    let rect = if rect.is_null() {
        None
    } else {
        // SAFETY: caller's promise.
        Some(unsafe { rect.read_unaligned() })
    };
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return 0;
    };
    if let (true, Some(rect)) = (options & 2 != 0, rect) {
        dc.fill(rect, dc.bk_color);
    }
    let saved = dc.clip;
    if let (true, Some(rect)) = (options & 4 != 0, rect) {
        dc.clip = dc.clip.intersect(&rect);
    }
    let was_opaque = dc.opaque;
    let opaque = std::mem::replace(&mut dc.opaque, was_opaque && options & 2 == 0);
    dc.text(objs, x, y, &text);
    dc.opaque = opaque;
    dc.clip = saved;
    1
}

/// # Safety
/// `text` holds `count` UTF-16 units.
pub unsafe extern "win64" fn ext_text_out_w(
    hdc: Hdc,
    x: i32,
    y: i32,
    options: u32,
    rect: *const Rect,
    text: *const u16,
    count: u32,
    _dx: *const i32,
) -> Bool {
    // SAFETY: caller's promise.
    let text = unsafe { wide(text, count as i32) };
    ext_text_out(hdc, x, y, options, rect, text)
}

/// # Safety
/// `text` holds `count` bytes.
pub unsafe extern "win64" fn ext_text_out_a(
    hdc: Hdc,
    x: i32,
    y: i32,
    options: u32,
    rect: *const Rect,
    text: *const u8,
    count: u32,
    _dx: *const i32,
) -> Bool {
    // SAFETY: caller's promise.
    let text = unsafe { narrow(text, count as i32) };
    ext_text_out(hdc, x, y, options, rect, text)
}

fn text_extent(hdc: Hdc, text: &str, size: *mut i32) -> Bool {
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return 0;
    };
    let (width, height, _) = text_size(text, dc.style(objs));
    drop(g);
    if !size.is_null() {
        // SAFETY: caller's promise.
        unsafe {
            size.write_unaligned(width);
            size.add(1).write_unaligned(height);
        }
    }
    1
}

/// # Safety
/// `text` holds `len` units; `size` is writable.
pub unsafe extern "win64" fn get_text_extent_point32_w(
    hdc: Hdc,
    text: *const u16,
    len: i32,
    size: *mut i32,
) -> Bool {
    // SAFETY: caller's promise.
    text_extent(hdc, &unsafe { wide(text, len.max(0)) }, size)
}

/// # Safety
/// `text` holds `len` bytes; `size` is writable.
pub unsafe extern "win64" fn get_text_extent_point32_a(hdc: Hdc, text: *const u8, len: i32, size: *mut i32) -> Bool {
    // SAFETY: caller's promise.
    text_extent(hdc, &unsafe { narrow(text, len.max(0)) }, size)
}

fn text_metrics(hdc: Hdc, out: *mut u8, is_wide: bool) -> Bool {
    if out.is_null() {
        return 0;
    }
    let (style, bold) = {
        let mut g = gdi_lock();
        let Some((dc, objs)) = g.split_ctx(hdc) else {
            return 0;
        };
        let style = dc.style(objs);
        let bold = matches!(object_ref(objs, dc.font), Some(Object::Font { bold: true, .. }));
        (style, bold)
    };
    let (_, height, _) = text_size("Hg", style);
    let (average, _, _) = text_size("x", style);
    let (widest, _, _) = text_size("W", style);
    let ascent = height * 4 / 5;
    let fields = [
        height,
        ascent,
        height - ascent,
        0,
        0,
        average,
        widest,
        if bold { 700 } else { 400 },
        0,
        96,
        96,
    ];
    // SAFETY: caller's promise.
    unsafe {
        for (i, field) in fields.iter().enumerate() {
            (out as *mut i32).add(i).write_unaligned(*field);
        }
        if is_wide {
            (out.add(44) as *mut u16).write_unaligned(32);
            (out.add(46) as *mut u16).write_unaligned(255);
            (out.add(48) as *mut u16).write_unaligned(b'?' as u16);
            (out.add(50) as *mut u16).write_unaligned(32);
            out.add(52).write(0);
            out.add(53).write(0);
            out.add(54).write(0);
            out.add(55).write(0x02);
            out.add(56).write(0);
        } else {
            out.add(44).write(32);
            out.add(45).write(255);
            out.add(46).write(b'?');
            out.add(47).write(32);
            for at in 48..51 {
                out.add(at).write(0);
            }
            out.add(51).write(0x02);
            out.add(52).write(0);
        }
    }
    1
}

pub extern "win64" fn get_text_metrics_w(hdc: Hdc, out: *mut u8) -> Bool {
    text_metrics(hdc, out, true)
}

pub extern "win64" fn get_text_metrics_a(hdc: Hdc, out: *mut u8) -> Bool {
    text_metrics(hdc, out, false)
}

pub extern "win64" fn move_to_ex(hdc: Hdc, x: i32, y: i32, previous: *mut i32) -> Bool {
    let mut g = gdi_lock();
    let Some(dc) = g.ctx(hdc) else {
        return 0;
    };
    let prev = dc.pos;
    dc.pos = (x, y);
    drop(g);
    if !previous.is_null() {
        // SAFETY: caller's promise.
        unsafe {
            previous.write_unaligned(prev.0);
            previous.add(1).write_unaligned(prev.1);
        }
    }
    1
}

pub extern "win64" fn line_to(hdc: Hdc, x: i32, y: i32) -> Bool {
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return 0;
    };
    if let Some((color, width)) = dc.pen(objs) {
        dc.line(dc.pos, (x, y), color, width);
    }
    dc.pos = (x, y);
    1
}

pub extern "win64" fn rectangle(hdc: Hdc, left: i32, top: i32, right: i32, bottom: i32) -> Bool {
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return 0;
    };
    dc.shape(objs, Rect::new(left, top, right, bottom), 0, 0);
    1
}

pub extern "win64" fn round_rect(
    hdc: Hdc,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    width: i32,
    height: i32,
) -> Bool {
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return 0;
    };
    dc.shape(objs, Rect::new(left, top, right, bottom), width, height);
    1
}

pub extern "win64" fn ellipse(hdc: Hdc, left: i32, top: i32, right: i32, bottom: i32) -> Bool {
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return 0;
    };
    dc.shape(objs, Rect::new(left, top, right, bottom), right - left, bottom - top);
    1
}

const MOST_POINTS: i32 = 4096;

fn points(list: *const i32, count: i32) -> Option<Vec<(i32, i32)>> {
    if list.is_null() || !(1..=MOST_POINTS).contains(&count) {
        return None;
    }
    // SAFETY: caller's promise.
    Some(
        (0..count as usize)
            .map(|i| unsafe { (list.add(i * 2).read_unaligned(), list.add(i * 2 + 1).read_unaligned()) })
            .collect(),
    )
}

pub extern "win64" fn polygon(hdc: Hdc, list: *const i32, count: i32) -> Bool {
    let Some(pts) = points(list, count) else {
        return 0;
    };
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return 0;
    };
    dc.polygon(objs, &pts);
    1
}

pub extern "win64" fn polyline(hdc: Hdc, list: *const i32, count: i32) -> Bool {
    let Some(pts) = points(list, count) else {
        return 0;
    };
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return 0;
    };
    dc.outline(objs, &pts, false);
    1
}

pub extern "win64" fn set_pixel(hdc: Hdc, x: i32, y: i32, color: u32) -> u32 {
    let mut g = gdi_lock();
    let Some(dc) = g.ctx(hdc) else {
        return 0xffff_ffff;
    };
    dc.plot(x, y, pixel_of(color));
    color
}

pub extern "win64" fn set_pixel_v(hdc: Hdc, x: i32, y: i32, color: u32) -> Bool {
    (set_pixel(hdc, x, y, color) != 0xffff_ffff) as Bool
}

pub extern "win64" fn get_pixel(hdc: Hdc, x: i32, y: i32) -> u32 {
    let mut g = gdi_lock();
    g.ctx(hdc)
        .and_then(|dc| dc.read(x, y))
        .map_or(0xffff_ffff, colorref_of)
}

fn pattern(dc: &Dc, objects: &[Object], rop: u32) -> Option<Option<u32>> {
    match rop {
        0x00f0_0021 => Some(dc.brush(objects)),
        0x0000_0042 => Some(Some(0)),
        0x00ff_0062 => Some(Some(0xffffff)),
        _ => None,
    }
}

pub extern "win64" fn pat_blt(hdc: Hdc, x: i32, y: i32, width: i32, height: i32, rop: u32) -> Bool {
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return 0;
    };
    let rect = Rect::new(x, y, x.saturating_add(width), y.saturating_add(height));
    if (rop == 0x0055_0009 || rop == 0x005a_0049) && !dc.surf.base.is_null() {
        let visible = rect.intersect(&dc.clip);
        for row in visible.top..visible.bottom {
            for column in visible.left..visible.right {
                // SAFETY: inside clip and surface.
                unsafe {
                    let pixel = dc.surf.at(column, row);
                    pixel.write(!pixel.read() & 0x00ff_ffff);
                }
            }
        }
        dc.mark(visible);
        return 1;
    }
    match pattern(dc, objs, rop) {
        Some(Some(color)) => {
            dc.fill(rect, color);
            1
        }
        Some(None) => 1,
        None => 0,
    }
}

fn combine(rop: u32, source: u32, below: u32) -> Option<u32> {
    Some(match rop {
        0x00cc_0020 => source,
        0x0033_0008 => !source & 0x00ff_ffff,
        0x00ee_0086 => source | below,
        0x0088_00c6 => source & below,
        0x0066_0046 => source ^ below,
        0x0000_0042 => 0,
        0x00ff_0062 => 0x00ff_ffff,
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments)]
fn blit(
    dst: Hdc,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    src: Hdc,
    sx: i32,
    sy: i32,
    swidth: i32,
    sheight: i32,
    rop: u32,
) -> Bool {
    if width <= 0 || height <= 0 || swidth <= 0 || sheight <= 0 {
        return 0;
    }
    let mut g = gdi_lock();
    let Some(from_surf) = g.ctx(src).map(|dc| dc.surf) else {
        drop(g);
        return pat_blt(dst, x, y, width, height, rop);
    };
    let Some(dc) = g.ctx(dst) else {
        return 0;
    };
    if dc.surf.base.is_null() || from_surf.base.is_null() {
        return 0;
    }
    let visible = Rect::new(x, y, x.saturating_add(width), y.saturating_add(height)).intersect(&dc.clip);
    if visible.is_empty() {
        return 1;
    }
    let vis_w = (visible.right - visible.left) as usize;
    if rop == 0x00cc_0020 && width == swidth && height == sheight && from_surf.base != dc.surf.base {
        let sx0 = sx + (visible.left - x);
        let sx_in_bounds = sx0 >= 0 && sx0.saturating_add(vis_w as i32) <= from_surf.width;
        for dy in visible.top..visible.bottom {
            let source_y = sy + (dy - y);
            // SAFETY: inside clip and surface.
            let dst_row = unsafe { std::slice::from_raw_parts_mut(dc.surf.at(visible.left, dy), vis_w) };
            if source_y >= 0 && source_y < from_surf.height && sx_in_bounds {
                // SAFETY: inside source surface.
                let src_row = unsafe { std::slice::from_raw_parts(from_surf.at(sx0, source_y), vis_w) };
                for (d, &s) in dst_row.iter_mut().zip(src_row.iter()) {
                    *d = s & 0x00ff_ffff;
                }
            } else if source_y >= 0 && source_y < from_surf.height {
                for (i, d) in dst_row.iter_mut().enumerate() {
                    let source_x = sx0 + i as i32;
                    *d = if source_x >= 0 && source_x < from_surf.width {
                        // SAFETY: inside source surface.
                        unsafe { from_surf.at(source_x, source_y).read() & 0x00ff_ffff }
                    } else {
                        0
                    };
                }
            } else {
                dst_row.fill(0);
            }
        }
        dc.mark(visible);
        return 1;
    }

    let src_xs: Vec<i32> = (visible.left..visible.right)
        .map(|dx| sx + ((dx - x) as i64 * swidth as i64 / width as i64) as i32)
        .collect();
    let mut row = vec![0u32; vis_w];
    for dy in visible.top..visible.bottom {
        let source_y = sy + ((dy - y) as i64 * sheight as i64 / height as i64) as i32;
        if source_y >= 0 && source_y < from_surf.height {
            for (i, &source_x) in src_xs.iter().enumerate() {
                row[i] = if source_x >= 0 && source_x < from_surf.width {
                    // SAFETY: inside source surface.
                    unsafe { from_surf.at(source_x, source_y).read() & 0x00ff_ffff }
                } else {
                    0
                };
            }
        } else {
            row.fill(0);
        }
        for (i, dx) in (visible.left..visible.right).enumerate() {
            // SAFETY: inside clip and destination.
            unsafe {
                let pixel = dc.surf.at(dx, dy);
                match combine(rop, row[i], pixel.read() & 0x00ff_ffff) {
                    Some(value) => pixel.write(value),
                    None => return 0,
                }
            }
        }
    }
    dc.mark(visible);
    1
}

#[allow(clippy::too_many_arguments)]
pub extern "win64" fn bit_blt(
    dst: Hdc,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    src: Hdc,
    sx: i32,
    sy: i32,
    rop: u32,
) -> Bool {
    blit(dst, x, y, width, height, src, sx, sy, width, height, rop)
}

#[allow(clippy::too_many_arguments)]
pub extern "win64" fn stretch_blt(
    dst: Hdc,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    src: Hdc,
    sx: i32,
    sy: i32,
    swidth: i32,
    sheight: i32,
    rop: u32,
) -> Bool {
    blit(dst, x, y, width, height, src, sx, sy, swidth, sheight, rop)
}

#[allow(clippy::too_many_arguments)]
pub extern "win64" fn alpha_blend(
    dst: Hdc,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    src: Hdc,
    sx: i32,
    sy: i32,
    swidth: i32,
    sheight: i32,
    blend_fn: u32,
) -> Bool {
    if width <= 0 || height <= 0 || swidth <= 0 || sheight <= 0 {
        return 0;
    }
    let const_alpha = (blend_fn >> 16) & 0xff;
    let alpha_format = (blend_fn >> 24) & 0xff;
    let mut g = gdi_lock();
    let Some(from_surf) = g.ctx(src).map(|dc| dc.surf) else {
        return 0;
    };
    let Some(dc) = g.ctx(dst) else {
        return 0;
    };
    if dc.surf.base.is_null() || from_surf.base.is_null() {
        return 0;
    }
    let visible = Rect::new(x, y, x.saturating_add(width), y.saturating_add(height)).intersect(&dc.clip);
    if visible.is_empty() {
        return 1;
    }
    for dy in visible.top..visible.bottom {
        let source_y = sy + ((dy - y) as i64 * sheight as i64 / height as i64) as i32;
        if !(0..from_surf.height).contains(&source_y) {
            continue;
        }
        for dx in visible.left..visible.right {
            let source_x = sx + ((dx - x) as i64 * swidth as i64 / width as i64) as i32;
            if !(0..from_surf.width).contains(&source_x) {
                continue;
            }
            // SAFETY: both coordinates checked inside surfaces.
            unsafe {
                let sp = from_surf.at(source_x, source_y).read();
                let dp = dc.surf.at(dx, dy).read();
                let a = if alpha_format & 1 != 0 {
                    (((sp >> 24) & 0xff) * const_alpha + 127) / 255
                } else {
                    const_alpha
                };
                dc.surf.at(dx, dy).write(mix(sp, dp, a));
            }
        }
    }
    dc.mark(visible);
    1
}

struct Dib {
    width: i32,
    rows: i32,
    top_down: bool,
    bytes: u32,
    pitch: usize,
    bits: *const u8,
}

impl Dib {
    fn new(info: *const u8, bits: *const u8) -> Option<Dib> {
        if info.is_null() || bits.is_null() {
            return None;
        }
        // SAFETY: caller's promise.
        let (width, height, count, compression) = unsafe {
            (
                (info.add(4) as *const i32).read_unaligned(),
                (info.add(8) as *const i32).read_unaligned(),
                (info.add(14) as *const u16).read_unaligned(),
                (info.add(16) as *const u32).read_unaligned(),
            )
        };
        let bytes = match (count, compression) {
            (32, 0 | 3) => 4,
            (24, 0) => 3,
            _ => return None,
        };
        if !(width > 0 && height != 0 && width < 1 << 14 && height.unsigned_abs() < 1 << 14) {
            return None;
        }
        let pitch = (width as usize * bytes as usize).next_multiple_of(4);
        Some(Dib {
            width,
            rows: height.abs(),
            top_down: height < 0,
            bytes,
            pitch,
            bits,
        })
    }

    #[inline]
    fn row_ptr(&self, y: i32) -> *const u8 {
        let row = if self.top_down { y } else { self.rows - 1 - y } as usize;
        // SAFETY: `y` checked in bounds.
        unsafe { self.bits.add(row * self.pitch) }
    }

    #[inline]
    fn pixel(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.width || y >= self.rows {
            return 0;
        }
        // SAFETY: inside DIB buffer.
        unsafe {
            let at = self.row_ptr(y).add(x as usize * self.bytes as usize);
            u32::from(at.read()) | u32::from(at.add(1).read()) << 8 | u32::from(at.add(2).read()) << 16
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_dib(
    hdc: Hdc,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    sx: i32,
    sy: i32,
    swidth: i32,
    sheight: i32,
    dib: &Dib,
) -> i32 {
    if width <= 0 || height <= 0 || swidth <= 0 || sheight <= 0 {
        return 0;
    }
    let mut g = gdi_lock();
    let Some(dc) = g.ctx(hdc) else {
        return 0;
    };
    if dc.surf.base.is_null() {
        return 0;
    }
    let visible = Rect::new(x, y, x.saturating_add(width), y.saturating_add(height)).intersect(&dc.clip);
    if visible.is_empty() {
        return height;
    }
    let vis_w = (visible.right - visible.left) as usize;
    if width == swidth && height == sheight {
        let sx0 = sx + (visible.left - x);
        let sx_in_bounds = sx0 >= 0 && sx0.saturating_add(vis_w as i32) <= dib.width;
        for dy in visible.top..visible.bottom {
            let source_y = sy + (dy - y);
            // SAFETY: inside clip and surface.
            let dst_row = unsafe { std::slice::from_raw_parts_mut(dc.surf.at(visible.left, dy), vis_w) };
            if source_y >= 0 && source_y < dib.rows && sx_in_bounds {
                // SAFETY: inside DIB buffer.
                let row_base = unsafe { dib.row_ptr(source_y).add(sx0 as usize * dib.bytes as usize) };
                if dib.bytes == 4 {
                    for (i, d) in dst_row.iter_mut().enumerate() {
                        // SAFETY: 4 bytes per pixel.
                        *d = unsafe { (row_base.add(i * 4) as *const u32).read_unaligned() & 0x00ff_ffff };
                    }
                } else {
                    for (i, d) in dst_row.iter_mut().enumerate() {
                        // SAFETY: 3 bytes per pixel.
                        let p = unsafe { row_base.add(i * 3) };
                        *d = unsafe {
                            u32::from(p.read()) | u32::from(p.add(1).read()) << 8 | u32::from(p.add(2).read()) << 16
                        };
                    }
                }
            } else {
                for (i, d) in dst_row.iter_mut().enumerate() {
                    *d = dib.pixel(sx0 + i as i32, source_y);
                }
            }
        }
        dc.mark(visible);
        return height;
    }
    let src_xs: Vec<i32> = (visible.left..visible.right)
        .map(|dx| sx + ((dx - x) as i64 * swidth as i64 / width as i64) as i32)
        .collect();
    for dy in visible.top..visible.bottom {
        let source_y = sy + ((dy - y) as i64 * sheight as i64 / height as i64) as i32;
        // SAFETY: inside clip and surface.
        let dst_row = unsafe { std::slice::from_raw_parts_mut(dc.surf.at(visible.left, dy), vis_w) };
        for (d, &source_x) in dst_row.iter_mut().zip(src_xs.iter()) {
            *d = dib.pixel(source_x, source_y);
        }
    }
    dc.mark(visible);
    height
}

#[allow(clippy::too_many_arguments)]
pub extern "win64" fn stretch_di_bits(
    hdc: Hdc,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    sx: i32,
    sy: i32,
    swidth: i32,
    sheight: i32,
    bits: *const u8,
    info: *const u8,
    _usage: u32,
    _rop: u32,
) -> i32 {
    match Dib::new(info, bits) {
        Some(dib) => draw_dib(hdc, x, y, width, height, sx, sy, swidth, sheight, &dib),
        None => 0,
    }
}

#[allow(clippy::too_many_arguments)]
pub extern "win64" fn set_di_bits_to_device(
    hdc: Hdc,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    sx: i32,
    sy: i32,
    _start_scan: u32,
    _lines: u32,
    bits: *const u8,
    info: *const u8,
    _usage: u32,
) -> i32 {
    match Dib::new(info, bits) {
        Some(dib) => draw_dib(hdc, x, y, width as i32, height as i32, sx, sy, width as i32, height as i32, &dib),
        None => 0,
    }
}

pub extern "win64" fn get_device_caps(hdc: Hdc, index: i32) -> i32 {
    let mut g = gdi_lock();
    let Some(dc) = g.ctx(hdc) else {
        return 0;
    };
    match index {
        8 => dc.surf.width,
        10 => dc.surf.height,
        12 => 32,
        14 => 1,
        88 | 90 => 96,
        _ => 0,
    }
}

pub extern "win64" fn save_dc(hdc: Hdc) -> i32 {
    let mut g = gdi_lock();
    let Some(dc) = g.ctx(hdc) else {
        return 0;
    };
    let saved = Saved {
        text_color: dc.text_color,
        bk_color: dc.bk_color,
        opaque: dc.opaque,
        align: dc.align,
        pen: dc.pen,
        brush: dc.brush,
        font: dc.font,
        bitmap: dc.bitmap,
        clip: dc.clip,
    };
    dc.saved.push(saved);
    dc.saved.len() as i32
}

pub extern "win64" fn restore_dc(hdc: Hdc, level: i32) -> Bool {
    let mut g = gdi_lock();
    let bitmap_to_select = {
        let Some(dc) = g.ctx(hdc) else {
            return 0;
        };
        let keep = if level < 0 {
            (dc.saved.len() as i32 + level).max(0)
        } else {
            level - 1
        };
        if keep < 0 || keep as usize >= dc.saved.len() {
            return 0;
        }
        let saved = dc.saved[keep as usize].clone();
        dc.saved.truncate(keep as usize);
        dc.text_color = saved.text_color;
        dc.bk_color = saved.bk_color;
        dc.opaque = saved.opaque;
        dc.align = saved.align;
        dc.pen = saved.pen;
        dc.brush = saved.brush;
        dc.font = saved.font;
        dc.clip = saved.clip;
        (dc.bitmap != saved.bitmap).then_some(saved.bitmap)
    };
    drop(g);
    if let Some(bm) = bitmap_to_select {
        select_object(hdc, bm);
    }
    1
}

pub extern "win64" fn intersect_clip_rect(hdc: Hdc, left: i32, top: i32, right: i32, bottom: i32) -> i32 {
    let mut g = gdi_lock();
    let Some(dc) = g.ctx(hdc) else {
        return 0;
    };
    dc.clip = dc.clip.intersect(&Rect::new(left, top, right, bottom));
    if dc.clip.is_empty() { 1 } else { 2 }
}

/// # Safety
/// `out` is null or writable `RECT`.
pub unsafe extern "win64" fn get_clip_box(hdc: Hdc, out: *mut Rect) -> i32 {
    let mut g = gdi_lock();
    let Some(dc) = g.ctx(hdc) else {
        return 0;
    };
    let clip = dc.clip;
    drop(g);
    if !out.is_null() {
        // SAFETY: caller's promise.
        unsafe { out.write_unaligned(clip) };
    }
    if clip.is_empty() { 1 } else { 2 }
}

pub extern "win64" fn one() -> i32 {
    1
}

pub extern "win64" fn set_map_mode(_hdc: Hdc, _mode: i32) -> i32 {
    1
}

pub fn fill_rect(hdc: Hdc, rect: Rect, brush: usize) -> bool {
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return false;
    };
    if let Some(color) = brush_pixel_with(objs, brush) {
        dc.fill(rect, color);
    }
    true
}

pub fn frame_rect(hdc: Hdc, rect: Rect, brush: usize) -> bool {
    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return false;
    };
    if let Some(color) = brush_pixel_with(objs, brush) {
        dc.fill(Rect::new(rect.left, rect.top, rect.right, rect.top + 1), color);
        dc.fill(Rect::new(rect.left, rect.bottom - 1, rect.right, rect.bottom), color);
        dc.fill(Rect::new(rect.left, rect.top, rect.left + 1, rect.bottom), color);
        dc.fill(Rect::new(rect.right - 1, rect.top, rect.right, rect.bottom), color);
    }
    true
}

pub fn draw_text(hdc: Hdc, text: &str, rect: &mut Rect, flags: u32) -> i32 {
    const CENTER: u32 = 0x1;
    const RIGHT: u32 = 0x2;
    const VCENTER: u32 = 0x4;
    const BOTTOM: u32 = 0x8;
    const WORDBREAK: u32 = 0x10;
    const SINGLELINE: u32 = 0x20;
    const CALCRECT: u32 = 0x400;
    const NOPREFIX: u32 = 0x800;

    let mut g = gdi_lock();
    let Some((dc, objs)) = g.split_ctx(hdc) else {
        return 0;
    };
    let style = dc.style(objs);
    let (_, line, _) = text_size("Hg", style);
    let text: String = if flags & NOPREFIX != 0 {
        text.into()
    } else {
        text.replace('&', "")
    };
    let room = (rect.right - rect.left).max(1);
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.split('\n') {
        let paragraph = paragraph.trim_end_matches('\r');
        if flags & WORDBREAK == 0 || flags & SINGLELINE != 0 {
            lines.push(paragraph.into());
            if flags & SINGLELINE != 0 {
                break;
            }
            continue;
        }
        let mut current = String::new();
        for word in paragraph.split(' ') {
            let candidate = if current.is_empty() {
                word.into()
            } else {
                format!("{current} {word}")
            };
            if !current.is_empty() && text_size(&candidate, style).0 > room {
                lines.push(std::mem::take(&mut current));
                current = word.into();
            } else {
                current = candidate;
            }
        }
        lines.push(current);
    }
    if flags & SINGLELINE != 0 && lines.is_empty() {
        lines.push(String::new());
    }
    let total = line * lines.len() as i32;
    let widest = lines.iter().map(|l| text_size(l, style).0).max().unwrap_or(0);
    if flags & CALCRECT != 0 {
        rect.right = rect.left + if flags & WORDBREAK != 0 { room } else { widest };
        rect.bottom = rect.top + total;
        return total;
    }
    let mut y = if flags & VCENTER != 0 && flags & SINGLELINE != 0 {
        rect.top + (rect.bottom - rect.top - total) / 2
    } else if flags & BOTTOM != 0 && flags & SINGLELINE != 0 {
        rect.bottom - total
    } else {
        rect.top
    };
    let saved = dc.clip;
    dc.clip = dc.clip.intersect(rect);
    let (align, opaque) = (dc.align, dc.opaque);
    dc.align = 0;
    for l in &lines {
        let width = text_size(l, style).0;
        let x = if flags & CENTER != 0 {
            rect.left + (room - width) / 2
        } else if flags & RIGHT != 0 {
            rect.right - width
        } else {
            rect.left
        };
        dc.text(objs, x, y, l);
        y += line;
    }
    dc.align = align;
    dc.opaque = opaque;
    dc.clip = saved;
    total
}

// ---------------------------------------------------------------- WGL pixel formats & SwapBuffers

pub extern "win64" fn choose_pixel_format(_hdc: Hdc, _pfd: *const u8) -> i32 {
    1
}

pub extern "win64" fn set_pixel_format(hdc: Hdc, format: i32, _pfd: *const u8) -> Bool {
    if format <= 0 {
        return 0;
    }
    let mut g = gdi_lock();
    let hwnd = g.ctx(hdc).map_or(0, |dc| dc.hwnd);
    if hwnd != 0 {
        g.pixel_formats.insert(hwnd, format);
    }
    1
}

pub extern "win64" fn get_pixel_format(hdc: Hdc) -> i32 {
    let mut g = gdi_lock();
    let hwnd = g.ctx(hdc).map_or(0, |dc| dc.hwnd);
    *g.pixel_formats.get(&hwnd).unwrap_or(&1)
}

/// # Safety
/// `pfd` is null or writable `PIXELFORMATDESCRIPTOR` (40 bytes).
pub unsafe extern "win64" fn describe_pixel_format(_hdc: Hdc, _format: i32, bytes: u32, pfd: *mut u8) -> i32 {
    if !pfd.is_null() && bytes >= 40 {
        let mut buf = [0u8; 40];
        buf[0..2].copy_from_slice(&40u16.to_le_bytes()); // nSize
        buf[2..4].copy_from_slice(&1u16.to_le_bytes()); // nVersion
        buf[4..8].copy_from_slice(&(0x1 | 0x4 | 0x20u32).to_le_bytes()); // PFD_DOUBLEBUFFER | DRAW_TO_WINDOW | SUPPORT_OPENGL
        buf[8] = 0; // PFD_TYPE_RGBA
        buf[9] = 32; // cColorBits
        buf[10] = 8; // cRedBits
        buf[11] = 16; // cRedShift
        buf[12] = 8; // cGreenBits
        buf[13] = 8; // cGreenShift
        buf[14] = 8; // cBlueBits
        buf[15] = 0; // cBlueShift
        buf[16] = 8; // cAlphaBits
        buf[17] = 24; // cAlphaShift
        buf[23] = 24; // cDepthBits
        buf[24] = 8; // cStencilBits
        // SAFETY: caller's promise.
        unsafe { std::ptr::copy_nonoverlapping(buf.as_ptr(), pfd, 40) };
    }
    1
}

pub extern "win64" fn swap_buffers(hdc: Hdc) -> Bool {
    if crate::gfx::opengl::try_swap_buffers_fast(hdc) {
        return 1;
    }
    let hwnd = dc_hwnd(hdc).unwrap_or(0);
    if hwnd == 0 {
        return 0;
    }
    if crate::gfx::opengl::try_swap_buffers(hwnd) {
        return 1;
    }
    user::commit_window_full(hwnd);
    1
}

pub extern "win64" fn create_bitmap(
    w: i32,
    h: i32,
    _planes: u32,
    _bpp: u32,
    _bits: *const u8,
) -> usize {
    let mut g = gdi_lock();
    let width = w.max(1);
    let height = h.max(1);
    add_object(
        &mut g,
        Object::Bitmap(Bitmap {
            width,
            height,
            bits: vec![0; (width as usize) * (height as usize)],
            flipped: false,
        }),
    )
}

pub extern "win64" fn create_dc_w(
    _driver: *const u16,
    _device: *const u16,
    _port: *const u16,
    _devmode: *const u8,
) -> Hdc {
    create_compatible_dc(0)
}

pub extern "win64" fn create_rect_rgn(_l: i32, _t: i32, _r: i32, _b: i32) -> usize {
    let mut g = gdi_lock();
    add_object(
        &mut g,
        Object::Bitmap(Bitmap {
            width: 1,
            height: 1,
            bits: vec![0],
            flipped: false,
        }),
    )
}

/// # Safety
/// `ramp` points at 3 * 256 `u16` values (1536 bytes).
pub unsafe extern "win64" fn get_device_gamma_ramp(_hdc: Hdc, ramp: *mut u16) -> Bool {
    if ramp.is_null() {
        return 0;
    }
    for ch in 0..3usize {
        for i in 0..256usize {
            let val = ((i * 65535) / 255) as u16;
            unsafe { ramp.add(ch * 256 + i).write_unaligned(val) };
        }
    }
    1
}

pub extern "win64" fn set_device_gamma_ramp(_hdc: Hdc, _ramp: *const u16) -> Bool {
    1
}

/// `GetObjectA`: fills `BITMAP`, `LOGBRUSH`, `LOGPEN`, or `LOGFONTA` from the GDI object table.
///
/// # Safety
/// `out` must be null or writable for `cb` bytes.
pub unsafe extern "win64" fn get_object_a(handle: usize, cb: i32, out: *mut u8) -> i32 {
    if handle == 0 {
        return 0;
    }
    let mut g = gdi_lock();
    let Some(idx) = object_index(&g.objects, handle) else {
        const SZ: i32 = 32;
        if out.is_null() {
            return SZ;
        }
        if cb >= SZ {
            unsafe {
                std::ptr::write_bytes(out, 0, SZ as usize);
                (out.add(4) as *mut i32).write_unaligned(16);
                (out.add(8) as *mut i32).write_unaligned(16);
                (out.add(12) as *mut i32).write_unaligned(64);
                (out.add(16) as *mut u16).write_unaligned(1);
                (out.add(18) as *mut u16).write_unaligned(32);
            }
            return SZ;
        }
        return 0;
    };
    match &mut g.objects[idx] {
        Object::Bitmap(bm) => {
            const SZ: i32 = 32; // sizeof(BITMAP) on x86-64
            if out.is_null() {
                return SZ;
            }
            if cb < SZ {
                return 0;
            }
            unsafe {
                std::ptr::write_bytes(out, 0, SZ as usize);
                (out.add(0) as *mut i32).write_unaligned(0); // bmType
                (out.add(4) as *mut i32).write_unaligned(bm.width);
                (out.add(8) as *mut i32).write_unaligned(bm.height);
                (out.add(12) as *mut i32).write_unaligned(bm.width * 4); // bmWidthBytes
                (out.add(16) as *mut u16).write_unaligned(1); // bmPlanes
                (out.add(18) as *mut u16).write_unaligned(32); // bmBitsPixel
                (out.add(24) as *mut *mut u32).write_unaligned(bm.bits.as_mut_ptr());
            }
            SZ
        }
        Object::Brush { color, null } => {
            const SZ: i32 = 16; // sizeof(LOGBRUSH) on x86-64
            if out.is_null() {
                return SZ;
            }
            if cb < SZ {
                return 0;
            }
            unsafe {
                std::ptr::write_bytes(out, 0, SZ as usize);
                (out.add(0) as *mut u32).write_unaligned(if *null { 1 } else { 0 });
                (out.add(4) as *mut u32).write_unaligned(*color);
            }
            SZ
        }
        Object::Pen { color, width, null } => {
            const SZ: i32 = 16; // sizeof(LOGPEN)
            if out.is_null() {
                return SZ;
            }
            if cb < SZ {
                return 0;
            }
            unsafe {
                std::ptr::write_bytes(out, 0, SZ as usize);
                (out.add(0) as *mut u32).write_unaligned(if *null { 5 } else { 0 });
                (out.add(4) as *mut i32).write_unaligned(*width);
                (out.add(12) as *mut u32).write_unaligned(*color);
            }
            SZ
        }
        Object::Font { px, bold } => {
            const SZ: i32 = 60; // sizeof(LOGFONTA)
            if out.is_null() {
                return SZ;
            }
            if cb < SZ {
                return 0;
            }
            unsafe {
                std::ptr::write_bytes(out, 0, SZ as usize);
                (out.add(0) as *mut i32).write_unaligned(-(*px as i32));
                (out.add(16) as *mut i32).write_unaligned(if *bold { 700 } else { 400 });
                let face = b"Segoe UI\0";
                std::ptr::copy_nonoverlapping(face.as_ptr(), out.add(28), face.len());
            }
            SZ
        }
        Object::Free => 0,
    }
}
