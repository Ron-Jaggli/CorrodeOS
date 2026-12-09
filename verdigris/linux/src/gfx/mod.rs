//! Windows graphics & 3D subsystem translations:
//! Direct3D 11 (`d3d11.dll`), Direct3D 12 (`d3d12.dll`), DXGI (`dxgi.dll`),
//! D3DCompiler (`d3dcompiler_47.dll`), Direct3D 9 (`d3d9.dll`),
//! OpenGL (`opengl32.dll`), and Vulkan (`vulkan-1.dll`).

pub mod com;
pub mod d3d11;
pub mod d3d12;
pub mod d3d9;
pub mod d3dcompiler;
pub mod dxbc;
pub mod dxgi;
pub mod opengl;
pub mod raster;
pub mod spirv;
pub mod vk_backend;
pub mod vulkan;
mod vulkan_procs;

use crate::translate::{Category, Export, Translation};

pub struct Direct3D11Translation;
impl Translation for Direct3D11Translation {
    fn id(&self) -> &str {
        "d3d11"
    }
    fn description(&self) -> &str {
        "Direct3D 11 device/context pipeline, SM4/SM5 DXBC->SPIR-V Vulkan GPU + CPU fallback"
    }
    fn category(&self) -> Category {
        Category::Graphics3D
    }
    fn dlls(&self) -> Vec<&str> {
        vec!["d3d11.dll"]
    }
    fn exports(&self) -> Vec<Export> {
        d3d11::exports()
    }
}

pub struct DxgiTranslation;
impl Translation for DxgiTranslation {
    fn id(&self) -> &str {
        "dxgi"
    }
    fn description(&self) -> &str {
        "DXGI 1.1-1.4 factory, adapter enumeration, and swap-chain presentation"
    }
    fn category(&self) -> Category {
        Category::Graphics3D
    }
    fn dlls(&self) -> Vec<&str> {
        vec!["dxgi.dll"]
    }
    fn exports(&self) -> Vec<Export> {
        dxgi::exports()
    }
}

pub struct D3dCompilerTranslation;
impl Translation for D3dCompilerTranslation {
    fn id(&self) -> &str {
        "d3dcompiler"
    }
    fn description(&self) -> &str {
        "HLSL-to-DXBC compiler, ID3DBlob, and SM4/SM5 disassembler"
    }
    fn category(&self) -> Category {
        Category::Graphics3D
    }
    fn dlls(&self) -> Vec<&str> {
        vec!["d3dcompiler_47.dll", "d3dcompiler_43.dll"]
    }
    fn exports(&self) -> Vec<Export> {
        d3dcompiler::exports()
    }
}

pub struct Direct3D9Translation;
impl Translation for Direct3D9Translation {
    fn id(&self) -> &str {
        "d3d9"
    }
    fn description(&self) -> &str {
        "Direct3D 9 fixed-function + SM2/SM3 shader Vulkan GPU + CPU software fallback"
    }
    fn category(&self) -> Category {
        Category::Graphics3D
    }
    fn dlls(&self) -> Vec<&str> {
        vec!["d3d9.dll"]
    }
    fn exports(&self) -> Vec<Export> {
        d3d9::exports()
    }
}

pub struct OpenGlTranslation;
impl Translation for OpenGlTranslation {
    fn id(&self) -> &str {
        "opengl32"
    }
    fn description(&self) -> &str {
        "Windows WGL/OpenGL 1.1-4.6 Win64 wrappers bridged to Linux libGL/GLX"
    }
    fn category(&self) -> Category {
        Category::Graphics3D
    }
    fn dlls(&self) -> Vec<&str> {
        vec!["opengl32.dll"]
    }
    fn exports(&self) -> Vec<Export> {
        opengl::exports()
    }
}

pub struct VulkanTranslation;
impl Translation for VulkanTranslation {
    fn id(&self) -> &str {
        "vulkan"
    }
    fn description(&self) -> &str {
        "Vulkan 1.0-1.4 ICD Win64 cached wrappers with VK_KHR_win32_surface -> Xlib/Headless"
    }
    fn category(&self) -> Category {
        Category::Graphics3D
    }
    fn dlls(&self) -> Vec<&str> {
        vec!["vulkan-1.dll"]
    }
    fn exports(&self) -> Vec<Export> {
        vulkan::exports()
    }
}

pub struct Direct3D12Translation;
impl Translation for Direct3D12Translation {
    fn id(&self) -> &str {
        "d3d12"
    }
    fn description(&self) -> &str {
        "Direct3D 12 device, command queue/list, heaps, PSOs on Vulkan GPU + CPU fallback"
    }
    fn category(&self) -> Category {
        Category::Graphics3D
    }
    fn dlls(&self) -> Vec<&str> {
        vec!["d3d12.dll"]
    }
    fn exports(&self) -> Vec<Export> {
        d3d12::exports()
    }
}

pub fn push_translations(items: &mut Vec<Box<dyn Translation>>) {
    items.push(Box::new(Direct3D11Translation));
    items.push(Box::new(Direct3D12Translation));
    items.push(Box::new(DxgiTranslation));
    items.push(Box::new(D3dCompilerTranslation));
    items.push(Box::new(Direct3D9Translation));
    items.push(Box::new(OpenGlTranslation));
    items.push(Box::new(VulkanTranslation));
}
