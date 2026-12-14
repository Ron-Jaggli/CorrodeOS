//! Modular Rust translation registry: each Windows DLL or subsystem is a
//! self-contained `Translation` implementation, plus external `.so` Rust
//! plugins loaded via `plugin.rs`.

use std::collections::{HashMap, HashSet};
use std::sync::{OnceLock, RwLock};

use crate::{audio, cxxrt, gdi, gfx, input, k32, libc, msvcrt, net, process, registry, shell, stdio, user, winextra};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Core,
    Windowing,
    Graphics3D,
    Audio,
    Input,
    Network,
    System,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Core => "Core",
            Category::Windowing => "Windowing",
            Category::Graphics3D => "Graphics3D",
            Category::Audio => "Audio",
            Category::Input => "Input",
            Category::Network => "Network",
            Category::System => "System",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Export {
    pub dll: String,
    pub name: String,
    pub ordinal: Option<u16>,
    pub address: usize,
}

impl Export {
    pub fn named(dll: &str, name: &str, address: usize) -> Self {
        Self {
            dll: dll.to_string(),
            name: name.to_string(),
            ordinal: None,
            address,
        }
    }

    pub fn with_ordinal(dll: &str, name: &str, ordinal: u16, address: usize) -> Self {
        Self {
            dll: dll.to_string(),
            name: name.to_string(),
            ordinal: Some(ordinal),
            address,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TranslationSummary {
    pub id: String,
    pub category: Category,
    pub description: String,
    pub dlls: Vec<String>,
    pub export_count: usize,
    pub source: String,
    pub enabled: bool,
}

pub trait Translation: Send + Sync {
    fn id(&self) -> &str;
    fn description(&self) -> &str;
    fn category(&self) -> Category;
    fn source(&self) -> &str {
        "built-in"
    }
    fn dlls(&self) -> Vec<&str>;
    fn matches_dll(&self, dll_lower: &str) -> bool {
        self.dlls().iter().any(|d| d.eq_ignore_ascii_case(dll_lower))
    }
    fn exports(&self) -> Vec<Export>;
    fn resolve_dynamic(&self, _dll_lower: &str, _name: &str) -> Option<usize> {
        None
    }
    fn shutdown(&self) {}
}

pub struct TranslationRegistry {
    items: Vec<Box<dyn Translation>>,
    disabled: HashSet<String>,
    by_name: HashMap<(String, String), usize>,
    by_ordinal: HashMap<(String, u16), usize>,
    cached_exports: Vec<Vec<Export>>,
}

impl TranslationRegistry {
    pub fn empty() -> Self {
        Self {
            items: Vec::new(),
            disabled: HashSet::new(),
            by_name: HashMap::new(),
            by_ordinal: HashMap::new(),
            cached_exports: Vec::new(),
        }
    }

    pub fn new_with_builtins() -> Self {
        let mut reg = Self::empty();
        reg.items.push(Box::new(Kernel32Translation));
        reg.items.push(Box::new(MsvcrtTranslation));
        reg.items.push(Box::new(cxxrt::CxxRtTranslation));
        reg.items.push(Box::new(User32Translation));
        reg.items.push(Box::new(Gdi32Translation));
        gfx::push_translations(&mut reg.items);
        reg.items.push(Box::new(registry::AdvapiTranslation));
        reg.items.push(Box::new(net::WinsockTranslation));
        reg.items.push(Box::new(audio::AudioTranslation));
        reg.items.push(Box::new(input::InputTranslation));
        reg.items.push(Box::new(shell::ShellTranslation));
        reg.items.push(Box::new(winextra::WinExtraTranslation));
        reg.rebuild_index();
        reg
    }

    #[allow(dead_code)]
    pub fn register_builtin(&mut self, translation: Box<dyn Translation>) {
        self.items.push(translation);
        self.rebuild_index();
    }

    /// Plugins are inserted ahead of built-ins so they override built-in exports cleanly.
    pub fn register_plugin(&mut self, translation: Box<dyn Translation>) {
        self.items.insert(0, translation);
        self.rebuild_index();
    }

    pub fn disable(&mut self, id: &str) {
        self.disabled.insert(id.to_ascii_lowercase());
        self.rebuild_index();
    }

    fn is_enabled(&self, t: &dyn Translation) -> bool {
        !self.disabled.contains(&t.id().to_ascii_lowercase())
    }

    pub fn rebuild_index(&mut self) {
        self.by_name.clear();
        self.by_ordinal.clear();
        self.cached_exports.clear();
        self.cached_exports.reserve(self.items.len());
        self.by_name.reserve(1024);
        for item in &self.items {
            let exps = item.exports();
            if self.is_enabled(item.as_ref()) {
                for exp in &exps {
                    let dll_lower = exp.dll.to_ascii_lowercase();
                    if !exp.name.is_empty() {
                        self.by_name
                            .entry((dll_lower.clone(), exp.name.clone()))
                            .or_insert(exp.address);
                    }
                    if let Some(ord) = exp.ordinal {
                        self.by_ordinal.entry((dll_lower, ord)).or_insert(exp.address);
                    }
                }
            }
            self.cached_exports.push(exps);
        }
    }

    pub fn handles_dll(&self, dll: &str) -> bool {
        let lower = normalize_dll_name(dll);
        self.items
            .iter()
            .any(|t| self.is_enabled(t.as_ref()) && t.matches_dll(&lower))
    }

    pub fn canonical_dll(&self, dll: &str) -> Option<String> {
        let lower = normalize_dll_name(dll);
        for item in &self.items {
            if self.is_enabled(item.as_ref()) && item.matches_dll(&lower) {
                if let Some(first) = item.dlls().into_iter().next() {
                    return Some(first.to_ascii_lowercase());
                }
            }
        }
        None
    }

    pub fn resolve_name(&self, dll: &str, name: &str) -> Option<usize> {
        let lower = normalize_dll_name(dll);
        if let Some(&addr) = self.by_name.get(&(lower.clone(), name.to_string())) {
            return Some(addr);
        }
        for item in &self.items {
            if !self.is_enabled(item.as_ref()) || !item.matches_dll(&lower) {
                continue;
            }
            for cand in item.dlls() {
                if let Some(&addr) = self.by_name.get(&(cand.to_ascii_lowercase(), name.to_string())) {
                    return Some(addr);
                }
            }
            if let Some(addr) = item.resolve_dynamic(&lower, name) {
                return Some(addr);
            }
        }
        None
    }

    pub fn resolve_ordinal(&self, dll: &str, ordinal: u16) -> Option<usize> {
        let lower = normalize_dll_name(dll);
        if let Some(&addr) = self.by_ordinal.get(&(lower.clone(), ordinal)) {
            return Some(addr);
        }
        for item in &self.items {
            if !self.is_enabled(item.as_ref()) || !item.matches_dll(&lower) {
                continue;
            }
            for cand in item.dlls() {
                if let Some(&addr) = self.by_ordinal.get(&(cand.to_ascii_lowercase(), ordinal)) {
                    return Some(addr);
                }
            }
        }
        None
    }

    pub fn all_exports(&self) -> Vec<(String, String, usize)> {
        let mut out = Vec::new();
        for (item, exps) in self.items.iter().zip(&self.cached_exports) {
            if !self.is_enabled(item.as_ref()) {
                continue;
            }
            for exp in exps {
                if !exp.name.is_empty() {
                    out.push((exp.dll.clone(), exp.name.clone(), exp.address));
                }
            }
        }
        out
    }

    pub fn exports_for(&self, filter: &str) -> Vec<(String, String, usize)> {
        let filter_lower = filter.to_ascii_lowercase();
        let filter_dll = normalize_dll_name(filter);
        let mut out = Vec::new();
        for (item, exps) in self.items.iter().zip(&self.cached_exports) {
            if !self.is_enabled(item.as_ref()) {
                continue;
            }
            let match_item = item.id().eq_ignore_ascii_case(&filter_lower) || item.matches_dll(&filter_dll);
            for exp in exps {
                if !exp.name.is_empty()
                    && (match_item
                        || exp.dll.eq_ignore_ascii_case(&filter_lower)
                        || normalize_dll_name(&exp.dll) == filter_dll)
                {
                    out.push((exp.dll.clone(), exp.name.clone(), exp.address));
                }
            }
        }
        out
    }

    pub fn summaries(&self) -> Vec<TranslationSummary> {
        self.items
            .iter()
            .zip(&self.cached_exports)
            .map(|(item, exps)| TranslationSummary {
                id: item.id().to_string(),
                category: item.category(),
                description: item.description().to_string(),
                dlls: item.dlls().into_iter().map(String::from).collect(),
                export_count: exps.len(),
                source: item.source().to_string(),
                enabled: self.is_enabled(item.as_ref()),
            })
            .collect()
    }

    pub fn shutdown_all(&self) {
        for item in &self.items {
            if self.is_enabled(item.as_ref()) {
                item.shutdown();
            }
        }
    }
}

pub fn normalize_dll_name(dll: &str) -> String {
    let base = dll.rsplit(['\\', '/']).next().unwrap_or(dll).to_ascii_lowercase();
    if base.ends_with(".dll") || base.ends_with(".drv") || base.ends_with(".exe") {
        base
    } else {
        format!("{base}.dll")
    }
}

static REGISTRY: OnceLock<RwLock<TranslationRegistry>> = OnceLock::new();

pub fn registry() -> &'static RwLock<TranslationRegistry> {
    REGISTRY.get_or_init(|| RwLock::new(TranslationRegistry::new_with_builtins()))
}

// ---------------------------------------------------------------- core built-ins

struct Kernel32Translation;

impl Translation for Kernel32Translation {
    fn id(&self) -> &str {
        "kernel32"
    }

    fn description(&self) -> &str {
        "Win32 core: files, console, heap, threads, sync, TLS, virtual memory, modules, VEH"
    }

    fn category(&self) -> Category {
        Category::Core
    }

    fn dlls(&self) -> Vec<&str> {
        vec!["kernel32.dll", "kernelbase.dll"]
    }

    fn matches_dll(&self, dll_lower: &str) -> bool {
        dll_lower == "kernel32.dll"
            || dll_lower == "kernelbase.dll"
            || dll_lower.starts_with("api-ms-win-core-")
    }

    fn exports(&self) -> Vec<Export> {
        let mut out = Vec::new();
        let mut add = |name: &str, addr: usize| out.push(Export::named("kernel32.dll", name, addr));
        add("GetStdHandle", k32::get_std_handle as *const () as usize);
        add("WriteFile", k32::write_file as *const () as usize);
        add("ExitProcess", k32::exit_process as *const () as usize);
        add("CreateFileW", k32::create_file_w as *const () as usize);
        add("CreateFileA", k32::create_file_a as *const () as usize);
        add("ReadFile", k32::read_file as *const () as usize);
        add("GetFileSize", k32::get_file_size as *const () as usize);
        add("GetFileSizeEx", k32::get_file_size_ex as *const () as usize);
        add("SetEndOfFile", k32::set_end_of_file as *const () as usize);
        add("GetFileTime", k32::get_file_time as *const () as usize);
        add("GetFileInformationByHandle", k32::get_file_information_by_handle as *const () as usize);
        add("CloseHandle", k32::close_handle as *const () as usize);
        add("DuplicateHandle", k32::duplicate_handle as *const () as usize);
        add("CreatePipe", k32::create_pipe as *const () as usize);
        add("CreateFileMappingW", k32::create_file_mapping_w as *const () as usize);
        add("CreateFileMappingA", k32::create_file_mapping_a as *const () as usize);
        add("MapViewOfFile", k32::map_view_of_file as *const () as usize);
        add("MapViewOfFileEx", k32::map_view_of_file_ex as *const () as usize);
        add("UnmapViewOfFile", k32::unmap_view_of_file as *const () as usize);
        add("GetLastError", k32::get_last_error as *const () as usize);
        add("SetLastError", k32::set_last_error as *const () as usize);
        add("FindFirstFileW", k32::find_first_file_w as *const () as usize);
        add("FindFirstFileExW", k32::find_first_file_ex_w as *const () as usize);
        add("FindFirstFileA", k32::find_first_file_a as *const () as usize);
        add("FindNextFileW", k32::find_next_file_w as *const () as usize);
        add("FindNextFileA", k32::find_next_file_a as *const () as usize);
        add("FindClose", k32::find_close as *const () as usize);
        add("GetCurrentDirectoryW", k32::get_current_directory_w as *const () as usize);
        add("GetCurrentDirectoryA", k32::get_current_directory_a as *const () as usize);
        add("SetCurrentDirectoryW", k32::set_current_directory_w as *const () as usize);
        add("SetCurrentDirectoryA", k32::set_current_directory_a as *const () as usize);
        add("GetFullPathNameW", k32::get_full_path_name_w as *const () as usize);
        add("GetFullPathNameA", k32::get_full_path_name_a as *const () as usize);
        add("GetTempPathW", k32::get_temp_path_w as *const () as usize);
        add("GetTempPathA", k32::get_temp_path_a as *const () as usize);
        add("GetCommandLineW", k32::get_command_line_w as *const () as usize);
        add("GetCommandLineA", k32::get_command_line_a as *const () as usize);
        add("GetProcessHeap", process::get_process_heap as *const () as usize);
        add("HeapCreate", process::heap_create as *const () as usize);
        add("HeapDestroy", process::heap_destroy as *const () as usize);
        add("HeapAlloc", process::heap_alloc as *const () as usize);
        add("HeapFree", process::heap_free as *const () as usize);
        add("HeapReAlloc", process::heap_re_alloc as *const () as usize);
        add("HeapSize", process::heap_size as *const () as usize);
        add("LocalAlloc", process::local_alloc as *const () as usize);
        add("LocalFree", process::local_free as *const () as usize);
        add("GlobalAlloc", process::global_alloc as *const () as usize);
        add("GlobalFree", process::global_free as *const () as usize);
        add("GlobalLock", process::global_lock as *const () as usize);
        add("GlobalUnlock", process::global_unlock as *const () as usize);
        add("GlobalSize", process::global_size as *const () as usize);
        add("TlsAlloc", process::tls_alloc as *const () as usize);
        add("TlsGetValue", process::tls_get_value as *const () as usize);
        add("TlsSetValue", process::tls_set_value as *const () as usize);
        add("TlsFree", process::tls_free as *const () as usize);
        add("FlsAlloc", process::fls_alloc as *const () as usize);
        add("FlsGetValue", process::fls_get_value as *const () as usize);
        add("FlsSetValue", process::fls_set_value as *const () as usize);
        add("FlsFree", process::fls_free as *const () as usize);
        add("InitializeCriticalSection", process::initialize_critical_section as *const () as usize);
        add("InitializeCriticalSectionAndSpinCount", process::initialize_critical_section_and_spin_count as *const () as usize);
        add("InitializeCriticalSectionEx", process::initialize_critical_section_ex as *const () as usize);
        add("EnterCriticalSection", process::enter_critical_section as *const () as usize);
        add("TryEnterCriticalSection", process::try_enter_critical_section as *const () as usize);
        add("LeaveCriticalSection", process::leave_critical_section as *const () as usize);
        add("DeleteCriticalSection", process::delete_critical_section as *const () as usize);
        add("InitializeSRWLock", process::initialize_srw_lock as *const () as usize);
        add("AcquireSRWLockExclusive", process::acquire_srw_lock_exclusive as *const () as usize);
        add("ReleaseSRWLockExclusive", process::release_srw_lock_exclusive as *const () as usize);
        add("AcquireSRWLockShared", process::acquire_srw_lock_shared as *const () as usize);
        add("ReleaseSRWLockShared", process::release_srw_lock_shared as *const () as usize);
        add("TryAcquireSRWLockExclusive", process::try_acquire_srw_lock_exclusive as *const () as usize);
        add("TryAcquireSRWLockShared", process::try_acquire_srw_lock_shared as *const () as usize);
        add("InitializeConditionVariable", process::initialize_condition_variable as *const () as usize);
        add("SleepConditionVariableCS", process::sleep_condition_variable_cs as *const () as usize);
        add("SleepConditionVariableSRW", process::sleep_condition_variable_srw as *const () as usize);
        add("WakeConditionVariable", process::wake_condition_variable as *const () as usize);
        add("WakeAllConditionVariable", process::wake_all_condition_variable as *const () as usize);
        add("InitOnceExecuteOnce", process::init_once_execute_once as *const () as usize);
        add("CreateThread", process::create_thread as *const () as usize);
        add("ExitThread", process::exit_thread as *const () as usize);
        add("GetCurrentThread", process::get_current_thread as *const () as usize);
        add("GetExitCodeThread", process::get_exit_code_thread as *const () as usize);
        add("ResumeThread", process::resume_thread as *const () as usize);
        add("SuspendThread", process::suspend_thread as *const () as usize);
        add("SwitchToThread", process::switch_to_thread as *const () as usize);
        add("SetThreadPriority", process::set_thread_priority as *const () as usize);
        add("GetThreadPriority", process::get_thread_priority as *const () as usize);
        add("CreateEventW", process::create_event_w as *const () as usize);
        add("CreateEventA", process::create_event_a as *const () as usize);
        add("SetEvent", process::set_event as *const () as usize);
        add("ResetEvent", process::reset_event as *const () as usize);
        add("PulseEvent", process::pulse_event as *const () as usize);
        add("CreateMutexW", process::create_mutex_w as *const () as usize);
        add("CreateMutexA", process::create_mutex_a as *const () as usize);
        add("ReleaseMutex", process::release_mutex as *const () as usize);
        add("CreateSemaphoreW", process::create_semaphore_w as *const () as usize);
        add("CreateSemaphoreA", process::create_semaphore_a as *const () as usize);
        add("ReleaseSemaphore", process::release_semaphore as *const () as usize);
        add("WaitForSingleObject", process::wait_for_single_object as *const () as usize);
        add("WaitForSingleObjectEx", process::wait_for_single_object_ex as *const () as usize);
        add("WaitForMultipleObjects", process::wait_for_multiple_objects as *const () as usize);
        add("WaitForMultipleObjectsEx", process::wait_for_multiple_objects_ex as *const () as usize);
        add("GetStartupInfoA", process::get_startup_info_a as *const () as usize);
        add("GetStartupInfoW", process::get_startup_info_w as *const () as usize);
        add("SetUnhandledExceptionFilter", process::set_unhandled_exception_filter as *const () as usize);
        add("AddVectoredExceptionHandler", process::add_vectored_exception_handler as *const () as usize);
        add("RemoveVectoredExceptionHandler", process::remove_vectored_exception_handler as *const () as usize);
        add("RaiseException", process::raise_exception as *const () as usize);
        add("IsDebuggerPresent", process::is_debugger_present as *const () as usize);
        add("OutputDebugStringA", process::output_debug_string_a as *const () as usize);
        add("OutputDebugStringW", process::output_debug_string_w as *const () as usize);
        add("EncodePointer", process::encode_pointer as *const () as usize);
        add("DecodePointer", process::decode_pointer as *const () as usize);
        add("GetSystemInfo", process::get_system_info as *const () as usize);
        add("GetNativeSystemInfo", process::get_system_info as *const () as usize);
        add("GlobalMemoryStatusEx", process::global_memory_status_ex as *const () as usize);
        add("GetVersion", process::get_version as *const () as usize);
        add("GetVersionExW", process::get_version_ex_w as *const () as usize);
        add("GetVersionExA", process::get_version_ex_a as *const () as usize);
        add("IsProcessorFeaturePresent", process::is_processor_feature_present as *const () as usize);
        add("GetProcessAffinityMask", process::get_process_affinity_mask as *const () as usize);
        add("VirtualQuery", process::virtual_query as *const () as usize);
        add("VirtualProtect", process::virtual_protect as *const () as usize);
        add("Sleep", process::sleep as *const () as usize);
        add("SleepEx", process::sleep_ex as *const () as usize);
        add("QueryPerformanceCounter", process::query_performance_counter as *const () as usize);
        add("QueryPerformanceFrequency", process::query_performance_frequency as *const () as usize);
        add("GetSystemTime", process::get_system_time as *const () as usize);
        add("GetLocalTime", process::get_local_time as *const () as usize);
        add("SystemTimeToFileTime", process::system_time_to_file_time as *const () as usize);
        add("FileTimeToSystemTime", process::file_time_to_system_time as *const () as usize);
        add("GetTimeZoneInformation", process::get_time_zone_information as *const () as usize);
        add("GetACP", process::get_acp as *const () as usize);
        add("IsDBCSLeadByteEx", process::is_dbcs_lead_byte_ex as *const () as usize);
        add("MultiByteToWideChar", process::multi_byte_to_wide_char as *const () as usize);
        add("WideCharToMultiByte", process::wide_char_to_multi_byte as *const () as usize);
        add("GetModuleHandleW", k32::get_module_handle_w as *const () as usize);
        add("GetModuleHandleA", k32::get_module_handle_a as *const () as usize);
        add("GetModuleHandleExW", k32::get_module_handle_ex_w as *const () as usize);
        add("GetModuleHandleExA", k32::get_module_handle_ex_a as *const () as usize);
        add("LoadLibraryW", k32::load_library_w as *const () as usize);
        add("LoadLibraryA", k32::load_library_a as *const () as usize);
        add("LoadLibraryExW", k32::load_library_ex_w as *const () as usize);
        add("LoadLibraryExA", k32::load_library_ex_a as *const () as usize);
        add("FreeLibrary", k32::free_library as *const () as usize);
        add("GetProcAddress", k32::get_proc_address as *const () as usize);
        add("GetModuleFileNameW", k32::get_module_file_name_w as *const () as usize);
        add("GetModuleFileNameA", k32::get_module_file_name_a as *const () as usize);
        add("GetEnvironmentVariableW", k32::get_environment_variable_w as *const () as usize);
        add("GetEnvironmentVariableA", k32::get_environment_variable_a as *const () as usize);
        add("SetEnvironmentVariableW", k32::set_environment_variable_w as *const () as usize);
        add("SetEnvironmentVariableA", k32::set_environment_variable_a as *const () as usize);
        add("GetEnvironmentStringsW", k32::get_environment_strings_w as *const () as usize);
        add("GetEnvironmentStringsA", k32::get_environment_strings_a as *const () as usize);
        add("FreeEnvironmentStringsW", k32::free_environment_strings_w as *const () as usize);
        add("FreeEnvironmentStringsA", k32::free_environment_strings_a as *const () as usize);
        add("GetFileType", k32::get_file_type as *const () as usize);
        add("GetSystemTimeAsFileTime", k32::get_system_time_as_file_time as *const () as usize);
        add("SetFilePointer", k32::set_file_pointer as *const () as usize);
        add("SetFilePointerEx", k32::set_file_pointer_ex as *const () as usize);
        add("FlushFileBuffers", k32::flush_file_buffers as *const () as usize);
        add("DeleteFileW", k32::delete_file_w as *const () as usize);
        add("DeleteFileA", k32::delete_file_a as *const () as usize);
        add("CreateDirectoryW", k32::create_directory_w as *const () as usize);
        add("CreateDirectoryA", k32::create_directory_a as *const () as usize);
        add("RemoveDirectoryW", k32::remove_directory_w as *const () as usize);
        add("RemoveDirectoryA", k32::remove_directory_a as *const () as usize);
        add("MoveFileW", k32::move_file_w as *const () as usize);
        add("MoveFileA", k32::move_file_a as *const () as usize);
        add("MoveFileExW", k32::move_file_ex_w as *const () as usize);
        add("MoveFileExA", k32::move_file_ex_a as *const () as usize);
        add("CopyFileW", k32::copy_file_w as *const () as usize);
        add("CopyFileA", k32::copy_file_a as *const () as usize);
        add("GetFileAttributesW", k32::get_file_attributes_w as *const () as usize);
        add("GetFileAttributesA", k32::get_file_attributes_a as *const () as usize);
        add("SetFileAttributesW", k32::set_file_attributes_w as *const () as usize);
        add("SetFileAttributesA", k32::set_file_attributes_a as *const () as usize);
        add("GetFileAttributesExW", k32::get_file_attributes_ex_w as *const () as usize);
        add("GetFileAttributesExA", k32::get_file_attributes_ex_a as *const () as usize);
        add("FormatMessageW", k32::format_message_w as *const () as usize);
        add("FormatMessageA", k32::format_message_a as *const () as usize);
        add("GetConsoleMode", k32::get_console_mode as *const () as usize);
        add("SetConsoleMode", k32::set_console_mode as *const () as usize);
        add("GetConsoleCP", process::get_console_cp as *const () as usize);
        add("GetConsoleOutputCP", process::get_console_cp as *const () as usize);
        add("SetConsoleCP", process::set_console_cp as *const () as usize);
        add("SetConsoleOutputCP", process::set_console_cp as *const () as usize);
        add("WriteConsoleW", k32::write_console_w as *const () as usize);
        add("WriteConsoleA", k32::write_console_a as *const () as usize);
        add("ReadConsoleW", k32::read_console_w as *const () as usize);
        add("ReadConsoleA", k32::read_console_a as *const () as usize);
        add("GetConsoleScreenBufferInfo", k32::get_console_screen_buffer_info as *const () as usize);
        add("SetConsoleTextAttribute", k32::set_console_text_attribute as *const () as usize);
        add("SetConsoleTitleW", k32::set_console_title_w as *const () as usize);
        add("SetConsoleTitleA", k32::set_console_title_a as *const () as usize);
        add("AllocConsole", k32::alloc_console as *const () as usize);
        add("FreeConsole", k32::free_console as *const () as usize);
        add("GetCurrentProcessId", process::get_current_process_id as *const () as usize);
        add("GetCurrentThreadId", process::get_current_thread_id as *const () as usize);
        add("GetTickCount", process::get_tick_count as *const () as usize);
        add("GetTickCount64", process::get_tick_count64 as *const () as usize);
        add("SetConsoleCtrlHandler", process::set_console_ctrl_handler as *const () as usize);
        add("VirtualAlloc", process::virtual_alloc as *const () as usize);
        add("VirtualFree", process::virtual_free as *const () as usize);
        add("TerminateProcess", k32::terminate_process as *const () as usize);
        add("GetCurrentProcess", k32::get_current_process as *const () as usize);
        add("OpenProcess", k32::open_process as *const () as usize);
        add("GetExitCodeProcess", k32::get_exit_code_process as *const () as usize);
        add("GetHandleInformation", k32::get_handle_information as *const () as usize);
        add("SetHandleInformation", k32::set_handle_information as *const () as usize);
        add("SetThreadDescription", k32::set_thread_description as *const () as usize);
        add("SetStdHandle", k32::set_std_handle as *const () as usize);
        add("DisableThreadLibraryCalls", k32::disable_thread_library_calls as *const () as usize);
        add("GetDiskFreeSpaceExW", k32::get_disk_free_space_ex_w as *const () as usize);
        add("CreateHardLinkW", k32::create_hard_link_w as *const () as usize);
        add("GetSystemTimePreciseAsFileTime", process::get_system_time_precise_as_file_time as *const () as usize);
        add("GetSystemTimeAdjustment", process::get_system_time_adjustment as *const () as usize);
        add("GetProcessTimes", process::get_process_times as *const () as usize);
        add("GetThreadTimes", process::get_thread_times as *const () as usize);
        add("SetSystemTime", process::set_system_time as *const () as usize);
        add("SetProcessAffinityMask", process::set_process_affinity_mask as *const () as usize);
        add("SetThreadExecutionState", process::set_thread_execution_state as *const () as usize);
        add("GetThreadContext", process::get_thread_context as *const () as usize);
        add("SetThreadContext", process::set_thread_context as *const () as usize);
        add("DebugBreak", process::debug_break as *const () as usize);
        add("InitializeSListHead", process::initialize_slist_head as *const () as usize);
        add("InterlockedFlushSList", process::interlocked_flush_slist as *const () as usize);
        add("RtlCaptureContext", process::rtl_capture_context as *const () as usize);
        add("RtlAddFunctionTable", process::rtl_add_function_table as *const () as usize);
        add("RtlLookupFunctionEntry", process::rtl_lookup_function_entry as *const () as usize);
        add("RtlPcToFileHeader", process::rtl_pc_to_file_header as *const () as usize);
        add("RtlVirtualUnwind", process::rtl_virtual_unwind as *const () as usize);
        add("RtlUnwindEx", process::rtl_unwind_ex as *const () as usize);
        add("UnhandledExceptionFilter", process::unhandled_exception_filter as *const () as usize);
        add("VerSetConditionMask", process::ver_set_condition_mask as *const () as usize);
        add("GetCPInfo", process::get_cp_info as *const () as usize);
        add("GetOEMCP", process::get_oem_cp as *const () as usize);
        add("IsValidCodePage", process::is_valid_code_page as *const () as usize);
        add("GetStringTypeW", process::get_string_type_w as *const () as usize);
        add("LCMapStringW", process::lc_map_string_w as *const () as usize);
        out
    }
}

struct MsvcrtTranslation;

impl Translation for MsvcrtTranslation {
    fn id(&self) -> &str {
        "msvcrt"
    }

    fn description(&self) -> &str {
        "C runtime (MSVCRT & UCRT): stdio, printf/scanf, heap, strings, math, locale"
    }

    fn category(&self) -> Category {
        Category::Core
    }

    fn dlls(&self) -> Vec<&str> {
        vec!["msvcrt.dll", "ucrtbase.dll", "msvcr120.dll"]
    }

    fn matches_dll(&self, dll_lower: &str) -> bool {
        dll_lower == "msvcrt.dll"
            || dll_lower == "ucrtbase.dll"
            || dll_lower == "msvcr120.dll"
            || dll_lower.starts_with("api-ms-win-crt-")
    }

    fn exports(&self) -> Vec<Export> {
        let mut out = Vec::new();
        let mut add = |name: &str, addr: usize| out.push(Export::named("msvcrt.dll", name, addr));
        // SAFETY: global CRT exported variables keep fixed addresses.
        add("_fmode", (&raw const msvcrt::MSVCRT_FMODE) as usize);
        add("_commode", (&raw const msvcrt::MSVCRT_COMMODE) as usize);
        add("__initenv", (&raw const msvcrt::MSVCRT_INITENV) as usize);
        add("_acmdln", (&raw const msvcrt::MSVCRT_ACMDLN) as usize);
        add("__getmainargs", msvcrt::getmainargs as *const () as usize);
        add("_initterm", msvcrt::initterm as *const () as usize);
        add("_onexit", msvcrt::onexit as *const () as usize);
        add("atexit", msvcrt::atexit as *const () as usize);
        add("exit", msvcrt::exit as *const () as usize);
        add("_exit", msvcrt::exit_now as *const () as usize);
        add("_cexit", msvcrt::cexit as *const () as usize);
        add("_amsg_exit", msvcrt::amsg_exit as *const () as usize);
        add("abort", msvcrt::abort as *const () as usize);
        add("_errno", msvcrt::errno as *const () as usize);
        add("_lock", msvcrt::lock as *const () as usize);
        add("_unlock", msvcrt::unlock as *const () as usize);
        add("__set_app_type", msvcrt::set_app_type as *const () as usize);
        add("__setusermatherr", msvcrt::setusermatherr as *const () as usize);
        add("__C_specific_handler", msvcrt::c_specific_handler as *const () as usize);
        add("signal", msvcrt::signal as *const () as usize);
        add("_beginthreadex", msvcrt::beginthreadex as *const () as usize);
        add("_endthreadex", msvcrt::endthreadex as *const () as usize);
        add("_initterm_e", msvcrt::initterm_e as *const () as usize);
        add("__acrt_iob_func", msvcrt::acrt_iob_func as *const () as usize);
        add("__stdio_common_vfprintf", msvcrt::stdio_common_vfprintf as *const () as usize);
        add("__stdio_common_vsprintf", msvcrt::stdio_common_vsprintf as *const () as usize);
        add("__stdio_common_vsscanf", msvcrt::stdio_common_vsscanf as *const () as usize);
        add("__p___argc", msvcrt::p_argc as *const () as usize);
        add("__p___argv", msvcrt::p_argv as *const () as usize);
        add("_configure_narrow_argv", msvcrt::configure_narrow_argv as *const () as usize);
        add("_initialize_narrow_environment", msvcrt::initialize_narrow_environment as *const () as usize);
        add("_get_initial_narrow_environment", msvcrt::get_initial_narrow_environment as *const () as usize);
        add("_initialize_onexit_table", msvcrt::initialize_onexit_table as *const () as usize);
        add("_register_onexit_function", msvcrt::register_onexit_function as *const () as usize);
        add("_execute_onexit_table", msvcrt::execute_onexit_table as *const () as usize);
        add("_crt_atexit", msvcrt::crt_atexit as *const () as usize);
        add("_seh_filter_exe", msvcrt::seh_filter_exe as *const () as usize);
        add("_set_new_mode", msvcrt::set_new_mode as *const () as usize);
        add("setlocale", msvcrt::setlocale as *const () as usize);
        add("___lc_codepage_func", msvcrt::lc_codepage as *const () as usize);
        add("___mb_cur_max_func", msvcrt::mb_cur_max as *const () as usize);
        add("localeconv", msvcrt::localeconv as *const () as usize);
        add("strerror", msvcrt::strerror as *const () as usize);
        add("__iob_func", msvcrt::iob_func as *const () as usize);
        add("fputc", stdio::fputc as *const () as usize);
        add("putc", stdio::fputc as *const () as usize);
        add("putchar", stdio::putchar as *const () as usize);
        add("fwrite", stdio::fwrite as *const () as usize);
        add("fputs", stdio::fputs as *const () as usize);
        add("puts", stdio::puts as *const () as usize);
        add("fopen", stdio::fopen as *const () as usize);
        add("fclose", stdio::fclose as *const () as usize);
        add("setvbuf", stdio::setvbuf as *const () as usize);
        add("fgetc", stdio::fgetc as *const () as usize);
        add("fgets", stdio::fgets as *const () as usize);
        add("fread", stdio::fread as *const () as usize);
        add("feof", stdio::feof as *const () as usize);
        add("ferror", stdio::ferror as *const () as usize);
        add("fflush", stdio::fflush as *const () as usize);
        add("printf", msvcrt::printf as *const () as usize);
        add("fprintf", msvcrt::fprintf as *const () as usize);
        add("sprintf", msvcrt::sprintf as *const () as usize);
        add("snprintf", msvcrt::c99_snprintf as *const () as usize);
        add("vsnprintf", msvcrt::c99_vsnprintf as *const () as usize);
        add("_snprintf", msvcrt::snprintf as *const () as usize);
        add("_snwprintf", msvcrt::snwprintf as *const () as usize);
        add("swprintf", msvcrt::snwprintf as *const () as usize);
        add("vprintf", msvcrt::vprintf as *const () as usize);
        add("vfprintf", msvcrt::vfprintf as *const () as usize);
        add("vsprintf", msvcrt::vsprintf as *const () as usize);
        add("_vsnprintf", msvcrt::vsnprintf as *const () as usize);
        add("sscanf", msvcrt::sscanf as *const () as usize);
        add("vsscanf", msvcrt::vsscanf as *const () as usize);
        add("scanf", msvcrt::scanf as *const () as usize);
        add("fscanf", msvcrt::fscanf as *const () as usize);
        add("malloc", msvcrt::malloc as *const () as usize);
        add("calloc", msvcrt::calloc as *const () as usize);
        add("realloc", msvcrt::realloc as *const () as usize);
        add("free", msvcrt::free as *const () as usize);
        add("memcpy", msvcrt::memcpy as *const () as usize);
        add("memmove", msvcrt::memmove as *const () as usize);
        add("memset", msvcrt::memset as *const () as usize);
        add("memcmp", msvcrt::memcmp as *const () as usize);
        add("strlen", msvcrt::strlen as *const () as usize);
        add("wcslen", msvcrt::wcslen as *const () as usize);
        add("strncmp", msvcrt::strncmp as *const () as usize);
        add("strcmp", msvcrt::strcmp as *const () as usize);
        add("strcpy", msvcrt::strcpy as *const () as usize);
        add("strcat", libc::strcat as *const () as usize);
        add("strncpy", libc::strncpy as *const () as usize);
        add("strchr", libc::strchr as *const () as usize);
        add("strrchr", libc::strrchr as *const () as usize);
        add("strstr", libc::strstr as *const () as usize);
        add("_stricmp", libc::stricmp as *const () as usize);
        add("_strnicmp", libc::strnicmp as *const () as usize);
        add("_strdup", libc::strdup as *const () as usize);
        add("wcscpy", libc::wcscpy as *const () as usize);
        add("wcscat", libc::wcscat as *const () as usize);
        add("wcsncpy", libc::wcsncpy as *const () as usize);
        add("wcscmp", libc::wcscmp as *const () as usize);
        add("wcsncmp", libc::wcsncmp as *const () as usize);
        add("_wcsicmp", libc::wcsicmp as *const () as usize);
        add("wcschr", libc::wcschr as *const () as usize);
        add("wcsrchr", libc::wcsrchr as *const () as usize);
        add("wcsstr", libc::wcsstr as *const () as usize);
        add("_wcsdup", libc::wcsdup as *const () as usize);
        add("memchr", libc::memchr as *const () as usize);
        add("strtol", libc::strtol as *const () as usize);
        add("strtoul", libc::strtoul as *const () as usize);
        add("strtoll", libc::strtoll as *const () as usize);
        add("strtoull", libc::strtoull as *const () as usize);
        add("strtod", libc::strtod as *const () as usize);
        add("strtof", libc::strtof as *const () as usize);
        add("atof", libc::atof as *const () as usize);
        add("atoi", libc::atoi as *const () as usize);
        add("atol", libc::atol as *const () as usize);
        add("_atoi64", libc::atoi64 as *const () as usize);
        add("sin", libc::m_sin as *const () as usize);
        add("cos", libc::m_cos as *const () as usize);
        add("tan", libc::m_tan as *const () as usize);
        add("asin", libc::m_asin as *const () as usize);
        add("acos", libc::m_acos as *const () as usize);
        add("atan", libc::m_atan as *const () as usize);
        add("atan2", libc::m_atan2 as *const () as usize);
        add("sqrt", libc::m_sqrt as *const () as usize);
        add("pow", libc::m_pow as *const () as usize);
        add("exp", libc::m_exp as *const () as usize);
        add("log", libc::m_log as *const () as usize);
        add("log10", libc::m_log10 as *const () as usize);
        add("floor", libc::m_floor as *const () as usize);
        add("ceil", libc::m_ceil as *const () as usize);
        add("fabs", libc::m_fabs as *const () as usize);
        add("fmod", libc::m_fmod as *const () as usize);
        add("ldexp", libc::m_ldexp as *const () as usize);
        add("frexp", libc::m_frexp as *const () as usize);
        add("sinf", libc::m_sinf as *const () as usize);
        add("cosf", libc::m_cosf as *const () as usize);
        add("tanf", libc::m_tanf as *const () as usize);
        add("sqrtf", libc::m_sqrtf as *const () as usize);
        add("powf", libc::m_powf as *const () as usize);
        add("floorf", libc::m_floorf as *const () as usize);
        add("ceilf", libc::m_ceilf as *const () as usize);
        add("atan2f", libc::m_atan2f as *const () as usize);
        add("fabsf", libc::m_fabsf as *const () as usize);
        add("fmodf", libc::m_fmodf as *const () as usize);
        add("qsort", libc::qsort as *const () as usize);
        add("bsearch", libc::bsearch as *const () as usize);
        add("getenv", libc::getenv as *const () as usize);
        add("srand", libc::srand as *const () as usize);
        add("rand", libc::rand as *const () as usize);
        add("_vscprintf", libc::vscprintf as *const () as usize);
        add("isalnum", libc::isalnum as *const () as usize);
        add("isalpha", libc::isalpha as *const () as usize);
        add("isdigit", libc::isdigit as *const () as usize);
        add("islower", libc::islower as *const () as usize);
        add("isupper", libc::isupper as *const () as usize);
        add("isxdigit", libc::isxdigit as *const () as usize);
        add("ispunct", libc::ispunct as *const () as usize);
        add("isspace", libc::isspace as *const () as usize);
        add("toupper", libc::toupper as *const () as usize);
        add("tolower", libc::tolower as *const () as usize);
        add("_time64", libc::time64 as *const () as usize);
        add("_time32", libc::time32 as *const () as usize);
        add("gmtime", libc::gmtime as *const () as usize);
        add("localtime", libc::gmtime as *const () as usize);
        add("mktime", libc::mktime as *const () as usize);
        add("strftime", libc::strftime as *const () as usize);
        add("clock", libc::clock as *const () as usize);
        add("getc", stdio::fgetc as *const () as usize);
        add("getchar", stdio::getchar as *const () as usize);
        add("ungetc", stdio::ungetc as *const () as usize);
        add("fseek", stdio::fseek as *const () as usize);
        add("_fseeki64", stdio::fseeki64 as *const () as usize);
        add("ftell", stdio::ftell as *const () as usize);
        add("_ftelli64", stdio::ftelli64 as *const () as usize);
        add("rewind", stdio::rewind as *const () as usize);
        add("clearerr", stdio::clearerr as *const () as usize);
        add("remove", stdio::remove as *const () as usize);
        add("rename", stdio::rename as *const () as usize);
        add("_access", stdio::access as *const () as usize);
        add("_getcwd", stdio::getcwd as *const () as usize);
        add("_chdir", stdio::chdir as *const () as usize);
        add("_mkdir", stdio::mkdir as *const () as usize);
        add("_rmdir", stdio::rmdir as *const () as usize);
        add("_unlink", stdio::unlink as *const () as usize);
        add("_stat64", stdio::stat64 as *const () as usize);
        add("_fileno", stdio::fileno as *const () as usize);
        add("_isatty", stdio::isatty as *const () as usize);
        add("_setmode", stdio::setmode as *const () as usize);
        add("_get_stream_buffer_pointers", stdio::get_stream_buffer_pointers as *const () as usize);
        add("_lock_file", stdio::lock_file as *const () as usize);
        add("_unlock_file", stdio::unlock_file as *const () as usize);
        add("_wfopen", stdio::wfopen as *const () as usize);
        add("fopen_s", stdio::fopen_s as *const () as usize);
        add("fgetpos", stdio::fgetpos as *const () as usize);
        add("fsetpos", stdio::fsetpos as *const () as usize);
        add("_write", stdio::posix_write as *const () as usize);
        add("_read", stdio::posix_read as *const () as usize);
        add("_close", stdio::posix_close as *const () as usize);
        add("_wopen", stdio::wopen as *const () as usize);
        add("_fdopen", stdio::fdopen as *const () as usize);
        add("_lseeki64", stdio::lseeki64 as *const () as usize);
        add("_telli64", stdio::telli64 as *const () as usize);
        add("_filelengthi64", stdio::filelengthi64 as *const () as usize);
        add("_fstat64", stdio::fstat64 as *const () as usize);
        add("_wstat64", stdio::wstat64 as *const () as usize);
        add("_get_osfhandle", stdio::get_osfhandle as *const () as usize);
        add("_wchdir", stdio::wchdir as *const () as usize);
        add("_wchmod", stdio::wchmod as *const () as usize);
        add("_wfindfirst", stdio::wfindfirst as *const () as usize);
        add("_wfindnext", stdio::wfindnext as *const () as usize);
        add("_findclose", stdio::findclose as *const () as usize);
        add("_wfullpath", stdio::wfullpath as *const () as usize);
        add("_wgetcwd", stdio::wgetcwd as *const () as usize);
        add("_wmkdir", stdio::wmkdir as *const () as usize);
        add("_wutime64", stdio::wutime64 as *const () as usize);
        add("fgetwc", stdio::fgetwc as *const () as usize);
        add("getwc", stdio::fgetwc as *const () as usize);
        add("putwc", stdio::putwc as *const () as usize);
        add("ungetwc", stdio::ungetwc as *const () as usize);
        add("_setjmp", msvcrt::verdigris_win64_setjmp as *const () as usize);
        add("longjmp", msvcrt::verdigris_win64_longjmp as *const () as usize);
        add("__lconv_init", msvcrt::lconv_init as *const () as usize);
        add("_callnewh", msvcrt::callnewh as *const () as usize);
        add("_seh_filter_dll", msvcrt::seh_filter_dll as *const () as usize);
        add("terminate", msvcrt::terminate_fn as *const () as usize);
        add("_assert", msvcrt::crt_assert as *const () as usize);
        add("_wassert", msvcrt::wassert as *const () as usize);
        add("_aligned_malloc", msvcrt::aligned_malloc as *const () as usize);
        add("_aligned_free", msvcrt::aligned_free as *const () as usize);
        add("_aligned_realloc", msvcrt::aligned_realloc as *const () as usize);
        add("_ultoa", msvcrt::ultoa as *const () as usize);
        add("_vsnwprintf", msvcrt::vsnwprintf as *const () as usize);
        add("_wgetenv", msvcrt::wgetenv as *const () as usize);
        add("mbrtowc", msvcrt::mbrtowc as *const () as usize);
        add("wcrtomb", msvcrt::wcrtomb as *const () as usize);
        add("acosf", libc::m_acosf as *const () as usize);
        add("fmaxf", libc::m_fmaxf as *const () as usize);
        add("fminf", libc::m_fminf as *const () as usize);
        add("logf", libc::m_logf as *const () as usize);
        add("_hypot", libc::m_hypot as *const () as usize);
        add("sinh", libc::m_sinh as *const () as usize);
        add("isblank", libc::isblank as *const () as usize);
        add("isprint", libc::isprint as *const () as usize);
        add("strnlen", libc::strnlen as *const () as usize);
        add("wcsnlen", libc::wcsnlen as *const () as usize);
        add("strcspn", libc::strcspn as *const () as usize);
        add("strspn", libc::strspn as *const () as usize);
        add("_strtoi64", libc::strtoll as *const () as usize);
        add("_strtoui64", libc::strtoull as *const () as usize);
        add("strcoll", libc::strcoll as *const () as usize);
        add("strxfrm", libc::strxfrm as *const () as usize);
        add("wcscoll", libc::wcscoll as *const () as usize);
        add("wcsxfrm", libc::wcsxfrm as *const () as usize);
        add("iswctype", libc::iswctype as *const () as usize);
        add("towlower", libc::towlower as *const () as usize);
        add("towupper", libc::towupper as *const () as usize);
        add("wcsftime", libc::wcsftime as *const () as usize);
        out
    }
}

struct User32Translation;

impl Translation for User32Translation {
    fn id(&self) -> &str {
        "user32"
    }

    fn description(&self) -> &str {
        "Win32 windowing: classes, windows, message loops, input, timers, monitors"
    }

    fn category(&self) -> Category {
        Category::Windowing
    }

    fn dlls(&self) -> Vec<&str> {
        vec!["user32.dll"]
    }

    fn exports(&self) -> Vec<Export> {
        let mut out = Vec::new();
        let mut add = |name: &str, addr: usize| out.push(Export::named("user32.dll", name, addr));
        add("RegisterClassW", user::register_class_w as *const () as usize);
        add("RegisterClassA", user::register_class_a as *const () as usize);
        add("RegisterClassExW", user::register_class_ex_w as *const () as usize);
        add("RegisterClassExA", user::register_class_ex_a as *const () as usize);
        add("UnregisterClassW", user::unregister_class_w as *const () as usize);
        add("UnregisterClassA", user::unregister_class_a as *const () as usize);
        add("CreateWindowExW", user::create_window_ex_w as *const () as usize);
        add("CreateWindowExA", user::create_window_ex_a as *const () as usize);
        add("ShowWindow", user::show_window as *const () as usize);
        add("DestroyWindow", user::destroy_window as *const () as usize);
        add("GetMessageW", user::get_message_w as *const () as usize);
        add("GetMessageA", user::get_message_w as *const () as usize);
        add("PeekMessageW", user::peek_message_w as *const () as usize);
        add("PeekMessageA", user::peek_message_w as *const () as usize);
        add("TranslateMessage", user::translate_message as *const () as usize);
        add("DispatchMessageW", user::dispatch_message_w as *const () as usize);
        add("DispatchMessageA", user::dispatch_message_w as *const () as usize);
        add("PostMessageW", user::post_message_w as *const () as usize);
        add("PostMessageA", user::post_message_w as *const () as usize);
        add("SendMessageW", user::send_message_w as *const () as usize);
        add("SendMessageA", user::send_message_w as *const () as usize);
        add("PostQuitMessage", user::post_quit_message as *const () as usize);
        add("CallWindowProcW", user::call_window_proc_w as *const () as usize);
        add("CallWindowProcA", user::call_window_proc_w as *const () as usize);
        add("DefWindowProcW", user::def_window_proc_w as *const () as usize);
        add("DefWindowProcA", user::def_window_proc_a as *const () as usize);
        add("BeginPaint", user::begin_paint as *const () as usize);
        add("EndPaint", user::end_paint as *const () as usize);
        add("GetDC", user::get_dc as *const () as usize);
        add("GetWindowDC", user::get_dc as *const () as usize);
        add("ReleaseDC", user::release_dc as *const () as usize);
        add("InvalidateRect", user::invalidate_rect as *const () as usize);
        add("ValidateRect", user::validate_rect as *const () as usize);
        add("UpdateWindow", user::update_window as *const () as usize);
        add("RedrawWindow", user::redraw_window as *const () as usize);
        add("GetUpdateRect", user::get_update_rect as *const () as usize);
        add("FillRect", user::fill_rect as *const () as usize);
        add("FrameRect", user::frame_rect as *const () as usize);
        add("DrawTextW", user::draw_text_w as *const () as usize);
        add("DrawTextA", user::draw_text_a as *const () as usize);
        add("GetClientRect", user::get_client_rect as *const () as usize);
        add("GetWindowRect", user::get_window_rect as *const () as usize);
        add("MoveWindow", user::move_window as *const () as usize);
        add("SetWindowPos", user::set_window_pos as *const () as usize);
        add("IsWindow", user::is_window as *const () as usize);
        add("IsWindowVisible", user::is_window_visible as *const () as usize);
        add("IsWindowEnabled", user::is_window_enabled as *const () as usize);
        add("EnableWindow", user::enable_window as *const () as usize);
        add("GetParent", user::get_parent as *const () as usize);
        add("GetDesktopWindow", user::get_desktop_window as *const () as usize);
        add("IsIconic", user::zero as *const () as usize);
        add("IsZoomed", user::zero as *const () as usize);
        add("GetFocus", user::get_focus as *const () as usize);
        add("SetFocus", user::set_focus as *const () as usize);
        add("GetActiveWindow", user::get_active_window as *const () as usize);
        add("SetActiveWindow", user::set_active_window as *const () as usize);
        add("GetForegroundWindow", user::get_active_window as *const () as usize);
        add("SetForegroundWindow", user::set_foreground_window as *const () as usize);
        add("SetCapture", user::set_capture as *const () as usize);
        add("ReleaseCapture", user::release_capture as *const () as usize);
        add("GetCapture", user::get_capture as *const () as usize);
        add("SetWindowTextW", user::set_window_text_w as *const () as usize);
        add("SetWindowTextA", user::set_window_text_a as *const () as usize);
        add("GetWindowTextW", user::get_window_text_w as *const () as usize);
        add("GetWindowTextA", user::get_window_text_a as *const () as usize);
        add("GetWindowTextLengthW", user::get_window_text_length_w as *const () as usize);
        add("GetWindowTextLengthA", user::get_window_text_length_a as *const () as usize);
        add("GetWindowLongPtrW", user::get_window_long_ptr as *const () as usize);
        add("GetWindowLongPtrA", user::get_window_long_ptr as *const () as usize);
        add("GetWindowLongW", user::get_window_long as *const () as usize);
        add("GetWindowLongA", user::get_window_long as *const () as usize);
        add("SetWindowLongPtrW", user::set_window_long_ptr as *const () as usize);
        add("SetWindowLongPtrA", user::set_window_long_ptr as *const () as usize);
        add("SetWindowLongW", user::set_window_long as *const () as usize);
        add("SetWindowLongA", user::set_window_long as *const () as usize);
        add("SetTimer", user::set_timer as *const () as usize);
        add("KillTimer", user::kill_timer as *const () as usize);
        add("GetKeyState", user::get_key_state as *const () as usize);
        add("GetAsyncKeyState", user::get_key_state as *const () as usize);
        add("GetCursorPos", user::get_cursor_pos as *const () as usize);
        add("SetCursorPos", user::set_cursor_pos as *const () as usize);
        add("ClipCursor", user::clip_cursor as *const () as usize);
        add("ScreenToClient", user::convert_point as *const () as usize);
        add("ClientToScreen", user::convert_point as *const () as usize);
        add("GetMessageTime", user::get_message_time as *const () as usize);
        add("GetMessagePos", user::get_message_pos as *const () as usize);
        add("GetDoubleClickTime", user::get_double_click_time as *const () as usize);
        add("LoadCursorW", user::some_handle as *const () as usize);
        add("LoadCursorA", user::some_handle as *const () as usize);
        add("LoadIconW", user::some_handle as *const () as usize);
        add("LoadIconA", user::some_handle as *const () as usize);
        add("SetCursor", user::set_cursor as *const () as usize);
        add("ShowCursor", user::show_cursor as *const () as usize);
        add("GetSystemMetrics", user::get_system_metrics as *const () as usize);
        add("GetSysColor", user::get_sys_color as *const () as usize);
        add("GetSysColorBrush", user::get_sys_color_brush as *const () as usize);
        add("AdjustWindowRect", user::adjust_window_rect as *const () as usize);
        add("AdjustWindowRectEx", user::adjust_window_rect_ex as *const () as usize);
        add("AdjustWindowRectExForDpi", user::adjust_window_rect_ex_for_dpi as *const () as usize);
        add("MonitorFromWindow", user::monitor_from_window as *const () as usize);
        add("GetMonitorInfoW", user::get_monitor_info_w as *const () as usize);
        add("GetMonitorInfoA", user::get_monitor_info_a as *const () as usize);
        add("EnumDisplaySettingsW", user::enum_display_settings_w as *const () as usize);
        add("EnumDisplaySettingsA", user::enum_display_settings_a as *const () as usize);
        add("MessageBoxW", user::message_box_w as *const () as usize);
        add("MessageBoxA", user::message_box_a as *const () as usize);
        add("SetRect", user::set_rect as *const () as usize);
        add("SetRectEmpty", user::set_rect_empty as *const () as usize);
        add("CopyRect", user::copy_rect as *const () as usize);
        add("OffsetRect", user::offset_rect as *const () as usize);
        add("InflateRect", user::inflate_rect as *const () as usize);
        add("PtInRect", user::pt_in_rect as *const () as usize);
        add("IsRectEmpty", user::is_rect_empty as *const () as usize);
        add("EqualRect", user::equal_rect as *const () as usize);
        add("IntersectRect", user::intersect_rect as *const () as usize);
        add("UnionRect", user::union_rect as *const () as usize);
        add("EnumDisplayMonitors", user::enum_display_monitors as *const () as usize);
        add("EnumDisplayDevicesW", user::enum_display_devices_w as *const () as usize);
        add("EnumDisplaySettingsExW", user::enum_display_settings_ex_w as *const () as usize);
        add("ChangeDisplaySettingsExW", user::change_display_settings_ex_w as *const () as usize);
        add("GetPropA", user::get_prop_a as *const () as usize);
        add("GetPropW", user::get_prop_w as *const () as usize);
        add("SetPropA", user::set_prop_a as *const () as usize);
        add("SetPropW", user::set_prop_w as *const () as usize);
        add("RemovePropW", user::remove_prop_w as *const () as usize);
        add("GetWindowPlacement", user::get_window_placement as *const () as usize);
        add("SetWindowPlacement", user::set_window_placement as *const () as usize);
        add("GetClassLongPtrW", user::get_class_long_ptr_w as *const () as usize);
        add("GetLayeredWindowAttributes", user::get_layered_window_attributes as *const () as usize);
        add("SetLayeredWindowAttributes", user::set_layered_window_attributes as *const () as usize);
        add("BringWindowToTop", user::bring_window_to_top as *const () as usize);
        add("FlashWindow", user::flash_window as *const () as usize);
        add("WindowFromPoint", user::window_from_point as *const () as usize);
        add("SystemParametersInfoW", user::system_parameters_info_w as *const () as usize);
        add("CreateIconIndirect", user::create_icon_indirect as *const () as usize);
        add("DestroyIcon", user::destroy_icon as *const () as usize);
        add("LoadImageW", user::load_image_w as *const () as usize);
        add("MapVirtualKeyW", user::map_virtual_key_w as *const () as usize);
        add("ToUnicode", user::to_unicode as *const () as usize);
        add("TrackMouseEvent", user::track_mouse_event as *const () as usize);
        add("GetMessageExtraInfo", user::get_message_extra_info as *const () as usize);
        add("WaitMessage", user::wait_message as *const () as usize);
        add("MsgWaitForMultipleObjects", user::msg_wait_for_multiple_objects as *const () as usize);
        add("RegisterRawInputDevices", user::register_raw_input_devices as *const () as usize);
        add("GetRawInputData", user::get_raw_input_data as *const () as usize);
        add("GetRawInputDeviceList", user::get_raw_input_device_list as *const () as usize);
        add("GetRawInputDeviceInfoA", user::get_raw_input_device_info_a as *const () as usize);
        add("RegisterDeviceNotificationW", user::register_device_notification_w as *const () as usize);
        add("UnregisterDeviceNotification", user::unregister_device_notification as *const () as usize);
        add("OpenClipboard", user::open_clipboard as *const () as usize);
        add("CloseClipboard", user::close_clipboard as *const () as usize);
        add("EmptyClipboard", user::empty_clipboard as *const () as usize);
        add("SetClipboardData", user::set_clipboard_data as *const () as usize);
        add("GetClipboardData", user::get_clipboard_data as *const () as usize);
        add("SetProcessDPIAware", user::set_process_dpi_aware as *const () as usize);
        add("SetProcessDpiAwarenessContext", user::set_process_dpi_awareness_context as *const () as usize);
        add("GetDpiForWindow", user::get_dpi_for_window as *const () as usize);
        add("GetSystemMetricsForDpi", user::get_system_metrics_for_dpi as *const () as usize);
        add("EnableNonClientDpiScaling", user::enable_non_client_dpi_scaling as *const () as usize);
        add("ChangeWindowMessageFilterEx", user::change_window_message_filter_ex as *const () as usize);
        out
    }
}

struct Gdi32Translation;

impl Translation for Gdi32Translation {
    fn id(&self) -> &str {
        "gdi32"
    }

    fn description(&self) -> &str {
        "GDI32 & MSIMG32: DCs, pens, brushes, fonts, shapes, BitBlt, DIBs, AlphaBlend, SwapBuffers"
    }

    fn category(&self) -> Category {
        Category::Windowing
    }

    fn dlls(&self) -> Vec<&str> {
        vec!["gdi32.dll", "msimg32.dll"]
    }

    fn exports(&self) -> Vec<Export> {
        let mut out = Vec::new();
        let mut add = |name: &str, addr: usize| out.push(Export::named("gdi32.dll", name, addr));
        add("GetStockObject", gdi::get_stock_object as *const () as usize);
        add("CreateSolidBrush", gdi::create_solid_brush as *const () as usize);
        add("CreatePen", gdi::create_pen as *const () as usize);
        add("CreateFontW", gdi::create_font_w as *const () as usize);
        add("CreateFontA", gdi::create_font_a as *const () as usize);
        add("CreateFontIndirectW", gdi::create_font_indirect_w as *const () as usize);
        add("CreateFontIndirectA", gdi::create_font_indirect_a as *const () as usize);
        add("CreateCompatibleDC", gdi::create_compatible_dc as *const () as usize);
        add("CreateCompatibleBitmap", gdi::create_compatible_bitmap as *const () as usize);
        add("CreateDIBSection", gdi::create_dib_section as *const () as usize);
        add("SelectObject", gdi::select_object as *const () as usize);
        add("DeleteObject", gdi::delete_object as *const () as usize);
        add("DeleteDC", gdi::delete_dc as *const () as usize);
        add("SetTextColor", gdi::set_text_color as *const () as usize);
        add("GetTextColor", gdi::get_text_color as *const () as usize);
        add("SetBkColor", gdi::set_bk_color as *const () as usize);
        add("GetBkColor", gdi::get_bk_color as *const () as usize);
        add("SetBkMode", gdi::set_bk_mode as *const () as usize);
        add("GetBkMode", gdi::get_bk_mode as *const () as usize);
        add("SetTextAlign", gdi::set_text_align as *const () as usize);
        add("GetTextAlign", gdi::get_text_align as *const () as usize);
        add("SetROP2", gdi::set_rop2 as *const () as usize);
        add("TextOutW", gdi::text_out_w as *const () as usize);
        add("TextOutA", gdi::text_out_a as *const () as usize);
        add("ExtTextOutW", gdi::ext_text_out_w as *const () as usize);
        add("ExtTextOutA", gdi::ext_text_out_a as *const () as usize);
        add("GetTextExtentPoint32W", gdi::get_text_extent_point32_w as *const () as usize);
        add("GetTextExtentPoint32A", gdi::get_text_extent_point32_a as *const () as usize);
        add("GetTextMetricsW", gdi::get_text_metrics_w as *const () as usize);
        add("GetTextMetricsA", gdi::get_text_metrics_a as *const () as usize);
        add("MoveToEx", gdi::move_to_ex as *const () as usize);
        add("LineTo", gdi::line_to as *const () as usize);
        add("Rectangle", gdi::rectangle as *const () as usize);
        add("RoundRect", gdi::round_rect as *const () as usize);
        add("Ellipse", gdi::ellipse as *const () as usize);
        add("Polygon", gdi::polygon as *const () as usize);
        add("Polyline", gdi::polyline as *const () as usize);
        add("SetPixel", gdi::set_pixel as *const () as usize);
        add("SetPixelV", gdi::set_pixel_v as *const () as usize);
        add("GetPixel", gdi::get_pixel as *const () as usize);
        add("PatBlt", gdi::pat_blt as *const () as usize);
        add("BitBlt", gdi::bit_blt as *const () as usize);
        add("StretchBlt", gdi::stretch_blt as *const () as usize);
        add("StretchDIBits", gdi::stretch_di_bits as *const () as usize);
        add("SetDIBitsToDevice", gdi::set_di_bits_to_device as *const () as usize);
        add("AlphaBlend", gdi::alpha_blend as *const () as usize);
        add("GetDeviceCaps", gdi::get_device_caps as *const () as usize);
        add("SaveDC", gdi::save_dc as *const () as usize);
        add("RestoreDC", gdi::restore_dc as *const () as usize);
        add("IntersectClipRect", gdi::intersect_clip_rect as *const () as usize);
        add("GetClipBox", gdi::get_clip_box as *const () as usize);
        add("SetMapMode", gdi::set_map_mode as *const () as usize);
        add("SetStretchBltMode", gdi::set_map_mode as *const () as usize);
        add("GdiFlush", gdi::one as *const () as usize);
        add("SetBrushOrgEx", gdi::one as *const () as usize);
        add("SetPolyFillMode", gdi::set_map_mode as *const () as usize);
        add("ChoosePixelFormat", gdi::choose_pixel_format as *const () as usize);
        add("SetPixelFormat", gdi::set_pixel_format as *const () as usize);
        add("GetPixelFormat", gdi::get_pixel_format as *const () as usize);
        add("DescribePixelFormat", gdi::describe_pixel_format as *const () as usize);
        add("SwapBuffers", gdi::swap_buffers as *const () as usize);
        add("CreateBitmap", gdi::create_bitmap as *const () as usize);
        add("CreateDCW", gdi::create_dc_w as *const () as usize);
        add("CreateRectRgn", gdi::create_rect_rgn as *const () as usize);
        add("GetDeviceGammaRamp", gdi::get_device_gamma_ramp as *const () as usize);
        add("SetDeviceGammaRamp", gdi::set_device_gamma_ramp as *const () as usize);
        out.push(Export::named("msimg32.dll", "AlphaBlend", gdi::alpha_blend as *const () as usize));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyTranslation(&'static str, &'static str, usize);

    impl Translation for DummyTranslation {
        fn id(&self) -> &str {
            self.0
        }
        fn description(&self) -> &str {
            "dummy"
        }
        fn category(&self) -> Category {
            Category::System
        }
        fn dlls(&self) -> Vec<&str> {
            vec![self.1]
        }
        fn exports(&self) -> Vec<Export> {
            vec![Export::with_ordinal(self.1, "DummyFn", 7, self.2)]
        }
    }

    #[test]
    fn plugins_override_builtins_and_disable_works() {
        let mut reg = TranslationRegistry::empty();
        reg.register_builtin(Box::new(DummyTranslation("builtin", "foo.dll", 0x1111)));
        assert_eq!(reg.resolve_name("FOO.DLL", "DummyFn"), Some(0x1111));
        assert_eq!(reg.resolve_ordinal("foo", 7), Some(0x1111));

        reg.register_plugin(Box::new(DummyTranslation("plugin", "foo.dll", 0x2222)));
        assert_eq!(reg.resolve_name("foo.dll", "DummyFn"), Some(0x2222));
        assert_eq!(reg.resolve_ordinal("foo.dll", 7), Some(0x2222));

        reg.disable("plugin");
        assert_eq!(reg.resolve_name("foo.dll", "DummyFn"), Some(0x1111));
        reg.disable("builtin");
        assert_eq!(reg.resolve_name("foo.dll", "DummyFn"), None);
        assert!(!reg.handles_dll("foo.dll"));
    }
}
