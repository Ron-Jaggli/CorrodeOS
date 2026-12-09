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

unsafe impl Sync for VerdigrisPluginExport {}
unsafe impl Sync for VerdigrisPluginDesc {}

#[no_mangle]
pub extern "win64" fn plugin_magic(x: i32) -> i32 {
    x * 10 + 7
}

static DLL_NAME: &[u8] = b"custom_plugin.dll";
static FN_NAME: &[u8] = b"PluginMagic";
static ID_NAME: &[u8] = b"custom_plugin";
static DESC_TEXT: &[u8] = b"Sample Rust translation plugin";

static mut EXPORTS: [VerdigrisPluginExport; 1] = [VerdigrisPluginExport {
    dll: DLL_NAME.as_ptr(),
    dll_len: DLL_NAME.len(),
    name: FN_NAME.as_ptr(),
    name_len: FN_NAME.len(),
    ordinal: 0,
    address: 0,
}];

static mut DESC: VerdigrisPluginDesc = VerdigrisPluginDesc {
    abi_version: 1,
    id: ID_NAME.as_ptr(),
    id_len: ID_NAME.len(),
    description: DESC_TEXT.as_ptr(),
    description_len: DESC_TEXT.len(),
    exports: core::ptr::null(),
    export_count: 1,
};

#[no_mangle]
pub extern "C" fn verdigris_plugin_init() -> *const VerdigrisPluginDesc {
    unsafe {
        EXPORTS[0].address = plugin_magic as *const () as usize;
        DESC.exports = EXPORTS.as_ptr();
        &raw const DESC
    }
}
