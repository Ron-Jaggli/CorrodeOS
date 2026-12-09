//! msvcrt's string, wide-string, math, number, sorting, character, random,
//! and time functions. Thread-safe via `Mutex` tables and `AtomicU32` seed.

use core::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::format::{format, Args};
use crate::msvcrt::{errno, strlen, strncmp, wcslen};
use crate::text::{number, to_long, to_unsigned_long};

const ERANGE: i32 = 34;

// ---------------------------------------------------------------- narrow strings

/// # Safety
/// `to` has room for `from` after its string.
pub unsafe extern "win64" fn strcat(to: *mut u8, from: *const u8) -> *mut u8 {
    // SAFETY: caller's promise.
    unsafe {
        let at = to.add(strlen(to));
        core::ptr::copy(from, at, strlen(from) + 1);
    }
    to
}

/// # Safety
/// `to` has room for `len` bytes; `from` is zero-ended or `len` long.
pub unsafe extern "win64" fn strncpy(to: *mut u8, from: *const u8, len: usize) -> *mut u8 {
    let mut ended = false;
    for i in 0..len {
        // SAFETY: caller's promise.
        unsafe {
            let byte = if ended { 0 } else { from.add(i).read() };
            ended |= byte == 0;
            to.add(i).write(byte);
        }
    }
    to
}

/// # Safety
/// `text` is zero-ended.
pub unsafe extern "win64" fn strchr(text: *const u8, c: i32) -> *mut u8 {
    let want = c as u8;
    let mut at = text;
    loop {
        // SAFETY: caller's promise.
        let byte = unsafe { at.read() };
        if byte == want {
            return at.cast_mut();
        }
        if byte == 0 {
            return core::ptr::null_mut();
        }
        // SAFETY: before zero.
        at = unsafe { at.add(1) };
    }
}

/// # Safety
/// `text` is zero-ended.
pub unsafe extern "win64" fn strrchr(text: *const u8, c: i32) -> *mut u8 {
    let want = c as u8;
    // SAFETY: caller's promise.
    let len = unsafe { strlen(text) };
    (0..=len)
        .rev()
        // SAFETY: inside string.
        .find(|i| unsafe { text.add(*i).read() } == want)
        // SAFETY: inside string.
        .map_or(core::ptr::null_mut(), |i| unsafe { text.add(i) }.cast_mut())
}

/// # Safety
/// Both strings are zero-ended.
pub unsafe extern "win64" fn strstr(haystack: *const u8, needle: *const u8) -> *mut u8 {
    // SAFETY: caller's promise.
    let (len, want) = unsafe { (strlen(haystack), strlen(needle)) };
    if want > len {
        return core::ptr::null_mut();
    }
    for i in 0..=len - want {
        // SAFETY: in bounds.
        if unsafe { strncmp(haystack.add(i), needle, want) } == 0 {
            // SAFETY: in bounds.
            return unsafe { haystack.add(i) }.cast_mut();
        }
    }
    core::ptr::null_mut()
}

/// # Safety
/// `a` and `b` are zero-ended.
pub unsafe extern "win64" fn stricmp(a: *const u8, b: *const u8) -> i32 {
    // SAFETY: caller's promise.
    unsafe { strnicmp(a, b, usize::MAX) }
}

/// # Safety
/// `a` and `b` are zero-ended or `most` bytes.
pub unsafe extern "win64" fn strnicmp(a: *const u8, b: *const u8, most: usize) -> i32 {
    for i in 0..most {
        // SAFETY: caller's promise.
        let (x, y) = unsafe { (a.add(i).read().to_ascii_lowercase(), b.add(i).read().to_ascii_lowercase()) };
        if x != y || x == 0 {
            return x as i32 - y as i32;
        }
    }
    0
}

/// # Safety
/// `text` is zero-ended.
pub unsafe extern "win64" fn strdup(text: *const u8) -> *mut u8 {
    if text.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: caller's promise.
    let len = unsafe { strlen(text) };
    let dst = crate::process::allocate(len + 1, false);
    if !dst.is_null() {
        // SAFETY: `dst` is `len + 1` bytes.
        unsafe { core::ptr::copy_nonoverlapping(text, dst, len + 1) };
    }
    dst
}

/// # Safety
/// `memory` has `len` readable bytes.
pub unsafe extern "win64" fn memchr(memory: *const u8, c: i32, len: usize) -> *mut u8 {
    let want = c as u8;
    for i in 0..len {
        // SAFETY: caller's promise.
        if unsafe { memory.add(i).read() } == want {
            // SAFETY: in bounds.
            return unsafe { memory.add(i) }.cast_mut();
        }
    }
    core::ptr::null_mut()
}

// ---------------------------------------------------------------- wide strings

/// # Safety
/// `from` is zero-ended UTF-16; `to` has room.
pub unsafe extern "win64" fn wcscpy(to: *mut u16, from: *const u16) -> *mut u16 {
    // SAFETY: caller's promise.
    let len = unsafe { wcslen(from) };
    // SAFETY: caller's promise.
    unsafe { core::ptr::copy(from, to, len + 1) };
    to
}

/// # Safety
/// `to` has room for `from`.
pub unsafe extern "win64" fn wcscat(to: *mut u16, from: *const u16) -> *mut u16 {
    // SAFETY: caller's promise.
    unsafe {
        let at = to.add(wcslen(to));
        core::ptr::copy(from, at, wcslen(from) + 1);
    }
    to
}

/// # Safety
/// `to` has room for `len` units.
pub unsafe extern "win64" fn wcsncpy(to: *mut u16, from: *const u16, len: usize) -> *mut u16 {
    let mut ended = false;
    for i in 0..len {
        // SAFETY: caller's promise.
        unsafe {
            let u = if ended { 0 } else { from.add(i).read_unaligned() };
            ended |= u == 0;
            to.add(i).write_unaligned(u);
        }
    }
    to
}

/// # Safety
/// `a` and `b` are zero-ended or `most` units.
pub unsafe extern "win64" fn wcsncmp(a: *const u16, b: *const u16, most: usize) -> i32 {
    for i in 0..most {
        // SAFETY: caller's promise.
        let (x, y) = unsafe { (a.add(i).read_unaligned(), b.add(i).read_unaligned()) };
        if x != y || x == 0 {
            return i32::from(x) - i32::from(y);
        }
    }
    0
}

/// # Safety
/// `a` and `b` are zero-ended.
pub unsafe extern "win64" fn wcscmp(a: *const u16, b: *const u16) -> i32 {
    // SAFETY: caller's promise.
    unsafe { wcsncmp(a, b, usize::MAX) }
}

/// # Safety
/// `a` and `b` are zero-ended.
pub unsafe extern "win64" fn wcsicmp(a: *const u16, b: *const u16) -> i32 {
    let mut i = 0;
    loop {
        // SAFETY: caller's promise.
        let (x, y) = unsafe { (a.add(i).read_unaligned(), b.add(i).read_unaligned()) };
        let xl = if x < 128 { (x as u8).to_ascii_lowercase() as u16 } else { x };
        let yl = if y < 128 { (y as u8).to_ascii_lowercase() as u16 } else { y };
        if xl != yl || xl == 0 {
            return i32::from(xl) - i32::from(yl);
        }
        i += 1;
    }
}

/// # Safety
/// `text` is zero-ended UTF-16.
pub unsafe extern "win64" fn wcschr(text: *const u16, c: u16) -> *mut u16 {
    let mut at = text;
    loop {
        // SAFETY: caller's promise.
        let u = unsafe { at.read_unaligned() };
        if u == c {
            return at.cast_mut();
        }
        if u == 0 {
            return core::ptr::null_mut();
        }
        // SAFETY: before zero.
        at = unsafe { at.add(1) };
    }
}

/// # Safety
/// `text` is zero-ended UTF-16.
pub unsafe extern "win64" fn wcsrchr(text: *const u16, c: u16) -> *mut u16 {
    // SAFETY: caller's promise.
    let len = unsafe { wcslen(text) };
    (0..=len)
        .rev()
        // SAFETY: inside string.
        .find(|i| unsafe { text.add(*i).read_unaligned() } == c)
        // SAFETY: inside string.
        .map_or(core::ptr::null_mut(), |i| unsafe { text.add(i) }.cast_mut())
}

/// # Safety
/// Both wide strings are zero-ended.
pub unsafe extern "win64" fn wcsstr(haystack: *const u16, needle: *const u16) -> *mut u16 {
    // SAFETY: caller's promise.
    let (len, want) = unsafe { (wcslen(haystack), wcslen(needle)) };
    if want > len {
        return core::ptr::null_mut();
    }
    for i in 0..=len - want {
        // SAFETY: in bounds.
        if unsafe { wcsncmp(haystack.add(i), needle, want) } == 0 {
            // SAFETY: in bounds.
            return unsafe { haystack.add(i) }.cast_mut();
        }
    }
    core::ptr::null_mut()
}

/// # Safety
/// `text` is zero-ended UTF-16.
pub unsafe extern "win64" fn wcsdup(text: *const u16) -> *mut u16 {
    if text.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: caller's promise.
    let len = unsafe { wcslen(text) };
    let dst = crate::process::allocate((len + 1) * 2, false) as *mut u16;
    if !dst.is_null() {
        // SAFETY: `dst` has room for `len + 1` units.
        unsafe { core::ptr::copy_nonoverlapping(text, dst, len + 1) };
    }
    dst
}

// ---------------------------------------------------------------- numbers

unsafe fn bytes<'a>(text: *const u8) -> &'a [u8] {
    // SAFETY: caller's promise.
    unsafe { core::slice::from_raw_parts(text, strlen(text)) }
}

fn set_errno(value: i32) {
    // SAFETY: thread-local errno pointer.
    unsafe { *errno() = value };
}

unsafe fn end_at(text: *const u8, len: usize, end: *mut *mut u8) {
    if !end.is_null() {
        // SAFETY: caller's promise.
        unsafe { end.write_unaligned(text.add(len).cast_mut()) };
    }
}

/// # Safety
/// As `strtol`.
pub unsafe extern "win64" fn strtol(text: *const u8, end: *mut *mut u8, base: i32) -> i32 {
    // SAFETY: caller's promise.
    let read = number(unsafe { bytes(text) }, base as u32);
    // SAFETY: caller's promise.
    unsafe { end_at(text, read.len, end) };
    let (value, out_of_range) = to_long(&read);
    if out_of_range {
        set_errno(ERANGE);
    }
    value
}

/// # Safety
/// As `strtoul`.
pub unsafe extern "win64" fn strtoul(text: *const u8, end: *mut *mut u8, base: i32) -> u32 {
    // SAFETY: caller's promise.
    let read = number(unsafe { bytes(text) }, base as u32);
    // SAFETY: caller's promise.
    unsafe { end_at(text, read.len, end) };
    let (value, out_of_range) = to_unsigned_long(&read);
    if out_of_range {
        set_errno(ERANGE);
    }
    value
}

/// # Safety
/// As `strtoll`.
pub unsafe extern "win64" fn strtoll(text: *const u8, end: *mut *mut u8, base: i32) -> i64 {
    // SAFETY: caller's promise.
    let read = number(unsafe { bytes(text) }, base as u32);
    // SAFETY: caller's promise.
    unsafe { end_at(text, read.len, end) };
    let Some(mag) = read.magnitude else {
        set_errno(ERANGE);
        return if read.negative { i64::MIN } else { i64::MAX };
    };
    if read.negative {
        let limit = (i64::MAX as u64) + 1;
        if mag > limit {
            set_errno(ERANGE);
            i64::MIN
        } else if mag == limit {
            i64::MIN
        } else {
            -(mag as i64)
        }
    } else if mag > i64::MAX as u64 {
        set_errno(ERANGE);
        i64::MAX
    } else {
        mag as i64
    }
}

/// # Safety
/// As `strtoull`.
pub unsafe extern "win64" fn strtoull(text: *const u8, end: *mut *mut u8, base: i32) -> u64 {
    // SAFETY: caller's promise.
    let read = number(unsafe { bytes(text) }, base as u32);
    // SAFETY: caller's promise.
    unsafe { end_at(text, read.len, end) };
    let Some(mag) = read.magnitude else {
        set_errno(ERANGE);
        return u64::MAX;
    };
    if read.negative {
        mag.wrapping_neg()
    } else {
        mag
    }
}

/// # Safety
/// `text` is zero-ended.
pub unsafe extern "win64" fn strtod(text: *const u8, end: *mut *mut u8) -> f64 {
    // SAFETY: caller's promise.
    let raw = unsafe { bytes(text) };
    let mut i = 0;
    while i < raw.len() && raw[i].is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < raw.len() && (raw[i] == b'+' || raw[i] == b'-') {
        i += 1;
    }
    let mut saw_digit = false;
    while i < raw.len() && raw[i].is_ascii_digit() {
        i += 1;
        saw_digit = true;
    }
    if i < raw.len() && raw[i] == b'.' {
        i += 1;
        while i < raw.len() && raw[i].is_ascii_digit() {
            i += 1;
            saw_digit = true;
        }
    }
    if !saw_digit {
        // SAFETY: caller's promise.
        unsafe { end_at(text, 0, end) };
        return 0.0;
    }
    if i < raw.len() && (raw[i] == b'e' || raw[i] == b'E') {
        let save = i;
        i += 1;
        if i < raw.len() && (raw[i] == b'+' || raw[i] == b'-') {
            i += 1;
        }
        let mut exp_digits = false;
        while i < raw.len() && raw[i].is_ascii_digit() {
            i += 1;
            exp_digits = true;
        }
        if !exp_digits {
            i = save;
        }
    }
    // SAFETY: caller's promise.
    unsafe { end_at(text, i, end) };
    std::str::from_utf8(&raw[start..i]).unwrap_or("0").parse::<f64>().unwrap_or(0.0)
}

/// # Safety
/// `text` is zero-ended.
pub unsafe extern "win64" fn strtof(text: *const u8, end: *mut *mut u8) -> f32 {
    // SAFETY: caller's promise.
    unsafe { strtod(text, end) as f32 }
}

/// # Safety
/// `text` is zero-ended.
pub unsafe extern "win64" fn atof(text: *const u8) -> f64 {
    // SAFETY: caller's promise.
    unsafe { strtod(text, core::ptr::null_mut()) }
}

/// # Safety
/// `text` is zero-ended.
pub unsafe extern "win64" fn atoi(text: *const u8) -> i32 {
    // SAFETY: caller's promise.
    to_long(&number(unsafe { bytes(text) }, 10)).0
}

/// # Safety
/// `text` is zero-ended.
pub unsafe extern "win64" fn atol(text: *const u8) -> i32 {
    // SAFETY: caller's promise.
    unsafe { atoi(text) }
}

/// # Safety
/// `text` is zero-ended.
pub unsafe extern "win64" fn atoi64(text: *const u8) -> i64 {
    // SAFETY: caller's promise.
    unsafe { strtoll(text, core::ptr::null_mut(), 10) }
}

// ---------------------------------------------------------------- math

macro_rules! math_f64_1 {
    ($($name:ident => $op:ident),* $(,)?) => {$(
        pub extern "win64" fn $name(x: f64) -> f64 { x.$op() }
    )*};
}

macro_rules! math_f32_1 {
    ($($name:ident => $op:ident),* $(,)?) => {$(
        pub extern "win64" fn $name(x: f32) -> f32 { x.$op() }
    )*};
}

math_f64_1! {
    m_sin => sin, m_cos => cos, m_tan => tan, m_sinh => sinh,
    m_asin => asin, m_acos => acos, m_atan => atan,
    m_sqrt => sqrt, m_exp => exp, m_log => ln, m_log10 => log10,
    m_floor => floor, m_ceil => ceil, m_fabs => abs,
}

math_f32_1! {
    m_sinf => sin, m_cosf => cos, m_tanf => tan,
    m_acosf => acos, m_logf => ln,
    m_sqrtf => sqrt, m_floorf => floor, m_ceilf => ceil, m_fabsf => abs,
}

pub extern "win64" fn m_fmaxf(x: f32, y: f32) -> f32 {
    x.max(y)
}
pub extern "win64" fn m_fminf(x: f32, y: f32) -> f32 {
    x.min(y)
}
pub extern "win64" fn m_hypot(x: f64, y: f64) -> f64 {
    x.hypot(y)
}

pub extern "win64" fn m_atan2(y: f64, x: f64) -> f64 {
    y.atan2(x)
}
pub extern "win64" fn m_atan2f(y: f32, x: f32) -> f32 {
    y.atan2(x)
}
pub extern "win64" fn m_pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}
pub extern "win64" fn m_powf(x: f32, y: f32) -> f32 {
    x.powf(y)
}
pub extern "win64" fn m_fmod(x: f64, y: f64) -> f64 {
    x % y
}
pub extern "win64" fn m_fmodf(x: f32, y: f32) -> f32 {
    x % y
}
pub extern "win64" fn m_ldexp(x: f64, exp: i32) -> f64 {
    x * 2.0f64.powi(exp)
}
/// # Safety
/// `exp` is writable.
pub unsafe extern "win64" fn m_frexp(x: f64, exp: *mut i32) -> f64 {
    if x == 0.0 {
        if !exp.is_null() {
            // SAFETY: caller's promise.
            unsafe { exp.write_unaligned(0) };
        }
        return 0.0;
    }
    let abs = x.abs();
    let e = abs.log2().floor() as i32 + 1;
    if !exp.is_null() {
        // SAFETY: caller's promise.
        unsafe { exp.write_unaligned(e) };
    }
    x * 2.0f64.powi(-e)
}

// ---------------------------------------------------------------- sorting

type Compare = extern "win64" fn(*const c_void, *const c_void) -> i32;

unsafe fn swap(a: *mut u8, b: *mut u8, size: usize) {
    if a != b {
        // SAFETY: caller's promise.
        unsafe { core::ptr::swap_nonoverlapping(a, b, size) };
    }
}

/// # Safety
/// `base` has `count` elements of `size` bytes.
pub unsafe extern "win64" fn qsort(base: *mut c_void, count: usize, size: usize, compare: Compare) {
    if count < 2 || size == 0 {
        return;
    }
    let base = base.cast::<u8>();
    // SAFETY: in bounds of array.
    let at = |i: usize| unsafe { base.add(i * size) };
    let less = |i: usize, j: usize| compare(at(i).cast(), at(j).cast()) < 0;
    let sift = |mut root: usize, len: usize| loop {
        let mut child = 2 * root + 1;
        if child >= len {
            break;
        }
        if child + 1 < len && less(child, child + 1) {
            child += 1;
        }
        if !less(root, child) {
            break;
        }
        // SAFETY: two distinct array slots.
        unsafe { swap(at(root), at(child), size) };
        root = child;
    };
    for root in (0..count / 2).rev() {
        sift(root, count);
    }
    for last in (1..count).rev() {
        // SAFETY: two distinct array slots.
        unsafe { swap(at(0), at(last), size) };
        sift(0, last);
    }
}

/// # Safety
/// `base` has `count` sorted elements of `size` bytes.
pub unsafe extern "win64" fn bsearch(
    key: *const c_void,
    base: *const c_void,
    count: usize,
    size: usize,
    compare: Compare,
) -> *mut c_void {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = low + (high - low) / 2;
        // SAFETY: `middle < count`.
        let element = unsafe { base.cast::<u8>().add(middle * size) };
        match compare(key, element.cast()) {
            0 => return element.cast_mut().cast(),
            order if order < 0 => high = middle,
            _ => low = middle + 1,
        }
    }
    core::ptr::null_mut()
}

// ---------------------------------------------------------------- env, rand, ctype, time

static GOT_ENV: OnceLock<Mutex<Vec<(String, usize)>>> = OnceLock::new();

fn got_env() -> &'static Mutex<Vec<(String, usize)>> {
    GOT_ENV.get_or_init(|| Mutex::new(Vec::new()))
}

/// # Safety
/// `name` is zero-ended.
pub unsafe extern "win64" fn getenv(name: *const u8) -> *mut u8 {
    // SAFETY: caller's promise.
    let name = String::from_utf8_lossy(unsafe { std::ffi::CStr::from_ptr(name.cast()) }.to_bytes()).into_owned();
    let Some(value) = crate::k32::env_get(&name) else {
        return core::ptr::null_mut();
    };
    let mut got = got_env().lock().unwrap();
    if let Some((_, ptr)) = got.iter().find(|(known, _)| *known == value) {
        return *ptr as *mut u8;
    }
    let text = crate::msvcrt::leak(value.as_bytes());
    got.push((value, text as usize));
    text
}

static SEED: AtomicU32 = AtomicU32::new(1);

pub extern "win64" fn srand(seed: u32) {
    SEED.store(seed, Ordering::Relaxed);
}

pub extern "win64" fn rand() -> i32 {
    let mut prev = SEED.load(Ordering::Relaxed);
    loop {
        let next = prev.wrapping_mul(214_013).wrapping_add(2_531_011);
        match SEED.compare_exchange_weak(prev, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return ((next >> 16) & 0x7fff) as i32,
            Err(cur) => prev = cur,
        }
    }
}

/// # Safety
/// As `vsprintf`.
pub unsafe extern "win64" fn vscprintf(text: *const u8, args: *const u64) -> i32 {
    // SAFETY: caller's promise.
    let count = unsafe { format(text, &mut Args(args), &mut |_| {}) };
    i32::try_from(count).unwrap_or(-1)
}

fn ascii(c: i32) -> Option<u8> {
    u8::try_from(c).ok().filter(u8::is_ascii)
}

macro_rules! class {
    ($($name:ident: $test:expr;)*) => {$(
        pub extern "win64" fn $name(c: i32) -> i32 {
            ascii(c).is_some_and($test) as i32
        }
    )*};
}

class! {
    isalnum: |b: u8| b.is_ascii_alphanumeric();
    isalpha: |b: u8| b.is_ascii_alphabetic();
    isdigit: |b: u8| b.is_ascii_digit();
    islower: |b: u8| b.is_ascii_lowercase();
    isupper: |b: u8| b.is_ascii_uppercase();
    isxdigit: |b: u8| b.is_ascii_hexdigit();
    ispunct: |b: u8| b.is_ascii_punctuation();
    isblank: |b: u8| b == b' ' || b == b'\t';
    isprint: |b: u8| (0x20..=0x7E).contains(&b);
    isspace: crate::text::is_space;
}

pub unsafe extern "win64" fn strnlen(text: *const u8, max_len: usize) -> usize {
    if text.is_null() {
        return 0;
    }
    let mut i = 0;
    while i < max_len && unsafe { text.add(i).read() } != 0 {
        i += 1;
    }
    i
}

pub unsafe extern "win64" fn wcsnlen(text: *const u16, max_len: usize) -> usize {
    if text.is_null() {
        return 0;
    }
    let mut i = 0;
    while i < max_len && unsafe { text.add(i).read_unaligned() } != 0 {
        i += 1;
    }
    i
}

pub unsafe extern "win64" fn strcspn(s: *const u8, reject: *const u8) -> usize {
    if s.is_null() || reject.is_null() {
        return 0;
    }
    let mut set = [false; 256];
    let mut r = reject;
    while unsafe { *r } != 0 {
        set[unsafe { *r } as usize] = true;
        r = unsafe { r.add(1) };
    }
    let mut len = 0;
    while unsafe { *s.add(len) } != 0 {
        if set[unsafe { *s.add(len) } as usize] {
            break;
        }
        len += 1;
    }
    len
}

pub unsafe extern "win64" fn strspn(s: *const u8, accept: *const u8) -> usize {
    if s.is_null() || accept.is_null() {
        return 0;
    }
    let mut set = [false; 256];
    let mut a = accept;
    while unsafe { *a } != 0 {
        set[unsafe { *a } as usize] = true;
        a = unsafe { a.add(1) };
    }
    let mut len = 0;
    while unsafe { *s.add(len) } != 0 {
        if !set[unsafe { *s.add(len) } as usize] {
            break;
        }
        len += 1;
    }
    len
}

pub unsafe extern "win64" fn strcoll(a: *const u8, b: *const u8) -> i32 {
    unsafe { crate::msvcrt::strcmp(a, b) }
}

pub unsafe extern "win64" fn strxfrm(dst: *mut u8, src: *const u8, n: usize) -> usize {
    let len = unsafe { crate::msvcrt::strlen(src) };
    if !dst.is_null() && n > 0 {
        let take = len.min(n - 1);
        unsafe {
            core::ptr::copy_nonoverlapping(src, dst, take);
            dst.add(take).write(0);
        }
    }
    len
}

pub unsafe extern "win64" fn wcscoll(a: *const u16, b: *const u16) -> i32 {
    unsafe { wcscmp(a, b) }
}

pub unsafe extern "win64" fn wcsxfrm(dst: *mut u16, src: *const u16, n: usize) -> usize {
    let len = unsafe { crate::msvcrt::wcslen(src) };
    if !dst.is_null() && n > 0 {
        let take = len.min(n - 1);
        unsafe {
            core::ptr::copy_nonoverlapping(src, dst, take);
            dst.add(take).write_unaligned(0);
        }
    }
    len
}

pub extern "win64" fn iswctype(wc: u16, desc: u16) -> i32 {
    let Some(b) = u8::try_from(wc).ok().filter(u8::is_ascii) else {
        return 0;
    };
    let mut m = 0u16;
    if b.is_ascii_uppercase() { m |= 0x0001; }
    if b.is_ascii_lowercase() { m |= 0x0002; }
    if b.is_ascii_digit() { m |= 0x0004; }
    if crate::text::is_space(b) { m |= 0x0008; }
    if b.is_ascii_punctuation() { m |= 0x0010; }
    if b.is_ascii_control() { m |= 0x0020; }
    if b == b' ' { m |= 0x0040; }
    if b.is_ascii_hexdigit() { m |= 0x0080; }
    i32::from((m & desc) != 0)
}

pub extern "win64" fn towlower(wc: u16) -> u16 {
    if let Some(b) = u8::try_from(wc).ok().filter(u8::is_ascii) {
        u16::from(b.to_ascii_lowercase())
    } else {
        wc
    }
}

pub extern "win64" fn towupper(wc: u16) -> u16 {
    if let Some(b) = u8::try_from(wc).ok().filter(u8::is_ascii) {
        u16::from(b.to_ascii_uppercase())
    } else {
        wc
    }
}

pub unsafe extern "win64" fn wcsftime(dst: *mut u16, max: usize, fmt: *const u16, tm: *const Tm) -> usize {
    if dst.is_null() || max == 0 || fmt.is_null() || tm.is_null() {
        return 0;
    }
    let f_str = unsafe { crate::k32::utf16_to_string(fmt) }.unwrap_or_default();
    let mut f_c = f_str.into_bytes();
    f_c.push(0);
    let mut narrow_out = vec![0u8; max];
    let n = unsafe { strftime(narrow_out.as_mut_ptr(), max, f_c.as_ptr(), tm) };
    if n == 0 {
        return 0;
    }
    for (i, &b) in narrow_out[..n].iter().enumerate() {
        unsafe { dst.add(i).write_unaligned(u16::from(b)) };
    }
    unsafe { dst.add(n).write_unaligned(0) };
    n
}

pub extern "win64" fn toupper(c: i32) -> i32 {
    ascii(c).map_or(c, |b| b.to_ascii_uppercase() as i32)
}

pub extern "win64" fn tolower(c: i32) -> i32 {
    ascii(c).map_or(c, |b| b.to_ascii_lowercase() as i32)
}

/// # Safety
/// `out` is null or writable.
pub unsafe extern "win64" fn time64(out: *mut i64) -> i64 {
    let now = crate::process::unix_seconds();
    if !out.is_null() {
        // SAFETY: caller's promise.
        unsafe { out.write_unaligned(now) };
    }
    now
}

/// # Safety
/// `out` is null or writable.
pub unsafe extern "win64" fn time32(out: *mut i32) -> i32 {
    let now = crate::process::unix_seconds() as i32;
    if !out.is_null() {
        // SAFETY: caller's promise.
        unsafe { out.write_unaligned(now) };
    }
    now
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Tm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
}

static TM_BUF: OnceLock<Mutex<Tm>> = OnceLock::new();

fn tm_from_unix(secs: i64) -> Tm {
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400) as i32;
    let wday = ((days + 4).rem_euclid(7)) as i32;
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
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let month_starts = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let yday = month_starts[(m - 1) as usize] + (d as i32 - 1) + i32::from(m > 2 && leap);
    Tm {
        tm_sec: rem % 60,
        tm_min: (rem % 3600) / 60,
        tm_hour: rem / 3600,
        tm_mday: d as i32,
        tm_mon: m as i32 - 1,
        tm_year: year - 1900,
        tm_wday: wday,
        tm_yday: yday,
        tm_isdst: 0,
    }
}

/// # Safety
/// `timep` points at `i64`.
pub unsafe extern "win64" fn gmtime(timep: *const i64) -> *mut Tm {
    if timep.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: caller's promise.
    let secs = unsafe { timep.read_unaligned() };
    let cell = TM_BUF.get_or_init(|| Mutex::new(tm_from_unix(0)));
    let mut guard = cell.lock().unwrap();
    *guard = tm_from_unix(secs);
    &mut *guard as *mut Tm
}

/// # Safety
/// `tm` is readable.
pub unsafe extern "win64" fn mktime(tm: *mut Tm) -> i64 {
    if tm.is_null() {
        return -1;
    }
    // SAFETY: caller's promise.
    let t = unsafe { tm.read_unaligned() };
    let mut y = i64::from(t.tm_year) + 1900;
    let mut m = i64::from(t.tm_mon) + 1;
    if m <= 2 {
        y -= 1;
        m += 12;
    }
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m - 3) + 2) / 5 + i64::from(t.tm_mday) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86400 + i64::from(t.tm_hour) * 3600 + i64::from(t.tm_min) * 60 + i64::from(t.tm_sec)
}

/// # Safety
/// `dst` holds `max` bytes; `fmt` is zero-ended; `tm` is readable.
pub unsafe extern "win64" fn strftime(dst: *mut u8, max: usize, fmt: *const u8, tm: *const Tm) -> usize {
    if dst.is_null() || max == 0 || fmt.is_null() || tm.is_null() {
        return 0;
    }
    // SAFETY: caller's promise.
    let f = unsafe { std::ffi::CStr::from_ptr(fmt.cast()) }.to_bytes();
    // SAFETY: caller's promise.
    let t = unsafe { tm.read_unaligned() };
    let mut out = String::new();
    let mut i = 0;
    while i < f.len() {
        if f[i] == b'%' && i + 1 < f.len() {
            i += 1;
            match f[i] {
                b'Y' => out.push_str(&format!("{:04}", t.tm_year + 1900)),
                b'm' => out.push_str(&format!("{:02}", t.tm_mon + 1)),
                b'd' => out.push_str(&format!("{:02}", t.tm_mday)),
                b'H' => out.push_str(&format!("{:02}", t.tm_hour)),
                b'M' => out.push_str(&format!("{:02}", t.tm_min)),
                b'S' => out.push_str(&format!("{:02}", t.tm_sec)),
                b'F' => out.push_str(&format!("{:04}-{:02}-{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday)),
                b'T' => out.push_str(&format!("{:02}:{:02}:{:02}", t.tm_hour, t.tm_min, t.tm_sec)),
                b'%' => out.push('%'),
                other => out.push(other as char),
            }
        } else {
            out.push(f[i] as char);
        }
        i += 1;
    }
    let bytes = out.as_bytes();
    if bytes.len() + 1 > max {
        return 0;
    }
    // SAFETY: `bytes.len() + 1 <= max`.
    unsafe {
        core::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
        dst.add(bytes.len()).write(0);
    }
    bytes.len()
}

pub extern "win64" fn clock() -> i32 {
    let ms = crate::process::now_ns() / 1_000_000;
    i32::try_from(ms).unwrap_or(i32::MAX)
}
