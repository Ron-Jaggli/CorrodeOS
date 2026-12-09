//! Dynamic Rust plugin loader (`--plugin path/to/libfoo.so`).
//!
//! A plugin is a native Linux shared library (`crate-type = ["cdylib"]`)
//! exporting a single C symbol:
//!
//! ```text
//! #[no_mangle]
//! pub extern "C" fn verdigris_plugin_init() -> *const VerdigrisPluginDesc
//! ```
//!
//! Each `VerdigrisPluginExport` provides a DLL name, export symbol name,
//! optional ordinal (0 for none), and the address of an `extern "win64"` Rust
//! function inside the plugin.

use std::collections::BTreeSet;
use std::path::Path;

use crate::sys::SharedLib;
use crate::translate::{Category, Export, Translation};

pub const VERDIGRIS_PLUGIN_ABI_VERSION: u32 = 1;

#[repr(C)]
pub struct VerdigrisPluginExport {
    pub dll: *const u8,
    pub dll_len: usize,
    pub name: *const u8,
    pub name_len: usize,
    pub ordinal: u16,
    pub address: usize,
}

#[repr(C)]
pub struct VerdigrisPluginDesc {
    pub abi_version: u32,
    pub id: *const u8,
    pub id_len: usize,
    pub description: *const u8,
    pub description_len: usize,
    pub exports: *const VerdigrisPluginExport,
    pub export_count: usize,
}

/// SAFETY: `ptr` must point to `len` valid UTF-8 bytes.
unsafe fn slice_str(ptr: *const u8, len: usize) -> Result<String, String> {
    if len == 0 {
        return Ok(String::new());
    }
    if ptr.is_null() {
        return Err("null string pointer in plugin descriptor".into());
    }
    // SAFETY: caller's promise from plugin ABI contract.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    std::str::from_utf8(bytes)
        .map(String::from)
        .map_err(|_| "non-UTF-8 string in plugin descriptor".into())
}

struct PluginTranslation {
    _lib: SharedLib,
    id: String,
    description: String,
    dll_names: Vec<String>,
    exports: Vec<Export>,
}

impl Translation for PluginTranslation {
    fn id(&self) -> &str {
        &self.id
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn category(&self) -> Category {
        Category::System
    }

    fn source(&self) -> &str {
        "plugin"
    }

    fn dlls(&self) -> Vec<&str> {
        self.dll_names.iter().map(String::as_str).collect()
    }

    fn exports(&self) -> Vec<Export> {
        self.exports.clone()
    }
}

pub fn load_plugin(path: &Path) -> Result<Box<dyn Translation>, String> {
    let path_str = path.to_str().ok_or_else(|| "plugin path is not valid UTF-8".to_string())?;
    let lib = SharedLib::open_any(&[path_str]).map_err(|e| format!("cannot load plugin {path_str}: {e}"))?;
    // SAFETY: `verdigris_plugin_init` follows `extern "C" fn() -> *const VerdigrisPluginDesc`.
    let init: extern "C" fn() -> *const VerdigrisPluginDesc = unsafe { lib.sym("verdigris_plugin_init") }
        .ok_or_else(|| format!("plugin {path_str} does not export verdigris_plugin_init"))?;
    let desc_ptr = init();
    if desc_ptr.is_null() {
        return Err(format!("plugin {path_str} returned null descriptor"));
    }
    // SAFETY: validated non-null descriptor pointer.
    let desc = unsafe { &*desc_ptr };
    if desc.abi_version != VERDIGRIS_PLUGIN_ABI_VERSION {
        return Err(format!(
            "plugin {path_str} has ABI version {}, expected {VERDIGRIS_PLUGIN_ABI_VERSION}",
            desc.abi_version
        ));
    }
    // SAFETY: plugin descriptor pointers and lengths validated.
    let id = unsafe { slice_str(desc.id, desc.id_len)? };
    // SAFETY: plugin descriptor pointers and lengths validated.
    let description = unsafe { slice_str(desc.description, desc.description_len)? };
    if id.is_empty() {
        return Err(format!("plugin {path_str} has empty id"));
    }
    if desc.export_count > 0 && desc.exports.is_null() {
        return Err(format!("plugin {path_str} has null exports array"));
    }
    // SAFETY: validated non-null array of `export_count` descriptors.
    let raw_exports = if desc.export_count == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(desc.exports, desc.export_count) }
    };

    let mut dll_set = BTreeSet::new();
    let mut exports = Vec::with_capacity(raw_exports.len());
    for raw in raw_exports {
        // SAFETY: validated strings in plugin export descriptor.
        let dll = unsafe { slice_str(raw.dll, raw.dll_len)? }.to_ascii_lowercase();
        // SAFETY: validated strings in plugin export descriptor.
        let name = unsafe { slice_str(raw.name, raw.name_len)? };
        if dll.is_empty() || raw.address == 0 {
            continue;
        }
        dll_set.insert(dll.clone());
        exports.push(Export {
            dll,
            name,
            ordinal: (raw.ordinal != 0).then_some(raw.ordinal),
            address: raw.address,
        });
    }

    Ok(Box::new(PluginTranslation {
        _lib: lib,
        id,
        description,
        dll_names: dll_set.into_iter().collect(),
        exports,
    }))
}
