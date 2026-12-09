//! Driver-agnostic hardware 3D command stream wire codec.
//!
//! Defines the `no_std + alloc` wire encoding and strict validation/decoding for
//! `corrode_abi::gpu3d`, shared between ring-3 clients (including future
//! `verdigris/linux/src/gfx/` integration) and any 3D-capable GPU driver
//! (`user/virtio-gpu` via VirtIO-GPU Venus or native `user/nvidia`).

#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::vec::Vec;
use corrode_abi::gpu3d;

pub const STREAM_MAGIC: u32 = 0x3344_5047; // "GPD3" LE
pub const STREAM_VERSION: u32 = 1;
pub const STREAM_HEADER_LEN: usize = 16;
pub const RECORD_HEADER_LEN: usize = 8;
pub const ADAPTER_CAPS_LEN: usize = 84;
pub const SPIRV_MAGIC: u32 = 0x0723_0203;

pub const MAX_COMMANDS: usize = 4096;
pub const MAX_VERTEX_BINDINGS: usize = 16;
pub const MAX_VERTEX_ATTRS: usize = 16;
pub const MAX_RESOURCE_BINDS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    TooShort,
    BadMagic,
    UnsupportedVersion,
    LengthMismatch,
    TooManyCommands,
    UnknownOpcode(u16),
    BadEnum,
    TooManyItems,
    BufferFull,
    BadSpirv,
}

pub mod opcode {
    pub const CREATE_BUFFER: u16 = 1;
    pub const DESTROY_BUFFER: u16 = 2;
    pub const UPLOAD_BUFFER: u16 = 3;
    pub const READBACK_BUFFER: u16 = 4;
    pub const CREATE_TEXTURE: u16 = 5;
    pub const DESTROY_TEXTURE: u16 = 6;
    pub const UPLOAD_TEXTURE: u16 = 7;
    pub const READBACK_TEXTURE: u16 = 8;
    pub const CREATE_SHADER: u16 = 9;
    pub const CREATE_GRAPHICS_PIPELINE: u16 = 10;
    pub const CREATE_COMPUTE_PIPELINE: u16 = 11;
    pub const CLEAR: u16 = 12;
    pub const DRAW: u16 = 13;
    pub const DRAW_INDEXED: u16 = 14;
    pub const DISPATCH: u16 = 15;
    pub const COPY_BUFFER: u16 = 16;
    pub const COPY_TEXTURE: u16 = 17;
    pub const BLIT: u16 = 18;
    pub const PRESENT: u16 = 19;
}

pub mod buffer_usage {
    pub const TRANSFER_SRC: u32 = 1 << 0;
    pub const TRANSFER_DST: u32 = 1 << 1;
    pub const UNIFORM: u32 = 1 << 2;
    pub const STORAGE: u32 = 1 << 3;
    pub const INDEX: u32 = 1 << 4;
    pub const VERTEX: u32 = 1 << 5;
    pub const ALL: u32 = 0x3f;
}

pub mod texture_usage {
    pub const TRANSFER_SRC: u32 = 1 << 0;
    pub const TRANSFER_DST: u32 = 1 << 1;
    pub const SAMPLED: u32 = 1 << 2;
    pub const COLOR_ATTACHMENT: u32 = 1 << 3;
    pub const DEPTH_STENCIL: u32 = 1 << 4;
    pub const ALL: u32 = 0x1f;
}

pub mod clear_flags {
    pub const COLOR: u32 = 1 << 0;
    pub const DEPTH: u32 = 1 << 1;
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    None = 0,
    R8G8B8A8Unorm = 1,
    B8G8R8A8Unorm = 2,
    D32Sfloat = 3,
    R32Sfloat = 4,
    R32G32Sfloat = 5,
    R32G32B32Sfloat = 6,
    R32G32B32A32Sfloat = 7,
}

impl Format {
    pub fn from_u32(v: u32) -> Result<Self, WireError> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::R8G8B8A8Unorm),
            2 => Ok(Self::B8G8R8A8Unorm),
            3 => Ok(Self::D32Sfloat),
            4 => Ok(Self::R32Sfloat),
            5 => Ok(Self::R32G32Sfloat),
            6 => Ok(Self::R32G32B32Sfloat),
            7 => Ok(Self::R32G32B32A32Sfloat),
            _ => Err(WireError::BadEnum),
        }
    }

    pub const fn bytes_per_pixel(self) -> Option<u32> {
        match self {
            Self::R8G8B8A8Unorm | Self::B8G8R8A8Unorm | Self::D32Sfloat | Self::R32Sfloat => Some(4),
            Self::R32G32Sfloat => Some(8),
            Self::R32G32B32Sfloat => Some(12),
            Self::R32G32B32A32Sfloat => Some(16),
            Self::None => None,
        }
    }
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderStage {
    Vertex = 1,
    Fragment = 2,
    Compute = 3,
}

impl ShaderStage {
    pub fn from_u32(v: u32) -> Result<Self, WireError> {
        match v {
            1 => Ok(Self::Vertex),
            2 => Ok(Self::Fragment),
            3 => Ok(Self::Compute),
            _ => Err(WireError::BadEnum),
        }
    }
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topology {
    PointList = 0,
    LineList = 1,
    LineStrip = 2,
    TriangleList = 3,
    TriangleStrip = 4,
}

impl Topology {
    pub fn from_u32(v: u32) -> Result<Self, WireError> {
        match v {
            0 => Ok(Self::PointList),
            1 => Ok(Self::LineList),
            2 => Ok(Self::LineStrip),
            3 => Ok(Self::TriangleList),
            4 => Ok(Self::TriangleStrip),
            _ => Err(WireError::BadEnum),
        }
    }
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillMode {
    Solid = 0,
    Wireframe = 1,
}

impl FillMode {
    pub fn from_u32(v: u32) -> Result<Self, WireError> {
        match v {
            0 => Ok(Self::Solid),
            1 => Ok(Self::Wireframe),
            _ => Err(WireError::BadEnum),
        }
    }
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CullMode {
    None = 0,
    Front = 1,
    Back = 2,
}

impl CullMode {
    pub fn from_u32(v: u32) -> Result<Self, WireError> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Front),
            2 => Ok(Self::Back),
            _ => Err(WireError::BadEnum),
        }
    }
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmpFunc {
    Never = 0,
    Less = 1,
    Equal = 2,
    LessEqual = 3,
    Greater = 4,
    NotEqual = 5,
    GreaterEqual = 6,
    Always = 7,
}

impl CmpFunc {
    pub fn from_u32(v: u32) -> Result<Self, WireError> {
        match v {
            0 => Ok(Self::Never),
            1 => Ok(Self::Less),
            2 => Ok(Self::Equal),
            3 => Ok(Self::LessEqual),
            4 => Ok(Self::Greater),
            5 => Ok(Self::NotEqual),
            6 => Ok(Self::GreaterEqual),
            7 => Ok(Self::Always),
            _ => Err(WireError::BadEnum),
        }
    }
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlendFactor {
    Zero = 0,
    One = 1,
    SrcAlpha = 2,
    InvSrcAlpha = 3,
    DstAlpha = 4,
    InvDstAlpha = 5,
    SrcColor = 6,
    InvSrcColor = 7,
    DstColor = 8,
    InvDstColor = 9,
}

impl BlendFactor {
    pub fn from_u32(v: u32) -> Result<Self, WireError> {
        match v {
            0 => Ok(Self::Zero),
            1 => Ok(Self::One),
            2 => Ok(Self::SrcAlpha),
            3 => Ok(Self::InvSrcAlpha),
            4 => Ok(Self::DstAlpha),
            5 => Ok(Self::InvDstAlpha),
            6 => Ok(Self::SrcColor),
            7 => Ok(Self::InvSrcColor),
            8 => Ok(Self::DstColor),
            9 => Ok(Self::InvDstColor),
            _ => Err(WireError::BadEnum),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdapterCaps {
    pub name: [u8; gpu3d::ADAPTER_NAME_MAX],
    pub vram_mib: u32,
    pub caps: u32,
    pub max_frames_in_flight: u32,
    pub vendor_id: u32,
    pub device_id: u32,
}

impl AdapterCaps {
    pub fn from_name(
        name_bytes: &[u8],
        vram_mib: u32,
        caps: u32,
        max_frames_in_flight: u32,
        vendor_id: u32,
        device_id: u32,
    ) -> Self {
        let mut name = [0u8; gpu3d::ADAPTER_NAME_MAX];
        let n = name_bytes.len().min(name.len());
        name[..n].copy_from_slice(&name_bytes[..n]);
        Self {
            name,
            vram_mib,
            caps,
            max_frames_in_flight,
            vendor_id,
            device_id,
        }
    }

    pub fn name_bytes(&self) -> &[u8] {
        let len = self
            .name
            .iter()
            .position(|b| *b == 0)
            .unwrap_or(self.name.len());
        &self.name[..len]
    }

    pub fn name_str(&self) -> &str {
        core::str::from_utf8(self.name_bytes()).unwrap_or("")
    }

    pub fn encode(&self, out: &mut [u8]) -> Result<usize, WireError> {
        if out.len() < ADAPTER_CAPS_LEN {
            return Err(WireError::BufferFull);
        }
        out[..64].copy_from_slice(&self.name);
        out[64..68].copy_from_slice(&self.vram_mib.to_le_bytes());
        out[68..72].copy_from_slice(&self.caps.to_le_bytes());
        out[72..76].copy_from_slice(&self.max_frames_in_flight.to_le_bytes());
        out[76..80].copy_from_slice(&self.vendor_id.to_le_bytes());
        out[80..84].copy_from_slice(&self.device_id.to_le_bytes());
        Ok(ADAPTER_CAPS_LEN)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        if bytes.len() < ADAPTER_CAPS_LEN {
            return Err(WireError::TooShort);
        }
        let mut name = [0u8; gpu3d::ADAPTER_NAME_MAX];
        name.copy_from_slice(&bytes[..64]);
        let r32 = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        Ok(Self {
            name,
            vram_mib: r32(64),
            caps: r32(68),
            max_frames_in_flight: r32(72),
            vendor_id: r32(76),
            device_id: r32(80),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VertexBinding {
    pub binding: u32,
    pub stride: u32,
    pub input_rate: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VertexAttr {
    pub location: u32,
    pub binding: u32,
    pub format: Format,
    pub offset: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RasterState {
    pub fill_mode: FillMode,
    pub cull_mode: CullMode,
    pub front_ccw: bool,
}

impl Default for RasterState {
    fn default() -> Self {
        Self {
            fill_mode: FillMode::Solid,
            cull_mode: CullMode::None,
            front_ccw: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DepthState {
    pub test: bool,
    pub write: bool,
    pub func: CmpFunc,
}

impl Default for DepthState {
    fn default() -> Self {
        Self {
            test: false,
            write: true,
            func: CmpFunc::Less,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlendState {
    pub enable: bool,
    pub src_color: BlendFactor,
    pub dst_color: BlendFactor,
    pub src_alpha: BlendFactor,
    pub dst_alpha: BlendFactor,
    pub write_mask: u8,
}

impl Default for BlendState {
    fn default() -> Self {
        Self {
            enable: false,
            src_color: BlendFactor::One,
            dst_color: BlendFactor::Zero,
            src_alpha: BlendFactor::One,
            dst_alpha: BlendFactor::Zero,
            write_mask: 0xf,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VertexBufferBind {
    pub buffer_id: u32,
    pub offset: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BufferBind {
    pub binding: u32,
    pub buffer_id: u32,
    pub offset: u64,
    pub range: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureBind {
    pub binding: u32,
    pub tex_id: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    CreateBuffer {
        id: u32,
        size: u64,
        usage: u32,
    },
    DestroyBuffer {
        id: u32,
    },
    UploadBuffer {
        id: u32,
        dst_offset: u64,
        shmem_offset: u64,
        len: u64,
    },
    ReadbackBuffer {
        id: u32,
        src_offset: u64,
        shmem_offset: u64,
        len: u64,
    },
    CreateTexture {
        id: u32,
        width: u32,
        height: u32,
        format: Format,
        usage: u32,
    },
    DestroyTexture {
        id: u32,
    },
    UploadTexture {
        id: u32,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        row_pitch: u32,
        shmem_offset: u64,
    },
    ReadbackTexture {
        id: u32,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        row_pitch: u32,
        shmem_offset: u64,
    },
    CreateShader {
        id: u32,
        stage: ShaderStage,
        spirv_offset: u64,
        spirv_len: u32,
    },
    CreateGraphicsPipeline {
        id: u32,
        vs_id: u32,
        fs_id: u32,
        color_format: Format,
        depth_format: Format,
        topology: Topology,
        raster: RasterState,
        depth: DepthState,
        blend: BlendState,
        vertex_bindings: Vec<VertexBinding>,
        vertex_attrs: Vec<VertexAttr>,
    },
    CreateComputePipeline {
        id: u32,
        cs_id: u32,
        uniform_count: u32,
        storage_count: u32,
        texture_count: u32,
    },
    Clear {
        tex_id: u32,
        color: [f32; 4],
        depth: f32,
        clear_flags: u32,
    },
    Draw {
        pipeline_id: u32,
        color_tex: u32,
        depth_tex: u32,
        viewport: [f32; 6],
        scissor: [i32; 4],
        vertex_buffers: Vec<VertexBufferBind>,
        uniform_buffers: Vec<BufferBind>,
        sampled_textures: Vec<TextureBind>,
        vertex_count: u32,
        instance_count: u32,
        first_vertex: u32,
        first_instance: u32,
    },
    DrawIndexed {
        pipeline_id: u32,
        color_tex: u32,
        depth_tex: u32,
        viewport: [f32; 6],
        scissor: [i32; 4],
        vertex_buffers: Vec<VertexBufferBind>,
        index_buffer: u32,
        index_offset: u64,
        index_u16: bool,
        uniform_buffers: Vec<BufferBind>,
        sampled_textures: Vec<TextureBind>,
        index_count: u32,
        instance_count: u32,
        first_index: u32,
        vertex_offset: i32,
        first_instance: u32,
    },
    Dispatch {
        pipeline_id: u32,
        uniform_buffers: Vec<BufferBind>,
        storage_buffers: Vec<BufferBind>,
        sampled_textures: Vec<TextureBind>,
        groups: [u32; 3],
    },
    CopyBuffer {
        src_id: u32,
        src_offset: u64,
        dst_id: u32,
        dst_offset: u64,
        len: u64,
    },
    CopyTexture {
        src_id: u32,
        src_x: u32,
        src_y: u32,
        dst_id: u32,
        dst_x: u32,
        dst_y: u32,
        width: u32,
        height: u32,
    },
    Blit {
        src_id: u32,
        src_rect: [i32; 4],
        dst_id: u32,
        dst_rect: [i32; 4],
        linear: bool,
    },
    Present {
        tex_id: u32,
        surface_slot: u32,
        fence_id: u64,
    },
}

/// Validate raw SPIR-V shader data bytes (never executable memory).
pub fn validate_spirv(bytes: &[u8]) -> Result<(), WireError> {
    if bytes.len() < 20 || !bytes.len().is_multiple_of(4) {
        return Err(WireError::BadSpirv);
    }
    let magic = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if magic != SPIRV_MAGIC {
        return Err(WireError::BadSpirv);
    }
    Ok(())
}

/// Write raw adapter name words as returned by `QUERY_CAPS(0, 1..2)`.
pub fn unpack_adapter_name_words(w1: [u64; 4], w2: [u64; 4], len: usize) -> [u8; gpu3d::ADAPTER_NAME_MAX] {
    let mut out = [0u8; gpu3d::ADAPTER_NAME_MAX];
    for (i, w) in w1.iter().chain(w2.iter()).enumerate() {
        out[i * 8..(i + 1) * 8].copy_from_slice(&w.to_le_bytes());
    }
    let clamped = len.min(out.len());
    out[clamped..].fill(0);
    out
}

pub fn pack_adapter_name_words(name: &[u8]) -> ([u64; 4], [u64; 4], usize) {
    let mut buf = [0u8; gpu3d::ADAPTER_NAME_MAX];
    let n = name.len().min(buf.len());
    buf[..n].copy_from_slice(&name[..n]);
    let mut w1 = [0u64; 4];
    let mut w2 = [0u64; 4];
    for i in 0..4 {
        w1[i] = u64::from_le_bytes(buf[i * 8..(i + 1) * 8].try_into().unwrap());
        w2[i] = u64::from_le_bytes(buf[32 + i * 8..32 + (i + 1) * 8].try_into().unwrap());
    }
    (w1, w2, n)
}

pub struct CommandStreamEncoder {
    buf: Vec<u8>,
    count: u32,
}

impl Default for CommandStreamEncoder {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandStreamEncoder {
    pub fn new() -> Self {
        let mut buf = Vec::with_capacity(256);
        buf.resize(STREAM_HEADER_LEN, 0);
        Self { buf, count: 0 }
    }

    pub fn clear(&mut self) {
        self.buf.truncate(STREAM_HEADER_LEN);
        self.buf[..STREAM_HEADER_LEN].fill(0);
        self.count = 0;
    }

    pub fn command_count(&self) -> u32 {
        self.count
    }

    fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }

    fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn vertex_binds(&mut self, items: &[VertexBufferBind]) {
        self.u32(items.len() as u32);
        for item in items {
            self.u32(item.buffer_id);
            self.u32(0);
            self.u64(item.offset);
        }
    }

    fn buffer_binds(&mut self, items: &[BufferBind]) {
        self.u32(items.len() as u32);
        for item in items {
            self.u32(item.binding);
            self.u32(item.buffer_id);
            self.u64(item.offset);
            self.u64(item.range);
        }
    }

    fn texture_binds(&mut self, items: &[TextureBind]) {
        self.u32(items.len() as u32);
        for item in items {
            self.u32(item.binding);
            self.u32(item.tex_id);
        }
    }

    pub fn push(&mut self, cmd: &Command) -> Result<(), WireError> {
        if self.count as usize >= MAX_COMMANDS {
            return Err(WireError::TooManyCommands);
        }
        let op = match cmd {
            Command::CreateBuffer { .. } => opcode::CREATE_BUFFER,
            Command::DestroyBuffer { .. } => opcode::DESTROY_BUFFER,
            Command::UploadBuffer { .. } => opcode::UPLOAD_BUFFER,
            Command::ReadbackBuffer { .. } => opcode::READBACK_BUFFER,
            Command::CreateTexture { .. } => opcode::CREATE_TEXTURE,
            Command::DestroyTexture { .. } => opcode::DESTROY_TEXTURE,
            Command::UploadTexture { .. } => opcode::UPLOAD_TEXTURE,
            Command::ReadbackTexture { .. } => opcode::READBACK_TEXTURE,
            Command::CreateShader { .. } => opcode::CREATE_SHADER,
            Command::CreateGraphicsPipeline { .. } => opcode::CREATE_GRAPHICS_PIPELINE,
            Command::CreateComputePipeline { .. } => opcode::CREATE_COMPUTE_PIPELINE,
            Command::Clear { .. } => opcode::CLEAR,
            Command::Draw { .. } => opcode::DRAW,
            Command::DrawIndexed { .. } => opcode::DRAW_INDEXED,
            Command::Dispatch { .. } => opcode::DISPATCH,
            Command::CopyBuffer { .. } => opcode::COPY_BUFFER,
            Command::CopyTexture { .. } => opcode::COPY_TEXTURE,
            Command::Blit { .. } => opcode::BLIT,
            Command::Present { .. } => opcode::PRESENT,
        };

        let header_at = self.buf.len();
        self.u16(op);
        self.u16(0);
        self.u32(0);
        let payload_at = self.buf.len();

        match cmd {
            Command::CreateBuffer { id, size, usage } => {
                self.u32(*id);
                self.u32(*usage);
                self.u64(*size);
            }
            Command::DestroyBuffer { id } | Command::DestroyTexture { id } => {
                self.u32(*id);
            }
            Command::UploadBuffer {
                id,
                dst_offset,
                shmem_offset,
                len,
            } => {
                self.u32(*id);
                self.u64(*dst_offset);
                self.u64(*shmem_offset);
                self.u64(*len);
            }
            Command::ReadbackBuffer {
                id,
                src_offset,
                shmem_offset,
                len,
            } => {
                self.u32(*id);
                self.u64(*src_offset);
                self.u64(*shmem_offset);
                self.u64(*len);
            }
            Command::CreateTexture {
                id,
                width,
                height,
                format,
                usage,
            } => {
                self.u32(*id);
                self.u32(*width);
                self.u32(*height);
                self.u32(*format as u32);
                self.u32(*usage);
            }
            Command::UploadTexture {
                id,
                x,
                y,
                width,
                height,
                row_pitch,
                shmem_offset,
            }
            | Command::ReadbackTexture {
                id,
                x,
                y,
                width,
                height,
                row_pitch,
                shmem_offset,
            } => {
                self.u32(*id);
                self.u32(*x);
                self.u32(*y);
                self.u32(*width);
                self.u32(*height);
                self.u32(*row_pitch);
                self.u64(*shmem_offset);
            }
            Command::CreateShader {
                id,
                stage,
                spirv_offset,
                spirv_len,
            } => {
                self.u32(*id);
                self.u32(*stage as u32);
                self.u64(*spirv_offset);
                self.u32(*spirv_len);
            }
            Command::CreateGraphicsPipeline {
                id,
                vs_id,
                fs_id,
                color_format,
                depth_format,
                topology,
                raster,
                depth,
                blend,
                vertex_bindings,
                vertex_attrs,
            } => {
                if vertex_bindings.len() > MAX_VERTEX_BINDINGS
                    || vertex_attrs.len() > MAX_VERTEX_ATTRS
                {
                    self.buf.truncate(header_at);
                    return Err(WireError::TooManyItems);
                }
                self.u32(*id);
                self.u32(*vs_id);
                self.u32(*fs_id);
                self.u32(*color_format as u32);
                self.u32(*depth_format as u32);
                self.u32(*topology as u32);
                self.u32(raster.fill_mode as u32);
                self.u32(raster.cull_mode as u32);
                self.u32(u32::from(raster.front_ccw));
                self.u32(u32::from(depth.test));
                self.u32(u32::from(depth.write));
                self.u32(depth.func as u32);
                self.u32(u32::from(blend.enable));
                self.u32(blend.src_color as u32);
                self.u32(blend.dst_color as u32);
                self.u32(blend.src_alpha as u32);
                self.u32(blend.dst_alpha as u32);
                self.u32(u32::from(blend.write_mask));
                self.u32(vertex_bindings.len() as u32);
                self.u32(vertex_attrs.len() as u32);
                for vb in vertex_bindings {
                    self.u32(vb.binding);
                    self.u32(vb.stride);
                    self.u32(vb.input_rate);
                }
                for va in vertex_attrs {
                    self.u32(va.location);
                    self.u32(va.binding);
                    self.u32(va.format as u32);
                    self.u32(va.offset);
                }
            }
            Command::CreateComputePipeline {
                id,
                cs_id,
                uniform_count,
                storage_count,
                texture_count,
            } => {
                self.u32(*id);
                self.u32(*cs_id);
                self.u32(*uniform_count);
                self.u32(*storage_count);
                self.u32(*texture_count);
            }
            Command::Clear {
                tex_id,
                color,
                depth,
                clear_flags,
            } => {
                self.u32(*tex_id);
                for c in color {
                    self.f32(*c);
                }
                self.f32(*depth);
                self.u32(*clear_flags);
            }
            Command::Draw {
                pipeline_id,
                color_tex,
                depth_tex,
                viewport,
                scissor,
                vertex_buffers,
                uniform_buffers,
                sampled_textures,
                vertex_count,
                instance_count,
                first_vertex,
                first_instance,
            } => {
                if vertex_buffers.len() > MAX_RESOURCE_BINDS
                    || uniform_buffers.len() > MAX_RESOURCE_BINDS
                    || sampled_textures.len() > MAX_RESOURCE_BINDS
                {
                    self.buf.truncate(header_at);
                    return Err(WireError::TooManyItems);
                }
                self.u32(*pipeline_id);
                self.u32(*color_tex);
                self.u32(*depth_tex);
                for v in viewport {
                    self.f32(*v);
                }
                for s in scissor {
                    self.i32(*s);
                }
                self.u32(*vertex_count);
                self.u32(*instance_count);
                self.u32(*first_vertex);
                self.u32(*first_instance);
                self.vertex_binds(vertex_buffers);
                self.buffer_binds(uniform_buffers);
                self.texture_binds(sampled_textures);
            }
            Command::DrawIndexed {
                pipeline_id,
                color_tex,
                depth_tex,
                viewport,
                scissor,
                vertex_buffers,
                index_buffer,
                index_offset,
                index_u16,
                uniform_buffers,
                sampled_textures,
                index_count,
                instance_count,
                first_index,
                vertex_offset,
                first_instance,
            } => {
                if vertex_buffers.len() > MAX_RESOURCE_BINDS
                    || uniform_buffers.len() > MAX_RESOURCE_BINDS
                    || sampled_textures.len() > MAX_RESOURCE_BINDS
                {
                    self.buf.truncate(header_at);
                    return Err(WireError::TooManyItems);
                }
                self.u32(*pipeline_id);
                self.u32(*color_tex);
                self.u32(*depth_tex);
                for v in viewport {
                    self.f32(*v);
                }
                for s in scissor {
                    self.i32(*s);
                }
                self.u32(*index_buffer);
                self.u64(*index_offset);
                self.u32(u32::from(*index_u16));
                self.u32(*index_count);
                self.u32(*instance_count);
                self.u32(*first_index);
                self.i32(*vertex_offset);
                self.u32(*first_instance);
                self.vertex_binds(vertex_buffers);
                self.buffer_binds(uniform_buffers);
                self.texture_binds(sampled_textures);
            }
            Command::Dispatch {
                pipeline_id,
                uniform_buffers,
                storage_buffers,
                sampled_textures,
                groups,
            } => {
                if uniform_buffers.len() > MAX_RESOURCE_BINDS
                    || storage_buffers.len() > MAX_RESOURCE_BINDS
                    || sampled_textures.len() > MAX_RESOURCE_BINDS
                {
                    self.buf.truncate(header_at);
                    return Err(WireError::TooManyItems);
                }
                self.u32(*pipeline_id);
                for g in groups {
                    self.u32(*g);
                }
                self.buffer_binds(uniform_buffers);
                self.buffer_binds(storage_buffers);
                self.texture_binds(sampled_textures);
            }
            Command::CopyBuffer {
                src_id,
                src_offset,
                dst_id,
                dst_offset,
                len,
            } => {
                self.u32(*src_id);
                self.u64(*src_offset);
                self.u32(*dst_id);
                self.u64(*dst_offset);
                self.u64(*len);
            }
            Command::CopyTexture {
                src_id,
                src_x,
                src_y,
                dst_id,
                dst_x,
                dst_y,
                width,
                height,
            } => {
                self.u32(*src_id);
                self.u32(*src_x);
                self.u32(*src_y);
                self.u32(*dst_id);
                self.u32(*dst_x);
                self.u32(*dst_y);
                self.u32(*width);
                self.u32(*height);
            }
            Command::Blit {
                src_id,
                src_rect,
                dst_id,
                dst_rect,
                linear,
            } => {
                self.u32(*src_id);
                for s in src_rect {
                    self.i32(*s);
                }
                self.u32(*dst_id);
                for d in dst_rect {
                    self.i32(*d);
                }
                self.u32(u32::from(*linear));
            }
            Command::Present {
                tex_id,
                surface_slot,
                fence_id,
            } => {
                self.u32(*tex_id);
                self.u32(*surface_slot);
                self.u64(*fence_id);
            }
        }

        let payload_len = (self.buf.len() - payload_at) as u32;
        while !(self.buf.len() - payload_at).is_multiple_of(4) {
            self.buf.push(0);
        }
        self.buf[header_at + 4..header_at + 8].copy_from_slice(&payload_len.to_le_bytes());
        self.count += 1;
        Ok(())
    }

    pub fn encode_into(&self, dst: &mut [u8]) -> Result<usize, WireError> {
        let total = self.buf.len();
        if dst.len() < total {
            return Err(WireError::BufferFull);
        }
        dst[..total].copy_from_slice(&self.buf);
        write_stream_header(&mut dst[..STREAM_HEADER_LEN], self.count, total as u32);
        Ok(total)
    }

    pub fn finish(mut self) -> Vec<u8> {
        let total = self.buf.len() as u32;
        write_stream_header(&mut self.buf[..STREAM_HEADER_LEN], self.count, total);
        self.buf
    }
}

fn write_stream_header(dst: &mut [u8], count: u32, total: u32) {
    dst[0..4].copy_from_slice(&STREAM_MAGIC.to_le_bytes());
    dst[4..8].copy_from_slice(&STREAM_VERSION.to_le_bytes());
    dst[8..12].copy_from_slice(&count.to_le_bytes());
    dst[12..16].copy_from_slice(&total.to_le_bytes());
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.at)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], WireError> {
        let end = self.at.checked_add(n).ok_or(WireError::TooShort)?;
        if end > self.bytes.len() {
            return Err(WireError::TooShort);
        }
        let slice = &self.bytes[self.at..end];
        self.at = end;
        Ok(slice)
    }

    fn u16(&mut self) -> Result<u16, WireError> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }

    fn u32(&mut self) -> Result<u32, WireError> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn i32(&mut self) -> Result<i32, WireError> {
        Ok(self.u32()? as i32)
    }

    fn f32(&mut self) -> Result<f32, WireError> {
        Ok(f32::from_bits(self.u32()?))
    }

    fn u64(&mut self) -> Result<u64, WireError> {
        let s = self.take(8)?;
        Ok(u64::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }

    fn count(&mut self, max: usize) -> Result<usize, WireError> {
        let n = self.u32()? as usize;
        if n > max {
            return Err(WireError::TooManyItems);
        }
        Ok(n)
    }

    fn vertex_binds(&mut self) -> Result<Vec<VertexBufferBind>, WireError> {
        let n = self.count(MAX_RESOURCE_BINDS)?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let buffer_id = self.u32()?;
            let _pad = self.u32()?;
            let offset = self.u64()?;
            out.push(VertexBufferBind { buffer_id, offset });
        }
        Ok(out)
    }

    fn buffer_binds(&mut self) -> Result<Vec<BufferBind>, WireError> {
        let n = self.count(MAX_RESOURCE_BINDS)?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(BufferBind {
                binding: self.u32()?,
                buffer_id: self.u32()?,
                offset: self.u64()?,
                range: self.u64()?,
            });
        }
        Ok(out)
    }

    fn texture_binds(&mut self) -> Result<Vec<TextureBind>, WireError> {
        let n = self.count(MAX_RESOURCE_BINDS)?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(TextureBind {
                binding: self.u32()?,
                tex_id: self.u32()?,
            });
        }
        Ok(out)
    }
}

pub fn decode_stream(bytes: &[u8]) -> Result<Vec<Command>, WireError> {
    if bytes.len() < STREAM_HEADER_LEN {
        return Err(WireError::TooShort);
    }
    let mut top = Reader::new(bytes);
    let magic = top.u32()?;
    if magic != STREAM_MAGIC {
        return Err(WireError::BadMagic);
    }
    let version = top.u32()?;
    if version != STREAM_VERSION {
        return Err(WireError::UnsupportedVersion);
    }
    let cmd_count = top.u32()? as usize;
    if cmd_count > MAX_COMMANDS {
        return Err(WireError::TooManyCommands);
    }
    let total_bytes = top.u32()? as usize;
    if total_bytes < STREAM_HEADER_LEN || total_bytes != bytes.len() {
        return Err(WireError::LengthMismatch);
    }

    let mut cmds = Vec::with_capacity(cmd_count);
    for _ in 0..cmd_count {
        let op = top.u16()?;
        let _flags = top.u16()?;
        let payload_len = top.u32()? as usize;
        let padded_len = payload_len.checked_add(3).ok_or(WireError::LengthMismatch)? & !3;
        let record = top.take(padded_len)?;
        let mut r = Reader::new(&record[..payload_len]);
        let cmd = decode_command(op, &mut r)?;
        if r.remaining() != 0 {
            return Err(WireError::LengthMismatch);
        }
        cmds.push(cmd);
    }
    if top.remaining() != 0 {
        return Err(WireError::LengthMismatch);
    }
    Ok(cmds)
}

fn decode_command(op: u16, r: &mut Reader<'_>) -> Result<Command, WireError> {
    Ok(match op {
        opcode::CREATE_BUFFER => {
            let id = r.u32()?;
            let usage = r.u32()?;
            let size = r.u64()?;
            Command::CreateBuffer { id, size, usage }
        }
        opcode::DESTROY_BUFFER => Command::DestroyBuffer { id: r.u32()? },
        opcode::UPLOAD_BUFFER => Command::UploadBuffer {
            id: r.u32()?,
            dst_offset: r.u64()?,
            shmem_offset: r.u64()?,
            len: r.u64()?,
        },
        opcode::READBACK_BUFFER => Command::ReadbackBuffer {
            id: r.u32()?,
            src_offset: r.u64()?,
            shmem_offset: r.u64()?,
            len: r.u64()?,
        },
        opcode::CREATE_TEXTURE => Command::CreateTexture {
            id: r.u32()?,
            width: r.u32()?,
            height: r.u32()?,
            format: Format::from_u32(r.u32()?)?,
            usage: r.u32()?,
        },
        opcode::DESTROY_TEXTURE => Command::DestroyTexture { id: r.u32()? },
        opcode::UPLOAD_TEXTURE => Command::UploadTexture {
            id: r.u32()?,
            x: r.u32()?,
            y: r.u32()?,
            width: r.u32()?,
            height: r.u32()?,
            row_pitch: r.u32()?,
            shmem_offset: r.u64()?,
        },
        opcode::READBACK_TEXTURE => Command::ReadbackTexture {
            id: r.u32()?,
            x: r.u32()?,
            y: r.u32()?,
            width: r.u32()?,
            height: r.u32()?,
            row_pitch: r.u32()?,
            shmem_offset: r.u64()?,
        },
        opcode::CREATE_SHADER => Command::CreateShader {
            id: r.u32()?,
            stage: ShaderStage::from_u32(r.u32()?)?,
            spirv_offset: r.u64()?,
            spirv_len: r.u32()?,
        },
        opcode::CREATE_GRAPHICS_PIPELINE => {
            let id = r.u32()?;
            let vs_id = r.u32()?;
            let fs_id = r.u32()?;
            let color_format = Format::from_u32(r.u32()?)?;
            let depth_format = Format::from_u32(r.u32()?)?;
            let topology = Topology::from_u32(r.u32()?)?;
            let raster = RasterState {
                fill_mode: FillMode::from_u32(r.u32()?)?,
                cull_mode: CullMode::from_u32(r.u32()?)?,
                front_ccw: r.u32()? != 0,
            };
            let depth = DepthState {
                test: r.u32()? != 0,
                write: r.u32()? != 0,
                func: CmpFunc::from_u32(r.u32()?)?,
            };
            let blend = BlendState {
                enable: r.u32()? != 0,
                src_color: BlendFactor::from_u32(r.u32()?)?,
                dst_color: BlendFactor::from_u32(r.u32()?)?,
                src_alpha: BlendFactor::from_u32(r.u32()?)?,
                dst_alpha: BlendFactor::from_u32(r.u32()?)?,
                write_mask: r.u32()? as u8,
            };
            let n_bindings = r.count(MAX_VERTEX_BINDINGS)?;
            let n_attrs = r.count(MAX_VERTEX_ATTRS)?;
            let mut vertex_bindings = Vec::with_capacity(n_bindings);
            for _ in 0..n_bindings {
                vertex_bindings.push(VertexBinding {
                    binding: r.u32()?,
                    stride: r.u32()?,
                    input_rate: r.u32()?,
                });
            }
            let mut vertex_attrs = Vec::with_capacity(n_attrs);
            for _ in 0..n_attrs {
                vertex_attrs.push(VertexAttr {
                    location: r.u32()?,
                    binding: r.u32()?,
                    format: Format::from_u32(r.u32()?)?,
                    offset: r.u32()?,
                });
            }
            Command::CreateGraphicsPipeline {
                id,
                vs_id,
                fs_id,
                color_format,
                depth_format,
                topology,
                raster,
                depth,
                blend,
                vertex_bindings,
                vertex_attrs,
            }
        }
        opcode::CREATE_COMPUTE_PIPELINE => Command::CreateComputePipeline {
            id: r.u32()?,
            cs_id: r.u32()?,
            uniform_count: r.u32()?,
            storage_count: r.u32()?,
            texture_count: r.u32()?,
        },
        opcode::CLEAR => Command::Clear {
            tex_id: r.u32()?,
            color: [r.f32()?, r.f32()?, r.f32()?, r.f32()?],
            depth: r.f32()?,
            clear_flags: r.u32()?,
        },
        opcode::DRAW => Command::Draw {
            pipeline_id: r.u32()?,
            color_tex: r.u32()?,
            depth_tex: r.u32()?,
            viewport: [r.f32()?, r.f32()?, r.f32()?, r.f32()?, r.f32()?, r.f32()?],
            scissor: [r.i32()?, r.i32()?, r.i32()?, r.i32()?],
            vertex_count: r.u32()?,
            instance_count: r.u32()?,
            first_vertex: r.u32()?,
            first_instance: r.u32()?,
            vertex_buffers: r.vertex_binds()?,
            uniform_buffers: r.buffer_binds()?,
            sampled_textures: r.texture_binds()?,
        },
        opcode::DRAW_INDEXED => Command::DrawIndexed {
            pipeline_id: r.u32()?,
            color_tex: r.u32()?,
            depth_tex: r.u32()?,
            viewport: [r.f32()?, r.f32()?, r.f32()?, r.f32()?, r.f32()?, r.f32()?],
            scissor: [r.i32()?, r.i32()?, r.i32()?, r.i32()?],
            index_buffer: r.u32()?,
            index_offset: r.u64()?,
            index_u16: r.u32()? != 0,
            index_count: r.u32()?,
            instance_count: r.u32()?,
            first_index: r.u32()?,
            vertex_offset: r.i32()?,
            first_instance: r.u32()?,
            vertex_buffers: r.vertex_binds()?,
            uniform_buffers: r.buffer_binds()?,
            sampled_textures: r.texture_binds()?,
        },
        opcode::DISPATCH => Command::Dispatch {
            pipeline_id: r.u32()?,
            groups: [r.u32()?, r.u32()?, r.u32()?],
            uniform_buffers: r.buffer_binds()?,
            storage_buffers: r.buffer_binds()?,
            sampled_textures: r.texture_binds()?,
        },
        opcode::COPY_BUFFER => Command::CopyBuffer {
            src_id: r.u32()?,
            src_offset: r.u64()?,
            dst_id: r.u32()?,
            dst_offset: r.u64()?,
            len: r.u64()?,
        },
        opcode::COPY_TEXTURE => Command::CopyTexture {
            src_id: r.u32()?,
            src_x: r.u32()?,
            src_y: r.u32()?,
            dst_id: r.u32()?,
            dst_x: r.u32()?,
            dst_y: r.u32()?,
            width: r.u32()?,
            height: r.u32()?,
        },
        opcode::BLIT => Command::Blit {
            src_id: r.u32()?,
            src_rect: [r.i32()?, r.i32()?, r.i32()?, r.i32()?],
            dst_id: r.u32()?,
            dst_rect: [r.i32()?, r.i32()?, r.i32()?, r.i32()?],
            linear: r.u32()? != 0,
        },
        opcode::PRESENT => Command::Present {
            tex_id: r.u32()?,
            surface_slot: r.u32()?,
            fence_id: r.u64()?,
        },
        other => return Err(WireError::UnknownOpcode(other)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_all_nineteen_commands() {
        let cmds = alloc::vec![
            Command::CreateBuffer {
                id: 1,
                size: 4096,
                usage: buffer_usage::VERTEX | buffer_usage::TRANSFER_DST,
            },
            Command::DestroyBuffer { id: 1 },
            Command::UploadBuffer {
                id: 2,
                dst_offset: 16,
                shmem_offset: 1024,
                len: 256,
            },
            Command::ReadbackBuffer {
                id: 2,
                src_offset: 32,
                shmem_offset: 2048,
                len: 128,
            },
            Command::CreateTexture {
                id: 3,
                width: 128,
                height: 64,
                format: Format::R8G8B8A8Unorm,
                usage: texture_usage::COLOR_ATTACHMENT | texture_usage::TRANSFER_SRC,
            },
            Command::DestroyTexture { id: 3 },
            Command::UploadTexture {
                id: 4,
                x: 1,
                y: 2,
                width: 16,
                height: 8,
                row_pitch: 64,
                shmem_offset: 4096,
            },
            Command::ReadbackTexture {
                id: 4,
                x: 0,
                y: 0,
                width: 64,
                height: 64,
                row_pitch: 256,
                shmem_offset: 8192,
            },
            Command::CreateShader {
                id: 5,
                stage: ShaderStage::Vertex,
                spirv_offset: 16384,
                spirv_len: 512,
            },
            Command::CreateGraphicsPipeline {
                id: 6,
                vs_id: 5,
                fs_id: 7,
                color_format: Format::R8G8B8A8Unorm,
                depth_format: Format::D32Sfloat,
                topology: Topology::TriangleList,
                raster: RasterState {
                    fill_mode: FillMode::Solid,
                    cull_mode: CullMode::Back,
                    front_ccw: true,
                },
                depth: DepthState {
                    test: true,
                    write: true,
                    func: CmpFunc::LessEqual,
                },
                blend: BlendState {
                    enable: true,
                    src_color: BlendFactor::SrcAlpha,
                    dst_color: BlendFactor::InvSrcAlpha,
                    src_alpha: BlendFactor::One,
                    dst_alpha: BlendFactor::Zero,
                    write_mask: 0xf,
                },
                vertex_bindings: alloc::vec![VertexBinding {
                    binding: 0,
                    stride: 24,
                    input_rate: 0,
                }],
                vertex_attrs: alloc::vec![VertexAttr {
                    location: 0,
                    binding: 0,
                    format: Format::R32G32B32Sfloat,
                    offset: 0,
                }],
            },
            Command::CreateComputePipeline {
                id: 8,
                cs_id: 9,
                uniform_count: 1,
                storage_count: 2,
                texture_count: 0,
            },
            Command::Clear {
                tex_id: 4,
                color: [1.0, 0.25, 0.5, 1.0],
                depth: 1.0,
                clear_flags: clear_flags::COLOR | clear_flags::DEPTH,
            },
            Command::Draw {
                pipeline_id: 6,
                color_tex: 4,
                depth_tex: 10,
                viewport: [0.0, 0.0, 64.0, 64.0, 0.0, 1.0],
                scissor: [0, 0, 64, 64],
                vertex_buffers: alloc::vec![VertexBufferBind {
                    buffer_id: 2,
                    offset: 0,
                }],
                uniform_buffers: alloc::vec![BufferBind {
                    binding: 0,
                    buffer_id: 11,
                    offset: 0,
                    range: 64,
                }],
                sampled_textures: alloc::vec![TextureBind {
                    binding: 16,
                    tex_id: 12,
                }],
                vertex_count: 3,
                instance_count: 1,
                first_vertex: 0,
                first_instance: 0,
            },
            Command::DrawIndexed {
                pipeline_id: 6,
                color_tex: 4,
                depth_tex: 0,
                viewport: [0.0, 0.0, 64.0, 64.0, 0.0, 1.0],
                scissor: [0, 0, 64, 64],
                vertex_buffers: alloc::vec![VertexBufferBind {
                    buffer_id: 2,
                    offset: 128,
                }],
                index_buffer: 13,
                index_offset: 64,
                index_u16: true,
                uniform_buffers: alloc::vec![],
                sampled_textures: alloc::vec![],
                index_count: 6,
                instance_count: 2,
                first_index: 0,
                vertex_offset: -1,
                first_instance: 0,
            },
            Command::Dispatch {
                pipeline_id: 8,
                uniform_buffers: alloc::vec![],
                storage_buffers: alloc::vec![BufferBind {
                    binding: 0,
                    buffer_id: 14,
                    offset: 0,
                    range: 256,
                }],
                sampled_textures: alloc::vec![],
                groups: [4, 2, 1],
            },
            Command::CopyBuffer {
                src_id: 2,
                src_offset: 0,
                dst_id: 14,
                dst_offset: 64,
                len: 128,
            },
            Command::CopyTexture {
                src_id: 4,
                src_x: 0,
                src_y: 0,
                dst_id: 15,
                dst_x: 4,
                dst_y: 4,
                width: 32,
                height: 32,
            },
            Command::Blit {
                src_id: 4,
                src_rect: [0, 0, 64, 64],
                dst_id: 15,
                dst_rect: [0, 0, 32, 32],
                linear: true,
            },
            Command::Present {
                tex_id: 15,
                surface_slot: 0,
                fence_id: 2,
            },
        ];

        let mut enc = CommandStreamEncoder::new();
        for c in &cmds {
            enc.push(c).unwrap();
        }
        let bytes = enc.finish();
        let decoded = decode_stream(&bytes).unwrap();
        assert_eq!(decoded, cmds);
    }

    #[test]
    fn adapter_caps_and_name_words_roundtrip() {
        let caps = AdapterCaps::from_name(
            b"NVIDIA GeForce RTX 3060 Ti",
            8192,
            (gpu3d::CAP_CLEAR_PRESENT | gpu3d::CAP_COPY_DMA | gpu3d::CAP_DRAW_3D | gpu3d::CAP_COMPUTE) as u32,
            2,
            0x10de,
            0x2489,
        );
        let mut buf = [0u8; ADAPTER_CAPS_LEN];
        assert_eq!(caps.encode(&mut buf).unwrap(), ADAPTER_CAPS_LEN);
        let back = AdapterCaps::decode(&buf).unwrap();
        assert_eq!(back, caps);
        assert_eq!(back.name_str(), "NVIDIA GeForce RTX 3060 Ti");

        let (w1, w2, n) = pack_adapter_name_words(caps.name_bytes());
        let unpacked = unpack_adapter_name_words(w1, w2, n);
        assert_eq!(&unpacked[..n], b"NVIDIA GeForce RTX 3060 Ti");
    }

    #[test]
    fn rejects_malformed_and_truncated_streams() {
        assert_eq!(decode_stream(&[]), Err(WireError::TooShort));
        assert_eq!(decode_stream(&[0u8; 15]), Err(WireError::TooShort));

        let mut bad_magic = [0u8; 16];
        bad_magic[0..4].copy_from_slice(&0xdead_beefu32.to_le_bytes());
        assert_eq!(decode_stream(&bad_magic), Err(WireError::BadMagic));

        let mut bad_ver = [0u8; 16];
        bad_ver[0..4].copy_from_slice(&STREAM_MAGIC.to_le_bytes());
        bad_ver[4..8].copy_from_slice(&99u32.to_le_bytes());
        assert_eq!(decode_stream(&bad_ver), Err(WireError::UnsupportedVersion));

        let mut too_many = [0u8; 16];
        too_many[0..4].copy_from_slice(&STREAM_MAGIC.to_le_bytes());
        too_many[4..8].copy_from_slice(&STREAM_VERSION.to_le_bytes());
        too_many[8..12].copy_from_slice(&(MAX_COMMANDS as u32 + 1).to_le_bytes());
        too_many[12..16].copy_from_slice(&16u32.to_le_bytes());
        assert_eq!(decode_stream(&too_many), Err(WireError::TooManyCommands));

        let mut enc = CommandStreamEncoder::new();
        enc.push(&Command::DestroyBuffer { id: 7 }).unwrap();
        let mut valid = enc.finish();
        // Truncate one byte
        assert!(decode_stream(&valid[..valid.len() - 1]).is_err());
        // Corrupt opcode
        valid[STREAM_HEADER_LEN] = 250;
        assert_eq!(
            decode_stream(&valid),
            Err(WireError::UnknownOpcode(250))
        );

        // Bad SPIR-V check
        assert_eq!(validate_spirv(&[0u8; 16]), Err(WireError::BadSpirv));
        assert_eq!(validate_spirv(&[0u8; 21]), Err(WireError::BadSpirv));
        let mut spv = [0u8; 20];
        spv[0..4].copy_from_slice(&SPIRV_MAGIC.to_le_bytes());
        assert_eq!(validate_spirv(&spv), Ok(()));
    }
}
