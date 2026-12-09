//! `d3dcompiler_47.dll` / `d3dcompiler_43.dll` translation: `ID3DBlob` COM object,
//! HLSL compilation via `gfx::dxbc`, blob creation, and disassembly.

use std::ffi::c_void;

use crate::gfx::com::{
    add_ref, query_iids, release, ComObj, Guid, Hresult, E_FAIL, E_INVALIDARG, E_OUTOFMEMORY,
    E_POINTER, IID_ID3D10BLOB, S_OK,
};
use crate::gfx::dxbc;
use crate::k32;
use crate::translate::Export;

#[repr(C)]
pub struct ID3DBlobVtbl {
    pub query_interface:
        unsafe extern "win64" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    pub add_ref: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub release: unsafe extern "win64" fn(*mut c_void) -> u32,
    pub get_buffer_pointer: unsafe extern "win64" fn(*mut c_void) -> *mut c_void,
    pub get_buffer_size: unsafe extern "win64" fn(*mut c_void) -> usize,
}

pub struct BlobData {
    pub bytes: Vec<u8>,
}

type BlobCom = ComObj<ID3DBlobVtbl, BlobData>;

unsafe extern "win64" fn blob_qi(
    this: *mut c_void,
    riid: *const Guid,
    ppv: *mut *mut c_void,
) -> Hresult {
    // SAFETY: valid `ID3DBlob` COM instance.
    unsafe { query_iids::<ID3DBlobVtbl, BlobData>(this, riid, ppv, &[IID_ID3D10BLOB]) }
}

unsafe extern "win64" fn blob_get_ptr(this: *mut c_void) -> *mut c_void {
    if this.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: valid `ID3DBlob` COM instance.
    let obj = unsafe { &mut *(this as *mut BlobCom) };
    obj.data.bytes.as_mut_ptr().cast()
}

unsafe extern "win64" fn blob_get_size(this: *mut c_void) -> usize {
    if this.is_null() {
        return 0;
    }
    // SAFETY: valid `ID3DBlob` COM instance.
    let obj = unsafe { &*(this as *const BlobCom) };
    obj.data.bytes.len()
}

static ID3DBLOB_VTBL: ID3DBlobVtbl = ID3DBlobVtbl {
    query_interface: blob_qi,
    add_ref: add_ref::<ID3DBlobVtbl, BlobData>,
    release: release::<ID3DBlobVtbl, BlobData>,
    get_buffer_pointer: blob_get_ptr,
    get_buffer_size: blob_get_size,
};

pub fn create_blob_from_vec(bytes: Vec<u8>) -> *mut c_void {
    ComObj::into_raw(&ID3DBLOB_VTBL, BlobData { bytes })
}

#[cfg(test)]
pub unsafe fn read_blob_bytes<'a>(blob: *mut c_void) -> Option<&'a [u8]> {
    if blob.is_null() {
        return None;
    }
    // SAFETY: callers pass an `ID3DBlob*` COM pointer.
    let obj = unsafe { &*(blob as *const BlobCom) };
    Some(&obj.data.bytes)
}

#[allow(non_snake_case)]
pub extern "win64" fn d3d_create_blob(size: usize, pp_blob: *mut *mut c_void) -> Hresult {
    if pp_blob.is_null() {
        return E_POINTER;
    }
    if size > 512 * 1024 * 1024 {
        return E_OUTOFMEMORY;
    }
    let ptr = create_blob_from_vec(vec![0u8; size]);
    // SAFETY: checked non-null.
    unsafe { pp_blob.write_unaligned(ptr) };
    S_OK
}

#[allow(non_snake_case)]
pub extern "win64" fn d3d_compile(
    src_data: *const u8,
    src_data_size: usize,
    _source_name: *const u8,
    _defines: *const c_void,
    _include: *const c_void,
    entrypoint: *const u8,
    target: *const u8,
    _flags1: u32,
    _flags2: u32,
    pp_code: *mut *mut c_void,
    pp_error_msgs: *mut *mut c_void,
) -> Hresult {
    if !pp_error_msgs.is_null() {
        // SAFETY: valid out pointer.
        unsafe { pp_error_msgs.write_unaligned(std::ptr::null_mut()) };
    }
    if pp_code.is_null() {
        return E_POINTER;
    }
    // SAFETY: valid out pointer.
    unsafe { pp_code.write_unaligned(std::ptr::null_mut()) };

    if src_data.is_null() || src_data_size == 0 || src_data_size > 16 * 1024 * 1024 {
        return E_INVALIDARG;
    }
    // SAFETY: bounded by `src_data_size`.
    let src_bytes = unsafe { std::slice::from_raw_parts(src_data, src_data_size) };
    let Ok(src_str) = std::str::from_utf8(src_bytes) else {
        return E_INVALIDARG;
    };
    let entry = unsafe { k32::cstr_to_string(entrypoint) }.unwrap_or_else(|| "main".into());
    let tgt = unsafe { k32::cstr_to_string(target) }.unwrap_or_else(|| "ps_4_0".into());

    match dxbc::compile_hlsl(src_str, &entry, &tgt) {
        Ok(bytecode) => {
            let blob = create_blob_from_vec(bytecode);
            // SAFETY: checked non-null.
            unsafe { pp_code.write_unaligned(blob) };
            S_OK
        }
        Err(msg) => {
            if !pp_error_msgs.is_null() {
                let mut err = msg.as_bytes().to_vec();
                err.push(0);
                let eblob = create_blob_from_vec(err);
                // SAFETY: checked non-null.
                unsafe { pp_error_msgs.write_unaligned(eblob) };
            }
            E_FAIL
        }
    }
}

#[allow(non_snake_case)]
pub extern "win64" fn d3d_compile2(
    src_data: *const u8,
    src_data_size: usize,
    source_name: *const u8,
    defines: *const c_void,
    include: *const c_void,
    entrypoint: *const u8,
    target: *const u8,
    flags1: u32,
    flags2: u32,
    _secondary_data_flags: u32,
    _secondary_data: *const c_void,
    _secondary_data_size: usize,
    pp_code: *mut *mut c_void,
    pp_error_msgs: *mut *mut c_void,
) -> Hresult {
    d3d_compile(
        src_data,
        src_data_size,
        source_name,
        defines,
        include,
        entrypoint,
        target,
        flags1,
        flags2,
        pp_code,
        pp_error_msgs,
    )
}

#[allow(non_snake_case)]
pub extern "win64" fn d3d_disassemble(
    src_data: *const u8,
    src_data_size: usize,
    _flags: u32,
    _comments: *const u8,
    pp_disassembly: *mut *mut c_void,
) -> Hresult {
    if pp_disassembly.is_null() {
        return E_POINTER;
    }
    // SAFETY: valid out pointer.
    unsafe { pp_disassembly.write_unaligned(std::ptr::null_mut()) };
    if src_data.is_null() || src_data_size < 32 {
        return E_INVALIDARG;
    }
    // SAFETY: bounded by `src_data_size`.
    let bytes = unsafe { std::slice::from_raw_parts(src_data, src_data_size) };
    match dxbc::parse(bytes) {
        Ok(prog) => {
            let mut text = dxbc::disassemble(&prog).into_bytes();
            text.push(0);
            let blob = create_blob_from_vec(text);
            // SAFETY: checked non-null.
            unsafe { pp_disassembly.write_unaligned(blob) };
            S_OK
        }
        Err(_) => E_FAIL,
    }
}

pub fn exports() -> Vec<Export> {
    vec![
        Export::named("d3dcompiler_47.dll", "D3DCompile", d3d_compile as *const () as usize),
        Export::named("d3dcompiler_47.dll", "D3DCompile2", d3d_compile2 as *const () as usize),
        Export::named("d3dcompiler_47.dll", "D3DCreateBlob", d3d_create_blob as *const () as usize),
        Export::named("d3dcompiler_47.dll", "D3DDisassemble", d3d_disassemble as *const () as usize),
        Export::named("d3dcompiler_43.dll", "D3DCompile", d3d_compile as *const () as usize),
        Export::named("d3dcompiler_43.dll", "D3DCreateBlob", d3d_create_blob as *const () as usize),
        Export::named("d3dcompiler_43.dll", "D3DDisassemble", d3d_disassemble as *const () as usize),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vtable_slot_count_and_compile_roundtrip() {
        assert_eq!(std::mem::size_of::<ID3DBlobVtbl>(), 5 * std::mem::size_of::<usize>());
        let src = b"float4 main() : SV_TARGET { return float4(1.0, 0.5, 0.25, 1.0); }";
        let mut code: *mut c_void = std::ptr::null_mut();
        let mut errs: *mut c_void = std::ptr::null_mut();
        let hr = d3d_compile(
            src.as_ptr(),
            src.len(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            c"main".as_ptr().cast(),
            c"ps_4_0".as_ptr().cast(),
            0,
            0,
            &mut code,
            &mut errs,
        );
        assert_eq!(hr, S_OK);
        assert!(!code.is_null());
        unsafe {
            let size = blob_get_size(code);
            let ptr = blob_get_ptr(code) as *const u8;
            let bytes = std::slice::from_raw_parts(ptr, size);
            let prog = dxbc::parse(bytes).unwrap();
            assert_eq!(prog.stage, dxbc::ShaderStage::Pixel);
            assert_eq!(release::<ID3DBlobVtbl, BlobData>(code), 0);
        }
    }
}
