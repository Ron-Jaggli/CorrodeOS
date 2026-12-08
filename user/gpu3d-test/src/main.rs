//! Ring-3 hardware 3D smoke & conformance test over `corrode_abi::gpu3d`.
//!
//! Runs with ONLY `SERVICE`, `POOL`, `LOG`, and one 64x64 `SURFACE`. Compiles real
//! SPIR-V 1.1 vertex, fragment, and compute shaders on the host GPU via `gpu3d`,
//! checks exact pixel and SSBO readback values, exercises CopyBuffer/CopyTexture
//! and 2-frames-in-flight pipelining, and presents the triangle onto `SURFACE`.

#![no_std]
#![no_main]

extern crate alloc;

mod shaders;

use alloc::vec::Vec;
use corrode_gpu3d::{
    buffer_usage, clear_flags, texture_usage, unpack_adapter_name_words, BlendState, BufferBind,
    Command, CommandStreamEncoder, DepthState, Format, RasterState, ShaderStage, Topology,
    VertexAttr, VertexBinding, VertexBufferBind,
};
use corrode_rt::abi::{gpu3d, rights};
use corrode_rt::{call, call_with, map, map_surface, println, Message};

corrode_rt::entry!(main);

const HEAP_PAGES: usize = 256;
const SHMEM_PAGES: usize = gpu3d::DEFAULT_SHMEM_PAGES;

const CMD_OFF: usize = 0;
const SPV_VS_OFF: usize = 0x10000;
const SPV_FS_OFF: usize = 0x12000;
const SPV_CS_OFF: usize = 0x14000;
const VTX_UP_OFF: usize = 0x20000;
const SSBO_UP_OFF: usize = 0x22000;
const TEX1_RB_OFF: usize = 0x30000;
const TEX2_RB_OFF: usize = 0x38000;
const SSBO_RB_OFF: usize = 0x40000;
const COPY_BUF_RB_OFF: usize = 0x41000;

fn fail(msg: &str) -> ! {
    println!("gpu3d-test : FAIL ({})", msg);
    corrode_rt::exit_with(1);
}

fn ipc_gpu3d(label: u64, words: [u64; 4]) -> [u64; 4] {
    let Ok(rep) = call(gpu3d::SERVICE, Message { label, words }, None) else {
        fail("ipc call failed");
    };
    if rep.message.words[0] != gpu3d::status::OK {
        println!(
            "gpu3d-test : rpc label={} status={} words={:?}",
            label, rep.message.words[0], rep.message.words
        );
        fail("gpu3d call returned error");
    }
    rep.message.words
}

fn submit_and_wait(shmem: *mut u8, ctx_id: u64, enc: &mut CommandStreamEncoder) {
    // SAFETY: `CMD_OFF..SPV_VS_OFF` is our exclusive RW staging window in `shmem`.
    let dst = unsafe { core::slice::from_raw_parts_mut(shmem.add(CMD_OFF), SPV_VS_OFF - CMD_OFF) };
    let Ok(len) = enc.encode_into(dst) else {
        fail("encode failed");
    };
    let ans = ipc_gpu3d(gpu3d::SUBMIT, [ctx_id, CMD_OFF as u64, len as u64, 0]);
    let fence_id = ans[1];
    ipc_gpu3d(gpu3d::WAIT_FENCE, [ctx_id, fence_id, 5_000_000_000, 0]);
    enc.clear();
}

fn submit_async(shmem: *mut u8, ctx_id: u64, enc: &mut CommandStreamEncoder) -> u64 {
    // SAFETY: `CMD_OFF..SPV_VS_OFF` is our exclusive RW staging window in `shmem`.
    let dst = unsafe { core::slice::from_raw_parts_mut(shmem.add(CMD_OFF), SPV_VS_OFF - CMD_OFF) };
    let Ok(len) = enc.encode_into(dst) else {
        fail("encode async failed");
    };
    let fence_id = ipc_gpu3d(gpu3d::SUBMIT, [ctx_id, CMD_OFF as u64, len as u64, 0])[1];
    enc.clear();
    fence_id
}

fn copy_spirv(shmem: *mut u8, offset: usize, words: &[u32]) -> u32 {
    let bytes_len = words.len() * 4;
    for (i, w) in words.iter().enumerate() {
        let le = w.to_le_bytes();
        // SAFETY: SPV offsets lie inside mapped 2 MiB `shmem`.
        unsafe {
            core::ptr::copy_nonoverlapping(le.as_ptr(), shmem.add(offset + i * 4), 4);
        }
    }
    bytes_len as u32
}

fn read_u32_slice(shmem: *const u8, offset: usize, count: usize) -> Vec<u32> {
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let mut b = [0u8; 4];
        unsafe {
            core::ptr::copy_nonoverlapping(shmem.add(offset + i * 4), b.as_mut_ptr(), 4);
        }
        out.push(u32::from_le_bytes(b));
    }
    out
}

fn read_rgba(shmem: *const u8, offset: usize, x: usize, y: usize) -> [u8; 4] {
    let p_off = offset + (y * 64 + x) * 4;
    let mut b = [0u8; 4];
    unsafe {
        core::ptr::copy_nonoverlapping(shmem.add(p_off), b.as_mut_ptr(), 4);
    }
    b
}

fn main() {
    corrode_rt::log::set(gpu3d::LOG);
    if corrode_rt::heap::init(gpu3d::POOL, gpu3d::HEAP, HEAP_PAGES).is_err() {
        fail("heap init");
    }

    // 1. Query adapter capabilities via stateless QUERY_CAPS.
    let c0 = ipc_gpu3d(gpu3d::QUERY_CAPS, [0, 0, 0, 0]);
    let caps_mask = c0[1];
    let vram_mib = c0[2];
    let name_len = c0[3] as usize;
    let Ok(c1) = call(
        gpu3d::SERVICE,
        Message {
            label: gpu3d::QUERY_CAPS,
            words: [0, 1, 0, 0],
        },
        None,
    ) else {
        fail("query name 1");
    };
    let Ok(c2) = call(
        gpu3d::SERVICE,
        Message {
            label: gpu3d::QUERY_CAPS,
            words: [0, 2, 0, 0],
        },
        None,
    ) else {
        fail("query name 2");
    };
    let name_bytes = unpack_adapter_name_words(c1.message.words, c2.message.words, name_len);
    let name = core::str::from_utf8(&name_bytes[..name_len.min(gpu3d::ADAPTER_NAME_MAX)]).unwrap_or("");
    let needed_caps = gpu3d::CAP_CLEAR_PRESENT
        | gpu3d::CAP_COPY_DMA
        | gpu3d::CAP_DRAW_3D
        | gpu3d::CAP_COMPUTE;
    if name.is_empty() || vram_mib == 0 || (caps_mask & needed_caps) != needed_caps {
        fail("missing adapter caps");
    }
    println!(
        "gpu3d-test : adapter = {}, {} MiB VRAM, caps = {:#x}",
        name, vram_mib, caps_mask
    );

    // 2. Allocate and map shared command/staging buffer, then OPEN_CTX.
    let Ok(shmem_bytes) = corrode_rt::alloc(gpu3d::POOL, SHMEM_PAGES, gpu3d::SHMEM) else {
        fail("alloc shmem");
    };
    let Ok(mapped) = map(gpu3d::SHMEM) else {
        fail("map shmem");
    };
    let shmem = mapped.address;
    let Ok(open_rep) = call_with(
        gpu3d::SERVICE,
        Message {
            label: gpu3d::OPEN_CTX,
            words: [shmem_bytes as u64, 0, 0, 0],
        },
        gpu3d::SHMEM,
        rights::READ | rights::WRITE,
        None,
    ) else {
        fail("OPEN_CTX rpc");
    };
    if open_rep.message.words[0] != gpu3d::status::OK {
        fail("OPEN_CTX status");
    }
    let ctx_id = open_rep.message.words[1];

    // Write SPIR-V shaders + vertex/SSBO input payloads into shmem.
    let vs_len = copy_spirv(shmem, SPV_VS_OFF, shaders::TRI_VERT);
    let fs_len = copy_spirv(shmem, SPV_FS_OFF, shaders::TRI_FRAG);
    let cs_len = copy_spirv(shmem, SPV_CS_OFF, shaders::COMP_COMP);

    let verts: [f32; 6] = [0.0, -0.5, 0.5, 0.5, -0.5, 0.5];
    for (i, &f) in verts.iter().enumerate() {
        let b = f.to_bits().to_le_bytes();
        unsafe {
            core::ptr::copy_nonoverlapping(b.as_ptr(), shmem.add(VTX_UP_OFF + i * 4), 4);
        }
    }
    for i in 0..64u32 {
        let b = i.to_le_bytes();
        unsafe {
            core::ptr::copy_nonoverlapping(b.as_ptr(), shmem.add(SSBO_UP_OFF + i as usize * 4), 4);
        }
    }

    let mut enc = CommandStreamEncoder::new();

    // 3. Texture Clear + Readback test.
    let tex_usage = texture_usage::COLOR_ATTACHMENT | texture_usage::TRANSFER_SRC | texture_usage::TRANSFER_DST;
    let _ = enc.push(&Command::CreateTexture {
        id: 1,
        width: 64,
        height: 64,
        format: Format::R8G8B8A8Unorm,
        usage: tex_usage,
    });
    let _ = enc.push(&Command::Clear {
        tex_id: 1,
        color: [1.0, 0.0, 0.0, 1.0],
        depth: 1.0,
        clear_flags: clear_flags::COLOR,
    });
    let _ = enc.push(&Command::ReadbackTexture {
        id: 1,
        x: 0,
        y: 0,
        width: 64,
        height: 64,
        row_pitch: 64 * 4,
        shmem_offset: TEX1_RB_OFF as u64,
    });
    submit_and_wait(shmem, ctx_id, &mut enc);
    if read_rgba(shmem, TEX1_RB_OFF, 0, 0) != [255, 0, 0, 255]
        || read_rgba(shmem, TEX1_RB_OFF, 32, 32) != [255, 0, 0, 255]
    {
        fail("clear texture readback mismatch");
    }

    // 4. SPIR-V Vertex + Fragment Triangle Draw + Readback test.
    let _ = enc.push(&Command::CreateBuffer {
        id: 1,
        size: 24,
        usage: buffer_usage::VERTEX | buffer_usage::TRANSFER_DST,
    });
    let _ = enc.push(&Command::UploadBuffer {
        id: 1,
        dst_offset: 0,
        shmem_offset: VTX_UP_OFF as u64,
        len: 24,
    });
    let _ = enc.push(&Command::CreateShader {
        id: 1,
        stage: ShaderStage::Vertex,
        spirv_offset: SPV_VS_OFF as u64,
        spirv_len: vs_len,
    });
    let _ = enc.push(&Command::CreateShader {
        id: 2,
        stage: ShaderStage::Fragment,
        spirv_offset: SPV_FS_OFF as u64,
        spirv_len: fs_len,
    });
    let _ = enc.push(&Command::CreateGraphicsPipeline {
        id: 1,
        vs_id: 1,
        fs_id: 2,
        color_format: Format::R8G8B8A8Unorm,
        depth_format: Format::None,
        topology: Topology::TriangleList,
        raster: RasterState::default(),
        depth: DepthState::default(),
        blend: BlendState::default(),
        vertex_bindings: alloc::vec![VertexBinding {
            binding: 0,
            stride: 8,
            input_rate: 0,
        }],
        vertex_attrs: alloc::vec![VertexAttr {
            location: 0,
            binding: 0,
            format: Format::R32G32Sfloat,
            offset: 0,
        }],
    });
    let _ = enc.push(&Command::Draw {
        pipeline_id: 1,
        color_tex: 1,
        depth_tex: 0,
        viewport: [0.0, 0.0, 64.0, 64.0, 0.0, 1.0],
        scissor: [0, 0, 64, 64],
        vertex_buffers: alloc::vec![VertexBufferBind {
            buffer_id: 1,
            offset: 0,
        }],
        uniform_buffers: Vec::new(),
        sampled_textures: Vec::new(),
        vertex_count: 3,
        instance_count: 1,
        first_vertex: 0,
        first_instance: 0,
    });
    let _ = enc.push(&Command::ReadbackTexture {
        id: 1,
        x: 0,
        y: 0,
        width: 64,
        height: 64,
        row_pitch: 64 * 4,
        shmem_offset: TEX1_RB_OFF as u64,
    });
    submit_and_wait(shmem, ctx_id, &mut enc);
    let corner = read_rgba(shmem, TEX1_RB_OFF, 0, 0);
    let center = read_rgba(shmem, TEX1_RB_OFF, 32, 32);
    if corner != [255, 0, 0, 255] || center != [0, 255, 0, 255] {
        println!("gpu3d-test : triangle corner={:?} center={:?}", corner, center);
        fail("triangle pixel verification failed");
    }

    // 5. SPIR-V Compute Shader Dispatch (`data[i] = data[i] * 3u + 7u`).
    let _ = enc.push(&Command::CreateBuffer {
        id: 2,
        size: 256,
        usage: buffer_usage::STORAGE | buffer_usage::TRANSFER_SRC | buffer_usage::TRANSFER_DST,
    });
    let _ = enc.push(&Command::UploadBuffer {
        id: 2,
        dst_offset: 0,
        shmem_offset: SSBO_UP_OFF as u64,
        len: 256,
    });
    let _ = enc.push(&Command::CreateShader {
        id: 3,
        stage: ShaderStage::Compute,
        spirv_offset: SPV_CS_OFF as u64,
        spirv_len: cs_len,
    });
    let _ = enc.push(&Command::CreateComputePipeline {
        id: 2,
        cs_id: 3,
        uniform_count: 0,
        storage_count: 1,
        texture_count: 0,
    });
    let _ = enc.push(&Command::Dispatch {
        pipeline_id: 2,
        uniform_buffers: Vec::new(),
        storage_buffers: alloc::vec![BufferBind {
            binding: 0,
            buffer_id: 2,
            offset: 0,
            range: 256,
        }],
        sampled_textures: Vec::new(),
        groups: [1, 1, 1],
    });
    let _ = enc.push(&Command::ReadbackBuffer {
        id: 2,
        src_offset: 0,
        shmem_offset: SSBO_RB_OFF as u64,
        len: 256,
    });
    submit_and_wait(shmem, ctx_id, &mut enc);
    let cs_out = read_u32_slice(shmem, SSBO_RB_OFF, 64);
    for (i, &val) in cs_out.iter().enumerate() {
        let expected = (i as u32) * 3 + 7;
        if val != expected {
            println!("gpu3d-test : compute[{}] = {}, expected {}", i, val, expected);
            fail("compute output mismatch");
        }
    }

    // 6. CopyBuffer & CopyTexture + 2-frames-in-flight test.
    let _ = enc.push(&Command::CreateBuffer {
        id: 3,
        size: 256,
        usage: buffer_usage::TRANSFER_SRC | buffer_usage::TRANSFER_DST,
    });
    let _ = enc.push(&Command::CreateTexture {
        id: 2,
        width: 64,
        height: 64,
        format: Format::R8G8B8A8Unorm,
        usage: tex_usage,
    });
    let _ = enc.push(&Command::CopyBuffer {
        src_id: 2,
        src_offset: 0,
        dst_id: 3,
        dst_offset: 0,
        len: 256,
    });
    let _ = enc.push(&Command::Clear {
        tex_id: 2,
        color: [0.0, 0.0, 1.0, 1.0],
        depth: 1.0,
        clear_flags: clear_flags::COLOR,
    });
    let fence_a = submit_async(shmem, ctx_id, &mut enc);

    let _ = enc.push(&Command::CopyTexture {
        src_id: 1,
        src_x: 0,
        src_y: 0,
        dst_id: 2,
        dst_x: 0,
        dst_y: 0,
        width: 64,
        height: 64,
    });
    let _ = enc.push(&Command::ReadbackBuffer {
        id: 3,
        src_offset: 0,
        shmem_offset: COPY_BUF_RB_OFF as u64,
        len: 256,
    });
    let _ = enc.push(&Command::ReadbackTexture {
        id: 2,
        x: 0,
        y: 0,
        width: 64,
        height: 64,
        row_pitch: 64 * 4,
        shmem_offset: TEX2_RB_OFF as u64,
    });
    let fence_b = submit_async(shmem, ctx_id, &mut enc);

    ipc_gpu3d(gpu3d::WAIT_FENCE, [ctx_id, fence_a, 5_000_000_000, 0]);
    ipc_gpu3d(gpu3d::WAIT_FENCE, [ctx_id, fence_b, 5_000_000_000, 0]);

    let cp_out = read_u32_slice(shmem, COPY_BUF_RB_OFF, 64);
    if cp_out != cs_out
        || read_rgba(shmem, TEX2_RB_OFF, 0, 0) != [255, 0, 0, 255]
        || read_rgba(shmem, TEX2_RB_OFF, 32, 32) != [0, 255, 0, 255]
    {
        fail("copy/2-in-flight verification failed");
    }

    // 7. Present rendered triangle texture onto `gpu3d::SURFACE` and check XRGB8888 pixels.
    let Ok(pres_rep) = call_with(
        gpu3d::SERVICE,
        Message {
            label: gpu3d::PRESENT_SURFACE,
            words: [ctx_id, 1, fence_b, gpu3d::PRESENT_FLAG_COMMIT],
        },
        gpu3d::SURFACE,
        rights::READ | rights::WRITE,
        None,
    ) else {
        fail("PRESENT_SURFACE rpc");
    };
    if pres_rep.message.words[0] != gpu3d::status::OK {
        fail("PRESENT_SURFACE status");
    }
    let Ok(surf) = map_surface(gpu3d::SURFACE) else {
        fail("map surface");
    };
    let stride = surf.pitch as usize / 4;
    let (surf_corner, surf_center) = unsafe {
        (
            surf.address.read_volatile(),
            surf.address.add(32 * stride + 32).read_volatile(),
        )
    };
    if (surf_corner & 0x00ff_ffff) != 0x00ff_0000
        || (surf_center & 0x00ff_ffff) != 0x0000_ff00
    {
        println!(
            "gpu3d-test : surface corner={:#08x} center={:#08x}",
            surf_corner, surf_center
        );
        fail("presented surface pixels mismatch");
    }

    // 8. Close context cleanly.
    ipc_gpu3d(gpu3d::CLOSE_CTX, [ctx_id, 0, 0, 0]);
    println!("gpu3d-test : PASS (SPIR-V triangle, compute, copy, 2-in-flight, surface present)");
}
