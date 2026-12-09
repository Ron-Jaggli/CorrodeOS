//! `vulkan-1.dll` translation: lazy `dlopen("libvulkan.so.1")`, cached
//! zero-allocation `extern "win64"` dispatch for Vulkan 1.0-1.4 + KHR/EXT
//! entry points (`vulkan_procs.rs`), WSI bridge translating
//! `VK_KHR_win32_surface` <-> `VK_KHR_xlib_surface` / `VK_EXT_headless_surface`,
//! ABI-safe debug messenger/report trampolines, and adapter enumeration helper.

use std::collections::HashMap;
use std::ffi::{c_char, c_void, CString};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::display;
use crate::gfx::vulkan_procs::{self, VK_CACHE, VK_CACHE_LEVEL};
use crate::k32;
use crate::sys::SharedLib;
use crate::translate::Export;
use crate::user;

const VK_SUCCESS: i32 = 0;
const VK_ERROR_INITIALIZATION_FAILED: i32 = -3;
const VK_ERROR_EXTENSION_NOT_PRESENT: i32 = -7;

#[derive(Clone, Debug)]
pub struct AdapterInfo {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub dedicated_vram: usize,
}

type VkGetInstProcFn = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void;
type VkGetDevProcFn = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void;

struct VkLib {
    lib: SharedLib,
    get_inst_proc: VkGetInstProcFn,
    get_dev_proc: VkGetDevProcFn,
}

// SAFETY: libvulkan loader functions are thread-safe.
unsafe impl Send for VkLib {}
// SAFETY: same as above.
unsafe impl Sync for VkLib {}

fn vk_lib() -> Option<&'static VkLib> {
    static LIB: OnceLock<Option<VkLib>> = OnceLock::new();
    LIB.get_or_init(|| {
        let lib = SharedLib::open_any(&["libvulkan.so.1", "libvulkan.so"]).ok()?;
        // SAFETY: standard Vulkan loader exports.
        unsafe {
            let get_inst_proc: VkGetInstProcFn = lib.sym("vkGetInstanceProcAddr")?;
            let get_dev_proc: VkGetDevProcFn = lib.sym("vkGetDeviceProcAddr")?;
            Some(VkLib {
                lib,
                get_inst_proc,
                get_dev_proc,
            })
        }
    })
    .as_ref()
}

static ACTIVE_INSTANCE: AtomicUsize = AtomicUsize::new(0);
static ACTIVE_DEVICE: AtomicUsize = AtomicUsize::new(0);
static QUEUE_PRESENT_FP: AtomicUsize = AtomicUsize::new(0);

fn reset_instance_and_device_caches() {
    QUEUE_PRESENT_FP.store(0, Ordering::Relaxed);
    for (slot, &lvl) in VK_CACHE.iter().zip(VK_CACHE_LEVEL.iter()) {
        if lvl >= 1 {
            slot.store(0, Ordering::Relaxed);
        }
    }
}

fn reset_device_cache() {
    QUEUE_PRESENT_FP.store(0, Ordering::Relaxed);
    for (slot, &lvl) in VK_CACHE.iter().zip(VK_CACHE_LEVEL.iter()) {
        if lvl >= 2 {
            slot.store(0, Ordering::Relaxed);
        }
    }
}

#[inline(never)]
pub(crate) fn resolve_vk_cached(idx: usize, level: u8, name: &str) -> usize {
    let Some(vk) = vk_lib() else {
        VK_CACHE[idx].store(1, Ordering::Relaxed);
        return 0;
    };
    let Ok(c_name) = CString::new(name) else {
        VK_CACHE[idx].store(1, Ordering::Relaxed);
        return 0;
    };
    let inst = ACTIVE_INSTANCE.load(Ordering::Acquire) as *mut c_void;
    let dev = ACTIVE_DEVICE.load(Ordering::Acquire) as *mut c_void;
    let mut ptr: *mut c_void = std::ptr::null_mut();

    // SAFETY: valid Vulkan loader function pointers and C string.
    unsafe {
        if level >= 2 && !dev.is_null() {
            ptr = (vk.get_dev_proc)(dev, c_name.as_ptr());
        }
        if ptr.is_null() && level >= 1 && !inst.is_null() {
            ptr = (vk.get_inst_proc)(inst, c_name.as_ptr());
        }
        if ptr.is_null() && level == 0 {
            ptr = (vk.get_inst_proc)(std::ptr::null_mut(), c_name.as_ptr());
        }
        if ptr.is_null() {
            if let Some(raw) = vk.lib.raw_sym(name) {
                ptr = raw;
            }
        }
    }

    if !ptr.is_null() {
        let addr = ptr as usize;
        VK_CACHE[idx].store(addr, Ordering::Relaxed);
        addr
    } else {
        VK_CACHE[idx].store(1, Ordering::Relaxed);
        0
    }
}

fn vk_global(name: &str) -> Option<*mut c_void> {
    let vk = vk_lib()?;
    if let Some(p) = vk.lib.raw_sym(name) {
        return Some(p);
    }
    let c = CString::new(name).ok()?;
    let p = unsafe { (vk.get_inst_proc)(std::ptr::null_mut(), c.as_ptr()) };
    if p.is_null() { None } else { Some(p) }
}

fn vk_inst(instance: *mut c_void, name: &str) -> Option<*mut c_void> {
    let vk = vk_lib()?;
    let c = CString::new(name).ok()?;
    let p = unsafe { (vk.get_inst_proc)(instance, c.as_ptr()) };
    if p.is_null() { None } else { Some(p) }
}

/// Probe host Vulkan ICD for primary physical device name, PCI IDs, and VRAM.
pub fn query_adapter_info() -> Option<AdapterInfo> {
    #[repr(C)]
    struct VkAppInfo {
        s_type: u32,
        next: *const c_void,
        app_name: *const c_char,
        app_ver: u32,
        eng_name: *const c_char,
        eng_ver: u32,
        api_ver: u32,
    }
    #[repr(C)]
    struct VkInstCreateInfo {
        s_type: u32,
        next: *const c_void,
        flags: u32,
        app_info: *const VkAppInfo,
        layer_count: u32,
        layers: *const *const c_char,
        ext_count: u32,
        exts: *const *const c_char,
    }
    type CreateInst =
        unsafe extern "C" fn(*const VkInstCreateInfo, *const c_void, *mut *mut c_void) -> i32;
    type EnumPhys =
        unsafe extern "C" fn(*mut c_void, *mut u32, *mut *mut c_void) -> i32;
    type GetProps = unsafe extern "C" fn(*mut c_void, *mut u8);
    type DestroyInst = unsafe extern "C" fn(*mut c_void, *const c_void);

    let create_fn: CreateInst = unsafe { std::mem::transmute(vk_global("vkCreateInstance")?) };
    let enum_fn: EnumPhys =
        unsafe { std::mem::transmute(vk_global("vkEnumeratePhysicalDevices")?) };
    let props_fn: GetProps =
        unsafe { std::mem::transmute(vk_global("vkGetPhysicalDeviceProperties")?) };
    let mem_fn: GetProps =
        unsafe { std::mem::transmute(vk_global("vkGetPhysicalDeviceMemoryProperties")?) };
    let destroy_fn: DestroyInst =
        unsafe { std::mem::transmute(vk_global("vkDestroyInstance")?) };

    let app_name = c"VerdigrisProbe".as_ptr();
    let app = VkAppInfo {
        s_type: 0,
        next: std::ptr::null(),
        app_name,
        app_ver: 1,
        eng_name: app_name,
        eng_ver: 1,
        api_ver: (1 << 22),
    };
    let info = VkInstCreateInfo {
        s_type: 1,
        next: std::ptr::null(),
        flags: 0,
        app_info: &app,
        layer_count: 0,
        layers: std::ptr::null(),
        ext_count: 0,
        exts: std::ptr::null(),
    };
    let mut inst: *mut c_void = std::ptr::null_mut();
    if unsafe { create_fn(&info, std::ptr::null(), &mut inst) } != 0 || inst.is_null() {
        return None;
    }

    let mut count = 0u32;
    let mut res = None;
    if unsafe { enum_fn(inst, &mut count, std::ptr::null_mut()) } == 0 && count > 0 {
        let mut phys = vec![std::ptr::null_mut(); count as usize];
        if unsafe { enum_fn(inst, &mut count, phys.as_mut_ptr()) } == 0 && !phys.is_empty() {
            // Verified VkPhysicalDeviceProperties layout: vendorID=8, deviceID=12, deviceName=20
            let mut props = vec![0u8; 824];
            unsafe { props_fn(phys[0], props.as_mut_ptr()) };
            let vendor_id = u32::from_le_bytes([props[8], props[9], props[10], props[11]]);
            let device_id = u32::from_le_bytes([props[12], props[13], props[14], props[15]]);
            let name_slice = &props[20..276];
            let end = name_slice.iter().position(|&b| b == 0).unwrap_or(256);
            let name = String::from_utf8_lossy(&name_slice[..end]).into_owned();

            // Verified VkPhysicalDeviceMemoryProperties: memoryHeapCount=260, memoryHeaps=264
            let mut mem = vec![0u8; 520];
            unsafe { mem_fn(phys[0], mem.as_mut_ptr()) };
            let heap_size = u64::from_le_bytes([
                mem[264], mem[265], mem[266], mem[267], mem[268], mem[269], mem[270], mem[271],
            ]) as usize;

            res = Some(AdapterInfo {
                name,
                vendor_id,
                device_id,
                dedicated_vram: heap_size,
            });
        }
    }
    unsafe { destroy_fn(inst, std::ptr::null()) };
    res
}

// ---------------------------------------------------------------- Windows Vulkan ABI & WSI Wrappers

#[repr(C)]
#[derive(Clone, Copy)]
pub struct VkExtensionProperties {
    extension_name: [u8; 256],
    spec_version: u32,
}

#[repr(C)]
pub struct VkInstanceCreateInfoWin {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    p_app_info: *const c_void,
    enabled_layer_count: u32,
    pp_enabled_layer_names: *const *const c_char,
    enabled_extension_count: u32,
    pp_enabled_extension_names: *const *const c_char,
}

#[repr(C)]
struct VkDeviceCreateInfoWin {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    queue_create_info_count: u32,
    p_queue_create_infos: *const c_void,
    enabled_layer_count: u32,
    pp_enabled_layer_names: *const *const c_char,
    enabled_extension_count: u32,
    pp_enabled_extension_names: *const *const c_char,
    p_enabled_features: *const c_void,
}

#[repr(C)]
pub struct VkWin32SurfaceCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    hinstance: usize,
    hwnd: usize,
}

#[repr(C)]
struct VkXlibSurfaceCreateInfo {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    dpy: *mut c_void,
    window: u64,
}

#[repr(C)]
struct VkHeadlessSurfaceCreateInfoExt {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
}

/// # Safety
/// Valid Vulkan loader pointers expected when non-null.
pub unsafe extern "win64" fn vk_enumerate_instance_extension_properties(
    layer_name: *const c_char,
    prop_count: *mut u32,
    props: *mut VkExtensionProperties,
) -> i32 {
    type Fn = unsafe extern "C" fn(*const c_char, *mut u32, *mut VkExtensionProperties) -> i32;
    let Some(sym) = vk_global("vkEnumerateInstanceExtensionProperties") else {
        return VK_ERROR_INITIALIZATION_FAILED;
    };
    let f: Fn = unsafe { std::mem::transmute(sym) };
    let res = unsafe { f(layer_name, prop_count, props) };
    if res >= 0 && !props.is_null() && !prop_count.is_null() {
        let count = unsafe { prop_count.read_unaligned() } as usize;
        let headless = display::is_headless();
        let mut has_win32 = false;
        let mut xlib_idx = None;
        let mut headless_idx = None;
        for i in 0..count {
            let p = unsafe { &*props.add(i) };
            let end = p.extension_name.iter().position(|&b| b == 0).unwrap_or(256);
            match &p.extension_name[..end] {
                b"VK_KHR_win32_surface" => has_win32 = true,
                b"VK_KHR_xlib_surface" => xlib_idx = Some(i),
                b"VK_EXT_headless_surface" => headless_idx = Some(i),
                _ => {}
            }
        }
        if !has_win32 {
            let target = if headless {
                headless_idx.or(xlib_idx)
            } else {
                xlib_idx.or(headless_idx)
            };
            if let Some(idx) = target {
                let p = unsafe { &mut *props.add(idx) };
                p.extension_name.fill(0);
                p.extension_name[..b"VK_KHR_win32_surface".len()]
                    .copy_from_slice(b"VK_KHR_win32_surface");
            }
        }
    }
    res
}

/// # Safety
/// Valid instance create info and output pointers.
pub unsafe extern "win64" fn vk_create_instance(
    create_info: *const VkInstanceCreateInfoWin,
    _alloc: *const c_void,
    instance: *mut *mut c_void,
) -> i32 {
    if create_info.is_null() || instance.is_null() {
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    type Fn =
        unsafe extern "C" fn(*const VkInstanceCreateInfoWin, *const c_void, *mut *mut c_void) -> i32;
    let Some(sym) = vk_global("vkCreateInstance") else {
        return VK_ERROR_INITIALIZATION_FAILED;
    };
    let f: Fn = unsafe { std::mem::transmute(sym) };

    let orig = unsafe { create_info.read_unaligned() };
    let mut cstrings: Vec<CString> = Vec::new();
    let mut ptrs: Vec<*const c_char> = Vec::new();
    let replacement = if display::is_headless() {
        "VK_EXT_headless_surface"
    } else {
        "VK_KHR_xlib_surface"
    };
    if orig.enabled_extension_count > 0 && !orig.pp_enabled_extension_names.is_null() {
        for i in 0..orig.enabled_extension_count as usize {
            let p = unsafe { *orig.pp_enabled_extension_names.add(i) };
            let name = unsafe { k32::cstr_to_string(p as *const u8) }.unwrap_or_default();
            let mapped = if name == "VK_KHR_win32_surface" {
                replacement.to_string()
            } else {
                name
            };
            let cs = CString::new(mapped).unwrap_or_else(|_| CString::new("").unwrap());
            ptrs.push(cs.as_ptr());
            cstrings.push(cs);
        }
    }
    let patched = VkInstanceCreateInfoWin {
        enabled_extension_count: ptrs.len() as u32,
        pp_enabled_extension_names: if ptrs.is_empty() {
            std::ptr::null()
        } else {
            ptrs.as_ptr()
        },
        ..orig
    };
    let res = unsafe { f(&patched, std::ptr::null(), instance) };
    if res == VK_SUCCESS {
        let inst = unsafe { instance.read_unaligned() };
        if !inst.is_null() {
            ACTIVE_INSTANCE.store(inst as usize, Ordering::Release);
            reset_instance_and_device_caches();
        }
    }
    res
}

/// # Safety
/// Valid Vulkan instance handle.
pub unsafe extern "win64" fn vk_destroy_instance(inst: *mut c_void, _alloc: *const c_void) {
    type Fn = unsafe extern "C" fn(*mut c_void, *const c_void);
    if !inst.is_null() && ACTIVE_INSTANCE.load(Ordering::Acquire) == inst as usize {
        ACTIVE_INSTANCE.store(0, Ordering::Release);
        ACTIVE_DEVICE.store(0, Ordering::Release);
        reset_instance_and_device_caches();
    }
    if let Some(sym) = vk_inst(inst, "vkDestroyInstance").or_else(|| vk_global("vkDestroyInstance")) {
        let f: Fn = unsafe { std::mem::transmute(sym) };
        unsafe { f(inst, std::ptr::null()) };
    }
}

/// # Safety
/// Valid Vulkan instance and count/output pointers.
pub unsafe extern "win64" fn vk_enumerate_physical_devices(
    inst: *mut c_void,
    count: *mut u32,
    phys: *mut *mut c_void,
) -> i32 {
    type Fn = unsafe extern "C" fn(*mut c_void, *mut u32, *mut *mut c_void) -> i32;
    let Some(sym) = vk_inst(inst, "vkEnumeratePhysicalDevices")
        .or_else(|| vk_global("vkEnumeratePhysicalDevices"))
    else {
        return VK_ERROR_INITIALIZATION_FAILED;
    };
    let f: Fn = unsafe { std::mem::transmute(sym) };
    unsafe { f(inst, count, phys) }
}

fn physical_device_has_extension(phys: *mut c_void, wanted: &str) -> bool {
    type EnumDevExtsFn =
        unsafe extern "C" fn(*mut c_void, *const c_char, *mut u32, *mut VkExtensionProperties) -> i32;
    let Some(sym) = vk_global("vkEnumerateDeviceExtensionProperties") else {
        return false;
    };
    let f: EnumDevExtsFn = unsafe { std::mem::transmute(sym) };
    let mut count = 0u32;
    if unsafe { f(phys, std::ptr::null(), &mut count, std::ptr::null_mut()) } < 0 || count == 0 {
        return false;
    }
    let mut props = vec![
        VkExtensionProperties {
            extension_name: [0; 256],
            spec_version: 0,
        };
        count as usize
    ];
    // SAFETY: `props` buffer length equals `count`.
    if unsafe { f(phys, std::ptr::null(), &mut count, props.as_mut_ptr()) } < 0 {
        return false;
    }
    for p in props.iter().take(count as usize) {
        let end = p.extension_name.iter().position(|&b| b == 0).unwrap_or(256);
        if &p.extension_name[..end] == wanted.as_bytes() {
            return true;
        }
    }
    false
}

/// # Safety
/// Valid physical device, create info, and output pointers.
pub unsafe extern "win64" fn vk_create_device(
    phys: *mut c_void,
    info: *const c_void,
    _alloc: *const c_void,
    dev: *mut *mut c_void,
) -> i32 {
    if info.is_null() || dev.is_null() {
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    type Fn =
        unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut *mut c_void) -> i32;
    let inst = ACTIVE_INSTANCE.load(Ordering::Acquire) as *mut c_void;
    let Some(sym) = vk_inst(inst, "vkCreateDevice").or_else(|| vk_global("vkCreateDevice")) else {
        return VK_ERROR_INITIALIZATION_FAILED;
    };
    let f: Fn = unsafe { std::mem::transmute(sym) };

    let orig = unsafe { (info as *const VkDeviceCreateInfoWin).read_unaligned() };
    let mut cstrings: Vec<CString> = Vec::new();
    let mut ptrs: Vec<*const c_char> = Vec::new();
    let mut stripped_fse: Option<bool> = None;
    if orig.enabled_extension_count > 0 && !orig.pp_enabled_extension_names.is_null() {
        for i in 0..orig.enabled_extension_count as usize {
            let p = unsafe { *orig.pp_enabled_extension_names.add(i) };
            let name = unsafe { k32::cstr_to_string(p as *const u8) }.unwrap_or_default();
            if name == "VK_EXT_full_screen_exclusive" {
                let supported = *stripped_fse
                    .get_or_insert_with(|| physical_device_has_extension(phys, "VK_EXT_full_screen_exclusive"));
                if !supported {
                    continue;
                }
            }
            if let Ok(cs) = CString::new(name) {
                ptrs.push(cs.as_ptr());
                cstrings.push(cs);
            }
        }
    }
    let patched = VkDeviceCreateInfoWin {
        enabled_extension_count: ptrs.len() as u32,
        pp_enabled_extension_names: if ptrs.is_empty() {
            std::ptr::null()
        } else {
            ptrs.as_ptr()
        },
        ..orig
    };
    let res = unsafe { f(phys, (&patched as *const VkDeviceCreateInfoWin).cast(), std::ptr::null(), dev) };
    if res == VK_SUCCESS {
        let d = unsafe { dev.read_unaligned() };
        if !d.is_null() {
            ACTIVE_DEVICE.store(d as usize, Ordering::Release);
            reset_device_cache();
        }
    }
    res
}

/// # Safety
/// Valid Vulkan device handle.
pub unsafe extern "win64" fn vk_destroy_device(dev: *mut c_void, _alloc: *const c_void) {
    type Fn = unsafe extern "C" fn(*mut c_void, *const c_void);
    if !dev.is_null() && ACTIVE_DEVICE.load(Ordering::Acquire) == dev as usize {
        ACTIVE_DEVICE.store(0, Ordering::Release);
        reset_device_cache();
    }
    let sym = vk_lib().and_then(|vk| {
        let c = c"vkDestroyDevice";
        let p = unsafe { (vk.get_dev_proc)(dev, c.as_ptr()) };
        if p.is_null() { None } else { Some(p) }
    }).or_else(|| vk_global("vkDestroyDevice"));
    if let Some(sym) = sym {
        let f: Fn = unsafe { std::mem::transmute(sym) };
        unsafe { f(dev, std::ptr::null()) };
    }
}

/// # Safety
/// Valid instance, Win32 surface info, and surface output pointers.
pub unsafe extern "win64" fn vk_create_win32_surface_khr(
    inst: *mut c_void,
    create_info: *const VkWin32SurfaceCreateInfo,
    _alloc: *const c_void,
    surface: *mut u64,
) -> i32 {
    if create_info.is_null() || surface.is_null() {
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    if display::is_headless() {
        type HeadlessFn = unsafe extern "C" fn(
            *mut c_void,
            *const VkHeadlessSurfaceCreateInfoExt,
            *const c_void,
            *mut u64,
        ) -> i32;
        let Some(sym) = vk_inst(inst, "vkCreateHeadlessSurfaceEXT") else {
            return VK_ERROR_EXTENSION_NOT_PRESENT;
        };
        let f: HeadlessFn = unsafe { std::mem::transmute(sym) };
        let hinfo = VkHeadlessSurfaceCreateInfoExt {
            s_type: 1000256000, // VK_STRUCTURE_TYPE_HEADLESS_SURFACE_CREATE_INFO_EXT
            p_next: std::ptr::null(),
            flags: 0,
        };
        return unsafe { f(inst, &hinfo, std::ptr::null(), surface) };
    }
    let win_info = unsafe { create_info.read_unaligned() };
    let Some((dpy, win)) = user::native_x11_window(win_info.hwnd) else {
        return VK_ERROR_EXTENSION_NOT_PRESENT;
    };
    type XlibSurfFn = unsafe extern "C" fn(
        *mut c_void,
        *const VkXlibSurfaceCreateInfo,
        *const c_void,
        *mut u64,
    ) -> i32;
    let Some(sym) = vk_inst(inst, "vkCreateXlibSurfaceKHR") else {
        return VK_ERROR_EXTENSION_NOT_PRESENT;
    };
    let f: XlibSurfFn = unsafe { std::mem::transmute(sym) };
    let xinfo = VkXlibSurfaceCreateInfo {
        s_type: 1000004000, // VK_STRUCTURE_TYPE_XLIB_SURFACE_CREATE_INFO_KHR
        p_next: std::ptr::null(),
        flags: 0,
        dpy,
        window: win,
    };
    unsafe { f(inst, &xinfo, std::ptr::null(), surface) }
}

pub extern "win64" fn vk_get_physical_device_win32_presentation_support_khr(
    phys: *mut c_void,
    qfi: u32,
) -> u32 {
    if display::is_headless() {
        return 1;
    }
    let Some((dpy, visual_id)) = display::default_x11_visual() else {
        return 1;
    };
    let inst = ACTIVE_INSTANCE.load(Ordering::Acquire) as *mut c_void;
    let Some(sym) = vk_inst(inst, "vkGetPhysicalDeviceXlibPresentationSupportKHR")
        .or_else(|| vk_global("vkGetPhysicalDeviceXlibPresentationSupportKHR"))
    else {
        return 1;
    };
    type XlibSupportFn = unsafe extern "C" fn(*mut c_void, u32, *mut c_void, u64) -> u32;
    let f: XlibSupportFn = unsafe { std::mem::transmute(sym) };
    unsafe { f(phys, qfi, dpy, visual_id) }
}

/// # Safety
/// Valid Vulkan queue handle and `VkPresentInfoKHR` pointer.
pub unsafe extern "win64" fn vk_queue_present_khr(q: *mut c_void, info: *const c_void) -> i32 {
    let mut addr = QUEUE_PRESENT_FP.load(Ordering::Relaxed);
    if addr == 0 {
        let dev = ACTIVE_DEVICE.load(Ordering::Acquire) as *mut c_void;
        let sym = vk_lib().and_then(|vk| {
            let c = c"vkQueuePresentKHR";
            let p = if !dev.is_null() {
                unsafe { (vk.get_dev_proc)(dev, c.as_ptr()) }
            } else {
                std::ptr::null_mut()
            };
            if p.is_null() { None } else { Some(p) }
        }).or_else(|| vk_global("vkQueuePresentKHR"));
        addr = sym.map_or(1, |p| p as usize);
        QUEUE_PRESENT_FP.store(addr, Ordering::Relaxed);
    }
    if addr <= 1 {
        return VK_ERROR_EXTENSION_NOT_PRESENT;
    }
    type Fn = unsafe extern "C" fn(*mut c_void, *const c_void) -> i32;
    let f: Fn = unsafe { std::mem::transmute(addr) };
    let res = unsafe { f(q, info) };
    if res >= 0 {
        display::notify_frame_presented();
    }
    res
}

pub extern "win64" fn vk_acquire_full_screen_exclusive_mode_ext(
    _dev: *mut c_void,
    _swapchain: u64,
) -> i32 {
    VK_SUCCESS
}

pub extern "win64" fn vk_release_full_screen_exclusive_mode_ext(
    _dev: *mut c_void,
    _swapchain: u64,
) -> i32 {
    VK_SUCCESS
}

/// # Safety
/// `surf_info` points to `VkPhysicalDeviceSurfaceInfo2KHR` (surface at offset 16).
pub unsafe extern "win64" fn vk_get_physical_device_surface_present_modes2_ext(
    phys: *mut c_void,
    surf_info: *const u8,
    count: *mut u32,
    modes: *mut u32,
) -> i32 {
    if surf_info.is_null() {
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    let surface = unsafe { (surf_info.add(16) as *const u64).read_unaligned() };
    type Fn = unsafe extern "C" fn(*mut c_void, u64, *mut u32, *mut u32) -> i32;
    let inst = ACTIVE_INSTANCE.load(Ordering::Acquire) as *mut c_void;
    let Some(sym) = vk_inst(inst, "vkGetPhysicalDeviceSurfacePresentModesKHR")
        .or_else(|| vk_global("vkGetPhysicalDeviceSurfacePresentModesKHR"))
    else {
        return VK_ERROR_EXTENSION_NOT_PRESENT;
    };
    let f: Fn = unsafe { std::mem::transmute(sym) };
    unsafe { f(phys, surface, count, modes) }
}

// ---------------------------------------------------------------- ABI-safe Debug Callback Trampolines

type Win64DebugUtilsCb =
    unsafe extern "win64" fn(u32, u32, *const c_void, *mut c_void) -> u32;
type Win64DebugReportCb = unsafe extern "win64" fn(
    u32,
    u32,
    u64,
    usize,
    i32,
    *const c_char,
    *const c_char,
    *mut c_void,
) -> u32;

struct DebugUtilsBox {
    win_cb: Win64DebugUtilsCb,
    win_user: *mut c_void,
}
// SAFETY: stored pointer is caller-owned Win64 context opaque to Vulkan.
unsafe impl Send for DebugUtilsBox {}
unsafe impl Sync for DebugUtilsBox {}

struct DebugReportBox {
    win_cb: Win64DebugReportCb,
    win_user: *mut c_void,
}
// SAFETY: same as above.
unsafe impl Send for DebugReportBox {}
unsafe impl Sync for DebugReportBox {}

fn debug_utils_map() -> &'static Mutex<HashMap<u64, Box<DebugUtilsBox>>> {
    static MAP: OnceLock<Mutex<HashMap<u64, Box<DebugUtilsBox>>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

fn debug_report_map() -> &'static Mutex<HashMap<u64, Box<DebugReportBox>>> {
    static MAP: OnceLock<Mutex<HashMap<u64, Box<DebugReportBox>>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

unsafe extern "C" fn debug_utils_trampoline(
    severity: u32,
    types: u32,
    cb_data: *const c_void,
    user_data: *mut c_void,
) -> u32 {
    if user_data.is_null() {
        return 0;
    }
    let ctx = unsafe { &*(user_data as *const DebugUtilsBox) };
    unsafe { (ctx.win_cb)(severity, types, cb_data, ctx.win_user) }
}

unsafe extern "C" fn debug_report_trampoline(
    flags: u32,
    obj_type: u32,
    obj: u64,
    loc: usize,
    msg_code: i32,
    layer_prefix: *const c_char,
    msg: *const c_char,
    user_data: *mut c_void,
) -> u32 {
    if user_data.is_null() {
        return 0;
    }
    let ctx = unsafe { &*(user_data as *const DebugReportBox) };
    unsafe {
        (ctx.win_cb)(
            flags,
            obj_type,
            obj,
            loc,
            msg_code,
            layer_prefix,
            msg,
            ctx.win_user,
        )
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkDebugUtilsMessengerCreateInfoExtRaw {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    message_severity: u32,
    message_type: u32,
    pfn_user_callback: *const c_void,
    p_user_data: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkDebugReportCallbackCreateInfoExtRaw {
    s_type: u32,
    p_next: *const c_void,
    flags: u32,
    pfn_callback: *const c_void,
    p_user_data: *mut c_void,
}

/// # Safety
/// Valid Vulkan instance, create info, and messenger output pointer.
pub unsafe extern "win64" fn vk_create_debug_utils_messenger_ext(
    inst: *mut c_void,
    create_info: *const c_void,
    _alloc: *const c_void,
    messenger: *mut u64,
) -> i32 {
    if create_info.is_null() || messenger.is_null() {
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    let Some(sym) = vk_inst(inst, "vkCreateDebugUtilsMessengerEXT") else {
        return VK_ERROR_EXTENSION_NOT_PRESENT;
    };
    let orig = unsafe { (create_info as *const VkDebugUtilsMessengerCreateInfoExtRaw).read_unaligned() };
    let win_cb: Win64DebugUtilsCb = unsafe { std::mem::transmute(orig.pfn_user_callback) };
    let mut boxed = Box::new(DebugUtilsBox {
        win_cb,
        win_user: orig.p_user_data,
    });
    let box_ptr = (&mut *boxed as *mut DebugUtilsBox).cast::<c_void>();
    let patched = VkDebugUtilsMessengerCreateInfoExtRaw {
        pfn_user_callback: debug_utils_trampoline as *const c_void,
        p_user_data: box_ptr,
        ..orig
    };
    type Fn = unsafe extern "C" fn(
        *mut c_void,
        *const VkDebugUtilsMessengerCreateInfoExtRaw,
        *const c_void,
        *mut u64,
    ) -> i32;
    let f: Fn = unsafe { std::mem::transmute(sym) };
    let res = unsafe { f(inst, &patched, std::ptr::null(), messenger) };
    if res == VK_SUCCESS {
        let handle = unsafe { messenger.read_unaligned() };
        debug_utils_map().lock().unwrap().insert(handle, boxed);
    }
    res
}

/// # Safety
/// Valid Vulkan instance and debug messenger handle.
pub unsafe extern "win64" fn vk_destroy_debug_utils_messenger_ext(
    inst: *mut c_void,
    messenger: u64,
    _alloc: *const c_void,
) {
    if let Some(sym) = vk_inst(inst, "vkDestroyDebugUtilsMessengerEXT") {
        type Fn = unsafe extern "C" fn(*mut c_void, u64, *const c_void);
        let f: Fn = unsafe { std::mem::transmute(sym) };
        unsafe { f(inst, messenger, std::ptr::null()) };
    }
    debug_utils_map().lock().unwrap().remove(&messenger);
}

/// # Safety
/// Valid Vulkan instance, create info, and callback output pointer.
pub unsafe extern "win64" fn vk_create_debug_report_callback_ext(
    inst: *mut c_void,
    create_info: *const c_void,
    _alloc: *const c_void,
    callback: *mut u64,
) -> i32 {
    if create_info.is_null() || callback.is_null() {
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    let Some(sym) = vk_inst(inst, "vkCreateDebugReportCallbackEXT") else {
        return VK_ERROR_EXTENSION_NOT_PRESENT;
    };
    let orig = unsafe { (create_info as *const VkDebugReportCallbackCreateInfoExtRaw).read_unaligned() };
    let win_cb: Win64DebugReportCb = unsafe { std::mem::transmute(orig.pfn_callback) };
    let mut boxed = Box::new(DebugReportBox {
        win_cb,
        win_user: orig.p_user_data,
    });
    let box_ptr = (&mut *boxed as *mut DebugReportBox).cast::<c_void>();
    let patched = VkDebugReportCallbackCreateInfoExtRaw {
        pfn_callback: debug_report_trampoline as *const c_void,
        p_user_data: box_ptr,
        ..orig
    };
    type Fn = unsafe extern "C" fn(
        *mut c_void,
        *const VkDebugReportCallbackCreateInfoExtRaw,
        *const c_void,
        *mut u64,
    ) -> i32;
    let f: Fn = unsafe { std::mem::transmute(sym) };
    let res = unsafe { f(inst, &patched, std::ptr::null(), callback) };
    if res == VK_SUCCESS {
        let handle = unsafe { callback.read_unaligned() };
        debug_report_map().lock().unwrap().insert(handle, boxed);
    }
    res
}

/// # Safety
/// Valid Vulkan instance and debug report callback handle.
pub unsafe extern "win64" fn vk_destroy_debug_report_callback_ext(
    inst: *mut c_void,
    callback: u64,
    _alloc: *const c_void,
) {
    if let Some(sym) = vk_inst(inst, "vkDestroyDebugReportCallbackEXT") {
        type Fn = unsafe extern "C" fn(*mut c_void, u64, *const c_void);
        let f: Fn = unsafe { std::mem::transmute(sym) };
        unsafe { f(inst, callback, std::ptr::null()) };
    }
    debug_report_map().lock().unwrap().remove(&callback);
}

// ---------------------------------------------------------------- Proc Resolution & Exports

fn is_win32_synthesized(name: &str) -> bool {
    matches!(
        name,
        "vkCreateWin32SurfaceKHR"
            | "vkGetPhysicalDeviceWin32PresentationSupportKHR"
            | "vkAcquireFullScreenExclusiveModeEXT"
            | "vkReleaseFullScreenExclusiveModeEXT"
            | "vkGetPhysicalDeviceSurfacePresentModes2EXT"
    )
}

fn is_global_proc(name: &str) -> bool {
    matches!(
        name,
        "vkGetInstanceProcAddr"
            | "vkCreateInstance"
            | "vkEnumerateInstanceVersion"
            | "vkEnumerateInstanceExtensionProperties"
            | "vkEnumerateInstanceLayerProperties"
    )
}

fn manual_entries() -> Vec<(&'static str, usize)> {
    vec![
        ("vkGetInstanceProcAddr", vk_get_instance_proc_addr as *const () as usize),
        ("vkGetDeviceProcAddr", vk_get_device_proc_addr as *const () as usize),
        ("vkEnumerateInstanceExtensionProperties", vk_enumerate_instance_extension_properties as *const () as usize),
        ("vkCreateInstance", vk_create_instance as *const () as usize),
        ("vkDestroyInstance", vk_destroy_instance as *const () as usize),
        ("vkEnumeratePhysicalDevices", vk_enumerate_physical_devices as *const () as usize),
        ("vkCreateDevice", vk_create_device as *const () as usize),
        ("vkDestroyDevice", vk_destroy_device as *const () as usize),
        ("vkCreateWin32SurfaceKHR", vk_create_win32_surface_khr as *const () as usize),
        ("vkGetPhysicalDeviceWin32PresentationSupportKHR", vk_get_physical_device_win32_presentation_support_khr as *const () as usize),
        ("vkQueuePresentKHR", vk_queue_present_khr as *const () as usize),
        ("vkAcquireFullScreenExclusiveModeEXT", vk_acquire_full_screen_exclusive_mode_ext as *const () as usize),
        ("vkReleaseFullScreenExclusiveModeEXT", vk_release_full_screen_exclusive_mode_ext as *const () as usize),
        ("vkGetPhysicalDeviceSurfacePresentModes2EXT", vk_get_physical_device_surface_present_modes2_ext as *const () as usize),
        ("vkCreateDebugUtilsMessengerEXT", vk_create_debug_utils_messenger_ext as *const () as usize),
        ("vkDestroyDebugUtilsMessengerEXT", vk_destroy_debug_utils_messenger_ext as *const () as usize),
        ("vkCreateDebugReportCallbackEXT", vk_create_debug_report_callback_ext as *const () as usize),
        ("vkDestroyDebugReportCallbackEXT", vk_destroy_debug_report_callback_ext as *const () as usize),
    ]
}

fn vk_proc_map() -> &'static HashMap<&'static str, usize> {
    static MAP: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut m = HashMap::with_capacity(820);
        for (k, v) in vulkan_procs::generated_entries() {
            m.insert(k, v);
        }
        for (k, v) in manual_entries() {
            m.insert(k, v);
        }
        m
    })
}

/// # Safety
/// `name` must be a valid NUL-terminated ASCII pointer.
pub unsafe extern "win64" fn vk_get_instance_proc_addr(
    inst: *mut c_void,
    name: *const u8,
) -> usize {
    let Some(n) = (unsafe { k32::cstr_to_string(name) }) else {
        return 0;
    };
    let Some(&wrapper) = vk_proc_map().get(n.as_str()) else {
        return 0;
    };
    if inst.is_null() {
        return if is_global_proc(&n) { wrapper } else { 0 };
    }
    if is_win32_synthesized(&n) || n == "vkGetInstanceProcAddr" {
        return wrapper;
    }
    let Some(vk) = vk_lib() else {
        return 0;
    };
    let Ok(c_name) = CString::new(n.as_str()) else {
        return 0;
    };
    let host_ptr = unsafe { (vk.get_inst_proc)(inst, c_name.as_ptr()) };
    if host_ptr.is_null() { 0 } else { wrapper }
}

/// # Safety
/// `name` must be a valid NUL-terminated ASCII pointer.
pub unsafe extern "win64" fn vk_get_device_proc_addr(
    dev: *mut c_void,
    name: *const u8,
) -> usize {
    let Some(n) = (unsafe { k32::cstr_to_string(name) }) else {
        return 0;
    };
    let Some(&wrapper) = vk_proc_map().get(n.as_str()) else {
        return 0;
    };
    if is_win32_synthesized(&n) {
        return wrapper;
    }
    let Some(vk) = vk_lib() else {
        return 0;
    };
    let Ok(c_name) = CString::new(n.as_str()) else {
        return 0;
    };
    let host_ptr = unsafe { (vk.get_dev_proc)(dev, c_name.as_ptr()) };
    if host_ptr.is_null() { 0 } else { wrapper }
}

pub fn exports() -> Vec<Export> {
    vk_proc_map()
        .iter()
        .map(|(&n, &a)| Export::named("vulkan-1.dll", n, a))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vulkan_exports_cover_core_extensions_and_win32_wsi() {
        let exps = exports();
        assert!(exps.len() > 750, "expected >750 exports, got {}", exps.len());
        let map = vk_proc_map();
        for name in [
            "vkCreateInstance",
            "vkCreateDevice",
            "vkCreateWin32SurfaceKHR",
            "vkGetPhysicalDeviceWin32PresentationSupportKHR",
            "vkCreateShaderModule",
            "vkCreateGraphicsPipelines",
            "vkCreateComputePipelines",
            "vkCreateRenderPass",
            "vkCreateImage",
            "vkCmdDraw",
            "vkCmdDrawIndexed",
            "vkCmdDispatch",
            "vkCmdBeginRendering",
            "vkCreateDebugUtilsMessengerEXT",
        ] {
            assert!(map.contains_key(name), "missing export {name}");
        }
    }

    #[test]
    fn get_instance_proc_addr_enforces_global_vs_instance_rules() {
        unsafe {
            assert_ne!(
                vk_get_instance_proc_addr(std::ptr::null_mut(), c"vkCreateInstance".as_ptr().cast()),
                0
            );
            assert_eq!(
                vk_get_instance_proc_addr(std::ptr::null_mut(), c"vkCmdDraw".as_ptr().cast()),
                0
            );
        }
    }

    #[test]
    fn live_adapter_probe_reports_gpu_when_icd_present() {
        if let Some(info) = query_adapter_info() {
            assert!(!info.name.is_empty());
            assert_ne!(info.vendor_id, 0);
        }
    }
}
