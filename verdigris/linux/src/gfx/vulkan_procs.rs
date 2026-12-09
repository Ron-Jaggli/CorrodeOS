// AUTO-GENERATED from Vulkan 1.4 registry headers (`vulkan_core.h`).
// Strict `extern "win64"` -> `extern "C"` wrappers with lock-free
// `AtomicUsize` dispatch cache and null-forced `VkAllocationCallbacks`.

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

pub(crate) const NUM_VK_PROCS: usize = 772;
#[allow(clippy::declare_interior_mutable_const)]
const ZERO_ATOMIC: AtomicUsize = AtomicUsize::new(0);
pub(crate) static VK_CACHE: [AtomicUsize; NUM_VK_PROCS] = [ZERO_ATOMIC; NUM_VK_PROCS];
pub(crate) static VK_CACHE_LEVEL: [u8; NUM_VK_PROCS] = [0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 0, 2, 2, 2, 2, 1, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 2, 2, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 1, 1, 1, 1, 1, 1, 1, 2, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 1, 1, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2, 1, 1, 2, 2, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 0, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 0, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 1, 2, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2];

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkAllocationFunction(a0: *mut c_void, a1: usize, a2: usize, a3: u32) -> *mut c_void {
    let addr = match VK_CACHE[0].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(0, 0, "vkAllocationFunction"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return std::ptr::null_mut();
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkAllocationFunction`.
    let func: unsafe extern "C" fn(*mut c_void, usize, usize, u32) -> *mut c_void = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkFreeFunction(a0: *mut c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[1].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(1, 0, "vkFreeFunction"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkFreeFunction`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkInternalAllocationNotification(a0: *mut c_void, a1: usize, a2: u32, a3: u32) {
    let addr = match VK_CACHE[2].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(2, 0, "vkInternalAllocationNotification"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkInternalAllocationNotification`.
    let func: unsafe extern "C" fn(*mut c_void, usize, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkInternalFreeNotification(a0: *mut c_void, a1: usize, a2: u32, a3: u32) {
    let addr = match VK_CACHE[3].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(3, 0, "vkInternalFreeNotification"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkInternalFreeNotification`.
    let func: unsafe extern "C" fn(*mut c_void, usize, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkReallocationFunction(a0: *mut c_void, a1: *mut c_void, a2: usize, a3: usize, a4: u32) -> *mut c_void {
    let addr = match VK_CACHE[4].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(4, 0, "vkReallocationFunction"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return std::ptr::null_mut();
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkReallocationFunction`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, usize, usize, u32) -> *mut c_void = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkVoidFunction() {
    let addr = match VK_CACHE[5].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(5, 0, "vkVoidFunction"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkVoidFunction`.
    let func: unsafe extern "C" fn() = unsafe { std::mem::transmute(addr) };
    unsafe { func() }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceFeatures(a0: *mut c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[6].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(6, 1, "vkGetPhysicalDeviceFeatures"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceFeatures`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceFormatProperties(a0: *mut c_void, a1: u32, a2: *mut c_void) {
    let addr = match VK_CACHE[7].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(7, 1, "vkGetPhysicalDeviceFormatProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceFormatProperties`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceImageFormatProperties(a0: *mut c_void, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32, a6: *mut c_void) -> i32 {
    let addr = match VK_CACHE[8].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(8, 1, "vkGetPhysicalDeviceImageFormatProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceImageFormatProperties`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceProperties(a0: *mut c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[9].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(9, 1, "vkGetPhysicalDeviceProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceProperties`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceQueueFamilyProperties(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[10].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(10, 1, "vkGetPhysicalDeviceQueueFamilyProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceQueueFamilyProperties`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceMemoryProperties(a0: *mut c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[11].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(11, 1, "vkGetPhysicalDeviceMemoryProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceMemoryProperties`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkEnumerateDeviceExtensionProperties(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[12].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(12, 1, "vkEnumerateDeviceExtensionProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkEnumerateDeviceExtensionProperties`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkEnumerateInstanceLayerProperties(a0: *mut c_void, a1: *mut c_void) -> i32 {
    let addr = match VK_CACHE[13].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(13, 0, "vkEnumerateInstanceLayerProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkEnumerateInstanceLayerProperties`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkEnumerateDeviceLayerProperties(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[14].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(14, 1, "vkEnumerateDeviceLayerProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkEnumerateDeviceLayerProperties`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceQueue(a0: *mut c_void, a1: u32, a2: u32, a3: *mut c_void) {
    let addr = match VK_CACHE[15].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(15, 2, "vkGetDeviceQueue"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceQueue`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkQueueSubmit(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u64) -> i32 {
    let addr = match VK_CACHE[16].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(16, 2, "vkQueueSubmit"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkQueueSubmit`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkQueueWaitIdle(a0: *mut c_void) -> i32 {
    let addr = match VK_CACHE[17].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(17, 2, "vkQueueWaitIdle"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkQueueWaitIdle`.
    let func: unsafe extern "C" fn(*mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDeviceWaitIdle(a0: *mut c_void) -> i32 {
    let addr = match VK_CACHE[18].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(18, 2, "vkDeviceWaitIdle"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDeviceWaitIdle`.
    let func: unsafe extern "C" fn(*mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkAllocateMemory(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[19].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(19, 2, "vkAllocateMemory"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkAllocateMemory`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkFreeMemory(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[20].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(20, 2, "vkFreeMemory"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkFreeMemory`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkMapMemory(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u32, a5: *mut c_void) -> i32 {
    let addr = match VK_CACHE[21].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(21, 2, "vkMapMemory"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkMapMemory`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u32, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkUnmapMemory(a0: *mut c_void, a1: u64) {
    let addr = match VK_CACHE[22].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(22, 2, "vkUnmapMemory"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkUnmapMemory`.
    let func: unsafe extern "C" fn(*mut c_void, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkFlushMappedMemoryRanges(a0: *mut c_void, a1: u32, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[23].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(23, 2, "vkFlushMappedMemoryRanges"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkFlushMappedMemoryRanges`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkInvalidateMappedMemoryRanges(a0: *mut c_void, a1: u32, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[24].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(24, 2, "vkInvalidateMappedMemoryRanges"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkInvalidateMappedMemoryRanges`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceMemoryCommitment(a0: *mut c_void, a1: u64, a2: *mut c_void) {
    let addr = match VK_CACHE[25].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(25, 2, "vkGetDeviceMemoryCommitment"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceMemoryCommitment`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBindBufferMemory(a0: *mut c_void, a1: u64, a2: u64, a3: u64) -> i32 {
    let addr = match VK_CACHE[26].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(26, 2, "vkBindBufferMemory"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBindBufferMemory`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBindImageMemory(a0: *mut c_void, a1: u64, a2: u64, a3: u64) -> i32 {
    let addr = match VK_CACHE[27].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(27, 2, "vkBindImageMemory"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBindImageMemory`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetBufferMemoryRequirements(a0: *mut c_void, a1: u64, a2: *mut c_void) {
    let addr = match VK_CACHE[28].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(28, 2, "vkGetBufferMemoryRequirements"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetBufferMemoryRequirements`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageMemoryRequirements(a0: *mut c_void, a1: u64, a2: *mut c_void) {
    let addr = match VK_CACHE[29].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(29, 2, "vkGetImageMemoryRequirements"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageMemoryRequirements`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageSparseMemoryRequirements(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) {
    let addr = match VK_CACHE[30].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(30, 2, "vkGetImageSparseMemoryRequirements"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageSparseMemoryRequirements`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceSparseImageFormatProperties(a0: *mut c_void, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32, a6: *mut c_void, a7: *mut c_void) {
    let addr = match VK_CACHE[31].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(31, 1, "vkGetPhysicalDeviceSparseImageFormatProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceSparseImageFormatProperties`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkQueueBindSparse(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u64) -> i32 {
    let addr = match VK_CACHE[32].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(32, 2, "vkQueueBindSparse"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkQueueBindSparse`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateFence(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[33].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(33, 2, "vkCreateFence"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateFence`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyFence(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[34].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(34, 2, "vkDestroyFence"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyFence`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkResetFences(a0: *mut c_void, a1: u32, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[35].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(35, 2, "vkResetFences"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkResetFences`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetFenceStatus(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[36].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(36, 2, "vkGetFenceStatus"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetFenceStatus`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkWaitForFences(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u32, a4: u64) -> i32 {
    let addr = match VK_CACHE[37].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(37, 2, "vkWaitForFences"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkWaitForFences`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u32, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateSemaphore(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[38].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(38, 2, "vkCreateSemaphore"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateSemaphore`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroySemaphore(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[39].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(39, 2, "vkDestroySemaphore"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroySemaphore`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateQueryPool(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[40].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(40, 2, "vkCreateQueryPool"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateQueryPool`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyQueryPool(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[41].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(41, 2, "vkDestroyQueryPool"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyQueryPool`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetQueryPoolResults(a0: *mut c_void, a1: u64, a2: u32, a3: u32, a4: usize, a5: *mut c_void, a6: u64, a7: u32) -> i32 {
    let addr = match VK_CACHE[42].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(42, 2, "vkGetQueryPoolResults"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetQueryPoolResults`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32, usize, *mut c_void, u64, u32) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateBuffer(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[43].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(43, 2, "vkCreateBuffer"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateBuffer`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyBuffer(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[44].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(44, 2, "vkDestroyBuffer"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyBuffer`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateImage(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[45].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(45, 2, "vkCreateImage"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateImage`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyImage(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[46].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(46, 2, "vkDestroyImage"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyImage`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageSubresourceLayout(a0: *mut c_void, a1: u64, a2: *const c_void, a3: *mut c_void) {
    let addr = match VK_CACHE[47].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(47, 2, "vkGetImageSubresourceLayout"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageSubresourceLayout`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateImageView(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[48].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(48, 2, "vkCreateImageView"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateImageView`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyImageView(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[49].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(49, 2, "vkDestroyImageView"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyImageView`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateCommandPool(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[50].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(50, 2, "vkCreateCommandPool"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateCommandPool`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyCommandPool(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[51].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(51, 2, "vkDestroyCommandPool"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyCommandPool`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkResetCommandPool(a0: *mut c_void, a1: u64, a2: u32) -> i32 {
    let addr = match VK_CACHE[52].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(52, 2, "vkResetCommandPool"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkResetCommandPool`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkAllocateCommandBuffers(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[53].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(53, 2, "vkAllocateCommandBuffers"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkAllocateCommandBuffers`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkFreeCommandBuffers(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[54].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(54, 2, "vkFreeCommandBuffers"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkFreeCommandBuffers`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBeginCommandBuffer(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[55].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(55, 2, "vkBeginCommandBuffer"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBeginCommandBuffer`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkEndCommandBuffer(a0: *mut c_void) -> i32 {
    let addr = match VK_CACHE[56].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(56, 2, "vkEndCommandBuffer"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkEndCommandBuffer`.
    let func: unsafe extern "C" fn(*mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkResetCommandBuffer(a0: *mut c_void, a1: u32) -> i32 {
    let addr = match VK_CACHE[57].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(57, 2, "vkResetCommandBuffer"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkResetCommandBuffer`.
    let func: unsafe extern "C" fn(*mut c_void, u32) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyBuffer(a0: *mut c_void, a1: u64, a2: u64, a3: u32, a4: *const c_void) {
    let addr = match VK_CACHE[58].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(58, 2, "vkCmdCopyBuffer"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyBuffer`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyImage(a0: *mut c_void, a1: u64, a2: u32, a3: u64, a4: u32, a5: u32, a6: *const c_void) {
    let addr = match VK_CACHE[59].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(59, 2, "vkCmdCopyImage"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyImage`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u64, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyBufferToImage(a0: *mut c_void, a1: u64, a2: u64, a3: u32, a4: u32, a5: *const c_void) {
    let addr = match VK_CACHE[60].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(60, 2, "vkCmdCopyBufferToImage"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyBufferToImage`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyImageToBuffer(a0: *mut c_void, a1: u64, a2: u32, a3: u64, a4: u32, a5: *const c_void) {
    let addr = match VK_CACHE[61].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(61, 2, "vkCmdCopyImageToBuffer"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyImageToBuffer`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u64, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdUpdateBuffer(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: *const c_void) {
    let addr = match VK_CACHE[62].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(62, 2, "vkCmdUpdateBuffer"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdUpdateBuffer`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdFillBuffer(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u32) {
    let addr = match VK_CACHE[63].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(63, 2, "vkCmdFillBuffer"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdFillBuffer`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPipelineBarrier(a0: *mut c_void, a1: u32, a2: u32, a3: u32, a4: u32, a5: *const c_void, a6: u32, a7: *const c_void, a8: u32, a9: *const c_void) {
    let addr = match VK_CACHE[64].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(64, 2, "vkCmdPipelineBarrier"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPipelineBarrier`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, *const c_void, u32, *const c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginQuery(a0: *mut c_void, a1: u64, a2: u32, a3: u32) {
    let addr = match VK_CACHE[65].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(65, 2, "vkCmdBeginQuery"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginQuery`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndQuery(a0: *mut c_void, a1: u64, a2: u32) {
    let addr = match VK_CACHE[66].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(66, 2, "vkCmdEndQuery"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndQuery`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdResetQueryPool(a0: *mut c_void, a1: u64, a2: u32, a3: u32) {
    let addr = match VK_CACHE[67].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(67, 2, "vkCmdResetQueryPool"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdResetQueryPool`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdWriteTimestamp(a0: *mut c_void, a1: u32, a2: u64, a3: u32) {
    let addr = match VK_CACHE[68].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(68, 2, "vkCmdWriteTimestamp"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdWriteTimestamp`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyQueryPoolResults(a0: *mut c_void, a1: u64, a2: u32, a3: u32, a4: u64, a5: u64, a6: u64, a7: u32) {
    let addr = match VK_CACHE[69].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(69, 2, "vkCmdCopyQueryPoolResults"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyQueryPoolResults`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32, u64, u64, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdExecuteCommands(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[70].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(70, 2, "vkCmdExecuteCommands"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdExecuteCommands`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateEvent(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[71].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(71, 2, "vkCreateEvent"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateEvent`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyEvent(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[72].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(72, 2, "vkDestroyEvent"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyEvent`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetEventStatus(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[73].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(73, 2, "vkGetEventStatus"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetEventStatus`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetEvent(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[74].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(74, 2, "vkSetEvent"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetEvent`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkResetEvent(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[75].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(75, 2, "vkResetEvent"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkResetEvent`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateBufferView(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[76].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(76, 2, "vkCreateBufferView"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateBufferView`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyBufferView(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[77].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(77, 2, "vkDestroyBufferView"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyBufferView`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateShaderModule(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[78].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(78, 2, "vkCreateShaderModule"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateShaderModule`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyShaderModule(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[79].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(79, 2, "vkDestroyShaderModule"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyShaderModule`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreatePipelineCache(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[80].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(80, 2, "vkCreatePipelineCache"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreatePipelineCache`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyPipelineCache(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[81].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(81, 2, "vkDestroyPipelineCache"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyPipelineCache`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPipelineCacheData(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[82].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(82, 2, "vkGetPipelineCacheData"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPipelineCacheData`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkMergePipelineCaches(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void) -> i32 {
    let addr = match VK_CACHE[83].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(83, 2, "vkMergePipelineCaches"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkMergePipelineCaches`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateComputePipelines(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void, _a4: *const c_void, a5: *mut c_void) -> i32 {
    let addr = match VK_CACHE[84].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(84, 2, "vkCreateComputePipelines"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateComputePipelines`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, std::ptr::null(), a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyPipeline(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[85].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(85, 2, "vkDestroyPipeline"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyPipeline`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreatePipelineLayout(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[86].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(86, 2, "vkCreatePipelineLayout"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreatePipelineLayout`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyPipelineLayout(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[87].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(87, 2, "vkDestroyPipelineLayout"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyPipelineLayout`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateSampler(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[88].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(88, 2, "vkCreateSampler"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateSampler`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroySampler(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[89].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(89, 2, "vkDestroySampler"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroySampler`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateDescriptorSetLayout(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[90].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(90, 2, "vkCreateDescriptorSetLayout"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateDescriptorSetLayout`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyDescriptorSetLayout(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[91].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(91, 2, "vkDestroyDescriptorSetLayout"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyDescriptorSetLayout`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateDescriptorPool(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[92].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(92, 2, "vkCreateDescriptorPool"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateDescriptorPool`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyDescriptorPool(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[93].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(93, 2, "vkDestroyDescriptorPool"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyDescriptorPool`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkResetDescriptorPool(a0: *mut c_void, a1: u64, a2: u32) -> i32 {
    let addr = match VK_CACHE[94].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(94, 2, "vkResetDescriptorPool"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkResetDescriptorPool`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkAllocateDescriptorSets(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[95].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(95, 2, "vkAllocateDescriptorSets"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkAllocateDescriptorSets`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkFreeDescriptorSets(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void) -> i32 {
    let addr = match VK_CACHE[96].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(96, 2, "vkFreeDescriptorSets"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkFreeDescriptorSets`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkUpdateDescriptorSets(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u32, a4: *const c_void) {
    let addr = match VK_CACHE[97].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(97, 2, "vkUpdateDescriptorSets"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkUpdateDescriptorSets`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindPipeline(a0: *mut c_void, a1: u32, a2: u64) {
    let addr = match VK_CACHE[98].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(98, 2, "vkCmdBindPipeline"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindPipeline`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindDescriptorSets(a0: *mut c_void, a1: u32, a2: u64, a3: u32, a4: u32, a5: *const c_void, a6: u32, a7: *const c_void) {
    let addr = match VK_CACHE[99].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(99, 2, "vkCmdBindDescriptorSets"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindDescriptorSets`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, u32, u32, *const c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdClearColorImage(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void, a4: u32, a5: *const c_void) {
    let addr = match VK_CACHE[100].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(100, 2, "vkCmdClearColorImage"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdClearColorImage`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDispatch(a0: *mut c_void, a1: u32, a2: u32, a3: u32) {
    let addr = match VK_CACHE[101].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(101, 2, "vkCmdDispatch"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDispatch`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDispatchIndirect(a0: *mut c_void, a1: u64, a2: u64) {
    let addr = match VK_CACHE[102].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(102, 2, "vkCmdDispatchIndirect"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDispatchIndirect`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetEvent(a0: *mut c_void, a1: u64, a2: u32) {
    let addr = match VK_CACHE[103].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(103, 2, "vkCmdSetEvent"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetEvent`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdResetEvent(a0: *mut c_void, a1: u64, a2: u32) {
    let addr = match VK_CACHE[104].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(104, 2, "vkCmdResetEvent"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdResetEvent`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdWaitEvents(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u32, a4: u32, a5: u32, a6: *const c_void, a7: u32, a8: *const c_void, a9: u32, a10: *const c_void) {
    let addr = match VK_CACHE[105].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(105, 2, "vkCmdWaitEvents"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdWaitEvents`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u32, u32, u32, *const c_void, u32, *const c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPushConstants(a0: *mut c_void, a1: u64, a2: u32, a3: u32, a4: u32, a5: *const c_void) {
    let addr = match VK_CACHE[106].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(106, 2, "vkCmdPushConstants"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPushConstants`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateGraphicsPipelines(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void, _a4: *const c_void, a5: *mut c_void) -> i32 {
    let addr = match VK_CACHE[107].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(107, 2, "vkCreateGraphicsPipelines"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateGraphicsPipelines`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, std::ptr::null(), a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateFramebuffer(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[108].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(108, 2, "vkCreateFramebuffer"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateFramebuffer`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyFramebuffer(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[109].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(109, 2, "vkDestroyFramebuffer"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyFramebuffer`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateRenderPass(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[110].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(110, 2, "vkCreateRenderPass"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateRenderPass`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyRenderPass(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[111].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(111, 2, "vkDestroyRenderPass"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyRenderPass`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetRenderAreaGranularity(a0: *mut c_void, a1: u64, a2: *mut c_void) {
    let addr = match VK_CACHE[112].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(112, 2, "vkGetRenderAreaGranularity"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetRenderAreaGranularity`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetViewport(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[113].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(113, 2, "vkCmdSetViewport"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetViewport`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetScissor(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[114].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(114, 2, "vkCmdSetScissor"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetScissor`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetLineWidth(a0: *mut c_void, a1: f32) {
    let addr = match VK_CACHE[115].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(115, 2, "vkCmdSetLineWidth"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetLineWidth`.
    let func: unsafe extern "C" fn(*mut c_void, f32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthBias(a0: *mut c_void, a1: f32, a2: f32, a3: f32) {
    let addr = match VK_CACHE[116].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(116, 2, "vkCmdSetDepthBias"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthBias`.
    let func: unsafe extern "C" fn(*mut c_void, f32, f32, f32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetBlendConstants(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[117].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(117, 2, "vkCmdSetBlendConstants"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetBlendConstants`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthBounds(a0: *mut c_void, a1: f32, a2: f32) {
    let addr = match VK_CACHE[118].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(118, 2, "vkCmdSetDepthBounds"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthBounds`.
    let func: unsafe extern "C" fn(*mut c_void, f32, f32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetStencilCompareMask(a0: *mut c_void, a1: u32, a2: u32) {
    let addr = match VK_CACHE[119].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(119, 2, "vkCmdSetStencilCompareMask"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetStencilCompareMask`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetStencilWriteMask(a0: *mut c_void, a1: u32, a2: u32) {
    let addr = match VK_CACHE[120].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(120, 2, "vkCmdSetStencilWriteMask"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetStencilWriteMask`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetStencilReference(a0: *mut c_void, a1: u32, a2: u32) {
    let addr = match VK_CACHE[121].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(121, 2, "vkCmdSetStencilReference"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetStencilReference`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindIndexBuffer(a0: *mut c_void, a1: u64, a2: u64, a3: u32) {
    let addr = match VK_CACHE[122].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(122, 2, "vkCmdBindIndexBuffer"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindIndexBuffer`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindVertexBuffers(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void, a4: *const c_void) {
    let addr = match VK_CACHE[123].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(123, 2, "vkCmdBindVertexBuffers"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindVertexBuffers`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDraw(a0: *mut c_void, a1: u32, a2: u32, a3: u32, a4: u32) {
    let addr = match VK_CACHE[124].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(124, 2, "vkCmdDraw"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDraw`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndexed(a0: *mut c_void, a1: u32, a2: u32, a3: u32, a4: i32, a5: u32) {
    let addr = match VK_CACHE[125].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(125, 2, "vkCmdDrawIndexed"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndexed`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32, i32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndirect(a0: *mut c_void, a1: u64, a2: u64, a3: u32, a4: u32) {
    let addr = match VK_CACHE[126].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(126, 2, "vkCmdDrawIndirect"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndirect`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndexedIndirect(a0: *mut c_void, a1: u64, a2: u64, a3: u32, a4: u32) {
    let addr = match VK_CACHE[127].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(127, 2, "vkCmdDrawIndexedIndirect"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndexedIndirect`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBlitImage(a0: *mut c_void, a1: u64, a2: u32, a3: u64, a4: u32, a5: u32, a6: *const c_void, a7: u32) {
    let addr = match VK_CACHE[128].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(128, 2, "vkCmdBlitImage"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBlitImage`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u64, u32, u32, *const c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdClearDepthStencilImage(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void, a4: u32, a5: *const c_void) {
    let addr = match VK_CACHE[129].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(129, 2, "vkCmdClearDepthStencilImage"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdClearDepthStencilImage`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdClearAttachments(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u32, a4: *const c_void) {
    let addr = match VK_CACHE[130].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(130, 2, "vkCmdClearAttachments"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdClearAttachments`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdResolveImage(a0: *mut c_void, a1: u64, a2: u32, a3: u64, a4: u32, a5: u32, a6: *const c_void) {
    let addr = match VK_CACHE[131].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(131, 2, "vkCmdResolveImage"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdResolveImage`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u64, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginRenderPass(a0: *mut c_void, a1: *const c_void, a2: u32) {
    let addr = match VK_CACHE[132].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(132, 2, "vkCmdBeginRenderPass"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginRenderPass`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdNextSubpass(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[133].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(133, 2, "vkCmdNextSubpass"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdNextSubpass`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndRenderPass(a0: *mut c_void) {
    let addr = match VK_CACHE[134].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(134, 2, "vkCmdEndRenderPass"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndRenderPass`.
    let func: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkEnumerateInstanceVersion(a0: *mut c_void) -> i32 {
    let addr = match VK_CACHE[135].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(135, 0, "vkEnumerateInstanceVersion"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkEnumerateInstanceVersion`.
    let func: unsafe extern "C" fn(*mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBindBufferMemory2(a0: *mut c_void, a1: u32, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[136].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(136, 2, "vkBindBufferMemory2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBindBufferMemory2`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBindImageMemory2(a0: *mut c_void, a1: u32, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[137].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(137, 2, "vkBindImageMemory2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBindImageMemory2`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceGroupPeerMemoryFeatures(a0: *mut c_void, a1: u32, a2: u32, a3: u32, a4: *mut c_void) {
    let addr = match VK_CACHE[138].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(138, 2, "vkGetDeviceGroupPeerMemoryFeatures"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceGroupPeerMemoryFeatures`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDeviceMask(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[139].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(139, 2, "vkCmdSetDeviceMask"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDeviceMask`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkEnumeratePhysicalDeviceGroups(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[140].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(140, 1, "vkEnumeratePhysicalDeviceGroups"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkEnumeratePhysicalDeviceGroups`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageMemoryRequirements2(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[141].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(141, 2, "vkGetImageMemoryRequirements2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageMemoryRequirements2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetBufferMemoryRequirements2(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[142].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(142, 2, "vkGetBufferMemoryRequirements2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetBufferMemoryRequirements2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageSparseMemoryRequirements2(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) {
    let addr = match VK_CACHE[143].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(143, 2, "vkGetImageSparseMemoryRequirements2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageSparseMemoryRequirements2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceFeatures2(a0: *mut c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[144].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(144, 1, "vkGetPhysicalDeviceFeatures2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceFeatures2`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceProperties2(a0: *mut c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[145].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(145, 1, "vkGetPhysicalDeviceProperties2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceProperties2`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceFormatProperties2(a0: *mut c_void, a1: u32, a2: *mut c_void) {
    let addr = match VK_CACHE[146].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(146, 1, "vkGetPhysicalDeviceFormatProperties2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceFormatProperties2`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceImageFormatProperties2(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[147].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(147, 1, "vkGetPhysicalDeviceImageFormatProperties2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceImageFormatProperties2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceQueueFamilyProperties2(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[148].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(148, 1, "vkGetPhysicalDeviceQueueFamilyProperties2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceQueueFamilyProperties2`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceMemoryProperties2(a0: *mut c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[149].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(149, 1, "vkGetPhysicalDeviceMemoryProperties2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceMemoryProperties2`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceSparseImageFormatProperties2(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) {
    let addr = match VK_CACHE[150].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(150, 1, "vkGetPhysicalDeviceSparseImageFormatProperties2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceSparseImageFormatProperties2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkTrimCommandPool(a0: *mut c_void, a1: u64, a2: u32) {
    let addr = match VK_CACHE[151].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(151, 2, "vkTrimCommandPool"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkTrimCommandPool`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceQueue2(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[152].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(152, 2, "vkGetDeviceQueue2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceQueue2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceExternalBufferProperties(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[153].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(153, 1, "vkGetPhysicalDeviceExternalBufferProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceExternalBufferProperties`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceExternalFenceProperties(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[154].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(154, 1, "vkGetPhysicalDeviceExternalFenceProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceExternalFenceProperties`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceExternalSemaphoreProperties(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[155].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(155, 1, "vkGetPhysicalDeviceExternalSemaphoreProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceExternalSemaphoreProperties`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDispatchBase(a0: *mut c_void, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32, a6: u32) {
    let addr = match VK_CACHE[156].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(156, 2, "vkCmdDispatchBase"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDispatchBase`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateDescriptorUpdateTemplate(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[157].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(157, 2, "vkCreateDescriptorUpdateTemplate"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateDescriptorUpdateTemplate`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyDescriptorUpdateTemplate(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[158].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(158, 2, "vkDestroyDescriptorUpdateTemplate"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyDescriptorUpdateTemplate`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkUpdateDescriptorSetWithTemplate(a0: *mut c_void, a1: u64, a2: u64, a3: *const c_void) {
    let addr = match VK_CACHE[159].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(159, 2, "vkUpdateDescriptorSetWithTemplate"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkUpdateDescriptorSetWithTemplate`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDescriptorSetLayoutSupport(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[160].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(160, 2, "vkGetDescriptorSetLayoutSupport"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDescriptorSetLayoutSupport`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateSamplerYcbcrConversion(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[161].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(161, 2, "vkCreateSamplerYcbcrConversion"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateSamplerYcbcrConversion`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroySamplerYcbcrConversion(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[162].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(162, 2, "vkDestroySamplerYcbcrConversion"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroySamplerYcbcrConversion`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkResetQueryPool(a0: *mut c_void, a1: u64, a2: u32, a3: u32) {
    let addr = match VK_CACHE[163].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(163, 2, "vkResetQueryPool"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkResetQueryPool`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetSemaphoreCounterValue(a0: *mut c_void, a1: u64, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[164].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(164, 2, "vkGetSemaphoreCounterValue"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetSemaphoreCounterValue`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkWaitSemaphores(a0: *mut c_void, a1: *const c_void, a2: u64) -> i32 {
    let addr = match VK_CACHE[165].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(165, 2, "vkWaitSemaphores"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkWaitSemaphores`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSignalSemaphore(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[166].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(166, 2, "vkSignalSemaphore"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSignalSemaphore`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetBufferDeviceAddress(a0: *mut c_void, a1: *const c_void) -> u64 {
    let addr = match VK_CACHE[167].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(167, 2, "vkGetBufferDeviceAddress"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetBufferDeviceAddress`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetBufferOpaqueCaptureAddress(a0: *mut c_void, a1: *const c_void) -> u64 {
    let addr = match VK_CACHE[168].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(168, 2, "vkGetBufferOpaqueCaptureAddress"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetBufferOpaqueCaptureAddress`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceMemoryOpaqueCaptureAddress(a0: *mut c_void, a1: *const c_void) -> u64 {
    let addr = match VK_CACHE[169].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(169, 2, "vkGetDeviceMemoryOpaqueCaptureAddress"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceMemoryOpaqueCaptureAddress`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndirectCount(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u64, a5: u32, a6: u32) {
    let addr = match VK_CACHE[170].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(170, 2, "vkCmdDrawIndirectCount"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndirectCount`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndexedIndirectCount(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u64, a5: u32, a6: u32) {
    let addr = match VK_CACHE[171].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(171, 2, "vkCmdDrawIndexedIndirectCount"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndexedIndirectCount`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateRenderPass2(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[172].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(172, 2, "vkCreateRenderPass2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateRenderPass2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginRenderPass2(a0: *mut c_void, a1: *const c_void, a2: *const c_void) {
    let addr = match VK_CACHE[173].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(173, 2, "vkCmdBeginRenderPass2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginRenderPass2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdNextSubpass2(a0: *mut c_void, a1: *const c_void, a2: *const c_void) {
    let addr = match VK_CACHE[174].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(174, 2, "vkCmdNextSubpass2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdNextSubpass2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndRenderPass2(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[175].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(175, 2, "vkCmdEndRenderPass2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndRenderPass2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceToolProperties(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[176].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(176, 1, "vkGetPhysicalDeviceToolProperties"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceToolProperties`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreatePrivateDataSlot(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[177].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(177, 2, "vkCreatePrivateDataSlot"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreatePrivateDataSlot`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyPrivateDataSlot(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[178].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(178, 2, "vkDestroyPrivateDataSlot"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyPrivateDataSlot`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetPrivateData(a0: *mut c_void, a1: u32, a2: u64, a3: u64, a4: u64) -> i32 {
    let addr = match VK_CACHE[179].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(179, 2, "vkSetPrivateData"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetPrivateData`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, u64, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPrivateData(a0: *mut c_void, a1: u32, a2: u64, a3: u64, a4: *mut c_void) {
    let addr = match VK_CACHE[180].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(180, 2, "vkGetPrivateData"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPrivateData`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, u64, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPipelineBarrier2(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[181].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(181, 2, "vkCmdPipelineBarrier2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPipelineBarrier2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdWriteTimestamp2(a0: *mut c_void, a1: u64, a2: u64, a3: u32) {
    let addr = match VK_CACHE[182].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(182, 2, "vkCmdWriteTimestamp2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdWriteTimestamp2`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkQueueSubmit2(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u64) -> i32 {
    let addr = match VK_CACHE[183].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(183, 2, "vkQueueSubmit2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkQueueSubmit2`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyBuffer2(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[184].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(184, 2, "vkCmdCopyBuffer2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyBuffer2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyImage2(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[185].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(185, 2, "vkCmdCopyImage2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyImage2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyBufferToImage2(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[186].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(186, 2, "vkCmdCopyBufferToImage2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyBufferToImage2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyImageToBuffer2(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[187].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(187, 2, "vkCmdCopyImageToBuffer2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyImageToBuffer2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceBufferMemoryRequirements(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[188].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(188, 2, "vkGetDeviceBufferMemoryRequirements"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceBufferMemoryRequirements`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceImageMemoryRequirements(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[189].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(189, 2, "vkGetDeviceImageMemoryRequirements"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceImageMemoryRequirements`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceImageSparseMemoryRequirements(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) {
    let addr = match VK_CACHE[190].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(190, 2, "vkGetDeviceImageSparseMemoryRequirements"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceImageSparseMemoryRequirements`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetEvent2(a0: *mut c_void, a1: u64, a2: *const c_void) {
    let addr = match VK_CACHE[191].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(191, 2, "vkCmdSetEvent2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetEvent2`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdResetEvent2(a0: *mut c_void, a1: u64, a2: u64) {
    let addr = match VK_CACHE[192].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(192, 2, "vkCmdResetEvent2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdResetEvent2`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdWaitEvents2(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *const c_void) {
    let addr = match VK_CACHE[193].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(193, 2, "vkCmdWaitEvents2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdWaitEvents2`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBlitImage2(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[194].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(194, 2, "vkCmdBlitImage2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBlitImage2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdResolveImage2(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[195].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(195, 2, "vkCmdResolveImage2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdResolveImage2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginRendering(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[196].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(196, 2, "vkCmdBeginRendering"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginRendering`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndRendering(a0: *mut c_void) {
    let addr = match VK_CACHE[197].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(197, 2, "vkCmdEndRendering"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndRendering`.
    let func: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetCullMode(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[198].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(198, 2, "vkCmdSetCullMode"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetCullMode`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetFrontFace(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[199].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(199, 2, "vkCmdSetFrontFace"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetFrontFace`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetPrimitiveTopology(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[200].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(200, 2, "vkCmdSetPrimitiveTopology"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetPrimitiveTopology`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetViewportWithCount(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[201].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(201, 2, "vkCmdSetViewportWithCount"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetViewportWithCount`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetScissorWithCount(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[202].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(202, 2, "vkCmdSetScissorWithCount"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetScissorWithCount`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindVertexBuffers2(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void, a4: *const c_void, a5: *const c_void, a6: *const c_void) {
    let addr = match VK_CACHE[203].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(203, 2, "vkCmdBindVertexBuffers2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindVertexBuffers2`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void, *const c_void, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthTestEnable(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[204].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(204, 2, "vkCmdSetDepthTestEnable"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthTestEnable`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthWriteEnable(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[205].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(205, 2, "vkCmdSetDepthWriteEnable"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthWriteEnable`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthCompareOp(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[206].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(206, 2, "vkCmdSetDepthCompareOp"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthCompareOp`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthBoundsTestEnable(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[207].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(207, 2, "vkCmdSetDepthBoundsTestEnable"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthBoundsTestEnable`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetStencilTestEnable(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[208].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(208, 2, "vkCmdSetStencilTestEnable"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetStencilTestEnable`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetStencilOp(a0: *mut c_void, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32) {
    let addr = match VK_CACHE[209].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(209, 2, "vkCmdSetStencilOp"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetStencilOp`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetRasterizerDiscardEnable(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[210].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(210, 2, "vkCmdSetRasterizerDiscardEnable"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetRasterizerDiscardEnable`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthBiasEnable(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[211].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(211, 2, "vkCmdSetDepthBiasEnable"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthBiasEnable`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetPrimitiveRestartEnable(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[212].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(212, 2, "vkCmdSetPrimitiveRestartEnable"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetPrimitiveRestartEnable`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkMapMemory2(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[213].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(213, 2, "vkMapMemory2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkMapMemory2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkUnmapMemory2(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[214].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(214, 2, "vkUnmapMemory2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkUnmapMemory2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceImageSubresourceLayout(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[215].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(215, 2, "vkGetDeviceImageSubresourceLayout"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceImageSubresourceLayout`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageSubresourceLayout2(a0: *mut c_void, a1: u64, a2: *const c_void, a3: *mut c_void) {
    let addr = match VK_CACHE[216].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(216, 2, "vkGetImageSubresourceLayout2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageSubresourceLayout2`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCopyMemoryToImage(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[217].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(217, 2, "vkCopyMemoryToImage"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCopyMemoryToImage`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCopyImageToMemory(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[218].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(218, 2, "vkCopyImageToMemory"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCopyImageToMemory`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCopyImageToImage(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[219].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(219, 2, "vkCopyImageToImage"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCopyImageToImage`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkTransitionImageLayout(a0: *mut c_void, a1: u32, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[220].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(220, 2, "vkTransitionImageLayout"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkTransitionImageLayout`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPushDescriptorSet(a0: *mut c_void, a1: u32, a2: u64, a3: u32, a4: u32, a5: *const c_void) {
    let addr = match VK_CACHE[221].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(221, 2, "vkCmdPushDescriptorSet"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPushDescriptorSet`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPushDescriptorSetWithTemplate(a0: *mut c_void, a1: u64, a2: u64, a3: u32, a4: *const c_void) {
    let addr = match VK_CACHE[222].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(222, 2, "vkCmdPushDescriptorSetWithTemplate"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPushDescriptorSetWithTemplate`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindDescriptorSets2(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[223].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(223, 2, "vkCmdBindDescriptorSets2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindDescriptorSets2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPushConstants2(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[224].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(224, 2, "vkCmdPushConstants2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPushConstants2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPushDescriptorSet2(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[225].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(225, 2, "vkCmdPushDescriptorSet2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPushDescriptorSet2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPushDescriptorSetWithTemplate2(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[226].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(226, 2, "vkCmdPushDescriptorSetWithTemplate2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPushDescriptorSetWithTemplate2`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetLineStipple(a0: *mut c_void, a1: u32, a2: u16) {
    let addr = match VK_CACHE[227].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(227, 2, "vkCmdSetLineStipple"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetLineStipple`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u16) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindIndexBuffer2(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u32) {
    let addr = match VK_CACHE[228].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(228, 2, "vkCmdBindIndexBuffer2"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindIndexBuffer2`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetRenderingAreaGranularity(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[229].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(229, 2, "vkGetRenderingAreaGranularity"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetRenderingAreaGranularity`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetRenderingAttachmentLocations(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[230].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(230, 2, "vkCmdSetRenderingAttachmentLocations"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetRenderingAttachmentLocations`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetRenderingInputAttachmentIndices(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[231].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(231, 2, "vkCmdSetRenderingInputAttachmentIndices"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetRenderingInputAttachmentIndices`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroySurfaceKHR(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[232].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(232, 1, "vkDestroySurfaceKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroySurfaceKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceSurfaceSupportKHR(a0: *mut c_void, a1: u32, a2: u64, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[233].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(233, 1, "vkGetPhysicalDeviceSurfaceSupportKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceSurfaceSupportKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceSurfaceCapabilitiesKHR(a0: *mut c_void, a1: u64, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[234].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(234, 1, "vkGetPhysicalDeviceSurfaceCapabilitiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceSurfaceCapabilitiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceSurfaceFormatsKHR(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[235].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(235, 1, "vkGetPhysicalDeviceSurfaceFormatsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceSurfaceFormatsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceSurfacePresentModesKHR(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[236].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(236, 1, "vkGetPhysicalDeviceSurfacePresentModesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceSurfacePresentModesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateSwapchainKHR(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[237].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(237, 2, "vkCreateSwapchainKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateSwapchainKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroySwapchainKHR(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[238].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(238, 2, "vkDestroySwapchainKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroySwapchainKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetSwapchainImagesKHR(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[239].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(239, 2, "vkGetSwapchainImagesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetSwapchainImagesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkAcquireNextImageKHR(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u64, a5: *mut c_void) -> i32 {
    let addr = match VK_CACHE[240].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(240, 2, "vkAcquireNextImageKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkAcquireNextImageKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u64, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceGroupPresentCapabilitiesKHR(a0: *mut c_void, a1: *mut c_void) -> i32 {
    let addr = match VK_CACHE[241].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(241, 2, "vkGetDeviceGroupPresentCapabilitiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceGroupPresentCapabilitiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceGroupSurfacePresentModesKHR(a0: *mut c_void, a1: u64, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[242].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(242, 2, "vkGetDeviceGroupSurfacePresentModesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceGroupSurfacePresentModesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDevicePresentRectanglesKHR(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[243].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(243, 1, "vkGetPhysicalDevicePresentRectanglesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDevicePresentRectanglesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkAcquireNextImage2KHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[244].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(244, 2, "vkAcquireNextImage2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkAcquireNextImage2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceDisplayPropertiesKHR(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[245].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(245, 1, "vkGetPhysicalDeviceDisplayPropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceDisplayPropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceDisplayPlanePropertiesKHR(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[246].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(246, 1, "vkGetPhysicalDeviceDisplayPlanePropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceDisplayPlanePropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDisplayPlaneSupportedDisplaysKHR(a0: *mut c_void, a1: u32, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[247].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(247, 1, "vkGetDisplayPlaneSupportedDisplaysKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDisplayPlaneSupportedDisplaysKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDisplayModePropertiesKHR(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[248].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(248, 1, "vkGetDisplayModePropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDisplayModePropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateDisplayModeKHR(a0: *mut c_void, a1: u64, a2: *const c_void, _a3: *const c_void, a4: *mut c_void) -> i32 {
    let addr = match VK_CACHE[249].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(249, 1, "vkCreateDisplayModeKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateDisplayModeKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, std::ptr::null(), a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDisplayPlaneCapabilitiesKHR(a0: *mut c_void, a1: u64, a2: u32, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[250].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(250, 1, "vkGetDisplayPlaneCapabilitiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDisplayPlaneCapabilitiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateDisplayPlaneSurfaceKHR(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[251].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(251, 1, "vkCreateDisplayPlaneSurfaceKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateDisplayPlaneSurfaceKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateSharedSwapchainsKHR(a0: *mut c_void, a1: u32, a2: *const c_void, _a3: *const c_void, a4: *mut c_void) -> i32 {
    let addr = match VK_CACHE[252].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(252, 2, "vkCreateSharedSwapchainsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateSharedSwapchainsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, std::ptr::null(), a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceVideoCapabilitiesKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[253].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(253, 1, "vkGetPhysicalDeviceVideoCapabilitiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceVideoCapabilitiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceVideoFormatPropertiesKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[254].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(254, 1, "vkGetPhysicalDeviceVideoFormatPropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceVideoFormatPropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateVideoSessionKHR(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[255].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(255, 2, "vkCreateVideoSessionKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateVideoSessionKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyVideoSessionKHR(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[256].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(256, 2, "vkDestroyVideoSessionKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyVideoSessionKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetVideoSessionMemoryRequirementsKHR(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[257].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(257, 2, "vkGetVideoSessionMemoryRequirementsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetVideoSessionMemoryRequirementsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBindVideoSessionMemoryKHR(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void) -> i32 {
    let addr = match VK_CACHE[258].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(258, 2, "vkBindVideoSessionMemoryKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBindVideoSessionMemoryKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateVideoSessionParametersKHR(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[259].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(259, 2, "vkCreateVideoSessionParametersKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateVideoSessionParametersKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkUpdateVideoSessionParametersKHR(a0: *mut c_void, a1: u64, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[260].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(260, 2, "vkUpdateVideoSessionParametersKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkUpdateVideoSessionParametersKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyVideoSessionParametersKHR(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[261].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(261, 2, "vkDestroyVideoSessionParametersKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyVideoSessionParametersKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginVideoCodingKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[262].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(262, 2, "vkCmdBeginVideoCodingKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginVideoCodingKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndVideoCodingKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[263].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(263, 2, "vkCmdEndVideoCodingKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndVideoCodingKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdControlVideoCodingKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[264].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(264, 2, "vkCmdControlVideoCodingKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdControlVideoCodingKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDecodeVideoKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[265].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(265, 2, "vkCmdDecodeVideoKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDecodeVideoKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginRenderingKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[266].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(266, 2, "vkCmdBeginRenderingKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginRenderingKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndRenderingKHR(a0: *mut c_void) {
    let addr = match VK_CACHE[267].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(267, 2, "vkCmdEndRenderingKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndRenderingKHR`.
    let func: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceFeatures2KHR(a0: *mut c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[268].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(268, 1, "vkGetPhysicalDeviceFeatures2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceFeatures2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceProperties2KHR(a0: *mut c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[269].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(269, 1, "vkGetPhysicalDeviceProperties2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceProperties2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceFormatProperties2KHR(a0: *mut c_void, a1: u32, a2: *mut c_void) {
    let addr = match VK_CACHE[270].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(270, 1, "vkGetPhysicalDeviceFormatProperties2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceFormatProperties2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceImageFormatProperties2KHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[271].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(271, 1, "vkGetPhysicalDeviceImageFormatProperties2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceImageFormatProperties2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceQueueFamilyProperties2KHR(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[272].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(272, 1, "vkGetPhysicalDeviceQueueFamilyProperties2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceQueueFamilyProperties2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceMemoryProperties2KHR(a0: *mut c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[273].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(273, 1, "vkGetPhysicalDeviceMemoryProperties2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceMemoryProperties2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceSparseImageFormatProperties2KHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) {
    let addr = match VK_CACHE[274].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(274, 1, "vkGetPhysicalDeviceSparseImageFormatProperties2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceSparseImageFormatProperties2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceGroupPeerMemoryFeaturesKHR(a0: *mut c_void, a1: u32, a2: u32, a3: u32, a4: *mut c_void) {
    let addr = match VK_CACHE[275].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(275, 2, "vkGetDeviceGroupPeerMemoryFeaturesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceGroupPeerMemoryFeaturesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDeviceMaskKHR(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[276].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(276, 2, "vkCmdSetDeviceMaskKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDeviceMaskKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDispatchBaseKHR(a0: *mut c_void, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32, a6: u32) {
    let addr = match VK_CACHE[277].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(277, 2, "vkCmdDispatchBaseKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDispatchBaseKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkTrimCommandPoolKHR(a0: *mut c_void, a1: u64, a2: u32) {
    let addr = match VK_CACHE[278].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(278, 2, "vkTrimCommandPoolKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkTrimCommandPoolKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkEnumeratePhysicalDeviceGroupsKHR(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[279].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(279, 1, "vkEnumeratePhysicalDeviceGroupsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkEnumeratePhysicalDeviceGroupsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceExternalBufferPropertiesKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[280].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(280, 1, "vkGetPhysicalDeviceExternalBufferPropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceExternalBufferPropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetMemoryFdKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[281].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(281, 2, "vkGetMemoryFdKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetMemoryFdKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetMemoryFdPropertiesKHR(a0: *mut c_void, a1: u32, a2: i32, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[282].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(282, 2, "vkGetMemoryFdPropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetMemoryFdPropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, i32, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceExternalSemaphorePropertiesKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[283].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(283, 1, "vkGetPhysicalDeviceExternalSemaphorePropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceExternalSemaphorePropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkImportSemaphoreFdKHR(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[284].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(284, 2, "vkImportSemaphoreFdKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkImportSemaphoreFdKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetSemaphoreFdKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[285].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(285, 2, "vkGetSemaphoreFdKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetSemaphoreFdKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPushDescriptorSetKHR(a0: *mut c_void, a1: u32, a2: u64, a3: u32, a4: u32, a5: *const c_void) {
    let addr = match VK_CACHE[286].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(286, 2, "vkCmdPushDescriptorSetKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPushDescriptorSetKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPushDescriptorSetWithTemplateKHR(a0: *mut c_void, a1: u64, a2: u64, a3: u32, a4: *const c_void) {
    let addr = match VK_CACHE[287].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(287, 2, "vkCmdPushDescriptorSetWithTemplateKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPushDescriptorSetWithTemplateKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateDescriptorUpdateTemplateKHR(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[288].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(288, 2, "vkCreateDescriptorUpdateTemplateKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateDescriptorUpdateTemplateKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyDescriptorUpdateTemplateKHR(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[289].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(289, 2, "vkDestroyDescriptorUpdateTemplateKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyDescriptorUpdateTemplateKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkUpdateDescriptorSetWithTemplateKHR(a0: *mut c_void, a1: u64, a2: u64, a3: *const c_void) {
    let addr = match VK_CACHE[290].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(290, 2, "vkUpdateDescriptorSetWithTemplateKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkUpdateDescriptorSetWithTemplateKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateRenderPass2KHR(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[291].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(291, 2, "vkCreateRenderPass2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateRenderPass2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginRenderPass2KHR(a0: *mut c_void, a1: *const c_void, a2: *const c_void) {
    let addr = match VK_CACHE[292].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(292, 2, "vkCmdBeginRenderPass2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginRenderPass2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdNextSubpass2KHR(a0: *mut c_void, a1: *const c_void, a2: *const c_void) {
    let addr = match VK_CACHE[293].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(293, 2, "vkCmdNextSubpass2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdNextSubpass2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndRenderPass2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[294].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(294, 2, "vkCmdEndRenderPass2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndRenderPass2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetSwapchainStatusKHR(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[295].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(295, 2, "vkGetSwapchainStatusKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetSwapchainStatusKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceExternalFencePropertiesKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[296].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(296, 1, "vkGetPhysicalDeviceExternalFencePropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceExternalFencePropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkImportFenceFdKHR(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[297].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(297, 2, "vkImportFenceFdKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkImportFenceFdKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetFenceFdKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[298].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(298, 2, "vkGetFenceFdKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetFenceFdKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkEnumeratePhysicalDeviceQueueFamilyPerformanceQueryCountersKHR(a0: *mut c_void, a1: u32, a2: *mut c_void, a3: *mut c_void, a4: *mut c_void) -> i32 {
    let addr = match VK_CACHE[299].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(299, 1, "vkEnumeratePhysicalDeviceQueueFamilyPerformanceQueryCountersKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkEnumeratePhysicalDeviceQueueFamilyPerformanceQueryCountersKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceQueueFamilyPerformanceQueryPassesKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[300].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(300, 1, "vkGetPhysicalDeviceQueueFamilyPerformanceQueryPassesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceQueueFamilyPerformanceQueryPassesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkAcquireProfilingLockKHR(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[301].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(301, 2, "vkAcquireProfilingLockKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkAcquireProfilingLockKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkReleaseProfilingLockKHR(a0: *mut c_void) {
    let addr = match VK_CACHE[302].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(302, 2, "vkReleaseProfilingLockKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkReleaseProfilingLockKHR`.
    let func: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceSurfaceCapabilities2KHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[303].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(303, 1, "vkGetPhysicalDeviceSurfaceCapabilities2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceSurfaceCapabilities2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceSurfaceFormats2KHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[304].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(304, 1, "vkGetPhysicalDeviceSurfaceFormats2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceSurfaceFormats2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceDisplayProperties2KHR(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[305].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(305, 1, "vkGetPhysicalDeviceDisplayProperties2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceDisplayProperties2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceDisplayPlaneProperties2KHR(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[306].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(306, 1, "vkGetPhysicalDeviceDisplayPlaneProperties2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceDisplayPlaneProperties2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDisplayModeProperties2KHR(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[307].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(307, 1, "vkGetDisplayModeProperties2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDisplayModeProperties2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDisplayPlaneCapabilities2KHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[308].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(308, 1, "vkGetDisplayPlaneCapabilities2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDisplayPlaneCapabilities2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageMemoryRequirements2KHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[309].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(309, 2, "vkGetImageMemoryRequirements2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageMemoryRequirements2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetBufferMemoryRequirements2KHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[310].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(310, 2, "vkGetBufferMemoryRequirements2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetBufferMemoryRequirements2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageSparseMemoryRequirements2KHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) {
    let addr = match VK_CACHE[311].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(311, 2, "vkGetImageSparseMemoryRequirements2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageSparseMemoryRequirements2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateSamplerYcbcrConversionKHR(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[312].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(312, 2, "vkCreateSamplerYcbcrConversionKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateSamplerYcbcrConversionKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroySamplerYcbcrConversionKHR(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[313].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(313, 2, "vkDestroySamplerYcbcrConversionKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroySamplerYcbcrConversionKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBindBufferMemory2KHR(a0: *mut c_void, a1: u32, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[314].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(314, 2, "vkBindBufferMemory2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBindBufferMemory2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBindImageMemory2KHR(a0: *mut c_void, a1: u32, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[315].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(315, 2, "vkBindImageMemory2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBindImageMemory2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDescriptorSetLayoutSupportKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[316].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(316, 2, "vkGetDescriptorSetLayoutSupportKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDescriptorSetLayoutSupportKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndirectCountKHR(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u64, a5: u32, a6: u32) {
    let addr = match VK_CACHE[317].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(317, 2, "vkCmdDrawIndirectCountKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndirectCountKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndexedIndirectCountKHR(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u64, a5: u32, a6: u32) {
    let addr = match VK_CACHE[318].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(318, 2, "vkCmdDrawIndexedIndirectCountKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndexedIndirectCountKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetSemaphoreCounterValueKHR(a0: *mut c_void, a1: u64, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[319].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(319, 2, "vkGetSemaphoreCounterValueKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetSemaphoreCounterValueKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkWaitSemaphoresKHR(a0: *mut c_void, a1: *const c_void, a2: u64) -> i32 {
    let addr = match VK_CACHE[320].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(320, 2, "vkWaitSemaphoresKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkWaitSemaphoresKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSignalSemaphoreKHR(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[321].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(321, 2, "vkSignalSemaphoreKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSignalSemaphoreKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceFragmentShadingRatesKHR(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[322].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(322, 1, "vkGetPhysicalDeviceFragmentShadingRatesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceFragmentShadingRatesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetFragmentShadingRateKHR(a0: *mut c_void, a1: *const c_void, a2: *const c_void) {
    let addr = match VK_CACHE[323].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(323, 2, "vkCmdSetFragmentShadingRateKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetFragmentShadingRateKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetRenderingAttachmentLocationsKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[324].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(324, 2, "vkCmdSetRenderingAttachmentLocationsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetRenderingAttachmentLocationsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetRenderingInputAttachmentIndicesKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[325].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(325, 2, "vkCmdSetRenderingInputAttachmentIndicesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetRenderingInputAttachmentIndicesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkWaitForPresentKHR(a0: *mut c_void, a1: u64, a2: u64, a3: u64) -> i32 {
    let addr = match VK_CACHE[326].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(326, 2, "vkWaitForPresentKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkWaitForPresentKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetBufferDeviceAddressKHR(a0: *mut c_void, a1: *const c_void) -> u64 {
    let addr = match VK_CACHE[327].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(327, 2, "vkGetBufferDeviceAddressKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetBufferDeviceAddressKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetBufferOpaqueCaptureAddressKHR(a0: *mut c_void, a1: *const c_void) -> u64 {
    let addr = match VK_CACHE[328].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(328, 2, "vkGetBufferOpaqueCaptureAddressKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetBufferOpaqueCaptureAddressKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceMemoryOpaqueCaptureAddressKHR(a0: *mut c_void, a1: *const c_void) -> u64 {
    let addr = match VK_CACHE[329].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(329, 2, "vkGetDeviceMemoryOpaqueCaptureAddressKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceMemoryOpaqueCaptureAddressKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateDeferredOperationKHR(a0: *mut c_void, _a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[330].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(330, 2, "vkCreateDeferredOperationKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateDeferredOperationKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, std::ptr::null(), a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyDeferredOperationKHR(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[331].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(331, 2, "vkDestroyDeferredOperationKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyDeferredOperationKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeferredOperationMaxConcurrencyKHR(a0: *mut c_void, a1: u64) -> u32 {
    let addr = match VK_CACHE[332].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(332, 2, "vkGetDeferredOperationMaxConcurrencyKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeferredOperationMaxConcurrencyKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> u32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeferredOperationResultKHR(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[333].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(333, 2, "vkGetDeferredOperationResultKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeferredOperationResultKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDeferredOperationJoinKHR(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[334].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(334, 2, "vkDeferredOperationJoinKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDeferredOperationJoinKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPipelineExecutablePropertiesKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[335].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(335, 2, "vkGetPipelineExecutablePropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPipelineExecutablePropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPipelineExecutableStatisticsKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[336].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(336, 2, "vkGetPipelineExecutableStatisticsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPipelineExecutableStatisticsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPipelineExecutableInternalRepresentationsKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[337].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(337, 2, "vkGetPipelineExecutableInternalRepresentationsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPipelineExecutableInternalRepresentationsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkMapMemory2KHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[338].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(338, 2, "vkMapMemory2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkMapMemory2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkUnmapMemory2KHR(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[339].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(339, 2, "vkUnmapMemory2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkUnmapMemory2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceVideoEncodeQualityLevelPropertiesKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[340].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(340, 1, "vkGetPhysicalDeviceVideoEncodeQualityLevelPropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceVideoEncodeQualityLevelPropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetEncodedVideoSessionParametersKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void, a4: *mut c_void) -> i32 {
    let addr = match VK_CACHE[341].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(341, 2, "vkGetEncodedVideoSessionParametersKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetEncodedVideoSessionParametersKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEncodeVideoKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[342].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(342, 2, "vkCmdEncodeVideoKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEncodeVideoKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetEvent2KHR(a0: *mut c_void, a1: u64, a2: *const c_void) {
    let addr = match VK_CACHE[343].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(343, 2, "vkCmdSetEvent2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetEvent2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdResetEvent2KHR(a0: *mut c_void, a1: u64, a2: u64) {
    let addr = match VK_CACHE[344].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(344, 2, "vkCmdResetEvent2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdResetEvent2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdWaitEvents2KHR(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *const c_void) {
    let addr = match VK_CACHE[345].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(345, 2, "vkCmdWaitEvents2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdWaitEvents2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPipelineBarrier2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[346].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(346, 2, "vkCmdPipelineBarrier2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPipelineBarrier2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdWriteTimestamp2KHR(a0: *mut c_void, a1: u64, a2: u64, a3: u32) {
    let addr = match VK_CACHE[347].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(347, 2, "vkCmdWriteTimestamp2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdWriteTimestamp2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkQueueSubmit2KHR(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u64) -> i32 {
    let addr = match VK_CACHE[348].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(348, 2, "vkQueueSubmit2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkQueueSubmit2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindIndexBuffer3KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[349].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(349, 2, "vkCmdBindIndexBuffer3KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindIndexBuffer3KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindVertexBuffers3KHR(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[350].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(350, 2, "vkCmdBindVertexBuffers3KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindVertexBuffers3KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndirect2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[351].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(351, 2, "vkCmdDrawIndirect2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndirect2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndexedIndirect2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[352].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(352, 2, "vkCmdDrawIndexedIndirect2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndexedIndirect2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDispatchIndirect2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[353].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(353, 2, "vkCmdDispatchIndirect2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDispatchIndirect2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyMemoryKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[354].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(354, 2, "vkCmdCopyMemoryKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyMemoryKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyMemoryToImageKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[355].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(355, 2, "vkCmdCopyMemoryToImageKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyMemoryToImageKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyImageToMemoryKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[356].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(356, 2, "vkCmdCopyImageToMemoryKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyImageToMemoryKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdUpdateMemoryKHR(a0: *mut c_void, a1: *const c_void, a2: u32, a3: u64, a4: *const c_void) {
    let addr = match VK_CACHE[357].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(357, 2, "vkCmdUpdateMemoryKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdUpdateMemoryKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, u32, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdFillMemoryKHR(a0: *mut c_void, a1: *const c_void, a2: u32, a3: u32) {
    let addr = match VK_CACHE[358].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(358, 2, "vkCmdFillMemoryKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdFillMemoryKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyQueryPoolResultsToMemoryKHR(a0: *mut c_void, a1: u64, a2: u32, a3: u32, a4: *const c_void, a5: u32, a6: u32) {
    let addr = match VK_CACHE[359].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(359, 2, "vkCmdCopyQueryPoolResultsToMemoryKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyQueryPoolResultsToMemoryKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32, *const c_void, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndirectCount2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[360].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(360, 2, "vkCmdDrawIndirectCount2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndirectCount2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndexedIndirectCount2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[361].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(361, 2, "vkCmdDrawIndexedIndirectCount2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndexedIndirectCount2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginConditionalRendering2EXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[362].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(362, 2, "vkCmdBeginConditionalRendering2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginConditionalRendering2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindTransformFeedbackBuffers2EXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[363].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(363, 2, "vkCmdBindTransformFeedbackBuffers2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindTransformFeedbackBuffers2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginTransformFeedback2EXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[364].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(364, 2, "vkCmdBeginTransformFeedback2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginTransformFeedback2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndTransformFeedback2EXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[365].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(365, 2, "vkCmdEndTransformFeedback2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndTransformFeedback2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndirectByteCount2EXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void, a4: u32, a5: u32) {
    let addr = match VK_CACHE[366].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(366, 2, "vkCmdDrawIndirectByteCount2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndirectByteCount2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawMeshTasksIndirect2EXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[367].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(367, 2, "vkCmdDrawMeshTasksIndirect2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawMeshTasksIndirect2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawMeshTasksIndirectCount2EXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[368].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(368, 2, "vkCmdDrawMeshTasksIndirectCount2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawMeshTasksIndirectCount2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdWriteMarkerToMemoryAMD(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[369].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(369, 2, "vkCmdWriteMarkerToMemoryAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdWriteMarkerToMemoryAMD`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateAccelerationStructure2KHR(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[370].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(370, 2, "vkCreateAccelerationStructure2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateAccelerationStructure2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyBuffer2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[371].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(371, 2, "vkCmdCopyBuffer2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyBuffer2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyImage2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[372].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(372, 2, "vkCmdCopyImage2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyImage2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyBufferToImage2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[373].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(373, 2, "vkCmdCopyBufferToImage2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyBufferToImage2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyImageToBuffer2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[374].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(374, 2, "vkCmdCopyImageToBuffer2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyImageToBuffer2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBlitImage2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[375].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(375, 2, "vkCmdBlitImage2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBlitImage2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdResolveImage2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[376].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(376, 2, "vkCmdResolveImage2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdResolveImage2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdTraceRaysIndirect2KHR(a0: *mut c_void, a1: u64) {
    let addr = match VK_CACHE[377].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(377, 2, "vkCmdTraceRaysIndirect2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdTraceRaysIndirect2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceBufferMemoryRequirementsKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[378].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(378, 2, "vkGetDeviceBufferMemoryRequirementsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceBufferMemoryRequirementsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceImageMemoryRequirementsKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[379].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(379, 2, "vkGetDeviceImageMemoryRequirementsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceImageMemoryRequirementsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceImageSparseMemoryRequirementsKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) {
    let addr = match VK_CACHE[380].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(380, 2, "vkGetDeviceImageSparseMemoryRequirementsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceImageSparseMemoryRequirementsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindIndexBuffer2KHR(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u32) {
    let addr = match VK_CACHE[381].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(381, 2, "vkCmdBindIndexBuffer2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindIndexBuffer2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetRenderingAreaGranularityKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[382].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(382, 2, "vkGetRenderingAreaGranularityKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetRenderingAreaGranularityKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceImageSubresourceLayoutKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[383].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(383, 2, "vkGetDeviceImageSubresourceLayoutKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceImageSubresourceLayoutKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageSubresourceLayout2KHR(a0: *mut c_void, a1: u64, a2: *const c_void, a3: *mut c_void) {
    let addr = match VK_CACHE[384].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(384, 2, "vkGetImageSubresourceLayout2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageSubresourceLayout2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkWaitForPresent2KHR(a0: *mut c_void, a1: u64, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[385].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(385, 2, "vkWaitForPresent2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkWaitForPresent2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreatePipelineBinariesKHR(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[386].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(386, 2, "vkCreatePipelineBinariesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreatePipelineBinariesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyPipelineBinaryKHR(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[387].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(387, 2, "vkDestroyPipelineBinaryKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyPipelineBinaryKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPipelineKeyKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[388].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(388, 2, "vkGetPipelineKeyKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPipelineKeyKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPipelineBinaryDataKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void, a4: *mut c_void) -> i32 {
    let addr = match VK_CACHE[389].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(389, 2, "vkGetPipelineBinaryDataKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPipelineBinaryDataKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkReleaseCapturedPipelineDataKHR(a0: *mut c_void, a1: *const c_void, _a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[390].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(390, 2, "vkReleaseCapturedPipelineDataKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkReleaseCapturedPipelineDataKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkReleaseSwapchainImagesKHR(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[391].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(391, 2, "vkReleaseSwapchainImagesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkReleaseSwapchainImagesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceCooperativeMatrixPropertiesKHR(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[392].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(392, 1, "vkGetPhysicalDeviceCooperativeMatrixPropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceCooperativeMatrixPropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetLineStippleKHR(a0: *mut c_void, a1: u32, a2: u16) {
    let addr = match VK_CACHE[393].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(393, 2, "vkCmdSetLineStippleKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetLineStippleKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u16) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceCalibrateableTimeDomainsKHR(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[394].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(394, 1, "vkGetPhysicalDeviceCalibrateableTimeDomainsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceCalibrateableTimeDomainsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetCalibratedTimestampsKHR(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *mut c_void, a4: *mut c_void) -> i32 {
    let addr = match VK_CACHE[395].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(395, 2, "vkGetCalibratedTimestampsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetCalibratedTimestampsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindDescriptorSets2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[396].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(396, 2, "vkCmdBindDescriptorSets2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindDescriptorSets2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPushConstants2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[397].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(397, 2, "vkCmdPushConstants2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPushConstants2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPushDescriptorSet2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[398].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(398, 2, "vkCmdPushDescriptorSet2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPushDescriptorSet2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPushDescriptorSetWithTemplate2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[399].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(399, 2, "vkCmdPushDescriptorSetWithTemplate2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPushDescriptorSetWithTemplate2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDescriptorBufferOffsets2EXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[400].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(400, 2, "vkCmdSetDescriptorBufferOffsets2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDescriptorBufferOffsets2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindDescriptorBufferEmbeddedSamplers2EXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[401].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(401, 2, "vkCmdBindDescriptorBufferEmbeddedSamplers2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindDescriptorBufferEmbeddedSamplers2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyMemoryIndirectKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[402].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(402, 2, "vkCmdCopyMemoryIndirectKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyMemoryIndirectKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyMemoryToImageIndirectKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[403].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(403, 2, "vkCmdCopyMemoryToImageIndirectKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyMemoryToImageIndirectKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceFaultReportsKHR(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[404].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(404, 2, "vkGetDeviceFaultReportsKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceFaultReportsKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceFaultDebugInfoKHR(a0: *mut c_void, a1: *mut c_void) -> i32 {
    let addr = match VK_CACHE[405].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(405, 2, "vkGetDeviceFaultDebugInfoKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceFaultDebugInfoKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndRendering2KHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[406].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(406, 2, "vkCmdEndRendering2KHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndRendering2KHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDebugReportCallbackEXT(a0: u32, a1: u32, a2: u64, a3: usize, a4: i32, a5: *const c_void, a6: *const c_void, a7: *mut c_void) -> u32 {
    let addr = match VK_CACHE[407].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(407, 0, "vkDebugReportCallbackEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDebugReportCallbackEXT`.
    let func: unsafe extern "C" fn(u32, u32, u64, usize, i32, *const c_void, *const c_void, *mut c_void) -> u32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDebugReportMessageEXT(a0: *mut c_void, a1: u32, a2: u32, a3: u64, a4: usize, a5: i32, a6: *const c_void, a7: *const c_void) {
    let addr = match VK_CACHE[408].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(408, 1, "vkDebugReportMessageEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDebugReportMessageEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u64, usize, i32, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDebugMarkerSetObjectTagEXT(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[409].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(409, 2, "vkDebugMarkerSetObjectTagEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDebugMarkerSetObjectTagEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDebugMarkerSetObjectNameEXT(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[410].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(410, 2, "vkDebugMarkerSetObjectNameEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDebugMarkerSetObjectNameEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDebugMarkerBeginEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[411].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(411, 2, "vkCmdDebugMarkerBeginEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDebugMarkerBeginEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDebugMarkerEndEXT(a0: *mut c_void) {
    let addr = match VK_CACHE[412].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(412, 2, "vkCmdDebugMarkerEndEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDebugMarkerEndEXT`.
    let func: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDebugMarkerInsertEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[413].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(413, 2, "vkCmdDebugMarkerInsertEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDebugMarkerInsertEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindTransformFeedbackBuffersEXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void, a4: *const c_void, a5: *const c_void) {
    let addr = match VK_CACHE[414].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(414, 2, "vkCmdBindTransformFeedbackBuffersEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindTransformFeedbackBuffersEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginTransformFeedbackEXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void, a4: *const c_void) {
    let addr = match VK_CACHE[415].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(415, 2, "vkCmdBeginTransformFeedbackEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginTransformFeedbackEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndTransformFeedbackEXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void, a4: *const c_void) {
    let addr = match VK_CACHE[416].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(416, 2, "vkCmdEndTransformFeedbackEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndTransformFeedbackEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginQueryIndexedEXT(a0: *mut c_void, a1: u64, a2: u32, a3: u32, a4: u32) {
    let addr = match VK_CACHE[417].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(417, 2, "vkCmdBeginQueryIndexedEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginQueryIndexedEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndQueryIndexedEXT(a0: *mut c_void, a1: u64, a2: u32, a3: u32) {
    let addr = match VK_CACHE[418].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(418, 2, "vkCmdEndQueryIndexedEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndQueryIndexedEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndirectByteCountEXT(a0: *mut c_void, a1: u32, a2: u32, a3: u64, a4: u64, a5: u32, a6: u32) {
    let addr = match VK_CACHE[419].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(419, 2, "vkCmdDrawIndirectByteCountEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndirectByteCountEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateCuModuleNVX(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[420].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(420, 2, "vkCreateCuModuleNVX"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateCuModuleNVX`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateCuFunctionNVX(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[421].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(421, 2, "vkCreateCuFunctionNVX"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateCuFunctionNVX`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyCuModuleNVX(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[422].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(422, 2, "vkDestroyCuModuleNVX"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyCuModuleNVX`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyCuFunctionNVX(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[423].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(423, 2, "vkDestroyCuFunctionNVX"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyCuFunctionNVX`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCuLaunchKernelNVX(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[424].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(424, 2, "vkCmdCuLaunchKernelNVX"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCuLaunchKernelNVX`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageViewHandleNVX(a0: *mut c_void, a1: *const c_void) -> u32 {
    let addr = match VK_CACHE[425].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(425, 2, "vkGetImageViewHandleNVX"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageViewHandleNVX`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> u32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageViewHandle64NVX(a0: *mut c_void, a1: *const c_void) -> u64 {
    let addr = match VK_CACHE[426].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(426, 2, "vkGetImageViewHandle64NVX"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageViewHandle64NVX`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageViewAddressNVX(a0: *mut c_void, a1: u64, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[427].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(427, 2, "vkGetImageViewAddressNVX"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageViewAddressNVX`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceCombinedImageSamplerIndexNVX(a0: *mut c_void, a1: u64, a2: u64) -> u64 {
    let addr = match VK_CACHE[428].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(428, 2, "vkGetDeviceCombinedImageSamplerIndexNVX"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceCombinedImageSamplerIndexNVX`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndirectCountAMD(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u64, a5: u32, a6: u32) {
    let addr = match VK_CACHE[429].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(429, 2, "vkCmdDrawIndirectCountAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndirectCountAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawIndexedIndirectCountAMD(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u64, a5: u32, a6: u32) {
    let addr = match VK_CACHE[430].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(430, 2, "vkCmdDrawIndexedIndirectCountAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawIndexedIndirectCountAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetShaderInfoAMD(a0: *mut c_void, a1: u64, a2: u32, a3: u32, a4: *mut c_void, a5: *mut c_void) -> i32 {
    let addr = match VK_CACHE[431].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(431, 2, "vkGetShaderInfoAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetShaderInfoAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceExternalImageFormatPropertiesNV(a0: *mut c_void, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32, a6: u32, a7: *mut c_void) -> i32 {
    let addr = match VK_CACHE[432].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(432, 1, "vkGetPhysicalDeviceExternalImageFormatPropertiesNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceExternalImageFormatPropertiesNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32, u32, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginConditionalRenderingEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[433].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(433, 2, "vkCmdBeginConditionalRenderingEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginConditionalRenderingEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndConditionalRenderingEXT(a0: *mut c_void) {
    let addr = match VK_CACHE[434].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(434, 2, "vkCmdEndConditionalRenderingEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndConditionalRenderingEXT`.
    let func: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetViewportWScalingNV(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[435].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(435, 2, "vkCmdSetViewportWScalingNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetViewportWScalingNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkReleaseDisplayEXT(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[436].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(436, 1, "vkReleaseDisplayEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkReleaseDisplayEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceSurfaceCapabilities2EXT(a0: *mut c_void, a1: u64, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[437].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(437, 1, "vkGetPhysicalDeviceSurfaceCapabilities2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceSurfaceCapabilities2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDisplayPowerControlEXT(a0: *mut c_void, a1: u64, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[438].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(438, 2, "vkDisplayPowerControlEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDisplayPowerControlEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkRegisterDeviceEventEXT(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[439].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(439, 2, "vkRegisterDeviceEventEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkRegisterDeviceEventEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkRegisterDisplayEventEXT(a0: *mut c_void, a1: u64, a2: *const c_void, _a3: *const c_void, a4: *mut c_void) -> i32 {
    let addr = match VK_CACHE[440].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(440, 2, "vkRegisterDisplayEventEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkRegisterDisplayEventEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, std::ptr::null(), a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetSwapchainCounterEXT(a0: *mut c_void, a1: u64, a2: u32, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[441].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(441, 2, "vkGetSwapchainCounterEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetSwapchainCounterEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetRefreshCycleDurationGOOGLE(a0: *mut c_void, a1: u64, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[442].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(442, 2, "vkGetRefreshCycleDurationGOOGLE"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetRefreshCycleDurationGOOGLE`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPastPresentationTimingGOOGLE(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[443].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(443, 2, "vkGetPastPresentationTimingGOOGLE"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPastPresentationTimingGOOGLE`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDiscardRectangleEXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[444].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(444, 2, "vkCmdSetDiscardRectangleEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDiscardRectangleEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDiscardRectangleEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[445].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(445, 2, "vkCmdSetDiscardRectangleEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDiscardRectangleEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDiscardRectangleModeEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[446].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(446, 2, "vkCmdSetDiscardRectangleModeEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDiscardRectangleModeEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetHdrMetadataEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *const c_void) {
    let addr = match VK_CACHE[447].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(447, 2, "vkSetHdrMetadataEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetHdrMetadataEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDebugUtilsMessengerCallbackEXT(a0: u32, a1: u32, a2: *const c_void, a3: *mut c_void) -> u32 {
    let addr = match VK_CACHE[448].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(448, 0, "vkDebugUtilsMessengerCallbackEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDebugUtilsMessengerCallbackEXT`.
    let func: unsafe extern "C" fn(u32, u32, *const c_void, *mut c_void) -> u32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetDebugUtilsObjectNameEXT(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[449].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(449, 2, "vkSetDebugUtilsObjectNameEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetDebugUtilsObjectNameEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetDebugUtilsObjectTagEXT(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[450].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(450, 2, "vkSetDebugUtilsObjectTagEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetDebugUtilsObjectTagEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkQueueBeginDebugUtilsLabelEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[451].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(451, 2, "vkQueueBeginDebugUtilsLabelEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkQueueBeginDebugUtilsLabelEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkQueueEndDebugUtilsLabelEXT(a0: *mut c_void) {
    let addr = match VK_CACHE[452].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(452, 2, "vkQueueEndDebugUtilsLabelEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkQueueEndDebugUtilsLabelEXT`.
    let func: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkQueueInsertDebugUtilsLabelEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[453].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(453, 2, "vkQueueInsertDebugUtilsLabelEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkQueueInsertDebugUtilsLabelEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginDebugUtilsLabelEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[454].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(454, 2, "vkCmdBeginDebugUtilsLabelEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginDebugUtilsLabelEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndDebugUtilsLabelEXT(a0: *mut c_void) {
    let addr = match VK_CACHE[455].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(455, 2, "vkCmdEndDebugUtilsLabelEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndDebugUtilsLabelEXT`.
    let func: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdInsertDebugUtilsLabelEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[456].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(456, 2, "vkCmdInsertDebugUtilsLabelEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdInsertDebugUtilsLabelEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSubmitDebugUtilsMessageEXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[457].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(457, 1, "vkSubmitDebugUtilsMessageEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSubmitDebugUtilsMessageEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateGpaSessionAMD(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[458].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(458, 2, "vkCreateGpaSessionAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateGpaSessionAMD`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyGpaSessionAMD(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[459].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(459, 2, "vkDestroyGpaSessionAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyGpaSessionAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetGpaDeviceClockModeAMD(a0: *mut c_void, a1: *mut c_void) -> i32 {
    let addr = match VK_CACHE[460].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(460, 2, "vkSetGpaDeviceClockModeAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetGpaDeviceClockModeAMD`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetGpaDeviceClockInfoAMD(a0: *mut c_void, a1: *mut c_void) -> i32 {
    let addr = match VK_CACHE[461].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(461, 2, "vkGetGpaDeviceClockInfoAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetGpaDeviceClockInfoAMD`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginGpaSessionAMD(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[462].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(462, 2, "vkCmdBeginGpaSessionAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginGpaSessionAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndGpaSessionAMD(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[463].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(463, 2, "vkCmdEndGpaSessionAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndGpaSessionAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginGpaSampleAMD(a0: *mut c_void, a1: u64, a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[464].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(464, 2, "vkCmdBeginGpaSampleAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginGpaSampleAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndGpaSampleAMD(a0: *mut c_void, a1: u64, a2: u32) {
    let addr = match VK_CACHE[465].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(465, 2, "vkCmdEndGpaSampleAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndGpaSampleAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetGpaSessionStatusAMD(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[466].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(466, 2, "vkGetGpaSessionStatusAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetGpaSessionStatusAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetGpaSessionResultsAMD(a0: *mut c_void, a1: u64, a2: u32, a3: *mut c_void, a4: *mut c_void) -> i32 {
    let addr = match VK_CACHE[467].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(467, 2, "vkGetGpaSessionResultsAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetGpaSessionResultsAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkResetGpaSessionAMD(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[468].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(468, 2, "vkResetGpaSessionAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkResetGpaSessionAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyGpaSessionResultsAMD(a0: *mut c_void, a1: u64) {
    let addr = match VK_CACHE[469].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(469, 2, "vkCmdCopyGpaSessionResultsAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyGpaSessionResultsAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkWriteSamplerDescriptorsEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *const c_void) -> i32 {
    let addr = match VK_CACHE[470].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(470, 2, "vkWriteSamplerDescriptorsEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkWriteSamplerDescriptorsEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkWriteResourceDescriptorsEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *const c_void) -> i32 {
    let addr = match VK_CACHE[471].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(471, 2, "vkWriteResourceDescriptorsEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkWriteResourceDescriptorsEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindSamplerHeapEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[472].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(472, 2, "vkCmdBindSamplerHeapEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindSamplerHeapEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindResourceHeapEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[473].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(473, 2, "vkCmdBindResourceHeapEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindResourceHeapEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPushDataEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[474].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(474, 2, "vkCmdPushDataEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPushDataEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageOpaqueCaptureDataEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[475].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(475, 2, "vkGetImageOpaqueCaptureDataEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageOpaqueCaptureDataEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceDescriptorSizeEXT(a0: *mut c_void, a1: u32) -> u64 {
    let addr = match VK_CACHE[476].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(476, 1, "vkGetPhysicalDeviceDescriptorSizeEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceDescriptorSizeEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkRegisterCustomBorderColorEXT(a0: *mut c_void, a1: *const c_void, a2: u32, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[477].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(477, 2, "vkRegisterCustomBorderColorEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkRegisterCustomBorderColorEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, u32, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkUnregisterCustomBorderColorEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[478].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(478, 2, "vkUnregisterCustomBorderColorEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkUnregisterCustomBorderColorEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetTensorOpaqueCaptureDataARM(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[479].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(479, 2, "vkGetTensorOpaqueCaptureDataARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetTensorOpaqueCaptureDataARM`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetSampleLocationsEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[480].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(480, 2, "vkCmdSetSampleLocationsEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetSampleLocationsEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceMultisamplePropertiesEXT(a0: *mut c_void, a1: u32, a2: *mut c_void) {
    let addr = match VK_CACHE[481].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(481, 1, "vkGetPhysicalDeviceMultisamplePropertiesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceMultisamplePropertiesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageDrmFormatModifierPropertiesEXT(a0: *mut c_void, a1: u64, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[482].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(482, 2, "vkGetImageDrmFormatModifierPropertiesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageDrmFormatModifierPropertiesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateValidationCacheEXT(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[483].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(483, 2, "vkCreateValidationCacheEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateValidationCacheEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyValidationCacheEXT(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[484].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(484, 2, "vkDestroyValidationCacheEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyValidationCacheEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkMergeValidationCachesEXT(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void) -> i32 {
    let addr = match VK_CACHE[485].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(485, 2, "vkMergeValidationCachesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkMergeValidationCachesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetValidationCacheDataEXT(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[486].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(486, 2, "vkGetValidationCacheDataEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetValidationCacheDataEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindShadingRateImageNV(a0: *mut c_void, a1: u64, a2: u32) {
    let addr = match VK_CACHE[487].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(487, 2, "vkCmdBindShadingRateImageNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindShadingRateImageNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetViewportShadingRatePaletteNV(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[488].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(488, 2, "vkCmdSetViewportShadingRatePaletteNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetViewportShadingRatePaletteNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetCoarseSampleOrderNV(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[489].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(489, 2, "vkCmdSetCoarseSampleOrderNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetCoarseSampleOrderNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateAccelerationStructureNV(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[490].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(490, 2, "vkCreateAccelerationStructureNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateAccelerationStructureNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyAccelerationStructureNV(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[491].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(491, 2, "vkDestroyAccelerationStructureNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyAccelerationStructureNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetAccelerationStructureMemoryRequirementsNV(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[492].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(492, 2, "vkGetAccelerationStructureMemoryRequirementsNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetAccelerationStructureMemoryRequirementsNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBindAccelerationStructureMemoryNV(a0: *mut c_void, a1: u32, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[493].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(493, 2, "vkBindAccelerationStructureMemoryNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBindAccelerationStructureMemoryNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBuildAccelerationStructureNV(a0: *mut c_void, a1: *const c_void, a2: u64, a3: u64, a4: u32, a5: u64, a6: u64, a7: u64, a8: u64) {
    let addr = match VK_CACHE[494].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(494, 2, "vkCmdBuildAccelerationStructureNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBuildAccelerationStructureNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, u64, u64, u32, u64, u64, u64, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7, a8) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyAccelerationStructureNV(a0: *mut c_void, a1: u64, a2: u64, a3: u32) {
    let addr = match VK_CACHE[495].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(495, 2, "vkCmdCopyAccelerationStructureNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyAccelerationStructureNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdTraceRaysNV(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64, a6: u64, a7: u64, a8: u64, a9: u64, a10: u64, a11: u64, a12: u32, a13: u32, a14: u32) {
    let addr = match VK_CACHE[496].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(496, 2, "vkCmdTraceRaysNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdTraceRaysNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u64, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateRayTracingPipelinesNV(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void, _a4: *const c_void, a5: *mut c_void) -> i32 {
    let addr = match VK_CACHE[497].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(497, 2, "vkCreateRayTracingPipelinesNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateRayTracingPipelinesNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, std::ptr::null(), a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetRayTracingShaderGroupHandlesKHR(a0: *mut c_void, a1: u64, a2: u32, a3: u32, a4: usize, a5: *mut c_void) -> i32 {
    let addr = match VK_CACHE[498].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(498, 2, "vkGetRayTracingShaderGroupHandlesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetRayTracingShaderGroupHandlesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32, usize, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetRayTracingShaderGroupHandlesNV(a0: *mut c_void, a1: u64, a2: u32, a3: u32, a4: usize, a5: *mut c_void) -> i32 {
    let addr = match VK_CACHE[499].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(499, 2, "vkGetRayTracingShaderGroupHandlesNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetRayTracingShaderGroupHandlesNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32, usize, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetAccelerationStructureHandleNV(a0: *mut c_void, a1: u64, a2: usize, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[500].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(500, 2, "vkGetAccelerationStructureHandleNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetAccelerationStructureHandleNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, usize, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdWriteAccelerationStructuresPropertiesNV(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u32, a4: u64, a5: u32) {
    let addr = match VK_CACHE[501].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(501, 2, "vkCmdWriteAccelerationStructuresPropertiesNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdWriteAccelerationStructuresPropertiesNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u32, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCompileDeferredNV(a0: *mut c_void, a1: u64, a2: u32) -> i32 {
    let addr = match VK_CACHE[502].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(502, 2, "vkCompileDeferredNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCompileDeferredNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetMemoryHostPointerPropertiesEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[503].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(503, 2, "vkGetMemoryHostPointerPropertiesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetMemoryHostPointerPropertiesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdWriteBufferMarkerAMD(a0: *mut c_void, a1: u32, a2: u64, a3: u64, a4: u32) {
    let addr = match VK_CACHE[504].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(504, 2, "vkCmdWriteBufferMarkerAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdWriteBufferMarkerAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdWriteBufferMarker2AMD(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u32) {
    let addr = match VK_CACHE[505].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(505, 2, "vkCmdWriteBufferMarker2AMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdWriteBufferMarker2AMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceCalibrateableTimeDomainsEXT(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[506].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(506, 1, "vkGetPhysicalDeviceCalibrateableTimeDomainsEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceCalibrateableTimeDomainsEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetCalibratedTimestampsEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *mut c_void, a4: *mut c_void) -> i32 {
    let addr = match VK_CACHE[507].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(507, 2, "vkGetCalibratedTimestampsEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetCalibratedTimestampsEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawMeshTasksNV(a0: *mut c_void, a1: u32, a2: u32) {
    let addr = match VK_CACHE[508].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(508, 2, "vkCmdDrawMeshTasksNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawMeshTasksNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawMeshTasksIndirectNV(a0: *mut c_void, a1: u64, a2: u64, a3: u32, a4: u32) {
    let addr = match VK_CACHE[509].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(509, 2, "vkCmdDrawMeshTasksIndirectNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawMeshTasksIndirectNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawMeshTasksIndirectCountNV(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u64, a5: u32, a6: u32) {
    let addr = match VK_CACHE[510].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(510, 2, "vkCmdDrawMeshTasksIndirectCountNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawMeshTasksIndirectCountNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetExclusiveScissorEnableNV(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[511].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(511, 2, "vkCmdSetExclusiveScissorEnableNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetExclusiveScissorEnableNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetExclusiveScissorNV(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[512].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(512, 2, "vkCmdSetExclusiveScissorNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetExclusiveScissorNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetCheckpointNV(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[513].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(513, 2, "vkCmdSetCheckpointNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetCheckpointNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetQueueCheckpointDataNV(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[514].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(514, 2, "vkGetQueueCheckpointDataNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetQueueCheckpointDataNV`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetQueueCheckpointData2NV(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[515].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(515, 2, "vkGetQueueCheckpointData2NV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetQueueCheckpointData2NV`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetSwapchainPresentTimingQueueSizeEXT(a0: *mut c_void, a1: u64, a2: u32) -> i32 {
    let addr = match VK_CACHE[516].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(516, 2, "vkSetSwapchainPresentTimingQueueSizeEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetSwapchainPresentTimingQueueSizeEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetSwapchainTimingPropertiesEXT(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[517].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(517, 2, "vkGetSwapchainTimingPropertiesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetSwapchainTimingPropertiesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetSwapchainTimeDomainPropertiesEXT(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[518].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(518, 2, "vkGetSwapchainTimeDomainPropertiesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetSwapchainTimeDomainPropertiesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPastPresentationTimingEXT(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[519].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(519, 2, "vkGetPastPresentationTimingEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPastPresentationTimingEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkInitializePerformanceApiINTEL(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[520].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(520, 2, "vkInitializePerformanceApiINTEL"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkInitializePerformanceApiINTEL`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkUninitializePerformanceApiINTEL(a0: *mut c_void) {
    let addr = match VK_CACHE[521].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(521, 2, "vkUninitializePerformanceApiINTEL"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkUninitializePerformanceApiINTEL`.
    let func: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetPerformanceMarkerINTEL(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[522].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(522, 2, "vkCmdSetPerformanceMarkerINTEL"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetPerformanceMarkerINTEL`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetPerformanceStreamMarkerINTEL(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[523].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(523, 2, "vkCmdSetPerformanceStreamMarkerINTEL"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetPerformanceStreamMarkerINTEL`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetPerformanceOverrideINTEL(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[524].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(524, 2, "vkCmdSetPerformanceOverrideINTEL"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetPerformanceOverrideINTEL`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkAcquirePerformanceConfigurationINTEL(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[525].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(525, 2, "vkAcquirePerformanceConfigurationINTEL"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkAcquirePerformanceConfigurationINTEL`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkReleasePerformanceConfigurationINTEL(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[526].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(526, 2, "vkReleasePerformanceConfigurationINTEL"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkReleasePerformanceConfigurationINTEL`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkQueueSetPerformanceConfigurationINTEL(a0: *mut c_void, a1: u64) -> i32 {
    let addr = match VK_CACHE[527].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(527, 2, "vkQueueSetPerformanceConfigurationINTEL"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkQueueSetPerformanceConfigurationINTEL`.
    let func: unsafe extern "C" fn(*mut c_void, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPerformanceParameterINTEL(a0: *mut c_void, a1: u32, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[528].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(528, 2, "vkGetPerformanceParameterINTEL"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPerformanceParameterINTEL`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetLocalDimmingAMD(a0: *mut c_void, a1: u64, a2: u32) {
    let addr = match VK_CACHE[529].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(529, 2, "vkSetLocalDimmingAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetLocalDimmingAMD`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetBufferDeviceAddressEXT(a0: *mut c_void, a1: *const c_void) -> u64 {
    let addr = match VK_CACHE[530].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(530, 2, "vkGetBufferDeviceAddressEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetBufferDeviceAddressEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceToolPropertiesEXT(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[531].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(531, 1, "vkGetPhysicalDeviceToolPropertiesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceToolPropertiesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceCooperativeMatrixPropertiesNV(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[532].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(532, 1, "vkGetPhysicalDeviceCooperativeMatrixPropertiesNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceCooperativeMatrixPropertiesNV`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceSupportedFramebufferMixedSamplesCombinationsNV(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[533].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(533, 1, "vkGetPhysicalDeviceSupportedFramebufferMixedSamplesCombinationsNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceSupportedFramebufferMixedSamplesCombinationsNV`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateHeadlessSurfaceEXT(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[534].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(534, 1, "vkCreateHeadlessSurfaceEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateHeadlessSurfaceEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetLineStippleEXT(a0: *mut c_void, a1: u32, a2: u16) {
    let addr = match VK_CACHE[535].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(535, 2, "vkCmdSetLineStippleEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetLineStippleEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u16) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkResetQueryPoolEXT(a0: *mut c_void, a1: u64, a2: u32, a3: u32) {
    let addr = match VK_CACHE[536].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(536, 2, "vkResetQueryPoolEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkResetQueryPoolEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetCullModeEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[537].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(537, 2, "vkCmdSetCullModeEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetCullModeEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetFrontFaceEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[538].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(538, 2, "vkCmdSetFrontFaceEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetFrontFaceEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetPrimitiveTopologyEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[539].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(539, 2, "vkCmdSetPrimitiveTopologyEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetPrimitiveTopologyEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetViewportWithCountEXT(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[540].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(540, 2, "vkCmdSetViewportWithCountEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetViewportWithCountEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetScissorWithCountEXT(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[541].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(541, 2, "vkCmdSetScissorWithCountEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetScissorWithCountEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindVertexBuffers2EXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void, a4: *const c_void, a5: *const c_void, a6: *const c_void) {
    let addr = match VK_CACHE[542].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(542, 2, "vkCmdBindVertexBuffers2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindVertexBuffers2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void, *const c_void, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthTestEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[543].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(543, 2, "vkCmdSetDepthTestEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthTestEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthWriteEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[544].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(544, 2, "vkCmdSetDepthWriteEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthWriteEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthCompareOpEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[545].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(545, 2, "vkCmdSetDepthCompareOpEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthCompareOpEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthBoundsTestEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[546].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(546, 2, "vkCmdSetDepthBoundsTestEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthBoundsTestEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetStencilTestEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[547].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(547, 2, "vkCmdSetStencilTestEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetStencilTestEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetStencilOpEXT(a0: *mut c_void, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32) {
    let addr = match VK_CACHE[548].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(548, 2, "vkCmdSetStencilOpEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetStencilOpEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCopyMemoryToImageEXT(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[549].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(549, 2, "vkCopyMemoryToImageEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCopyMemoryToImageEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCopyImageToMemoryEXT(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[550].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(550, 2, "vkCopyImageToMemoryEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCopyImageToMemoryEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCopyImageToImageEXT(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[551].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(551, 2, "vkCopyImageToImageEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCopyImageToImageEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkTransitionImageLayoutEXT(a0: *mut c_void, a1: u32, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[552].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(552, 2, "vkTransitionImageLayoutEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkTransitionImageLayoutEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageSubresourceLayout2EXT(a0: *mut c_void, a1: u64, a2: *const c_void, a3: *mut c_void) {
    let addr = match VK_CACHE[553].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(553, 2, "vkGetImageSubresourceLayout2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageSubresourceLayout2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkReleaseSwapchainImagesEXT(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[554].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(554, 2, "vkReleaseSwapchainImagesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkReleaseSwapchainImagesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetGeneratedCommandsMemoryRequirementsNV(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[555].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(555, 2, "vkGetGeneratedCommandsMemoryRequirementsNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetGeneratedCommandsMemoryRequirementsNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPreprocessGeneratedCommandsNV(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[556].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(556, 2, "vkCmdPreprocessGeneratedCommandsNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPreprocessGeneratedCommandsNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdExecuteGeneratedCommandsNV(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[557].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(557, 2, "vkCmdExecuteGeneratedCommandsNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdExecuteGeneratedCommandsNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindPipelineShaderGroupNV(a0: *mut c_void, a1: u32, a2: u64, a3: u32) {
    let addr = match VK_CACHE[558].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(558, 2, "vkCmdBindPipelineShaderGroupNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindPipelineShaderGroupNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateIndirectCommandsLayoutNV(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[559].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(559, 2, "vkCreateIndirectCommandsLayoutNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateIndirectCommandsLayoutNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyIndirectCommandsLayoutNV(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[560].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(560, 2, "vkDestroyIndirectCommandsLayoutNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyIndirectCommandsLayoutNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthBias2EXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[561].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(561, 2, "vkCmdSetDepthBias2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthBias2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDeviceMemoryReportCallbackEXT(a0: *const c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[562].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(562, 0, "vkDeviceMemoryReportCallbackEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDeviceMemoryReportCallbackEXT`.
    let func: unsafe extern "C" fn(*const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkAcquireDrmDisplayEXT(a0: *mut c_void, a1: i32, a2: u64) -> i32 {
    let addr = match VK_CACHE[563].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(563, 1, "vkAcquireDrmDisplayEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkAcquireDrmDisplayEXT`.
    let func: unsafe extern "C" fn(*mut c_void, i32, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDrmDisplayEXT(a0: *mut c_void, a1: i32, a2: u32, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[564].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(564, 1, "vkGetDrmDisplayEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDrmDisplayEXT`.
    let func: unsafe extern "C" fn(*mut c_void, i32, u32, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreatePrivateDataSlotEXT(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[565].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(565, 2, "vkCreatePrivateDataSlotEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreatePrivateDataSlotEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyPrivateDataSlotEXT(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[566].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(566, 2, "vkDestroyPrivateDataSlotEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyPrivateDataSlotEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetPrivateDataEXT(a0: *mut c_void, a1: u32, a2: u64, a3: u64, a4: u64) -> i32 {
    let addr = match VK_CACHE[567].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(567, 2, "vkSetPrivateDataEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetPrivateDataEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, u64, u64) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPrivateDataEXT(a0: *mut c_void, a1: u32, a2: u64, a3: u64, a4: *mut c_void) {
    let addr = match VK_CACHE[568].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(568, 2, "vkGetPrivateDataEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPrivateDataEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, u64, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkQueueSetPerfHintQCOM(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[569].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(569, 2, "vkQueueSetPerfHintQCOM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkQueueSetPerfHintQCOM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDispatchTileQCOM(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[570].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(570, 2, "vkCmdDispatchTileQCOM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDispatchTileQCOM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginPerTileExecutionQCOM(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[571].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(571, 2, "vkCmdBeginPerTileExecutionQCOM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginPerTileExecutionQCOM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndPerTileExecutionQCOM(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[572].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(572, 2, "vkCmdEndPerTileExecutionQCOM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndPerTileExecutionQCOM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetLatencySleepModeLegacyNV(a0: *mut c_void, a1: u32, a2: u32, a3: u32) {
    let addr = match VK_CACHE[573].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(573, 2, "vkSetLatencySleepModeLegacyNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetLatencySleepModeLegacyNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkLatencySleepLegacyNV(a0: *mut c_void, a1: u64, a2: u64) {
    let addr = match VK_CACHE[574].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(574, 2, "vkLatencySleepLegacyNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkLatencySleepLegacyNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetLatencyMarkerLegacyNV(a0: *mut c_void, a1: u64, a2: u32) {
    let addr = match VK_CACHE[575].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(575, 2, "vkSetLatencyMarkerLegacyNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetLatencyMarkerLegacyNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetLatencyTimingsLegacyNV(a0: *mut c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[576].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(576, 2, "vkGetLatencyTimingsLegacyNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetLatencyTimingsLegacyNV`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkQueueNotifyOutOfBandLegacyNV(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[577].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(577, 2, "vkQueueNotifyOutOfBandLegacyNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkQueueNotifyOutOfBandLegacyNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetSleepStatusLegacyNV(a0: *mut c_void, a1: *mut c_void) {
    let addr = match VK_CACHE[578].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(578, 2, "vkGetSleepStatusLegacyNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetSleepStatusLegacyNV`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkShutdownLatencyDeviceLegacyNV(a0: *mut c_void) {
    let addr = match VK_CACHE[579].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(579, 2, "vkShutdownLatencyDeviceLegacyNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkShutdownLatencyDeviceLegacyNV`.
    let func: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDescriptorSetLayoutSizeEXT(a0: *mut c_void, a1: u64, a2: *mut c_void) {
    let addr = match VK_CACHE[580].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(580, 2, "vkGetDescriptorSetLayoutSizeEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDescriptorSetLayoutSizeEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDescriptorSetLayoutBindingOffsetEXT(a0: *mut c_void, a1: u64, a2: u32, a3: *mut c_void) {
    let addr = match VK_CACHE[581].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(581, 2, "vkGetDescriptorSetLayoutBindingOffsetEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDescriptorSetLayoutBindingOffsetEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDescriptorEXT(a0: *mut c_void, a1: *const c_void, a2: usize, a3: *mut c_void) {
    let addr = match VK_CACHE[582].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(582, 2, "vkGetDescriptorEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDescriptorEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindDescriptorBuffersEXT(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[583].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(583, 2, "vkCmdBindDescriptorBuffersEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindDescriptorBuffersEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDescriptorBufferOffsetsEXT(a0: *mut c_void, a1: u32, a2: u64, a3: u32, a4: u32, a5: *const c_void, a6: *const c_void) {
    let addr = match VK_CACHE[584].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(584, 2, "vkCmdSetDescriptorBufferOffsetsEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDescriptorBufferOffsetsEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, u32, u32, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindDescriptorBufferEmbeddedSamplersEXT(a0: *mut c_void, a1: u32, a2: u64, a3: u32) {
    let addr = match VK_CACHE[585].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(585, 2, "vkCmdBindDescriptorBufferEmbeddedSamplersEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindDescriptorBufferEmbeddedSamplersEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetBufferOpaqueCaptureDescriptorDataEXT(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[586].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(586, 2, "vkGetBufferOpaqueCaptureDescriptorDataEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetBufferOpaqueCaptureDescriptorDataEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageOpaqueCaptureDescriptorDataEXT(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[587].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(587, 2, "vkGetImageOpaqueCaptureDescriptorDataEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageOpaqueCaptureDescriptorDataEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetImageViewOpaqueCaptureDescriptorDataEXT(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[588].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(588, 2, "vkGetImageViewOpaqueCaptureDescriptorDataEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetImageViewOpaqueCaptureDescriptorDataEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetSamplerOpaqueCaptureDescriptorDataEXT(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[589].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(589, 2, "vkGetSamplerOpaqueCaptureDescriptorDataEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetSamplerOpaqueCaptureDescriptorDataEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetAccelerationStructureOpaqueCaptureDescriptorDataEXT(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[590].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(590, 2, "vkGetAccelerationStructureOpaqueCaptureDescriptorDataEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetAccelerationStructureOpaqueCaptureDescriptorDataEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetFragmentShadingRateEnumNV(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[591].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(591, 2, "vkCmdSetFragmentShadingRateEnumNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetFragmentShadingRateEnumNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceFaultInfoEXT(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[592].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(592, 2, "vkGetDeviceFaultInfoEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceFaultInfoEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetVertexInputEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u32, a4: *const c_void) {
    let addr = match VK_CACHE[593].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(593, 2, "vkCmdSetVertexInputEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetVertexInputEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceSubpassShadingMaxWorkgroupSizeHUAWEI(a0: *mut c_void, a1: u64, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[594].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(594, 2, "vkGetDeviceSubpassShadingMaxWorkgroupSizeHUAWEI"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceSubpassShadingMaxWorkgroupSizeHUAWEI`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSubpassShadingHUAWEI(a0: *mut c_void) {
    let addr = match VK_CACHE[595].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(595, 2, "vkCmdSubpassShadingHUAWEI"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSubpassShadingHUAWEI`.
    let func: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindInvocationMaskHUAWEI(a0: *mut c_void, a1: u64, a2: u32) {
    let addr = match VK_CACHE[596].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(596, 2, "vkCmdBindInvocationMaskHUAWEI"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindInvocationMaskHUAWEI`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetMemoryRemoteAddressNV(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[597].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(597, 2, "vkGetMemoryRemoteAddressNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetMemoryRemoteAddressNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPipelinePropertiesEXT(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[598].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(598, 2, "vkGetPipelinePropertiesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPipelinePropertiesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetPatchControlPointsEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[599].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(599, 2, "vkCmdSetPatchControlPointsEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetPatchControlPointsEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetRasterizerDiscardEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[600].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(600, 2, "vkCmdSetRasterizerDiscardEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetRasterizerDiscardEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthBiasEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[601].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(601, 2, "vkCmdSetDepthBiasEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthBiasEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetLogicOpEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[602].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(602, 2, "vkCmdSetLogicOpEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetLogicOpEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetPrimitiveRestartEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[603].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(603, 2, "vkCmdSetPrimitiveRestartEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetPrimitiveRestartEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetColorWriteEnableEXT(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[604].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(604, 2, "vkCmdSetColorWriteEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetColorWriteEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawMultiEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u32, a4: u32, a5: u32) {
    let addr = match VK_CACHE[605].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(605, 2, "vkCmdDrawMultiEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawMultiEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawMultiIndexedEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u32, a4: u32, a5: u32, a6: *const c_void) {
    let addr = match VK_CACHE[606].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(606, 2, "vkCmdDrawMultiIndexedEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawMultiIndexedEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u32, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateMicromapEXT(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[607].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(607, 2, "vkCreateMicromapEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateMicromapEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyMicromapEXT(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[608].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(608, 2, "vkDestroyMicromapEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyMicromapEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBuildMicromapsEXT(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[609].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(609, 2, "vkCmdBuildMicromapsEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBuildMicromapsEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBuildMicromapsEXT(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void) -> i32 {
    let addr = match VK_CACHE[610].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(610, 2, "vkBuildMicromapsEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBuildMicromapsEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCopyMicromapEXT(a0: *mut c_void, a1: u64, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[611].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(611, 2, "vkCopyMicromapEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCopyMicromapEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCopyMicromapToMemoryEXT(a0: *mut c_void, a1: u64, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[612].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(612, 2, "vkCopyMicromapToMemoryEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCopyMicromapToMemoryEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCopyMemoryToMicromapEXT(a0: *mut c_void, a1: u64, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[613].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(613, 2, "vkCopyMemoryToMicromapEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCopyMemoryToMicromapEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkWriteMicromapsPropertiesEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u32, a4: usize, a5: *mut c_void, a6: usize) -> i32 {
    let addr = match VK_CACHE[614].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(614, 2, "vkWriteMicromapsPropertiesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkWriteMicromapsPropertiesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u32, usize, *mut c_void, usize) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyMicromapEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[615].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(615, 2, "vkCmdCopyMicromapEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyMicromapEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyMicromapToMemoryEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[616].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(616, 2, "vkCmdCopyMicromapToMemoryEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyMicromapToMemoryEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyMemoryToMicromapEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[617].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(617, 2, "vkCmdCopyMemoryToMicromapEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyMemoryToMicromapEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdWriteMicromapsPropertiesEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u32, a4: u64, a5: u32) {
    let addr = match VK_CACHE[618].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(618, 2, "vkCmdWriteMicromapsPropertiesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdWriteMicromapsPropertiesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u32, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceMicromapCompatibilityEXT(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[619].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(619, 2, "vkGetDeviceMicromapCompatibilityEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceMicromapCompatibilityEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetMicromapBuildSizesEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *mut c_void) {
    let addr = match VK_CACHE[620].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(620, 2, "vkGetMicromapBuildSizesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetMicromapBuildSizesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawClusterHUAWEI(a0: *mut c_void, a1: u32, a2: u32, a3: u32) {
    let addr = match VK_CACHE[621].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(621, 2, "vkCmdDrawClusterHUAWEI"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawClusterHUAWEI`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawClusterIndirectHUAWEI(a0: *mut c_void, a1: u64, a2: u64) {
    let addr = match VK_CACHE[622].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(622, 2, "vkCmdDrawClusterIndirectHUAWEI"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawClusterIndirectHUAWEI`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetDeviceMemoryPriorityEXT(a0: *mut c_void, a1: u64, a2: f32) {
    let addr = match VK_CACHE[623].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(623, 2, "vkSetDeviceMemoryPriorityEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetDeviceMemoryPriorityEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, f32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDispatchParametersARM(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[624].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(624, 2, "vkCmdSetDispatchParametersARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDispatchParametersARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDescriptorSetLayoutHostMappingInfoVALVE(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[625].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(625, 2, "vkGetDescriptorSetLayoutHostMappingInfoVALVE"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDescriptorSetLayoutHostMappingInfoVALVE`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDescriptorSetHostMappingVALVE(a0: *mut c_void, a1: u64, a2: *mut c_void) {
    let addr = match VK_CACHE[626].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(626, 2, "vkGetDescriptorSetHostMappingVALVE"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDescriptorSetHostMappingVALVE`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyMemoryIndirectNV(a0: *mut c_void, a1: u64, a2: u32, a3: u32) {
    let addr = match VK_CACHE[627].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(627, 2, "vkCmdCopyMemoryIndirectNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyMemoryIndirectNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyMemoryToImageIndirectNV(a0: *mut c_void, a1: u64, a2: u32, a3: u32, a4: u64, a5: u32, a6: *const c_void) {
    let addr = match VK_CACHE[628].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(628, 2, "vkCmdCopyMemoryToImageIndirectNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyMemoryToImageIndirectNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32, u64, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDecompressMemoryNV(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[629].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(629, 2, "vkCmdDecompressMemoryNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDecompressMemoryNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDecompressMemoryIndirectCountNV(a0: *mut c_void, a1: u64, a2: u64, a3: u32) {
    let addr = match VK_CACHE[630].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(630, 2, "vkCmdDecompressMemoryIndirectCountNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDecompressMemoryIndirectCountNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPipelineIndirectMemoryRequirementsNV(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[631].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(631, 2, "vkGetPipelineIndirectMemoryRequirementsNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPipelineIndirectMemoryRequirementsNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdUpdatePipelineIndirectBufferNV(a0: *mut c_void, a1: u32, a2: u64) {
    let addr = match VK_CACHE[632].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(632, 2, "vkCmdUpdatePipelineIndirectBufferNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdUpdatePipelineIndirectBufferNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPipelineIndirectDeviceAddressNV(a0: *mut c_void, a1: *const c_void) -> u64 {
    let addr = match VK_CACHE[633].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(633, 2, "vkGetPipelineIndirectDeviceAddressNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPipelineIndirectDeviceAddressNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthClampEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[634].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(634, 2, "vkCmdSetDepthClampEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthClampEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetPolygonModeEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[635].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(635, 2, "vkCmdSetPolygonModeEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetPolygonModeEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetRasterizationSamplesEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[636].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(636, 2, "vkCmdSetRasterizationSamplesEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetRasterizationSamplesEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetSampleMaskEXT(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[637].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(637, 2, "vkCmdSetSampleMaskEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetSampleMaskEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetAlphaToCoverageEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[638].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(638, 2, "vkCmdSetAlphaToCoverageEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetAlphaToCoverageEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetAlphaToOneEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[639].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(639, 2, "vkCmdSetAlphaToOneEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetAlphaToOneEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetLogicOpEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[640].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(640, 2, "vkCmdSetLogicOpEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetLogicOpEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetColorBlendEnableEXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[641].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(641, 2, "vkCmdSetColorBlendEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetColorBlendEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetColorBlendEquationEXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[642].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(642, 2, "vkCmdSetColorBlendEquationEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetColorBlendEquationEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetColorWriteMaskEXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[643].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(643, 2, "vkCmdSetColorWriteMaskEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetColorWriteMaskEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetTessellationDomainOriginEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[644].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(644, 2, "vkCmdSetTessellationDomainOriginEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetTessellationDomainOriginEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetRasterizationStreamEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[645].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(645, 2, "vkCmdSetRasterizationStreamEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetRasterizationStreamEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetConservativeRasterizationModeEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[646].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(646, 2, "vkCmdSetConservativeRasterizationModeEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetConservativeRasterizationModeEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetExtraPrimitiveOverestimationSizeEXT(a0: *mut c_void, a1: f32) {
    let addr = match VK_CACHE[647].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(647, 2, "vkCmdSetExtraPrimitiveOverestimationSizeEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetExtraPrimitiveOverestimationSizeEXT`.
    let func: unsafe extern "C" fn(*mut c_void, f32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthClipEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[648].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(648, 2, "vkCmdSetDepthClipEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthClipEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetSampleLocationsEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[649].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(649, 2, "vkCmdSetSampleLocationsEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetSampleLocationsEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetColorBlendAdvancedEXT(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[650].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(650, 2, "vkCmdSetColorBlendAdvancedEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetColorBlendAdvancedEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetProvokingVertexModeEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[651].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(651, 2, "vkCmdSetProvokingVertexModeEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetProvokingVertexModeEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetLineRasterizationModeEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[652].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(652, 2, "vkCmdSetLineRasterizationModeEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetLineRasterizationModeEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetLineStippleEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[653].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(653, 2, "vkCmdSetLineStippleEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetLineStippleEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthClipNegativeOneToOneEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[654].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(654, 2, "vkCmdSetDepthClipNegativeOneToOneEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthClipNegativeOneToOneEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetViewportWScalingEnableNV(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[655].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(655, 2, "vkCmdSetViewportWScalingEnableNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetViewportWScalingEnableNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetViewportSwizzleNV(a0: *mut c_void, a1: u32, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[656].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(656, 2, "vkCmdSetViewportSwizzleNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetViewportSwizzleNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetCoverageToColorEnableNV(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[657].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(657, 2, "vkCmdSetCoverageToColorEnableNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetCoverageToColorEnableNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetCoverageToColorLocationNV(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[658].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(658, 2, "vkCmdSetCoverageToColorLocationNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetCoverageToColorLocationNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetCoverageModulationModeNV(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[659].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(659, 2, "vkCmdSetCoverageModulationModeNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetCoverageModulationModeNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetCoverageModulationTableEnableNV(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[660].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(660, 2, "vkCmdSetCoverageModulationTableEnableNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetCoverageModulationTableEnableNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetCoverageModulationTableNV(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[661].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(661, 2, "vkCmdSetCoverageModulationTableNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetCoverageModulationTableNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetShadingRateImageEnableNV(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[662].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(662, 2, "vkCmdSetShadingRateImageEnableNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetShadingRateImageEnableNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetRepresentativeFragmentTestEnableNV(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[663].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(663, 2, "vkCmdSetRepresentativeFragmentTestEnableNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetRepresentativeFragmentTestEnableNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetCoverageReductionModeNV(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[664].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(664, 2, "vkCmdSetCoverageReductionModeNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetCoverageReductionModeNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetInstanceProcAddrLUNARG(a0: *mut c_void, a1: *const c_void) -> *mut c_void {
    let addr = match VK_CACHE[665].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(665, 1, "vkGetInstanceProcAddrLUNARG"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return std::ptr::null_mut();
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetInstanceProcAddrLUNARG`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateTensorARM(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[666].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(666, 2, "vkCreateTensorARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateTensorARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyTensorARM(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[667].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(667, 2, "vkDestroyTensorARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyTensorARM`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateTensorViewARM(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[668].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(668, 2, "vkCreateTensorViewARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateTensorViewARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyTensorViewARM(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[669].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(669, 2, "vkDestroyTensorViewARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyTensorViewARM`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetTensorMemoryRequirementsARM(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[670].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(670, 2, "vkGetTensorMemoryRequirementsARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetTensorMemoryRequirementsARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBindTensorMemoryARM(a0: *mut c_void, a1: u32, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[671].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(671, 2, "vkBindTensorMemoryARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBindTensorMemoryARM`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceTensorMemoryRequirementsARM(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[672].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(672, 2, "vkGetDeviceTensorMemoryRequirementsARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceTensorMemoryRequirementsARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyTensorARM(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[673].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(673, 2, "vkCmdCopyTensorARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyTensorARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceExternalTensorPropertiesARM(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[674].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(674, 1, "vkGetPhysicalDeviceExternalTensorPropertiesARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceExternalTensorPropertiesARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetTensorOpaqueCaptureDescriptorDataARM(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[675].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(675, 2, "vkGetTensorOpaqueCaptureDescriptorDataARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetTensorOpaqueCaptureDescriptorDataARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetTensorViewOpaqueCaptureDescriptorDataARM(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[676].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(676, 2, "vkGetTensorViewOpaqueCaptureDescriptorDataARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetTensorViewOpaqueCaptureDescriptorDataARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetShaderModuleIdentifierEXT(a0: *mut c_void, a1: u64, a2: *mut c_void) {
    let addr = match VK_CACHE[677].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(677, 2, "vkGetShaderModuleIdentifierEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetShaderModuleIdentifierEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetShaderModuleCreateInfoIdentifierEXT(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[678].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(678, 2, "vkGetShaderModuleCreateInfoIdentifierEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetShaderModuleCreateInfoIdentifierEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceOpticalFlowImageFormatsNV(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[679].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(679, 1, "vkGetPhysicalDeviceOpticalFlowImageFormatsNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceOpticalFlowImageFormatsNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateOpticalFlowSessionNV(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[680].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(680, 2, "vkCreateOpticalFlowSessionNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateOpticalFlowSessionNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyOpticalFlowSessionNV(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[681].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(681, 2, "vkDestroyOpticalFlowSessionNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyOpticalFlowSessionNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBindOpticalFlowSessionImageNV(a0: *mut c_void, a1: u64, a2: u32, a3: u64, a4: u32) -> i32 {
    let addr = match VK_CACHE[682].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(682, 2, "vkBindOpticalFlowSessionImageNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBindOpticalFlowSessionImageNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u64, u32) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdOpticalFlowExecuteNV(a0: *mut c_void, a1: u64, a2: *const c_void) {
    let addr = match VK_CACHE[683].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(683, 2, "vkCmdOpticalFlowExecuteNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdOpticalFlowExecuteNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkAntiLagUpdateAMD(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[684].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(684, 2, "vkAntiLagUpdateAMD"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkAntiLagUpdateAMD`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateShadersEXT(a0: *mut c_void, a1: u32, a2: *const c_void, _a3: *const c_void, a4: *mut c_void) -> i32 {
    let addr = match VK_CACHE[685].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(685, 2, "vkCreateShadersEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateShadersEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, std::ptr::null(), a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyShaderEXT(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[686].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(686, 2, "vkDestroyShaderEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyShaderEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetShaderBinaryDataEXT(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[687].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(687, 2, "vkGetShaderBinaryDataEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetShaderBinaryDataEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindShadersEXT(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *const c_void) {
    let addr = match VK_CACHE[688].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(688, 2, "vkCmdBindShadersEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindShadersEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetDepthClampRangeEXT(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[689].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(689, 2, "vkCmdSetDepthClampRangeEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetDepthClampRangeEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetFramebufferTilePropertiesQCOM(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[690].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(690, 2, "vkGetFramebufferTilePropertiesQCOM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetFramebufferTilePropertiesQCOM`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDynamicRenderingTilePropertiesQCOM(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[691].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(691, 2, "vkGetDynamicRenderingTilePropertiesQCOM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDynamicRenderingTilePropertiesQCOM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceCooperativeVectorPropertiesNV(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[692].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(692, 1, "vkGetPhysicalDeviceCooperativeVectorPropertiesNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceCooperativeVectorPropertiesNV`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkConvertCooperativeVectorMatrixNV(a0: *mut c_void, a1: *const c_void) -> i32 {
    let addr = match VK_CACHE[693].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(693, 2, "vkConvertCooperativeVectorMatrixNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkConvertCooperativeVectorMatrixNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdConvertCooperativeVectorMatrixNV(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[694].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(694, 2, "vkCmdConvertCooperativeVectorMatrixNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdConvertCooperativeVectorMatrixNV`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetLatencySleepModeNV(a0: *mut c_void, a1: u64, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[695].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(695, 2, "vkSetLatencySleepModeNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetLatencySleepModeNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkLatencySleepNV(a0: *mut c_void, a1: u64, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[696].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(696, 2, "vkLatencySleepNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkLatencySleepNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkSetLatencyMarkerNV(a0: *mut c_void, a1: u64, a2: *const c_void) {
    let addr = match VK_CACHE[697].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(697, 2, "vkSetLatencyMarkerNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkSetLatencyMarkerNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetLatencyTimingsNV(a0: *mut c_void, a1: u64, a2: *mut c_void) {
    let addr = match VK_CACHE[698].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(698, 2, "vkGetLatencyTimingsNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetLatencyTimingsNV`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkQueueNotifyOutOfBandNV(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[699].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(699, 2, "vkQueueNotifyOutOfBandNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkQueueNotifyOutOfBandNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateDataGraphPipelinesARM(a0: *mut c_void, a1: u64, a2: u64, a3: u32, a4: *const c_void, _a5: *const c_void, a6: *mut c_void) -> i32 {
    let addr = match VK_CACHE[700].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(700, 2, "vkCreateDataGraphPipelinesARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateDataGraphPipelinesARM`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, std::ptr::null(), a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateDataGraphPipelineSessionARM(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[701].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(701, 2, "vkCreateDataGraphPipelineSessionARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateDataGraphPipelineSessionARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDataGraphPipelineSessionBindPointRequirementsARM(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[702].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(702, 2, "vkGetDataGraphPipelineSessionBindPointRequirementsARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDataGraphPipelineSessionBindPointRequirementsARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDataGraphPipelineSessionMemoryRequirementsARM(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[703].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(703, 2, "vkGetDataGraphPipelineSessionMemoryRequirementsARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDataGraphPipelineSessionMemoryRequirementsARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBindDataGraphPipelineSessionMemoryARM(a0: *mut c_void, a1: u32, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[704].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(704, 2, "vkBindDataGraphPipelineSessionMemoryARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBindDataGraphPipelineSessionMemoryARM`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyDataGraphPipelineSessionARM(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[705].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(705, 2, "vkDestroyDataGraphPipelineSessionARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyDataGraphPipelineSessionARM`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDispatchDataGraphARM(a0: *mut c_void, a1: u64, a2: *const c_void) {
    let addr = match VK_CACHE[706].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(706, 2, "vkCmdDispatchDataGraphARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDispatchDataGraphARM`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDataGraphPipelineAvailablePropertiesARM(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[707].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(707, 2, "vkGetDataGraphPipelineAvailablePropertiesARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDataGraphPipelineAvailablePropertiesARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDataGraphPipelinePropertiesARM(a0: *mut c_void, a1: *const c_void, a2: u32, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[708].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(708, 2, "vkGetDataGraphPipelinePropertiesARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDataGraphPipelinePropertiesARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, u32, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceQueueFamilyDataGraphPropertiesARM(a0: *mut c_void, a1: u32, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[709].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(709, 1, "vkGetPhysicalDeviceQueueFamilyDataGraphPropertiesARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceQueueFamilyDataGraphPropertiesARM`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceQueueFamilyDataGraphProcessingEnginePropertiesARM(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[710].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(710, 1, "vkGetPhysicalDeviceQueueFamilyDataGraphProcessingEnginePropertiesARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceQueueFamilyDataGraphProcessingEnginePropertiesARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceQueueFamilyDataGraphEngineOperationPropertiesARM(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[711].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(711, 1, "vkGetPhysicalDeviceQueueFamilyDataGraphEngineOperationPropertiesARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceQueueFamilyDataGraphEngineOperationPropertiesARM`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetAttachmentFeedbackLoopEnableEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[712].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(712, 2, "vkCmdSetAttachmentFeedbackLoopEnableEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetAttachmentFeedbackLoopEnableEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBindTileMemoryQCOM(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[713].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(713, 2, "vkCmdBindTileMemoryQCOM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBindTileMemoryQCOM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDecompressMemoryEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[714].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(714, 2, "vkCmdDecompressMemoryEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDecompressMemoryEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDecompressMemoryIndirectCountEXT(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u32, a5: u32) {
    let addr = match VK_CACHE[715].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(715, 2, "vkCmdDecompressMemoryIndirectCountEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDecompressMemoryIndirectCountEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateExternalComputeQueueNV(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[716].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(716, 2, "vkCreateExternalComputeQueueNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateExternalComputeQueueNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyExternalComputeQueueNV(a0: *mut c_void, a1: *mut c_void, _a2: *const c_void) {
    let addr = match VK_CACHE[717].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(717, 2, "vkDestroyExternalComputeQueueNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyExternalComputeQueueNV`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetExternalComputeQueueDataNV(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[718].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(718, 2, "vkGetExternalComputeQueueDataNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetExternalComputeQueueDataNV`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetClusterAccelerationStructureBuildSizesNV(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[719].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(719, 2, "vkGetClusterAccelerationStructureBuildSizesNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetClusterAccelerationStructureBuildSizesNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBuildClusterAccelerationStructureIndirectNV(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[720].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(720, 2, "vkCmdBuildClusterAccelerationStructureIndirectNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBuildClusterAccelerationStructureIndirectNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPartitionedAccelerationStructuresBuildSizesNV(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[721].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(721, 2, "vkGetPartitionedAccelerationStructuresBuildSizesNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPartitionedAccelerationStructuresBuildSizesNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBuildPartitionedAccelerationStructuresNV(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[722].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(722, 2, "vkCmdBuildPartitionedAccelerationStructuresNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBuildPartitionedAccelerationStructuresNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetGeneratedCommandsMemoryRequirementsEXT(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[723].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(723, 2, "vkGetGeneratedCommandsMemoryRequirementsEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetGeneratedCommandsMemoryRequirementsEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdPreprocessGeneratedCommandsEXT(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[724].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(724, 2, "vkCmdPreprocessGeneratedCommandsEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdPreprocessGeneratedCommandsEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdExecuteGeneratedCommandsEXT(a0: *mut c_void, a1: u32, a2: *const c_void) {
    let addr = match VK_CACHE[725].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(725, 2, "vkCmdExecuteGeneratedCommandsEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdExecuteGeneratedCommandsEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateIndirectCommandsLayoutEXT(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[726].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(726, 2, "vkCreateIndirectCommandsLayoutEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateIndirectCommandsLayoutEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyIndirectCommandsLayoutEXT(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[727].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(727, 2, "vkDestroyIndirectCommandsLayoutEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyIndirectCommandsLayoutEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateIndirectExecutionSetEXT(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[728].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(728, 2, "vkCreateIndirectExecutionSetEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateIndirectExecutionSetEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyIndirectExecutionSetEXT(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[729].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(729, 2, "vkDestroyIndirectExecutionSetEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyIndirectExecutionSetEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkUpdateIndirectExecutionSetPipelineEXT(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[730].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(730, 2, "vkUpdateIndirectExecutionSetPipelineEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkUpdateIndirectExecutionSetPipelineEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkUpdateIndirectExecutionSetShaderEXT(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void) {
    let addr = match VK_CACHE[731].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(731, 2, "vkUpdateIndirectExecutionSetShaderEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkUpdateIndirectExecutionSetShaderEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceCooperativeMatrixFlexibleDimensionsPropertiesNV(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[732].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(732, 1, "vkGetPhysicalDeviceCooperativeMatrixFlexibleDimensionsPropertiesNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceCooperativeMatrixFlexibleDimensionsPropertiesNV`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkEnumeratePhysicalDeviceQueueFamilyPerformanceCountersByRegionARM(a0: *mut c_void, a1: u32, a2: *mut c_void, a3: *mut c_void, a4: *mut c_void) -> i32 {
    let addr = match VK_CACHE[733].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(733, 1, "vkEnumeratePhysicalDeviceQueueFamilyPerformanceCountersByRegionARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkEnumeratePhysicalDeviceQueueFamilyPerformanceCountersByRegionARM`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkEnumeratePhysicalDeviceShaderInstrumentationMetricsARM(a0: *mut c_void, a1: *mut c_void, a2: *mut c_void) -> i32 {
    let addr = match VK_CACHE[734].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(734, 1, "vkEnumeratePhysicalDeviceShaderInstrumentationMetricsARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkEnumeratePhysicalDeviceShaderInstrumentationMetricsARM`.
    let func: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateShaderInstrumentationARM(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[735].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(735, 2, "vkCreateShaderInstrumentationARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateShaderInstrumentationARM`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyShaderInstrumentationARM(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[736].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(736, 2, "vkDestroyShaderInstrumentationARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyShaderInstrumentationARM`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginShaderInstrumentationARM(a0: *mut c_void, a1: u64) {
    let addr = match VK_CACHE[737].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(737, 2, "vkCmdBeginShaderInstrumentationARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginShaderInstrumentationARM`.
    let func: unsafe extern "C" fn(*mut c_void, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndShaderInstrumentationARM(a0: *mut c_void) {
    let addr = match VK_CACHE[738].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(738, 2, "vkCmdEndShaderInstrumentationARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndShaderInstrumentationARM`.
    let func: unsafe extern "C" fn(*mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetShaderInstrumentationValuesARM(a0: *mut c_void, a1: u64, a2: *mut c_void, a3: *mut c_void, a4: u32) -> i32 {
    let addr = match VK_CACHE[739].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(739, 2, "vkGetShaderInstrumentationValuesARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetShaderInstrumentationValuesARM`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *mut c_void, *mut c_void, u32) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkClearShaderInstrumentationMetricsARM(a0: *mut c_void, a1: u64) {
    let addr = match VK_CACHE[740].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(740, 2, "vkClearShaderInstrumentationMetricsARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkClearShaderInstrumentationMetricsARM`.
    let func: unsafe extern "C" fn(*mut c_void, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdEndRendering2EXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[741].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(741, 2, "vkCmdEndRendering2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdEndRendering2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBeginCustomResolveEXT(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[742].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(742, 2, "vkCmdBeginCustomResolveEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBeginCustomResolveEXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceQueueFamilyDataGraphOpticalFlowImageFormatsARM(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *const c_void, a4: *mut c_void, a5: *mut c_void) -> i32 {
    let addr = match VK_CACHE[743].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(743, 1, "vkGetPhysicalDeviceQueueFamilyDataGraphOpticalFlowImageFormatsARM"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceQueueFamilyDataGraphOpticalFlowImageFormatsARM`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetComputeOccupancyPriorityNV(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[744].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(744, 2, "vkCmdSetComputeOccupancyPriorityNV"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetComputeOccupancyPriorityNV`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetPhysicalDeviceCooperativeMatrixProperties2EXT(a0: *mut c_void, a1: *const c_void, a2: *mut c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[745].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(745, 1, "vkGetPhysicalDeviceCooperativeMatrixProperties2EXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetPhysicalDeviceCooperativeMatrixProperties2EXT`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetPrimitiveRestartIndexEXT(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[746].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(746, 2, "vkCmdSetPrimitiveRestartIndexEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetPrimitiveRestartIndexEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateAccelerationStructureKHR(a0: *mut c_void, a1: *const c_void, _a2: *const c_void, a3: *mut c_void) -> i32 {
    let addr = match VK_CACHE[747].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(747, 2, "vkCreateAccelerationStructureKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateAccelerationStructureKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null(), a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkDestroyAccelerationStructureKHR(a0: *mut c_void, a1: u64, _a2: *const c_void) {
    let addr = match VK_CACHE[748].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(748, 2, "vkDestroyAccelerationStructureKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkDestroyAccelerationStructureKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, std::ptr::null()) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBuildAccelerationStructuresKHR(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *const c_void) {
    let addr = match VK_CACHE[749].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(749, 2, "vkCmdBuildAccelerationStructuresKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBuildAccelerationStructuresKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdBuildAccelerationStructuresIndirectKHR(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *const c_void, a4: *const c_void, a5: *const c_void) {
    let addr = match VK_CACHE[750].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(750, 2, "vkCmdBuildAccelerationStructuresIndirectKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdBuildAccelerationStructuresIndirectKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *const c_void, *const c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkBuildAccelerationStructuresKHR(a0: *mut c_void, a1: u64, a2: u32, a3: *const c_void, a4: *const c_void) -> i32 {
    let addr = match VK_CACHE[751].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(751, 2, "vkBuildAccelerationStructuresKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkBuildAccelerationStructuresKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, *const c_void, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCopyAccelerationStructureKHR(a0: *mut c_void, a1: u64, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[752].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(752, 2, "vkCopyAccelerationStructureKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCopyAccelerationStructureKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCopyAccelerationStructureToMemoryKHR(a0: *mut c_void, a1: u64, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[753].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(753, 2, "vkCopyAccelerationStructureToMemoryKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCopyAccelerationStructureToMemoryKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCopyMemoryToAccelerationStructureKHR(a0: *mut c_void, a1: u64, a2: *const c_void) -> i32 {
    let addr = match VK_CACHE[754].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(754, 2, "vkCopyMemoryToAccelerationStructureKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCopyMemoryToAccelerationStructureKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, *const c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkWriteAccelerationStructuresPropertiesKHR(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u32, a4: usize, a5: *mut c_void, a6: usize) -> i32 {
    let addr = match VK_CACHE[755].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(755, 2, "vkWriteAccelerationStructuresPropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkWriteAccelerationStructuresPropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u32, usize, *mut c_void, usize) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyAccelerationStructureKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[756].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(756, 2, "vkCmdCopyAccelerationStructureKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyAccelerationStructureKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyAccelerationStructureToMemoryKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[757].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(757, 2, "vkCmdCopyAccelerationStructureToMemoryKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyAccelerationStructureToMemoryKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdCopyMemoryToAccelerationStructureKHR(a0: *mut c_void, a1: *const c_void) {
    let addr = match VK_CACHE[758].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(758, 2, "vkCmdCopyMemoryToAccelerationStructureKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdCopyMemoryToAccelerationStructureKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetAccelerationStructureDeviceAddressKHR(a0: *mut c_void, a1: *const c_void) -> u64 {
    let addr = match VK_CACHE[759].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(759, 2, "vkGetAccelerationStructureDeviceAddressKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetAccelerationStructureDeviceAddressKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdWriteAccelerationStructuresPropertiesKHR(a0: *mut c_void, a1: u32, a2: *const c_void, a3: u32, a4: u64, a5: u32) {
    let addr = match VK_CACHE[760].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(760, 2, "vkCmdWriteAccelerationStructuresPropertiesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdWriteAccelerationStructuresPropertiesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, u32, u64, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetDeviceAccelerationStructureCompatibilityKHR(a0: *mut c_void, a1: *const c_void, a2: *mut c_void) {
    let addr = match VK_CACHE[761].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(761, 2, "vkGetDeviceAccelerationStructureCompatibilityKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetDeviceAccelerationStructureCompatibilityKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetAccelerationStructureBuildSizesKHR(a0: *mut c_void, a1: u32, a2: *const c_void, a3: *const c_void, a4: *mut c_void) {
    let addr = match VK_CACHE[762].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(762, 2, "vkGetAccelerationStructureBuildSizesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetAccelerationStructureBuildSizesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32, *const c_void, *const c_void, *mut c_void) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdTraceRaysKHR(a0: *mut c_void, a1: *const c_void, a2: *const c_void, a3: *const c_void, a4: *const c_void, a5: u32, a6: u32, a7: u32) {
    let addr = match VK_CACHE[763].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(763, 2, "vkCmdTraceRaysKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdTraceRaysKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *const c_void, *const c_void, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6, a7) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCreateRayTracingPipelinesKHR(a0: *mut c_void, a1: u64, a2: u64, a3: u32, a4: *const c_void, _a5: *const c_void, a6: *mut c_void) -> i32 {
    let addr = match VK_CACHE[764].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(764, 2, "vkCreateRayTracingPipelinesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCreateRayTracingPipelinesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32, *const c_void, *const c_void, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, std::ptr::null(), a6) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetRayTracingCaptureReplayShaderGroupHandlesKHR(a0: *mut c_void, a1: u64, a2: u32, a3: u32, a4: usize, a5: *mut c_void) -> i32 {
    let addr = match VK_CACHE[765].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(765, 2, "vkGetRayTracingCaptureReplayShaderGroupHandlesKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return -7;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetRayTracingCaptureReplayShaderGroupHandlesKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32, usize, *mut c_void) -> i32 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdTraceRaysIndirectKHR(a0: *mut c_void, a1: *const c_void, a2: *const c_void, a3: *const c_void, a4: *const c_void, a5: u64) {
    let addr = match VK_CACHE[766].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(766, 2, "vkCmdTraceRaysIndirectKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdTraceRaysIndirectKHR`.
    let func: unsafe extern "C" fn(*mut c_void, *const c_void, *const c_void, *const c_void, *const c_void, u64) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkGetRayTracingShaderGroupStackSizeKHR(a0: *mut c_void, a1: u64, a2: u32, a3: u32) -> u64 {
    let addr = match VK_CACHE[767].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(767, 2, "vkGetRayTracingShaderGroupStackSizeKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return 0;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkGetRayTracingShaderGroupStackSizeKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u32, u32) -> u64 = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdSetRayTracingPipelineStackSizeKHR(a0: *mut c_void, a1: u32) {
    let addr = match VK_CACHE[768].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(768, 2, "vkCmdSetRayTracingPipelineStackSizeKHR"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdSetRayTracingPipelineStackSizeKHR`.
    let func: unsafe extern "C" fn(*mut c_void, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawMeshTasksEXT(a0: *mut c_void, a1: u32, a2: u32, a3: u32) {
    let addr = match VK_CACHE[769].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(769, 2, "vkCmdDrawMeshTasksEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawMeshTasksEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u32, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawMeshTasksIndirectEXT(a0: *mut c_void, a1: u64, a2: u64, a3: u32, a4: u32) {
    let addr = match VK_CACHE[770].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(770, 2, "vkCmdDrawMeshTasksIndirectEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawMeshTasksIndirectEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4) }
}

#[allow(non_snake_case, clippy::too_many_arguments, clippy::missing_safety_doc)]
pub unsafe extern "win64" fn w_vkCmdDrawMeshTasksIndirectCountEXT(a0: *mut c_void, a1: u64, a2: u64, a3: u64, a4: u64, a5: u32, a6: u32) {
    let addr = match VK_CACHE[771].load(Ordering::Relaxed) {
        0 => crate::gfx::vulkan::resolve_vk_cached(771, 2, "vkCmdDrawMeshTasksIndirectCountEXT"),
        1 => 0,
        p => p,
    };
    if addr == 0 {
        return;
    }
    // SAFETY: signature matches Vulkan 1.4 C ABI declaration for `vkCmdDrawMeshTasksIndirectCountEXT`.
    let func: unsafe extern "C" fn(*mut c_void, u64, u64, u64, u64, u32, u32) = unsafe { std::mem::transmute(addr) };
    unsafe { func(a0, a1, a2, a3, a4, a5, a6) }
}

pub(crate) fn generated_entries() -> Vec<(&'static str, usize)> {
    vec![
        ("vkAllocationFunction", w_vkAllocationFunction as *const () as usize),
        ("vkFreeFunction", w_vkFreeFunction as *const () as usize),
        ("vkInternalAllocationNotification", w_vkInternalAllocationNotification as *const () as usize),
        ("vkInternalFreeNotification", w_vkInternalFreeNotification as *const () as usize),
        ("vkReallocationFunction", w_vkReallocationFunction as *const () as usize),
        ("vkVoidFunction", w_vkVoidFunction as *const () as usize),
        ("vkGetPhysicalDeviceFeatures", w_vkGetPhysicalDeviceFeatures as *const () as usize),
        ("vkGetPhysicalDeviceFormatProperties", w_vkGetPhysicalDeviceFormatProperties as *const () as usize),
        ("vkGetPhysicalDeviceImageFormatProperties", w_vkGetPhysicalDeviceImageFormatProperties as *const () as usize),
        ("vkGetPhysicalDeviceProperties", w_vkGetPhysicalDeviceProperties as *const () as usize),
        ("vkGetPhysicalDeviceQueueFamilyProperties", w_vkGetPhysicalDeviceQueueFamilyProperties as *const () as usize),
        ("vkGetPhysicalDeviceMemoryProperties", w_vkGetPhysicalDeviceMemoryProperties as *const () as usize),
        ("vkEnumerateDeviceExtensionProperties", w_vkEnumerateDeviceExtensionProperties as *const () as usize),
        ("vkEnumerateInstanceLayerProperties", w_vkEnumerateInstanceLayerProperties as *const () as usize),
        ("vkEnumerateDeviceLayerProperties", w_vkEnumerateDeviceLayerProperties as *const () as usize),
        ("vkGetDeviceQueue", w_vkGetDeviceQueue as *const () as usize),
        ("vkQueueSubmit", w_vkQueueSubmit as *const () as usize),
        ("vkQueueWaitIdle", w_vkQueueWaitIdle as *const () as usize),
        ("vkDeviceWaitIdle", w_vkDeviceWaitIdle as *const () as usize),
        ("vkAllocateMemory", w_vkAllocateMemory as *const () as usize),
        ("vkFreeMemory", w_vkFreeMemory as *const () as usize),
        ("vkMapMemory", w_vkMapMemory as *const () as usize),
        ("vkUnmapMemory", w_vkUnmapMemory as *const () as usize),
        ("vkFlushMappedMemoryRanges", w_vkFlushMappedMemoryRanges as *const () as usize),
        ("vkInvalidateMappedMemoryRanges", w_vkInvalidateMappedMemoryRanges as *const () as usize),
        ("vkGetDeviceMemoryCommitment", w_vkGetDeviceMemoryCommitment as *const () as usize),
        ("vkBindBufferMemory", w_vkBindBufferMemory as *const () as usize),
        ("vkBindImageMemory", w_vkBindImageMemory as *const () as usize),
        ("vkGetBufferMemoryRequirements", w_vkGetBufferMemoryRequirements as *const () as usize),
        ("vkGetImageMemoryRequirements", w_vkGetImageMemoryRequirements as *const () as usize),
        ("vkGetImageSparseMemoryRequirements", w_vkGetImageSparseMemoryRequirements as *const () as usize),
        ("vkGetPhysicalDeviceSparseImageFormatProperties", w_vkGetPhysicalDeviceSparseImageFormatProperties as *const () as usize),
        ("vkQueueBindSparse", w_vkQueueBindSparse as *const () as usize),
        ("vkCreateFence", w_vkCreateFence as *const () as usize),
        ("vkDestroyFence", w_vkDestroyFence as *const () as usize),
        ("vkResetFences", w_vkResetFences as *const () as usize),
        ("vkGetFenceStatus", w_vkGetFenceStatus as *const () as usize),
        ("vkWaitForFences", w_vkWaitForFences as *const () as usize),
        ("vkCreateSemaphore", w_vkCreateSemaphore as *const () as usize),
        ("vkDestroySemaphore", w_vkDestroySemaphore as *const () as usize),
        ("vkCreateQueryPool", w_vkCreateQueryPool as *const () as usize),
        ("vkDestroyQueryPool", w_vkDestroyQueryPool as *const () as usize),
        ("vkGetQueryPoolResults", w_vkGetQueryPoolResults as *const () as usize),
        ("vkCreateBuffer", w_vkCreateBuffer as *const () as usize),
        ("vkDestroyBuffer", w_vkDestroyBuffer as *const () as usize),
        ("vkCreateImage", w_vkCreateImage as *const () as usize),
        ("vkDestroyImage", w_vkDestroyImage as *const () as usize),
        ("vkGetImageSubresourceLayout", w_vkGetImageSubresourceLayout as *const () as usize),
        ("vkCreateImageView", w_vkCreateImageView as *const () as usize),
        ("vkDestroyImageView", w_vkDestroyImageView as *const () as usize),
        ("vkCreateCommandPool", w_vkCreateCommandPool as *const () as usize),
        ("vkDestroyCommandPool", w_vkDestroyCommandPool as *const () as usize),
        ("vkResetCommandPool", w_vkResetCommandPool as *const () as usize),
        ("vkAllocateCommandBuffers", w_vkAllocateCommandBuffers as *const () as usize),
        ("vkFreeCommandBuffers", w_vkFreeCommandBuffers as *const () as usize),
        ("vkBeginCommandBuffer", w_vkBeginCommandBuffer as *const () as usize),
        ("vkEndCommandBuffer", w_vkEndCommandBuffer as *const () as usize),
        ("vkResetCommandBuffer", w_vkResetCommandBuffer as *const () as usize),
        ("vkCmdCopyBuffer", w_vkCmdCopyBuffer as *const () as usize),
        ("vkCmdCopyImage", w_vkCmdCopyImage as *const () as usize),
        ("vkCmdCopyBufferToImage", w_vkCmdCopyBufferToImage as *const () as usize),
        ("vkCmdCopyImageToBuffer", w_vkCmdCopyImageToBuffer as *const () as usize),
        ("vkCmdUpdateBuffer", w_vkCmdUpdateBuffer as *const () as usize),
        ("vkCmdFillBuffer", w_vkCmdFillBuffer as *const () as usize),
        ("vkCmdPipelineBarrier", w_vkCmdPipelineBarrier as *const () as usize),
        ("vkCmdBeginQuery", w_vkCmdBeginQuery as *const () as usize),
        ("vkCmdEndQuery", w_vkCmdEndQuery as *const () as usize),
        ("vkCmdResetQueryPool", w_vkCmdResetQueryPool as *const () as usize),
        ("vkCmdWriteTimestamp", w_vkCmdWriteTimestamp as *const () as usize),
        ("vkCmdCopyQueryPoolResults", w_vkCmdCopyQueryPoolResults as *const () as usize),
        ("vkCmdExecuteCommands", w_vkCmdExecuteCommands as *const () as usize),
        ("vkCreateEvent", w_vkCreateEvent as *const () as usize),
        ("vkDestroyEvent", w_vkDestroyEvent as *const () as usize),
        ("vkGetEventStatus", w_vkGetEventStatus as *const () as usize),
        ("vkSetEvent", w_vkSetEvent as *const () as usize),
        ("vkResetEvent", w_vkResetEvent as *const () as usize),
        ("vkCreateBufferView", w_vkCreateBufferView as *const () as usize),
        ("vkDestroyBufferView", w_vkDestroyBufferView as *const () as usize),
        ("vkCreateShaderModule", w_vkCreateShaderModule as *const () as usize),
        ("vkDestroyShaderModule", w_vkDestroyShaderModule as *const () as usize),
        ("vkCreatePipelineCache", w_vkCreatePipelineCache as *const () as usize),
        ("vkDestroyPipelineCache", w_vkDestroyPipelineCache as *const () as usize),
        ("vkGetPipelineCacheData", w_vkGetPipelineCacheData as *const () as usize),
        ("vkMergePipelineCaches", w_vkMergePipelineCaches as *const () as usize),
        ("vkCreateComputePipelines", w_vkCreateComputePipelines as *const () as usize),
        ("vkDestroyPipeline", w_vkDestroyPipeline as *const () as usize),
        ("vkCreatePipelineLayout", w_vkCreatePipelineLayout as *const () as usize),
        ("vkDestroyPipelineLayout", w_vkDestroyPipelineLayout as *const () as usize),
        ("vkCreateSampler", w_vkCreateSampler as *const () as usize),
        ("vkDestroySampler", w_vkDestroySampler as *const () as usize),
        ("vkCreateDescriptorSetLayout", w_vkCreateDescriptorSetLayout as *const () as usize),
        ("vkDestroyDescriptorSetLayout", w_vkDestroyDescriptorSetLayout as *const () as usize),
        ("vkCreateDescriptorPool", w_vkCreateDescriptorPool as *const () as usize),
        ("vkDestroyDescriptorPool", w_vkDestroyDescriptorPool as *const () as usize),
        ("vkResetDescriptorPool", w_vkResetDescriptorPool as *const () as usize),
        ("vkAllocateDescriptorSets", w_vkAllocateDescriptorSets as *const () as usize),
        ("vkFreeDescriptorSets", w_vkFreeDescriptorSets as *const () as usize),
        ("vkUpdateDescriptorSets", w_vkUpdateDescriptorSets as *const () as usize),
        ("vkCmdBindPipeline", w_vkCmdBindPipeline as *const () as usize),
        ("vkCmdBindDescriptorSets", w_vkCmdBindDescriptorSets as *const () as usize),
        ("vkCmdClearColorImage", w_vkCmdClearColorImage as *const () as usize),
        ("vkCmdDispatch", w_vkCmdDispatch as *const () as usize),
        ("vkCmdDispatchIndirect", w_vkCmdDispatchIndirect as *const () as usize),
        ("vkCmdSetEvent", w_vkCmdSetEvent as *const () as usize),
        ("vkCmdResetEvent", w_vkCmdResetEvent as *const () as usize),
        ("vkCmdWaitEvents", w_vkCmdWaitEvents as *const () as usize),
        ("vkCmdPushConstants", w_vkCmdPushConstants as *const () as usize),
        ("vkCreateGraphicsPipelines", w_vkCreateGraphicsPipelines as *const () as usize),
        ("vkCreateFramebuffer", w_vkCreateFramebuffer as *const () as usize),
        ("vkDestroyFramebuffer", w_vkDestroyFramebuffer as *const () as usize),
        ("vkCreateRenderPass", w_vkCreateRenderPass as *const () as usize),
        ("vkDestroyRenderPass", w_vkDestroyRenderPass as *const () as usize),
        ("vkGetRenderAreaGranularity", w_vkGetRenderAreaGranularity as *const () as usize),
        ("vkCmdSetViewport", w_vkCmdSetViewport as *const () as usize),
        ("vkCmdSetScissor", w_vkCmdSetScissor as *const () as usize),
        ("vkCmdSetLineWidth", w_vkCmdSetLineWidth as *const () as usize),
        ("vkCmdSetDepthBias", w_vkCmdSetDepthBias as *const () as usize),
        ("vkCmdSetBlendConstants", w_vkCmdSetBlendConstants as *const () as usize),
        ("vkCmdSetDepthBounds", w_vkCmdSetDepthBounds as *const () as usize),
        ("vkCmdSetStencilCompareMask", w_vkCmdSetStencilCompareMask as *const () as usize),
        ("vkCmdSetStencilWriteMask", w_vkCmdSetStencilWriteMask as *const () as usize),
        ("vkCmdSetStencilReference", w_vkCmdSetStencilReference as *const () as usize),
        ("vkCmdBindIndexBuffer", w_vkCmdBindIndexBuffer as *const () as usize),
        ("vkCmdBindVertexBuffers", w_vkCmdBindVertexBuffers as *const () as usize),
        ("vkCmdDraw", w_vkCmdDraw as *const () as usize),
        ("vkCmdDrawIndexed", w_vkCmdDrawIndexed as *const () as usize),
        ("vkCmdDrawIndirect", w_vkCmdDrawIndirect as *const () as usize),
        ("vkCmdDrawIndexedIndirect", w_vkCmdDrawIndexedIndirect as *const () as usize),
        ("vkCmdBlitImage", w_vkCmdBlitImage as *const () as usize),
        ("vkCmdClearDepthStencilImage", w_vkCmdClearDepthStencilImage as *const () as usize),
        ("vkCmdClearAttachments", w_vkCmdClearAttachments as *const () as usize),
        ("vkCmdResolveImage", w_vkCmdResolveImage as *const () as usize),
        ("vkCmdBeginRenderPass", w_vkCmdBeginRenderPass as *const () as usize),
        ("vkCmdNextSubpass", w_vkCmdNextSubpass as *const () as usize),
        ("vkCmdEndRenderPass", w_vkCmdEndRenderPass as *const () as usize),
        ("vkEnumerateInstanceVersion", w_vkEnumerateInstanceVersion as *const () as usize),
        ("vkBindBufferMemory2", w_vkBindBufferMemory2 as *const () as usize),
        ("vkBindImageMemory2", w_vkBindImageMemory2 as *const () as usize),
        ("vkGetDeviceGroupPeerMemoryFeatures", w_vkGetDeviceGroupPeerMemoryFeatures as *const () as usize),
        ("vkCmdSetDeviceMask", w_vkCmdSetDeviceMask as *const () as usize),
        ("vkEnumeratePhysicalDeviceGroups", w_vkEnumeratePhysicalDeviceGroups as *const () as usize),
        ("vkGetImageMemoryRequirements2", w_vkGetImageMemoryRequirements2 as *const () as usize),
        ("vkGetBufferMemoryRequirements2", w_vkGetBufferMemoryRequirements2 as *const () as usize),
        ("vkGetImageSparseMemoryRequirements2", w_vkGetImageSparseMemoryRequirements2 as *const () as usize),
        ("vkGetPhysicalDeviceFeatures2", w_vkGetPhysicalDeviceFeatures2 as *const () as usize),
        ("vkGetPhysicalDeviceProperties2", w_vkGetPhysicalDeviceProperties2 as *const () as usize),
        ("vkGetPhysicalDeviceFormatProperties2", w_vkGetPhysicalDeviceFormatProperties2 as *const () as usize),
        ("vkGetPhysicalDeviceImageFormatProperties2", w_vkGetPhysicalDeviceImageFormatProperties2 as *const () as usize),
        ("vkGetPhysicalDeviceQueueFamilyProperties2", w_vkGetPhysicalDeviceQueueFamilyProperties2 as *const () as usize),
        ("vkGetPhysicalDeviceMemoryProperties2", w_vkGetPhysicalDeviceMemoryProperties2 as *const () as usize),
        ("vkGetPhysicalDeviceSparseImageFormatProperties2", w_vkGetPhysicalDeviceSparseImageFormatProperties2 as *const () as usize),
        ("vkTrimCommandPool", w_vkTrimCommandPool as *const () as usize),
        ("vkGetDeviceQueue2", w_vkGetDeviceQueue2 as *const () as usize),
        ("vkGetPhysicalDeviceExternalBufferProperties", w_vkGetPhysicalDeviceExternalBufferProperties as *const () as usize),
        ("vkGetPhysicalDeviceExternalFenceProperties", w_vkGetPhysicalDeviceExternalFenceProperties as *const () as usize),
        ("vkGetPhysicalDeviceExternalSemaphoreProperties", w_vkGetPhysicalDeviceExternalSemaphoreProperties as *const () as usize),
        ("vkCmdDispatchBase", w_vkCmdDispatchBase as *const () as usize),
        ("vkCreateDescriptorUpdateTemplate", w_vkCreateDescriptorUpdateTemplate as *const () as usize),
        ("vkDestroyDescriptorUpdateTemplate", w_vkDestroyDescriptorUpdateTemplate as *const () as usize),
        ("vkUpdateDescriptorSetWithTemplate", w_vkUpdateDescriptorSetWithTemplate as *const () as usize),
        ("vkGetDescriptorSetLayoutSupport", w_vkGetDescriptorSetLayoutSupport as *const () as usize),
        ("vkCreateSamplerYcbcrConversion", w_vkCreateSamplerYcbcrConversion as *const () as usize),
        ("vkDestroySamplerYcbcrConversion", w_vkDestroySamplerYcbcrConversion as *const () as usize),
        ("vkResetQueryPool", w_vkResetQueryPool as *const () as usize),
        ("vkGetSemaphoreCounterValue", w_vkGetSemaphoreCounterValue as *const () as usize),
        ("vkWaitSemaphores", w_vkWaitSemaphores as *const () as usize),
        ("vkSignalSemaphore", w_vkSignalSemaphore as *const () as usize),
        ("vkGetBufferDeviceAddress", w_vkGetBufferDeviceAddress as *const () as usize),
        ("vkGetBufferOpaqueCaptureAddress", w_vkGetBufferOpaqueCaptureAddress as *const () as usize),
        ("vkGetDeviceMemoryOpaqueCaptureAddress", w_vkGetDeviceMemoryOpaqueCaptureAddress as *const () as usize),
        ("vkCmdDrawIndirectCount", w_vkCmdDrawIndirectCount as *const () as usize),
        ("vkCmdDrawIndexedIndirectCount", w_vkCmdDrawIndexedIndirectCount as *const () as usize),
        ("vkCreateRenderPass2", w_vkCreateRenderPass2 as *const () as usize),
        ("vkCmdBeginRenderPass2", w_vkCmdBeginRenderPass2 as *const () as usize),
        ("vkCmdNextSubpass2", w_vkCmdNextSubpass2 as *const () as usize),
        ("vkCmdEndRenderPass2", w_vkCmdEndRenderPass2 as *const () as usize),
        ("vkGetPhysicalDeviceToolProperties", w_vkGetPhysicalDeviceToolProperties as *const () as usize),
        ("vkCreatePrivateDataSlot", w_vkCreatePrivateDataSlot as *const () as usize),
        ("vkDestroyPrivateDataSlot", w_vkDestroyPrivateDataSlot as *const () as usize),
        ("vkSetPrivateData", w_vkSetPrivateData as *const () as usize),
        ("vkGetPrivateData", w_vkGetPrivateData as *const () as usize),
        ("vkCmdPipelineBarrier2", w_vkCmdPipelineBarrier2 as *const () as usize),
        ("vkCmdWriteTimestamp2", w_vkCmdWriteTimestamp2 as *const () as usize),
        ("vkQueueSubmit2", w_vkQueueSubmit2 as *const () as usize),
        ("vkCmdCopyBuffer2", w_vkCmdCopyBuffer2 as *const () as usize),
        ("vkCmdCopyImage2", w_vkCmdCopyImage2 as *const () as usize),
        ("vkCmdCopyBufferToImage2", w_vkCmdCopyBufferToImage2 as *const () as usize),
        ("vkCmdCopyImageToBuffer2", w_vkCmdCopyImageToBuffer2 as *const () as usize),
        ("vkGetDeviceBufferMemoryRequirements", w_vkGetDeviceBufferMemoryRequirements as *const () as usize),
        ("vkGetDeviceImageMemoryRequirements", w_vkGetDeviceImageMemoryRequirements as *const () as usize),
        ("vkGetDeviceImageSparseMemoryRequirements", w_vkGetDeviceImageSparseMemoryRequirements as *const () as usize),
        ("vkCmdSetEvent2", w_vkCmdSetEvent2 as *const () as usize),
        ("vkCmdResetEvent2", w_vkCmdResetEvent2 as *const () as usize),
        ("vkCmdWaitEvents2", w_vkCmdWaitEvents2 as *const () as usize),
        ("vkCmdBlitImage2", w_vkCmdBlitImage2 as *const () as usize),
        ("vkCmdResolveImage2", w_vkCmdResolveImage2 as *const () as usize),
        ("vkCmdBeginRendering", w_vkCmdBeginRendering as *const () as usize),
        ("vkCmdEndRendering", w_vkCmdEndRendering as *const () as usize),
        ("vkCmdSetCullMode", w_vkCmdSetCullMode as *const () as usize),
        ("vkCmdSetFrontFace", w_vkCmdSetFrontFace as *const () as usize),
        ("vkCmdSetPrimitiveTopology", w_vkCmdSetPrimitiveTopology as *const () as usize),
        ("vkCmdSetViewportWithCount", w_vkCmdSetViewportWithCount as *const () as usize),
        ("vkCmdSetScissorWithCount", w_vkCmdSetScissorWithCount as *const () as usize),
        ("vkCmdBindVertexBuffers2", w_vkCmdBindVertexBuffers2 as *const () as usize),
        ("vkCmdSetDepthTestEnable", w_vkCmdSetDepthTestEnable as *const () as usize),
        ("vkCmdSetDepthWriteEnable", w_vkCmdSetDepthWriteEnable as *const () as usize),
        ("vkCmdSetDepthCompareOp", w_vkCmdSetDepthCompareOp as *const () as usize),
        ("vkCmdSetDepthBoundsTestEnable", w_vkCmdSetDepthBoundsTestEnable as *const () as usize),
        ("vkCmdSetStencilTestEnable", w_vkCmdSetStencilTestEnable as *const () as usize),
        ("vkCmdSetStencilOp", w_vkCmdSetStencilOp as *const () as usize),
        ("vkCmdSetRasterizerDiscardEnable", w_vkCmdSetRasterizerDiscardEnable as *const () as usize),
        ("vkCmdSetDepthBiasEnable", w_vkCmdSetDepthBiasEnable as *const () as usize),
        ("vkCmdSetPrimitiveRestartEnable", w_vkCmdSetPrimitiveRestartEnable as *const () as usize),
        ("vkMapMemory2", w_vkMapMemory2 as *const () as usize),
        ("vkUnmapMemory2", w_vkUnmapMemory2 as *const () as usize),
        ("vkGetDeviceImageSubresourceLayout", w_vkGetDeviceImageSubresourceLayout as *const () as usize),
        ("vkGetImageSubresourceLayout2", w_vkGetImageSubresourceLayout2 as *const () as usize),
        ("vkCopyMemoryToImage", w_vkCopyMemoryToImage as *const () as usize),
        ("vkCopyImageToMemory", w_vkCopyImageToMemory as *const () as usize),
        ("vkCopyImageToImage", w_vkCopyImageToImage as *const () as usize),
        ("vkTransitionImageLayout", w_vkTransitionImageLayout as *const () as usize),
        ("vkCmdPushDescriptorSet", w_vkCmdPushDescriptorSet as *const () as usize),
        ("vkCmdPushDescriptorSetWithTemplate", w_vkCmdPushDescriptorSetWithTemplate as *const () as usize),
        ("vkCmdBindDescriptorSets2", w_vkCmdBindDescriptorSets2 as *const () as usize),
        ("vkCmdPushConstants2", w_vkCmdPushConstants2 as *const () as usize),
        ("vkCmdPushDescriptorSet2", w_vkCmdPushDescriptorSet2 as *const () as usize),
        ("vkCmdPushDescriptorSetWithTemplate2", w_vkCmdPushDescriptorSetWithTemplate2 as *const () as usize),
        ("vkCmdSetLineStipple", w_vkCmdSetLineStipple as *const () as usize),
        ("vkCmdBindIndexBuffer2", w_vkCmdBindIndexBuffer2 as *const () as usize),
        ("vkGetRenderingAreaGranularity", w_vkGetRenderingAreaGranularity as *const () as usize),
        ("vkCmdSetRenderingAttachmentLocations", w_vkCmdSetRenderingAttachmentLocations as *const () as usize),
        ("vkCmdSetRenderingInputAttachmentIndices", w_vkCmdSetRenderingInputAttachmentIndices as *const () as usize),
        ("vkDestroySurfaceKHR", w_vkDestroySurfaceKHR as *const () as usize),
        ("vkGetPhysicalDeviceSurfaceSupportKHR", w_vkGetPhysicalDeviceSurfaceSupportKHR as *const () as usize),
        ("vkGetPhysicalDeviceSurfaceCapabilitiesKHR", w_vkGetPhysicalDeviceSurfaceCapabilitiesKHR as *const () as usize),
        ("vkGetPhysicalDeviceSurfaceFormatsKHR", w_vkGetPhysicalDeviceSurfaceFormatsKHR as *const () as usize),
        ("vkGetPhysicalDeviceSurfacePresentModesKHR", w_vkGetPhysicalDeviceSurfacePresentModesKHR as *const () as usize),
        ("vkCreateSwapchainKHR", w_vkCreateSwapchainKHR as *const () as usize),
        ("vkDestroySwapchainKHR", w_vkDestroySwapchainKHR as *const () as usize),
        ("vkGetSwapchainImagesKHR", w_vkGetSwapchainImagesKHR as *const () as usize),
        ("vkAcquireNextImageKHR", w_vkAcquireNextImageKHR as *const () as usize),
        ("vkGetDeviceGroupPresentCapabilitiesKHR", w_vkGetDeviceGroupPresentCapabilitiesKHR as *const () as usize),
        ("vkGetDeviceGroupSurfacePresentModesKHR", w_vkGetDeviceGroupSurfacePresentModesKHR as *const () as usize),
        ("vkGetPhysicalDevicePresentRectanglesKHR", w_vkGetPhysicalDevicePresentRectanglesKHR as *const () as usize),
        ("vkAcquireNextImage2KHR", w_vkAcquireNextImage2KHR as *const () as usize),
        ("vkGetPhysicalDeviceDisplayPropertiesKHR", w_vkGetPhysicalDeviceDisplayPropertiesKHR as *const () as usize),
        ("vkGetPhysicalDeviceDisplayPlanePropertiesKHR", w_vkGetPhysicalDeviceDisplayPlanePropertiesKHR as *const () as usize),
        ("vkGetDisplayPlaneSupportedDisplaysKHR", w_vkGetDisplayPlaneSupportedDisplaysKHR as *const () as usize),
        ("vkGetDisplayModePropertiesKHR", w_vkGetDisplayModePropertiesKHR as *const () as usize),
        ("vkCreateDisplayModeKHR", w_vkCreateDisplayModeKHR as *const () as usize),
        ("vkGetDisplayPlaneCapabilitiesKHR", w_vkGetDisplayPlaneCapabilitiesKHR as *const () as usize),
        ("vkCreateDisplayPlaneSurfaceKHR", w_vkCreateDisplayPlaneSurfaceKHR as *const () as usize),
        ("vkCreateSharedSwapchainsKHR", w_vkCreateSharedSwapchainsKHR as *const () as usize),
        ("vkGetPhysicalDeviceVideoCapabilitiesKHR", w_vkGetPhysicalDeviceVideoCapabilitiesKHR as *const () as usize),
        ("vkGetPhysicalDeviceVideoFormatPropertiesKHR", w_vkGetPhysicalDeviceVideoFormatPropertiesKHR as *const () as usize),
        ("vkCreateVideoSessionKHR", w_vkCreateVideoSessionKHR as *const () as usize),
        ("vkDestroyVideoSessionKHR", w_vkDestroyVideoSessionKHR as *const () as usize),
        ("vkGetVideoSessionMemoryRequirementsKHR", w_vkGetVideoSessionMemoryRequirementsKHR as *const () as usize),
        ("vkBindVideoSessionMemoryKHR", w_vkBindVideoSessionMemoryKHR as *const () as usize),
        ("vkCreateVideoSessionParametersKHR", w_vkCreateVideoSessionParametersKHR as *const () as usize),
        ("vkUpdateVideoSessionParametersKHR", w_vkUpdateVideoSessionParametersKHR as *const () as usize),
        ("vkDestroyVideoSessionParametersKHR", w_vkDestroyVideoSessionParametersKHR as *const () as usize),
        ("vkCmdBeginVideoCodingKHR", w_vkCmdBeginVideoCodingKHR as *const () as usize),
        ("vkCmdEndVideoCodingKHR", w_vkCmdEndVideoCodingKHR as *const () as usize),
        ("vkCmdControlVideoCodingKHR", w_vkCmdControlVideoCodingKHR as *const () as usize),
        ("vkCmdDecodeVideoKHR", w_vkCmdDecodeVideoKHR as *const () as usize),
        ("vkCmdBeginRenderingKHR", w_vkCmdBeginRenderingKHR as *const () as usize),
        ("vkCmdEndRenderingKHR", w_vkCmdEndRenderingKHR as *const () as usize),
        ("vkGetPhysicalDeviceFeatures2KHR", w_vkGetPhysicalDeviceFeatures2KHR as *const () as usize),
        ("vkGetPhysicalDeviceProperties2KHR", w_vkGetPhysicalDeviceProperties2KHR as *const () as usize),
        ("vkGetPhysicalDeviceFormatProperties2KHR", w_vkGetPhysicalDeviceFormatProperties2KHR as *const () as usize),
        ("vkGetPhysicalDeviceImageFormatProperties2KHR", w_vkGetPhysicalDeviceImageFormatProperties2KHR as *const () as usize),
        ("vkGetPhysicalDeviceQueueFamilyProperties2KHR", w_vkGetPhysicalDeviceQueueFamilyProperties2KHR as *const () as usize),
        ("vkGetPhysicalDeviceMemoryProperties2KHR", w_vkGetPhysicalDeviceMemoryProperties2KHR as *const () as usize),
        ("vkGetPhysicalDeviceSparseImageFormatProperties2KHR", w_vkGetPhysicalDeviceSparseImageFormatProperties2KHR as *const () as usize),
        ("vkGetDeviceGroupPeerMemoryFeaturesKHR", w_vkGetDeviceGroupPeerMemoryFeaturesKHR as *const () as usize),
        ("vkCmdSetDeviceMaskKHR", w_vkCmdSetDeviceMaskKHR as *const () as usize),
        ("vkCmdDispatchBaseKHR", w_vkCmdDispatchBaseKHR as *const () as usize),
        ("vkTrimCommandPoolKHR", w_vkTrimCommandPoolKHR as *const () as usize),
        ("vkEnumeratePhysicalDeviceGroupsKHR", w_vkEnumeratePhysicalDeviceGroupsKHR as *const () as usize),
        ("vkGetPhysicalDeviceExternalBufferPropertiesKHR", w_vkGetPhysicalDeviceExternalBufferPropertiesKHR as *const () as usize),
        ("vkGetMemoryFdKHR", w_vkGetMemoryFdKHR as *const () as usize),
        ("vkGetMemoryFdPropertiesKHR", w_vkGetMemoryFdPropertiesKHR as *const () as usize),
        ("vkGetPhysicalDeviceExternalSemaphorePropertiesKHR", w_vkGetPhysicalDeviceExternalSemaphorePropertiesKHR as *const () as usize),
        ("vkImportSemaphoreFdKHR", w_vkImportSemaphoreFdKHR as *const () as usize),
        ("vkGetSemaphoreFdKHR", w_vkGetSemaphoreFdKHR as *const () as usize),
        ("vkCmdPushDescriptorSetKHR", w_vkCmdPushDescriptorSetKHR as *const () as usize),
        ("vkCmdPushDescriptorSetWithTemplateKHR", w_vkCmdPushDescriptorSetWithTemplateKHR as *const () as usize),
        ("vkCreateDescriptorUpdateTemplateKHR", w_vkCreateDescriptorUpdateTemplateKHR as *const () as usize),
        ("vkDestroyDescriptorUpdateTemplateKHR", w_vkDestroyDescriptorUpdateTemplateKHR as *const () as usize),
        ("vkUpdateDescriptorSetWithTemplateKHR", w_vkUpdateDescriptorSetWithTemplateKHR as *const () as usize),
        ("vkCreateRenderPass2KHR", w_vkCreateRenderPass2KHR as *const () as usize),
        ("vkCmdBeginRenderPass2KHR", w_vkCmdBeginRenderPass2KHR as *const () as usize),
        ("vkCmdNextSubpass2KHR", w_vkCmdNextSubpass2KHR as *const () as usize),
        ("vkCmdEndRenderPass2KHR", w_vkCmdEndRenderPass2KHR as *const () as usize),
        ("vkGetSwapchainStatusKHR", w_vkGetSwapchainStatusKHR as *const () as usize),
        ("vkGetPhysicalDeviceExternalFencePropertiesKHR", w_vkGetPhysicalDeviceExternalFencePropertiesKHR as *const () as usize),
        ("vkImportFenceFdKHR", w_vkImportFenceFdKHR as *const () as usize),
        ("vkGetFenceFdKHR", w_vkGetFenceFdKHR as *const () as usize),
        ("vkEnumeratePhysicalDeviceQueueFamilyPerformanceQueryCountersKHR", w_vkEnumeratePhysicalDeviceQueueFamilyPerformanceQueryCountersKHR as *const () as usize),
        ("vkGetPhysicalDeviceQueueFamilyPerformanceQueryPassesKHR", w_vkGetPhysicalDeviceQueueFamilyPerformanceQueryPassesKHR as *const () as usize),
        ("vkAcquireProfilingLockKHR", w_vkAcquireProfilingLockKHR as *const () as usize),
        ("vkReleaseProfilingLockKHR", w_vkReleaseProfilingLockKHR as *const () as usize),
        ("vkGetPhysicalDeviceSurfaceCapabilities2KHR", w_vkGetPhysicalDeviceSurfaceCapabilities2KHR as *const () as usize),
        ("vkGetPhysicalDeviceSurfaceFormats2KHR", w_vkGetPhysicalDeviceSurfaceFormats2KHR as *const () as usize),
        ("vkGetPhysicalDeviceDisplayProperties2KHR", w_vkGetPhysicalDeviceDisplayProperties2KHR as *const () as usize),
        ("vkGetPhysicalDeviceDisplayPlaneProperties2KHR", w_vkGetPhysicalDeviceDisplayPlaneProperties2KHR as *const () as usize),
        ("vkGetDisplayModeProperties2KHR", w_vkGetDisplayModeProperties2KHR as *const () as usize),
        ("vkGetDisplayPlaneCapabilities2KHR", w_vkGetDisplayPlaneCapabilities2KHR as *const () as usize),
        ("vkGetImageMemoryRequirements2KHR", w_vkGetImageMemoryRequirements2KHR as *const () as usize),
        ("vkGetBufferMemoryRequirements2KHR", w_vkGetBufferMemoryRequirements2KHR as *const () as usize),
        ("vkGetImageSparseMemoryRequirements2KHR", w_vkGetImageSparseMemoryRequirements2KHR as *const () as usize),
        ("vkCreateSamplerYcbcrConversionKHR", w_vkCreateSamplerYcbcrConversionKHR as *const () as usize),
        ("vkDestroySamplerYcbcrConversionKHR", w_vkDestroySamplerYcbcrConversionKHR as *const () as usize),
        ("vkBindBufferMemory2KHR", w_vkBindBufferMemory2KHR as *const () as usize),
        ("vkBindImageMemory2KHR", w_vkBindImageMemory2KHR as *const () as usize),
        ("vkGetDescriptorSetLayoutSupportKHR", w_vkGetDescriptorSetLayoutSupportKHR as *const () as usize),
        ("vkCmdDrawIndirectCountKHR", w_vkCmdDrawIndirectCountKHR as *const () as usize),
        ("vkCmdDrawIndexedIndirectCountKHR", w_vkCmdDrawIndexedIndirectCountKHR as *const () as usize),
        ("vkGetSemaphoreCounterValueKHR", w_vkGetSemaphoreCounterValueKHR as *const () as usize),
        ("vkWaitSemaphoresKHR", w_vkWaitSemaphoresKHR as *const () as usize),
        ("vkSignalSemaphoreKHR", w_vkSignalSemaphoreKHR as *const () as usize),
        ("vkGetPhysicalDeviceFragmentShadingRatesKHR", w_vkGetPhysicalDeviceFragmentShadingRatesKHR as *const () as usize),
        ("vkCmdSetFragmentShadingRateKHR", w_vkCmdSetFragmentShadingRateKHR as *const () as usize),
        ("vkCmdSetRenderingAttachmentLocationsKHR", w_vkCmdSetRenderingAttachmentLocationsKHR as *const () as usize),
        ("vkCmdSetRenderingInputAttachmentIndicesKHR", w_vkCmdSetRenderingInputAttachmentIndicesKHR as *const () as usize),
        ("vkWaitForPresentKHR", w_vkWaitForPresentKHR as *const () as usize),
        ("vkGetBufferDeviceAddressKHR", w_vkGetBufferDeviceAddressKHR as *const () as usize),
        ("vkGetBufferOpaqueCaptureAddressKHR", w_vkGetBufferOpaqueCaptureAddressKHR as *const () as usize),
        ("vkGetDeviceMemoryOpaqueCaptureAddressKHR", w_vkGetDeviceMemoryOpaqueCaptureAddressKHR as *const () as usize),
        ("vkCreateDeferredOperationKHR", w_vkCreateDeferredOperationKHR as *const () as usize),
        ("vkDestroyDeferredOperationKHR", w_vkDestroyDeferredOperationKHR as *const () as usize),
        ("vkGetDeferredOperationMaxConcurrencyKHR", w_vkGetDeferredOperationMaxConcurrencyKHR as *const () as usize),
        ("vkGetDeferredOperationResultKHR", w_vkGetDeferredOperationResultKHR as *const () as usize),
        ("vkDeferredOperationJoinKHR", w_vkDeferredOperationJoinKHR as *const () as usize),
        ("vkGetPipelineExecutablePropertiesKHR", w_vkGetPipelineExecutablePropertiesKHR as *const () as usize),
        ("vkGetPipelineExecutableStatisticsKHR", w_vkGetPipelineExecutableStatisticsKHR as *const () as usize),
        ("vkGetPipelineExecutableInternalRepresentationsKHR", w_vkGetPipelineExecutableInternalRepresentationsKHR as *const () as usize),
        ("vkMapMemory2KHR", w_vkMapMemory2KHR as *const () as usize),
        ("vkUnmapMemory2KHR", w_vkUnmapMemory2KHR as *const () as usize),
        ("vkGetPhysicalDeviceVideoEncodeQualityLevelPropertiesKHR", w_vkGetPhysicalDeviceVideoEncodeQualityLevelPropertiesKHR as *const () as usize),
        ("vkGetEncodedVideoSessionParametersKHR", w_vkGetEncodedVideoSessionParametersKHR as *const () as usize),
        ("vkCmdEncodeVideoKHR", w_vkCmdEncodeVideoKHR as *const () as usize),
        ("vkCmdSetEvent2KHR", w_vkCmdSetEvent2KHR as *const () as usize),
        ("vkCmdResetEvent2KHR", w_vkCmdResetEvent2KHR as *const () as usize),
        ("vkCmdWaitEvents2KHR", w_vkCmdWaitEvents2KHR as *const () as usize),
        ("vkCmdPipelineBarrier2KHR", w_vkCmdPipelineBarrier2KHR as *const () as usize),
        ("vkCmdWriteTimestamp2KHR", w_vkCmdWriteTimestamp2KHR as *const () as usize),
        ("vkQueueSubmit2KHR", w_vkQueueSubmit2KHR as *const () as usize),
        ("vkCmdBindIndexBuffer3KHR", w_vkCmdBindIndexBuffer3KHR as *const () as usize),
        ("vkCmdBindVertexBuffers3KHR", w_vkCmdBindVertexBuffers3KHR as *const () as usize),
        ("vkCmdDrawIndirect2KHR", w_vkCmdDrawIndirect2KHR as *const () as usize),
        ("vkCmdDrawIndexedIndirect2KHR", w_vkCmdDrawIndexedIndirect2KHR as *const () as usize),
        ("vkCmdDispatchIndirect2KHR", w_vkCmdDispatchIndirect2KHR as *const () as usize),
        ("vkCmdCopyMemoryKHR", w_vkCmdCopyMemoryKHR as *const () as usize),
        ("vkCmdCopyMemoryToImageKHR", w_vkCmdCopyMemoryToImageKHR as *const () as usize),
        ("vkCmdCopyImageToMemoryKHR", w_vkCmdCopyImageToMemoryKHR as *const () as usize),
        ("vkCmdUpdateMemoryKHR", w_vkCmdUpdateMemoryKHR as *const () as usize),
        ("vkCmdFillMemoryKHR", w_vkCmdFillMemoryKHR as *const () as usize),
        ("vkCmdCopyQueryPoolResultsToMemoryKHR", w_vkCmdCopyQueryPoolResultsToMemoryKHR as *const () as usize),
        ("vkCmdDrawIndirectCount2KHR", w_vkCmdDrawIndirectCount2KHR as *const () as usize),
        ("vkCmdDrawIndexedIndirectCount2KHR", w_vkCmdDrawIndexedIndirectCount2KHR as *const () as usize),
        ("vkCmdBeginConditionalRendering2EXT", w_vkCmdBeginConditionalRendering2EXT as *const () as usize),
        ("vkCmdBindTransformFeedbackBuffers2EXT", w_vkCmdBindTransformFeedbackBuffers2EXT as *const () as usize),
        ("vkCmdBeginTransformFeedback2EXT", w_vkCmdBeginTransformFeedback2EXT as *const () as usize),
        ("vkCmdEndTransformFeedback2EXT", w_vkCmdEndTransformFeedback2EXT as *const () as usize),
        ("vkCmdDrawIndirectByteCount2EXT", w_vkCmdDrawIndirectByteCount2EXT as *const () as usize),
        ("vkCmdDrawMeshTasksIndirect2EXT", w_vkCmdDrawMeshTasksIndirect2EXT as *const () as usize),
        ("vkCmdDrawMeshTasksIndirectCount2EXT", w_vkCmdDrawMeshTasksIndirectCount2EXT as *const () as usize),
        ("vkCmdWriteMarkerToMemoryAMD", w_vkCmdWriteMarkerToMemoryAMD as *const () as usize),
        ("vkCreateAccelerationStructure2KHR", w_vkCreateAccelerationStructure2KHR as *const () as usize),
        ("vkCmdCopyBuffer2KHR", w_vkCmdCopyBuffer2KHR as *const () as usize),
        ("vkCmdCopyImage2KHR", w_vkCmdCopyImage2KHR as *const () as usize),
        ("vkCmdCopyBufferToImage2KHR", w_vkCmdCopyBufferToImage2KHR as *const () as usize),
        ("vkCmdCopyImageToBuffer2KHR", w_vkCmdCopyImageToBuffer2KHR as *const () as usize),
        ("vkCmdBlitImage2KHR", w_vkCmdBlitImage2KHR as *const () as usize),
        ("vkCmdResolveImage2KHR", w_vkCmdResolveImage2KHR as *const () as usize),
        ("vkCmdTraceRaysIndirect2KHR", w_vkCmdTraceRaysIndirect2KHR as *const () as usize),
        ("vkGetDeviceBufferMemoryRequirementsKHR", w_vkGetDeviceBufferMemoryRequirementsKHR as *const () as usize),
        ("vkGetDeviceImageMemoryRequirementsKHR", w_vkGetDeviceImageMemoryRequirementsKHR as *const () as usize),
        ("vkGetDeviceImageSparseMemoryRequirementsKHR", w_vkGetDeviceImageSparseMemoryRequirementsKHR as *const () as usize),
        ("vkCmdBindIndexBuffer2KHR", w_vkCmdBindIndexBuffer2KHR as *const () as usize),
        ("vkGetRenderingAreaGranularityKHR", w_vkGetRenderingAreaGranularityKHR as *const () as usize),
        ("vkGetDeviceImageSubresourceLayoutKHR", w_vkGetDeviceImageSubresourceLayoutKHR as *const () as usize),
        ("vkGetImageSubresourceLayout2KHR", w_vkGetImageSubresourceLayout2KHR as *const () as usize),
        ("vkWaitForPresent2KHR", w_vkWaitForPresent2KHR as *const () as usize),
        ("vkCreatePipelineBinariesKHR", w_vkCreatePipelineBinariesKHR as *const () as usize),
        ("vkDestroyPipelineBinaryKHR", w_vkDestroyPipelineBinaryKHR as *const () as usize),
        ("vkGetPipelineKeyKHR", w_vkGetPipelineKeyKHR as *const () as usize),
        ("vkGetPipelineBinaryDataKHR", w_vkGetPipelineBinaryDataKHR as *const () as usize),
        ("vkReleaseCapturedPipelineDataKHR", w_vkReleaseCapturedPipelineDataKHR as *const () as usize),
        ("vkReleaseSwapchainImagesKHR", w_vkReleaseSwapchainImagesKHR as *const () as usize),
        ("vkGetPhysicalDeviceCooperativeMatrixPropertiesKHR", w_vkGetPhysicalDeviceCooperativeMatrixPropertiesKHR as *const () as usize),
        ("vkCmdSetLineStippleKHR", w_vkCmdSetLineStippleKHR as *const () as usize),
        ("vkGetPhysicalDeviceCalibrateableTimeDomainsKHR", w_vkGetPhysicalDeviceCalibrateableTimeDomainsKHR as *const () as usize),
        ("vkGetCalibratedTimestampsKHR", w_vkGetCalibratedTimestampsKHR as *const () as usize),
        ("vkCmdBindDescriptorSets2KHR", w_vkCmdBindDescriptorSets2KHR as *const () as usize),
        ("vkCmdPushConstants2KHR", w_vkCmdPushConstants2KHR as *const () as usize),
        ("vkCmdPushDescriptorSet2KHR", w_vkCmdPushDescriptorSet2KHR as *const () as usize),
        ("vkCmdPushDescriptorSetWithTemplate2KHR", w_vkCmdPushDescriptorSetWithTemplate2KHR as *const () as usize),
        ("vkCmdSetDescriptorBufferOffsets2EXT", w_vkCmdSetDescriptorBufferOffsets2EXT as *const () as usize),
        ("vkCmdBindDescriptorBufferEmbeddedSamplers2EXT", w_vkCmdBindDescriptorBufferEmbeddedSamplers2EXT as *const () as usize),
        ("vkCmdCopyMemoryIndirectKHR", w_vkCmdCopyMemoryIndirectKHR as *const () as usize),
        ("vkCmdCopyMemoryToImageIndirectKHR", w_vkCmdCopyMemoryToImageIndirectKHR as *const () as usize),
        ("vkGetDeviceFaultReportsKHR", w_vkGetDeviceFaultReportsKHR as *const () as usize),
        ("vkGetDeviceFaultDebugInfoKHR", w_vkGetDeviceFaultDebugInfoKHR as *const () as usize),
        ("vkCmdEndRendering2KHR", w_vkCmdEndRendering2KHR as *const () as usize),
        ("vkDebugReportCallbackEXT", w_vkDebugReportCallbackEXT as *const () as usize),
        ("vkDebugReportMessageEXT", w_vkDebugReportMessageEXT as *const () as usize),
        ("vkDebugMarkerSetObjectTagEXT", w_vkDebugMarkerSetObjectTagEXT as *const () as usize),
        ("vkDebugMarkerSetObjectNameEXT", w_vkDebugMarkerSetObjectNameEXT as *const () as usize),
        ("vkCmdDebugMarkerBeginEXT", w_vkCmdDebugMarkerBeginEXT as *const () as usize),
        ("vkCmdDebugMarkerEndEXT", w_vkCmdDebugMarkerEndEXT as *const () as usize),
        ("vkCmdDebugMarkerInsertEXT", w_vkCmdDebugMarkerInsertEXT as *const () as usize),
        ("vkCmdBindTransformFeedbackBuffersEXT", w_vkCmdBindTransformFeedbackBuffersEXT as *const () as usize),
        ("vkCmdBeginTransformFeedbackEXT", w_vkCmdBeginTransformFeedbackEXT as *const () as usize),
        ("vkCmdEndTransformFeedbackEXT", w_vkCmdEndTransformFeedbackEXT as *const () as usize),
        ("vkCmdBeginQueryIndexedEXT", w_vkCmdBeginQueryIndexedEXT as *const () as usize),
        ("vkCmdEndQueryIndexedEXT", w_vkCmdEndQueryIndexedEXT as *const () as usize),
        ("vkCmdDrawIndirectByteCountEXT", w_vkCmdDrawIndirectByteCountEXT as *const () as usize),
        ("vkCreateCuModuleNVX", w_vkCreateCuModuleNVX as *const () as usize),
        ("vkCreateCuFunctionNVX", w_vkCreateCuFunctionNVX as *const () as usize),
        ("vkDestroyCuModuleNVX", w_vkDestroyCuModuleNVX as *const () as usize),
        ("vkDestroyCuFunctionNVX", w_vkDestroyCuFunctionNVX as *const () as usize),
        ("vkCmdCuLaunchKernelNVX", w_vkCmdCuLaunchKernelNVX as *const () as usize),
        ("vkGetImageViewHandleNVX", w_vkGetImageViewHandleNVX as *const () as usize),
        ("vkGetImageViewHandle64NVX", w_vkGetImageViewHandle64NVX as *const () as usize),
        ("vkGetImageViewAddressNVX", w_vkGetImageViewAddressNVX as *const () as usize),
        ("vkGetDeviceCombinedImageSamplerIndexNVX", w_vkGetDeviceCombinedImageSamplerIndexNVX as *const () as usize),
        ("vkCmdDrawIndirectCountAMD", w_vkCmdDrawIndirectCountAMD as *const () as usize),
        ("vkCmdDrawIndexedIndirectCountAMD", w_vkCmdDrawIndexedIndirectCountAMD as *const () as usize),
        ("vkGetShaderInfoAMD", w_vkGetShaderInfoAMD as *const () as usize),
        ("vkGetPhysicalDeviceExternalImageFormatPropertiesNV", w_vkGetPhysicalDeviceExternalImageFormatPropertiesNV as *const () as usize),
        ("vkCmdBeginConditionalRenderingEXT", w_vkCmdBeginConditionalRenderingEXT as *const () as usize),
        ("vkCmdEndConditionalRenderingEXT", w_vkCmdEndConditionalRenderingEXT as *const () as usize),
        ("vkCmdSetViewportWScalingNV", w_vkCmdSetViewportWScalingNV as *const () as usize),
        ("vkReleaseDisplayEXT", w_vkReleaseDisplayEXT as *const () as usize),
        ("vkGetPhysicalDeviceSurfaceCapabilities2EXT", w_vkGetPhysicalDeviceSurfaceCapabilities2EXT as *const () as usize),
        ("vkDisplayPowerControlEXT", w_vkDisplayPowerControlEXT as *const () as usize),
        ("vkRegisterDeviceEventEXT", w_vkRegisterDeviceEventEXT as *const () as usize),
        ("vkRegisterDisplayEventEXT", w_vkRegisterDisplayEventEXT as *const () as usize),
        ("vkGetSwapchainCounterEXT", w_vkGetSwapchainCounterEXT as *const () as usize),
        ("vkGetRefreshCycleDurationGOOGLE", w_vkGetRefreshCycleDurationGOOGLE as *const () as usize),
        ("vkGetPastPresentationTimingGOOGLE", w_vkGetPastPresentationTimingGOOGLE as *const () as usize),
        ("vkCmdSetDiscardRectangleEXT", w_vkCmdSetDiscardRectangleEXT as *const () as usize),
        ("vkCmdSetDiscardRectangleEnableEXT", w_vkCmdSetDiscardRectangleEnableEXT as *const () as usize),
        ("vkCmdSetDiscardRectangleModeEXT", w_vkCmdSetDiscardRectangleModeEXT as *const () as usize),
        ("vkSetHdrMetadataEXT", w_vkSetHdrMetadataEXT as *const () as usize),
        ("vkDebugUtilsMessengerCallbackEXT", w_vkDebugUtilsMessengerCallbackEXT as *const () as usize),
        ("vkSetDebugUtilsObjectNameEXT", w_vkSetDebugUtilsObjectNameEXT as *const () as usize),
        ("vkSetDebugUtilsObjectTagEXT", w_vkSetDebugUtilsObjectTagEXT as *const () as usize),
        ("vkQueueBeginDebugUtilsLabelEXT", w_vkQueueBeginDebugUtilsLabelEXT as *const () as usize),
        ("vkQueueEndDebugUtilsLabelEXT", w_vkQueueEndDebugUtilsLabelEXT as *const () as usize),
        ("vkQueueInsertDebugUtilsLabelEXT", w_vkQueueInsertDebugUtilsLabelEXT as *const () as usize),
        ("vkCmdBeginDebugUtilsLabelEXT", w_vkCmdBeginDebugUtilsLabelEXT as *const () as usize),
        ("vkCmdEndDebugUtilsLabelEXT", w_vkCmdEndDebugUtilsLabelEXT as *const () as usize),
        ("vkCmdInsertDebugUtilsLabelEXT", w_vkCmdInsertDebugUtilsLabelEXT as *const () as usize),
        ("vkSubmitDebugUtilsMessageEXT", w_vkSubmitDebugUtilsMessageEXT as *const () as usize),
        ("vkCreateGpaSessionAMD", w_vkCreateGpaSessionAMD as *const () as usize),
        ("vkDestroyGpaSessionAMD", w_vkDestroyGpaSessionAMD as *const () as usize),
        ("vkSetGpaDeviceClockModeAMD", w_vkSetGpaDeviceClockModeAMD as *const () as usize),
        ("vkGetGpaDeviceClockInfoAMD", w_vkGetGpaDeviceClockInfoAMD as *const () as usize),
        ("vkCmdBeginGpaSessionAMD", w_vkCmdBeginGpaSessionAMD as *const () as usize),
        ("vkCmdEndGpaSessionAMD", w_vkCmdEndGpaSessionAMD as *const () as usize),
        ("vkCmdBeginGpaSampleAMD", w_vkCmdBeginGpaSampleAMD as *const () as usize),
        ("vkCmdEndGpaSampleAMD", w_vkCmdEndGpaSampleAMD as *const () as usize),
        ("vkGetGpaSessionStatusAMD", w_vkGetGpaSessionStatusAMD as *const () as usize),
        ("vkGetGpaSessionResultsAMD", w_vkGetGpaSessionResultsAMD as *const () as usize),
        ("vkResetGpaSessionAMD", w_vkResetGpaSessionAMD as *const () as usize),
        ("vkCmdCopyGpaSessionResultsAMD", w_vkCmdCopyGpaSessionResultsAMD as *const () as usize),
        ("vkWriteSamplerDescriptorsEXT", w_vkWriteSamplerDescriptorsEXT as *const () as usize),
        ("vkWriteResourceDescriptorsEXT", w_vkWriteResourceDescriptorsEXT as *const () as usize),
        ("vkCmdBindSamplerHeapEXT", w_vkCmdBindSamplerHeapEXT as *const () as usize),
        ("vkCmdBindResourceHeapEXT", w_vkCmdBindResourceHeapEXT as *const () as usize),
        ("vkCmdPushDataEXT", w_vkCmdPushDataEXT as *const () as usize),
        ("vkGetImageOpaqueCaptureDataEXT", w_vkGetImageOpaqueCaptureDataEXT as *const () as usize),
        ("vkGetPhysicalDeviceDescriptorSizeEXT", w_vkGetPhysicalDeviceDescriptorSizeEXT as *const () as usize),
        ("vkRegisterCustomBorderColorEXT", w_vkRegisterCustomBorderColorEXT as *const () as usize),
        ("vkUnregisterCustomBorderColorEXT", w_vkUnregisterCustomBorderColorEXT as *const () as usize),
        ("vkGetTensorOpaqueCaptureDataARM", w_vkGetTensorOpaqueCaptureDataARM as *const () as usize),
        ("vkCmdSetSampleLocationsEXT", w_vkCmdSetSampleLocationsEXT as *const () as usize),
        ("vkGetPhysicalDeviceMultisamplePropertiesEXT", w_vkGetPhysicalDeviceMultisamplePropertiesEXT as *const () as usize),
        ("vkGetImageDrmFormatModifierPropertiesEXT", w_vkGetImageDrmFormatModifierPropertiesEXT as *const () as usize),
        ("vkCreateValidationCacheEXT", w_vkCreateValidationCacheEXT as *const () as usize),
        ("vkDestroyValidationCacheEXT", w_vkDestroyValidationCacheEXT as *const () as usize),
        ("vkMergeValidationCachesEXT", w_vkMergeValidationCachesEXT as *const () as usize),
        ("vkGetValidationCacheDataEXT", w_vkGetValidationCacheDataEXT as *const () as usize),
        ("vkCmdBindShadingRateImageNV", w_vkCmdBindShadingRateImageNV as *const () as usize),
        ("vkCmdSetViewportShadingRatePaletteNV", w_vkCmdSetViewportShadingRatePaletteNV as *const () as usize),
        ("vkCmdSetCoarseSampleOrderNV", w_vkCmdSetCoarseSampleOrderNV as *const () as usize),
        ("vkCreateAccelerationStructureNV", w_vkCreateAccelerationStructureNV as *const () as usize),
        ("vkDestroyAccelerationStructureNV", w_vkDestroyAccelerationStructureNV as *const () as usize),
        ("vkGetAccelerationStructureMemoryRequirementsNV", w_vkGetAccelerationStructureMemoryRequirementsNV as *const () as usize),
        ("vkBindAccelerationStructureMemoryNV", w_vkBindAccelerationStructureMemoryNV as *const () as usize),
        ("vkCmdBuildAccelerationStructureNV", w_vkCmdBuildAccelerationStructureNV as *const () as usize),
        ("vkCmdCopyAccelerationStructureNV", w_vkCmdCopyAccelerationStructureNV as *const () as usize),
        ("vkCmdTraceRaysNV", w_vkCmdTraceRaysNV as *const () as usize),
        ("vkCreateRayTracingPipelinesNV", w_vkCreateRayTracingPipelinesNV as *const () as usize),
        ("vkGetRayTracingShaderGroupHandlesKHR", w_vkGetRayTracingShaderGroupHandlesKHR as *const () as usize),
        ("vkGetRayTracingShaderGroupHandlesNV", w_vkGetRayTracingShaderGroupHandlesNV as *const () as usize),
        ("vkGetAccelerationStructureHandleNV", w_vkGetAccelerationStructureHandleNV as *const () as usize),
        ("vkCmdWriteAccelerationStructuresPropertiesNV", w_vkCmdWriteAccelerationStructuresPropertiesNV as *const () as usize),
        ("vkCompileDeferredNV", w_vkCompileDeferredNV as *const () as usize),
        ("vkGetMemoryHostPointerPropertiesEXT", w_vkGetMemoryHostPointerPropertiesEXT as *const () as usize),
        ("vkCmdWriteBufferMarkerAMD", w_vkCmdWriteBufferMarkerAMD as *const () as usize),
        ("vkCmdWriteBufferMarker2AMD", w_vkCmdWriteBufferMarker2AMD as *const () as usize),
        ("vkGetPhysicalDeviceCalibrateableTimeDomainsEXT", w_vkGetPhysicalDeviceCalibrateableTimeDomainsEXT as *const () as usize),
        ("vkGetCalibratedTimestampsEXT", w_vkGetCalibratedTimestampsEXT as *const () as usize),
        ("vkCmdDrawMeshTasksNV", w_vkCmdDrawMeshTasksNV as *const () as usize),
        ("vkCmdDrawMeshTasksIndirectNV", w_vkCmdDrawMeshTasksIndirectNV as *const () as usize),
        ("vkCmdDrawMeshTasksIndirectCountNV", w_vkCmdDrawMeshTasksIndirectCountNV as *const () as usize),
        ("vkCmdSetExclusiveScissorEnableNV", w_vkCmdSetExclusiveScissorEnableNV as *const () as usize),
        ("vkCmdSetExclusiveScissorNV", w_vkCmdSetExclusiveScissorNV as *const () as usize),
        ("vkCmdSetCheckpointNV", w_vkCmdSetCheckpointNV as *const () as usize),
        ("vkGetQueueCheckpointDataNV", w_vkGetQueueCheckpointDataNV as *const () as usize),
        ("vkGetQueueCheckpointData2NV", w_vkGetQueueCheckpointData2NV as *const () as usize),
        ("vkSetSwapchainPresentTimingQueueSizeEXT", w_vkSetSwapchainPresentTimingQueueSizeEXT as *const () as usize),
        ("vkGetSwapchainTimingPropertiesEXT", w_vkGetSwapchainTimingPropertiesEXT as *const () as usize),
        ("vkGetSwapchainTimeDomainPropertiesEXT", w_vkGetSwapchainTimeDomainPropertiesEXT as *const () as usize),
        ("vkGetPastPresentationTimingEXT", w_vkGetPastPresentationTimingEXT as *const () as usize),
        ("vkInitializePerformanceApiINTEL", w_vkInitializePerformanceApiINTEL as *const () as usize),
        ("vkUninitializePerformanceApiINTEL", w_vkUninitializePerformanceApiINTEL as *const () as usize),
        ("vkCmdSetPerformanceMarkerINTEL", w_vkCmdSetPerformanceMarkerINTEL as *const () as usize),
        ("vkCmdSetPerformanceStreamMarkerINTEL", w_vkCmdSetPerformanceStreamMarkerINTEL as *const () as usize),
        ("vkCmdSetPerformanceOverrideINTEL", w_vkCmdSetPerformanceOverrideINTEL as *const () as usize),
        ("vkAcquirePerformanceConfigurationINTEL", w_vkAcquirePerformanceConfigurationINTEL as *const () as usize),
        ("vkReleasePerformanceConfigurationINTEL", w_vkReleasePerformanceConfigurationINTEL as *const () as usize),
        ("vkQueueSetPerformanceConfigurationINTEL", w_vkQueueSetPerformanceConfigurationINTEL as *const () as usize),
        ("vkGetPerformanceParameterINTEL", w_vkGetPerformanceParameterINTEL as *const () as usize),
        ("vkSetLocalDimmingAMD", w_vkSetLocalDimmingAMD as *const () as usize),
        ("vkGetBufferDeviceAddressEXT", w_vkGetBufferDeviceAddressEXT as *const () as usize),
        ("vkGetPhysicalDeviceToolPropertiesEXT", w_vkGetPhysicalDeviceToolPropertiesEXT as *const () as usize),
        ("vkGetPhysicalDeviceCooperativeMatrixPropertiesNV", w_vkGetPhysicalDeviceCooperativeMatrixPropertiesNV as *const () as usize),
        ("vkGetPhysicalDeviceSupportedFramebufferMixedSamplesCombinationsNV", w_vkGetPhysicalDeviceSupportedFramebufferMixedSamplesCombinationsNV as *const () as usize),
        ("vkCreateHeadlessSurfaceEXT", w_vkCreateHeadlessSurfaceEXT as *const () as usize),
        ("vkCmdSetLineStippleEXT", w_vkCmdSetLineStippleEXT as *const () as usize),
        ("vkResetQueryPoolEXT", w_vkResetQueryPoolEXT as *const () as usize),
        ("vkCmdSetCullModeEXT", w_vkCmdSetCullModeEXT as *const () as usize),
        ("vkCmdSetFrontFaceEXT", w_vkCmdSetFrontFaceEXT as *const () as usize),
        ("vkCmdSetPrimitiveTopologyEXT", w_vkCmdSetPrimitiveTopologyEXT as *const () as usize),
        ("vkCmdSetViewportWithCountEXT", w_vkCmdSetViewportWithCountEXT as *const () as usize),
        ("vkCmdSetScissorWithCountEXT", w_vkCmdSetScissorWithCountEXT as *const () as usize),
        ("vkCmdBindVertexBuffers2EXT", w_vkCmdBindVertexBuffers2EXT as *const () as usize),
        ("vkCmdSetDepthTestEnableEXT", w_vkCmdSetDepthTestEnableEXT as *const () as usize),
        ("vkCmdSetDepthWriteEnableEXT", w_vkCmdSetDepthWriteEnableEXT as *const () as usize),
        ("vkCmdSetDepthCompareOpEXT", w_vkCmdSetDepthCompareOpEXT as *const () as usize),
        ("vkCmdSetDepthBoundsTestEnableEXT", w_vkCmdSetDepthBoundsTestEnableEXT as *const () as usize),
        ("vkCmdSetStencilTestEnableEXT", w_vkCmdSetStencilTestEnableEXT as *const () as usize),
        ("vkCmdSetStencilOpEXT", w_vkCmdSetStencilOpEXT as *const () as usize),
        ("vkCopyMemoryToImageEXT", w_vkCopyMemoryToImageEXT as *const () as usize),
        ("vkCopyImageToMemoryEXT", w_vkCopyImageToMemoryEXT as *const () as usize),
        ("vkCopyImageToImageEXT", w_vkCopyImageToImageEXT as *const () as usize),
        ("vkTransitionImageLayoutEXT", w_vkTransitionImageLayoutEXT as *const () as usize),
        ("vkGetImageSubresourceLayout2EXT", w_vkGetImageSubresourceLayout2EXT as *const () as usize),
        ("vkReleaseSwapchainImagesEXT", w_vkReleaseSwapchainImagesEXT as *const () as usize),
        ("vkGetGeneratedCommandsMemoryRequirementsNV", w_vkGetGeneratedCommandsMemoryRequirementsNV as *const () as usize),
        ("vkCmdPreprocessGeneratedCommandsNV", w_vkCmdPreprocessGeneratedCommandsNV as *const () as usize),
        ("vkCmdExecuteGeneratedCommandsNV", w_vkCmdExecuteGeneratedCommandsNV as *const () as usize),
        ("vkCmdBindPipelineShaderGroupNV", w_vkCmdBindPipelineShaderGroupNV as *const () as usize),
        ("vkCreateIndirectCommandsLayoutNV", w_vkCreateIndirectCommandsLayoutNV as *const () as usize),
        ("vkDestroyIndirectCommandsLayoutNV", w_vkDestroyIndirectCommandsLayoutNV as *const () as usize),
        ("vkCmdSetDepthBias2EXT", w_vkCmdSetDepthBias2EXT as *const () as usize),
        ("vkDeviceMemoryReportCallbackEXT", w_vkDeviceMemoryReportCallbackEXT as *const () as usize),
        ("vkAcquireDrmDisplayEXT", w_vkAcquireDrmDisplayEXT as *const () as usize),
        ("vkGetDrmDisplayEXT", w_vkGetDrmDisplayEXT as *const () as usize),
        ("vkCreatePrivateDataSlotEXT", w_vkCreatePrivateDataSlotEXT as *const () as usize),
        ("vkDestroyPrivateDataSlotEXT", w_vkDestroyPrivateDataSlotEXT as *const () as usize),
        ("vkSetPrivateDataEXT", w_vkSetPrivateDataEXT as *const () as usize),
        ("vkGetPrivateDataEXT", w_vkGetPrivateDataEXT as *const () as usize),
        ("vkQueueSetPerfHintQCOM", w_vkQueueSetPerfHintQCOM as *const () as usize),
        ("vkCmdDispatchTileQCOM", w_vkCmdDispatchTileQCOM as *const () as usize),
        ("vkCmdBeginPerTileExecutionQCOM", w_vkCmdBeginPerTileExecutionQCOM as *const () as usize),
        ("vkCmdEndPerTileExecutionQCOM", w_vkCmdEndPerTileExecutionQCOM as *const () as usize),
        ("vkSetLatencySleepModeLegacyNV", w_vkSetLatencySleepModeLegacyNV as *const () as usize),
        ("vkLatencySleepLegacyNV", w_vkLatencySleepLegacyNV as *const () as usize),
        ("vkSetLatencyMarkerLegacyNV", w_vkSetLatencyMarkerLegacyNV as *const () as usize),
        ("vkGetLatencyTimingsLegacyNV", w_vkGetLatencyTimingsLegacyNV as *const () as usize),
        ("vkQueueNotifyOutOfBandLegacyNV", w_vkQueueNotifyOutOfBandLegacyNV as *const () as usize),
        ("vkGetSleepStatusLegacyNV", w_vkGetSleepStatusLegacyNV as *const () as usize),
        ("vkShutdownLatencyDeviceLegacyNV", w_vkShutdownLatencyDeviceLegacyNV as *const () as usize),
        ("vkGetDescriptorSetLayoutSizeEXT", w_vkGetDescriptorSetLayoutSizeEXT as *const () as usize),
        ("vkGetDescriptorSetLayoutBindingOffsetEXT", w_vkGetDescriptorSetLayoutBindingOffsetEXT as *const () as usize),
        ("vkGetDescriptorEXT", w_vkGetDescriptorEXT as *const () as usize),
        ("vkCmdBindDescriptorBuffersEXT", w_vkCmdBindDescriptorBuffersEXT as *const () as usize),
        ("vkCmdSetDescriptorBufferOffsetsEXT", w_vkCmdSetDescriptorBufferOffsetsEXT as *const () as usize),
        ("vkCmdBindDescriptorBufferEmbeddedSamplersEXT", w_vkCmdBindDescriptorBufferEmbeddedSamplersEXT as *const () as usize),
        ("vkGetBufferOpaqueCaptureDescriptorDataEXT", w_vkGetBufferOpaqueCaptureDescriptorDataEXT as *const () as usize),
        ("vkGetImageOpaqueCaptureDescriptorDataEXT", w_vkGetImageOpaqueCaptureDescriptorDataEXT as *const () as usize),
        ("vkGetImageViewOpaqueCaptureDescriptorDataEXT", w_vkGetImageViewOpaqueCaptureDescriptorDataEXT as *const () as usize),
        ("vkGetSamplerOpaqueCaptureDescriptorDataEXT", w_vkGetSamplerOpaqueCaptureDescriptorDataEXT as *const () as usize),
        ("vkGetAccelerationStructureOpaqueCaptureDescriptorDataEXT", w_vkGetAccelerationStructureOpaqueCaptureDescriptorDataEXT as *const () as usize),
        ("vkCmdSetFragmentShadingRateEnumNV", w_vkCmdSetFragmentShadingRateEnumNV as *const () as usize),
        ("vkGetDeviceFaultInfoEXT", w_vkGetDeviceFaultInfoEXT as *const () as usize),
        ("vkCmdSetVertexInputEXT", w_vkCmdSetVertexInputEXT as *const () as usize),
        ("vkGetDeviceSubpassShadingMaxWorkgroupSizeHUAWEI", w_vkGetDeviceSubpassShadingMaxWorkgroupSizeHUAWEI as *const () as usize),
        ("vkCmdSubpassShadingHUAWEI", w_vkCmdSubpassShadingHUAWEI as *const () as usize),
        ("vkCmdBindInvocationMaskHUAWEI", w_vkCmdBindInvocationMaskHUAWEI as *const () as usize),
        ("vkGetMemoryRemoteAddressNV", w_vkGetMemoryRemoteAddressNV as *const () as usize),
        ("vkGetPipelinePropertiesEXT", w_vkGetPipelinePropertiesEXT as *const () as usize),
        ("vkCmdSetPatchControlPointsEXT", w_vkCmdSetPatchControlPointsEXT as *const () as usize),
        ("vkCmdSetRasterizerDiscardEnableEXT", w_vkCmdSetRasterizerDiscardEnableEXT as *const () as usize),
        ("vkCmdSetDepthBiasEnableEXT", w_vkCmdSetDepthBiasEnableEXT as *const () as usize),
        ("vkCmdSetLogicOpEXT", w_vkCmdSetLogicOpEXT as *const () as usize),
        ("vkCmdSetPrimitiveRestartEnableEXT", w_vkCmdSetPrimitiveRestartEnableEXT as *const () as usize),
        ("vkCmdSetColorWriteEnableEXT", w_vkCmdSetColorWriteEnableEXT as *const () as usize),
        ("vkCmdDrawMultiEXT", w_vkCmdDrawMultiEXT as *const () as usize),
        ("vkCmdDrawMultiIndexedEXT", w_vkCmdDrawMultiIndexedEXT as *const () as usize),
        ("vkCreateMicromapEXT", w_vkCreateMicromapEXT as *const () as usize),
        ("vkDestroyMicromapEXT", w_vkDestroyMicromapEXT as *const () as usize),
        ("vkCmdBuildMicromapsEXT", w_vkCmdBuildMicromapsEXT as *const () as usize),
        ("vkBuildMicromapsEXT", w_vkBuildMicromapsEXT as *const () as usize),
        ("vkCopyMicromapEXT", w_vkCopyMicromapEXT as *const () as usize),
        ("vkCopyMicromapToMemoryEXT", w_vkCopyMicromapToMemoryEXT as *const () as usize),
        ("vkCopyMemoryToMicromapEXT", w_vkCopyMemoryToMicromapEXT as *const () as usize),
        ("vkWriteMicromapsPropertiesEXT", w_vkWriteMicromapsPropertiesEXT as *const () as usize),
        ("vkCmdCopyMicromapEXT", w_vkCmdCopyMicromapEXT as *const () as usize),
        ("vkCmdCopyMicromapToMemoryEXT", w_vkCmdCopyMicromapToMemoryEXT as *const () as usize),
        ("vkCmdCopyMemoryToMicromapEXT", w_vkCmdCopyMemoryToMicromapEXT as *const () as usize),
        ("vkCmdWriteMicromapsPropertiesEXT", w_vkCmdWriteMicromapsPropertiesEXT as *const () as usize),
        ("vkGetDeviceMicromapCompatibilityEXT", w_vkGetDeviceMicromapCompatibilityEXT as *const () as usize),
        ("vkGetMicromapBuildSizesEXT", w_vkGetMicromapBuildSizesEXT as *const () as usize),
        ("vkCmdDrawClusterHUAWEI", w_vkCmdDrawClusterHUAWEI as *const () as usize),
        ("vkCmdDrawClusterIndirectHUAWEI", w_vkCmdDrawClusterIndirectHUAWEI as *const () as usize),
        ("vkSetDeviceMemoryPriorityEXT", w_vkSetDeviceMemoryPriorityEXT as *const () as usize),
        ("vkCmdSetDispatchParametersARM", w_vkCmdSetDispatchParametersARM as *const () as usize),
        ("vkGetDescriptorSetLayoutHostMappingInfoVALVE", w_vkGetDescriptorSetLayoutHostMappingInfoVALVE as *const () as usize),
        ("vkGetDescriptorSetHostMappingVALVE", w_vkGetDescriptorSetHostMappingVALVE as *const () as usize),
        ("vkCmdCopyMemoryIndirectNV", w_vkCmdCopyMemoryIndirectNV as *const () as usize),
        ("vkCmdCopyMemoryToImageIndirectNV", w_vkCmdCopyMemoryToImageIndirectNV as *const () as usize),
        ("vkCmdDecompressMemoryNV", w_vkCmdDecompressMemoryNV as *const () as usize),
        ("vkCmdDecompressMemoryIndirectCountNV", w_vkCmdDecompressMemoryIndirectCountNV as *const () as usize),
        ("vkGetPipelineIndirectMemoryRequirementsNV", w_vkGetPipelineIndirectMemoryRequirementsNV as *const () as usize),
        ("vkCmdUpdatePipelineIndirectBufferNV", w_vkCmdUpdatePipelineIndirectBufferNV as *const () as usize),
        ("vkGetPipelineIndirectDeviceAddressNV", w_vkGetPipelineIndirectDeviceAddressNV as *const () as usize),
        ("vkCmdSetDepthClampEnableEXT", w_vkCmdSetDepthClampEnableEXT as *const () as usize),
        ("vkCmdSetPolygonModeEXT", w_vkCmdSetPolygonModeEXT as *const () as usize),
        ("vkCmdSetRasterizationSamplesEXT", w_vkCmdSetRasterizationSamplesEXT as *const () as usize),
        ("vkCmdSetSampleMaskEXT", w_vkCmdSetSampleMaskEXT as *const () as usize),
        ("vkCmdSetAlphaToCoverageEnableEXT", w_vkCmdSetAlphaToCoverageEnableEXT as *const () as usize),
        ("vkCmdSetAlphaToOneEnableEXT", w_vkCmdSetAlphaToOneEnableEXT as *const () as usize),
        ("vkCmdSetLogicOpEnableEXT", w_vkCmdSetLogicOpEnableEXT as *const () as usize),
        ("vkCmdSetColorBlendEnableEXT", w_vkCmdSetColorBlendEnableEXT as *const () as usize),
        ("vkCmdSetColorBlendEquationEXT", w_vkCmdSetColorBlendEquationEXT as *const () as usize),
        ("vkCmdSetColorWriteMaskEXT", w_vkCmdSetColorWriteMaskEXT as *const () as usize),
        ("vkCmdSetTessellationDomainOriginEXT", w_vkCmdSetTessellationDomainOriginEXT as *const () as usize),
        ("vkCmdSetRasterizationStreamEXT", w_vkCmdSetRasterizationStreamEXT as *const () as usize),
        ("vkCmdSetConservativeRasterizationModeEXT", w_vkCmdSetConservativeRasterizationModeEXT as *const () as usize),
        ("vkCmdSetExtraPrimitiveOverestimationSizeEXT", w_vkCmdSetExtraPrimitiveOverestimationSizeEXT as *const () as usize),
        ("vkCmdSetDepthClipEnableEXT", w_vkCmdSetDepthClipEnableEXT as *const () as usize),
        ("vkCmdSetSampleLocationsEnableEXT", w_vkCmdSetSampleLocationsEnableEXT as *const () as usize),
        ("vkCmdSetColorBlendAdvancedEXT", w_vkCmdSetColorBlendAdvancedEXT as *const () as usize),
        ("vkCmdSetProvokingVertexModeEXT", w_vkCmdSetProvokingVertexModeEXT as *const () as usize),
        ("vkCmdSetLineRasterizationModeEXT", w_vkCmdSetLineRasterizationModeEXT as *const () as usize),
        ("vkCmdSetLineStippleEnableEXT", w_vkCmdSetLineStippleEnableEXT as *const () as usize),
        ("vkCmdSetDepthClipNegativeOneToOneEXT", w_vkCmdSetDepthClipNegativeOneToOneEXT as *const () as usize),
        ("vkCmdSetViewportWScalingEnableNV", w_vkCmdSetViewportWScalingEnableNV as *const () as usize),
        ("vkCmdSetViewportSwizzleNV", w_vkCmdSetViewportSwizzleNV as *const () as usize),
        ("vkCmdSetCoverageToColorEnableNV", w_vkCmdSetCoverageToColorEnableNV as *const () as usize),
        ("vkCmdSetCoverageToColorLocationNV", w_vkCmdSetCoverageToColorLocationNV as *const () as usize),
        ("vkCmdSetCoverageModulationModeNV", w_vkCmdSetCoverageModulationModeNV as *const () as usize),
        ("vkCmdSetCoverageModulationTableEnableNV", w_vkCmdSetCoverageModulationTableEnableNV as *const () as usize),
        ("vkCmdSetCoverageModulationTableNV", w_vkCmdSetCoverageModulationTableNV as *const () as usize),
        ("vkCmdSetShadingRateImageEnableNV", w_vkCmdSetShadingRateImageEnableNV as *const () as usize),
        ("vkCmdSetRepresentativeFragmentTestEnableNV", w_vkCmdSetRepresentativeFragmentTestEnableNV as *const () as usize),
        ("vkCmdSetCoverageReductionModeNV", w_vkCmdSetCoverageReductionModeNV as *const () as usize),
        ("vkGetInstanceProcAddrLUNARG", w_vkGetInstanceProcAddrLUNARG as *const () as usize),
        ("vkCreateTensorARM", w_vkCreateTensorARM as *const () as usize),
        ("vkDestroyTensorARM", w_vkDestroyTensorARM as *const () as usize),
        ("vkCreateTensorViewARM", w_vkCreateTensorViewARM as *const () as usize),
        ("vkDestroyTensorViewARM", w_vkDestroyTensorViewARM as *const () as usize),
        ("vkGetTensorMemoryRequirementsARM", w_vkGetTensorMemoryRequirementsARM as *const () as usize),
        ("vkBindTensorMemoryARM", w_vkBindTensorMemoryARM as *const () as usize),
        ("vkGetDeviceTensorMemoryRequirementsARM", w_vkGetDeviceTensorMemoryRequirementsARM as *const () as usize),
        ("vkCmdCopyTensorARM", w_vkCmdCopyTensorARM as *const () as usize),
        ("vkGetPhysicalDeviceExternalTensorPropertiesARM", w_vkGetPhysicalDeviceExternalTensorPropertiesARM as *const () as usize),
        ("vkGetTensorOpaqueCaptureDescriptorDataARM", w_vkGetTensorOpaqueCaptureDescriptorDataARM as *const () as usize),
        ("vkGetTensorViewOpaqueCaptureDescriptorDataARM", w_vkGetTensorViewOpaqueCaptureDescriptorDataARM as *const () as usize),
        ("vkGetShaderModuleIdentifierEXT", w_vkGetShaderModuleIdentifierEXT as *const () as usize),
        ("vkGetShaderModuleCreateInfoIdentifierEXT", w_vkGetShaderModuleCreateInfoIdentifierEXT as *const () as usize),
        ("vkGetPhysicalDeviceOpticalFlowImageFormatsNV", w_vkGetPhysicalDeviceOpticalFlowImageFormatsNV as *const () as usize),
        ("vkCreateOpticalFlowSessionNV", w_vkCreateOpticalFlowSessionNV as *const () as usize),
        ("vkDestroyOpticalFlowSessionNV", w_vkDestroyOpticalFlowSessionNV as *const () as usize),
        ("vkBindOpticalFlowSessionImageNV", w_vkBindOpticalFlowSessionImageNV as *const () as usize),
        ("vkCmdOpticalFlowExecuteNV", w_vkCmdOpticalFlowExecuteNV as *const () as usize),
        ("vkAntiLagUpdateAMD", w_vkAntiLagUpdateAMD as *const () as usize),
        ("vkCreateShadersEXT", w_vkCreateShadersEXT as *const () as usize),
        ("vkDestroyShaderEXT", w_vkDestroyShaderEXT as *const () as usize),
        ("vkGetShaderBinaryDataEXT", w_vkGetShaderBinaryDataEXT as *const () as usize),
        ("vkCmdBindShadersEXT", w_vkCmdBindShadersEXT as *const () as usize),
        ("vkCmdSetDepthClampRangeEXT", w_vkCmdSetDepthClampRangeEXT as *const () as usize),
        ("vkGetFramebufferTilePropertiesQCOM", w_vkGetFramebufferTilePropertiesQCOM as *const () as usize),
        ("vkGetDynamicRenderingTilePropertiesQCOM", w_vkGetDynamicRenderingTilePropertiesQCOM as *const () as usize),
        ("vkGetPhysicalDeviceCooperativeVectorPropertiesNV", w_vkGetPhysicalDeviceCooperativeVectorPropertiesNV as *const () as usize),
        ("vkConvertCooperativeVectorMatrixNV", w_vkConvertCooperativeVectorMatrixNV as *const () as usize),
        ("vkCmdConvertCooperativeVectorMatrixNV", w_vkCmdConvertCooperativeVectorMatrixNV as *const () as usize),
        ("vkSetLatencySleepModeNV", w_vkSetLatencySleepModeNV as *const () as usize),
        ("vkLatencySleepNV", w_vkLatencySleepNV as *const () as usize),
        ("vkSetLatencyMarkerNV", w_vkSetLatencyMarkerNV as *const () as usize),
        ("vkGetLatencyTimingsNV", w_vkGetLatencyTimingsNV as *const () as usize),
        ("vkQueueNotifyOutOfBandNV", w_vkQueueNotifyOutOfBandNV as *const () as usize),
        ("vkCreateDataGraphPipelinesARM", w_vkCreateDataGraphPipelinesARM as *const () as usize),
        ("vkCreateDataGraphPipelineSessionARM", w_vkCreateDataGraphPipelineSessionARM as *const () as usize),
        ("vkGetDataGraphPipelineSessionBindPointRequirementsARM", w_vkGetDataGraphPipelineSessionBindPointRequirementsARM as *const () as usize),
        ("vkGetDataGraphPipelineSessionMemoryRequirementsARM", w_vkGetDataGraphPipelineSessionMemoryRequirementsARM as *const () as usize),
        ("vkBindDataGraphPipelineSessionMemoryARM", w_vkBindDataGraphPipelineSessionMemoryARM as *const () as usize),
        ("vkDestroyDataGraphPipelineSessionARM", w_vkDestroyDataGraphPipelineSessionARM as *const () as usize),
        ("vkCmdDispatchDataGraphARM", w_vkCmdDispatchDataGraphARM as *const () as usize),
        ("vkGetDataGraphPipelineAvailablePropertiesARM", w_vkGetDataGraphPipelineAvailablePropertiesARM as *const () as usize),
        ("vkGetDataGraphPipelinePropertiesARM", w_vkGetDataGraphPipelinePropertiesARM as *const () as usize),
        ("vkGetPhysicalDeviceQueueFamilyDataGraphPropertiesARM", w_vkGetPhysicalDeviceQueueFamilyDataGraphPropertiesARM as *const () as usize),
        ("vkGetPhysicalDeviceQueueFamilyDataGraphProcessingEnginePropertiesARM", w_vkGetPhysicalDeviceQueueFamilyDataGraphProcessingEnginePropertiesARM as *const () as usize),
        ("vkGetPhysicalDeviceQueueFamilyDataGraphEngineOperationPropertiesARM", w_vkGetPhysicalDeviceQueueFamilyDataGraphEngineOperationPropertiesARM as *const () as usize),
        ("vkCmdSetAttachmentFeedbackLoopEnableEXT", w_vkCmdSetAttachmentFeedbackLoopEnableEXT as *const () as usize),
        ("vkCmdBindTileMemoryQCOM", w_vkCmdBindTileMemoryQCOM as *const () as usize),
        ("vkCmdDecompressMemoryEXT", w_vkCmdDecompressMemoryEXT as *const () as usize),
        ("vkCmdDecompressMemoryIndirectCountEXT", w_vkCmdDecompressMemoryIndirectCountEXT as *const () as usize),
        ("vkCreateExternalComputeQueueNV", w_vkCreateExternalComputeQueueNV as *const () as usize),
        ("vkDestroyExternalComputeQueueNV", w_vkDestroyExternalComputeQueueNV as *const () as usize),
        ("vkGetExternalComputeQueueDataNV", w_vkGetExternalComputeQueueDataNV as *const () as usize),
        ("vkGetClusterAccelerationStructureBuildSizesNV", w_vkGetClusterAccelerationStructureBuildSizesNV as *const () as usize),
        ("vkCmdBuildClusterAccelerationStructureIndirectNV", w_vkCmdBuildClusterAccelerationStructureIndirectNV as *const () as usize),
        ("vkGetPartitionedAccelerationStructuresBuildSizesNV", w_vkGetPartitionedAccelerationStructuresBuildSizesNV as *const () as usize),
        ("vkCmdBuildPartitionedAccelerationStructuresNV", w_vkCmdBuildPartitionedAccelerationStructuresNV as *const () as usize),
        ("vkGetGeneratedCommandsMemoryRequirementsEXT", w_vkGetGeneratedCommandsMemoryRequirementsEXT as *const () as usize),
        ("vkCmdPreprocessGeneratedCommandsEXT", w_vkCmdPreprocessGeneratedCommandsEXT as *const () as usize),
        ("vkCmdExecuteGeneratedCommandsEXT", w_vkCmdExecuteGeneratedCommandsEXT as *const () as usize),
        ("vkCreateIndirectCommandsLayoutEXT", w_vkCreateIndirectCommandsLayoutEXT as *const () as usize),
        ("vkDestroyIndirectCommandsLayoutEXT", w_vkDestroyIndirectCommandsLayoutEXT as *const () as usize),
        ("vkCreateIndirectExecutionSetEXT", w_vkCreateIndirectExecutionSetEXT as *const () as usize),
        ("vkDestroyIndirectExecutionSetEXT", w_vkDestroyIndirectExecutionSetEXT as *const () as usize),
        ("vkUpdateIndirectExecutionSetPipelineEXT", w_vkUpdateIndirectExecutionSetPipelineEXT as *const () as usize),
        ("vkUpdateIndirectExecutionSetShaderEXT", w_vkUpdateIndirectExecutionSetShaderEXT as *const () as usize),
        ("vkGetPhysicalDeviceCooperativeMatrixFlexibleDimensionsPropertiesNV", w_vkGetPhysicalDeviceCooperativeMatrixFlexibleDimensionsPropertiesNV as *const () as usize),
        ("vkEnumeratePhysicalDeviceQueueFamilyPerformanceCountersByRegionARM", w_vkEnumeratePhysicalDeviceQueueFamilyPerformanceCountersByRegionARM as *const () as usize),
        ("vkEnumeratePhysicalDeviceShaderInstrumentationMetricsARM", w_vkEnumeratePhysicalDeviceShaderInstrumentationMetricsARM as *const () as usize),
        ("vkCreateShaderInstrumentationARM", w_vkCreateShaderInstrumentationARM as *const () as usize),
        ("vkDestroyShaderInstrumentationARM", w_vkDestroyShaderInstrumentationARM as *const () as usize),
        ("vkCmdBeginShaderInstrumentationARM", w_vkCmdBeginShaderInstrumentationARM as *const () as usize),
        ("vkCmdEndShaderInstrumentationARM", w_vkCmdEndShaderInstrumentationARM as *const () as usize),
        ("vkGetShaderInstrumentationValuesARM", w_vkGetShaderInstrumentationValuesARM as *const () as usize),
        ("vkClearShaderInstrumentationMetricsARM", w_vkClearShaderInstrumentationMetricsARM as *const () as usize),
        ("vkCmdEndRendering2EXT", w_vkCmdEndRendering2EXT as *const () as usize),
        ("vkCmdBeginCustomResolveEXT", w_vkCmdBeginCustomResolveEXT as *const () as usize),
        ("vkGetPhysicalDeviceQueueFamilyDataGraphOpticalFlowImageFormatsARM", w_vkGetPhysicalDeviceQueueFamilyDataGraphOpticalFlowImageFormatsARM as *const () as usize),
        ("vkCmdSetComputeOccupancyPriorityNV", w_vkCmdSetComputeOccupancyPriorityNV as *const () as usize),
        ("vkGetPhysicalDeviceCooperativeMatrixProperties2EXT", w_vkGetPhysicalDeviceCooperativeMatrixProperties2EXT as *const () as usize),
        ("vkCmdSetPrimitiveRestartIndexEXT", w_vkCmdSetPrimitiveRestartIndexEXT as *const () as usize),
        ("vkCreateAccelerationStructureKHR", w_vkCreateAccelerationStructureKHR as *const () as usize),
        ("vkDestroyAccelerationStructureKHR", w_vkDestroyAccelerationStructureKHR as *const () as usize),
        ("vkCmdBuildAccelerationStructuresKHR", w_vkCmdBuildAccelerationStructuresKHR as *const () as usize),
        ("vkCmdBuildAccelerationStructuresIndirectKHR", w_vkCmdBuildAccelerationStructuresIndirectKHR as *const () as usize),
        ("vkBuildAccelerationStructuresKHR", w_vkBuildAccelerationStructuresKHR as *const () as usize),
        ("vkCopyAccelerationStructureKHR", w_vkCopyAccelerationStructureKHR as *const () as usize),
        ("vkCopyAccelerationStructureToMemoryKHR", w_vkCopyAccelerationStructureToMemoryKHR as *const () as usize),
        ("vkCopyMemoryToAccelerationStructureKHR", w_vkCopyMemoryToAccelerationStructureKHR as *const () as usize),
        ("vkWriteAccelerationStructuresPropertiesKHR", w_vkWriteAccelerationStructuresPropertiesKHR as *const () as usize),
        ("vkCmdCopyAccelerationStructureKHR", w_vkCmdCopyAccelerationStructureKHR as *const () as usize),
        ("vkCmdCopyAccelerationStructureToMemoryKHR", w_vkCmdCopyAccelerationStructureToMemoryKHR as *const () as usize),
        ("vkCmdCopyMemoryToAccelerationStructureKHR", w_vkCmdCopyMemoryToAccelerationStructureKHR as *const () as usize),
        ("vkGetAccelerationStructureDeviceAddressKHR", w_vkGetAccelerationStructureDeviceAddressKHR as *const () as usize),
        ("vkCmdWriteAccelerationStructuresPropertiesKHR", w_vkCmdWriteAccelerationStructuresPropertiesKHR as *const () as usize),
        ("vkGetDeviceAccelerationStructureCompatibilityKHR", w_vkGetDeviceAccelerationStructureCompatibilityKHR as *const () as usize),
        ("vkGetAccelerationStructureBuildSizesKHR", w_vkGetAccelerationStructureBuildSizesKHR as *const () as usize),
        ("vkCmdTraceRaysKHR", w_vkCmdTraceRaysKHR as *const () as usize),
        ("vkCreateRayTracingPipelinesKHR", w_vkCreateRayTracingPipelinesKHR as *const () as usize),
        ("vkGetRayTracingCaptureReplayShaderGroupHandlesKHR", w_vkGetRayTracingCaptureReplayShaderGroupHandlesKHR as *const () as usize),
        ("vkCmdTraceRaysIndirectKHR", w_vkCmdTraceRaysIndirectKHR as *const () as usize),
        ("vkGetRayTracingShaderGroupStackSizeKHR", w_vkGetRayTracingShaderGroupStackSizeKHR as *const () as usize),
        ("vkCmdSetRayTracingPipelineStackSizeKHR", w_vkCmdSetRayTracingPipelineStackSizeKHR as *const () as usize),
        ("vkCmdDrawMeshTasksEXT", w_vkCmdDrawMeshTasksEXT as *const () as usize),
        ("vkCmdDrawMeshTasksIndirectEXT", w_vkCmdDrawMeshTasksIndirectEXT as *const () as usize),
        ("vkCmdDrawMeshTasksIndirectCountEXT", w_vkCmdDrawMeshTasksIndirectCountEXT as *const () as usize),
    ]
}
