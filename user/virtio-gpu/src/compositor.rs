//! Venus GPU-accelerated 2D + Liquid Glass desktop compositor.
//!
//! Executes `corrode_render::CommandList` operations on the host Vulkan GPU via
//! VirtIO-GPU Venus (`VenusServer`) instead of rasterizing on the CPU.

use alloc::vec::Vec;
use core::sync::atomic::{fence, Ordering};

use corrode_rt::abi::gpu;
use corrode_render::software::SURFACES;
use corrode_render::{Color, Command, CommandList, Rect};
use corrode_rt::println;
use corrode_venus::commands::{
    self, BufferImageCopy, DescriptorPoolSize, DescriptorSetLayoutBinding, DescriptorWriteInfo,
    GraphicsPipelineDesc, ImageBarrier, VertexInputAttributeDesc, VertexInputBindingDesc,
    WriteDescriptorSet,
};
use corrode_venus::cs::CsEncoder;
use corrode_venus::vk;

use crate::compositor_shaders::{COMP_FRAG, COMP_VERT};
use crate::venus::VenusServer;
use crate::Device;

const ATLAS_W: u32 = gpu::ATLAS_WIDTH;
const ATLAS_H: u32 = gpu::ATLAS_HEIGHT;
const MAX_QUADS: usize = 2048;
const VBO_BYTES: usize = MAX_QUADS * 6 * core::mem::size_of::<CompVertex>();
const STAGING_BYTES: usize = 8 * 1024 * 1024;
const FENCE_TIMEOUT_NS: u64 = 5_000_000_000;

#[repr(C)]
#[derive(Clone, Copy)]
struct CompVertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
    rect: [f32; 4],
    params: [f32; 4],
}

#[derive(Clone, Copy)]
struct GpuImage {
    vk_img: u64,
    vk_mem: u64,
    vk_view: u64,
    desc_set: u64,
    width: u32,
    height: u32,
    layout: i32,
}

#[derive(Clone, Copy)]
struct SurfaceEntry {
    ptr: *const u8,
    width: u32,
    height: u32,
    hash: u64,
    img: GpuImage,
}

pub(crate) struct VenusCompositor {
    width: u32,
    height: u32,
    cmd_pool: u64,
    cmd_buf: u64,
    fence_h: u64,
    render_pass: u64,
    framebuffer: u64,
    desc_layout: u64,
    desc_pool: u64,
    pipe_layout: u64,
    pipe_opaque: u64,
    pipe_blend: u64,
    vbo_buf: u64,
    vbo_ptr: *mut u8,
    staging_buf: u64,
    staging_ptr: *mut u8,
    rt_img: GpuImage,
    bg_img: GpuImage,
    atlas_img: GpuImage,
    surfaces: [Option<SurfaceEntry>; SURFACES],
}

impl VenusCompositor {
    pub(crate) fn init(
        dev: &mut Device,
        venus: &mut VenusServer,
        width: u32,
        height: u32,
    ) -> Result<Self, u64> {
        let mut enc = CsEncoder::with_capacity(2048);

        let (vbo_buf, _vbo_mem, vbo_ptr, _) = venus.create_host_buffer(
            dev,
            VBO_BYTES,
            vk::buffer_usage::VERTEX_BUFFER,
        )?;
        let (staging_buf, _stg_mem, staging_ptr, _) = venus.create_host_buffer(
            dev,
            STAGING_BYTES,
            vk::buffer_usage::TRANSFER_SRC | vk::buffer_usage::TRANSFER_DST,
        )?;

        let rt_img = create_image(
            dev,
            venus,
            width,
            height,
            vk::image_usage::COLOR_ATTACHMENT
                | vk::image_usage::TRANSFER_SRC
                | vk::image_usage::SAMPLED,
            0,
        )?;
        let bg_img = create_image(
            dev,
            venus,
            width,
            height,
            vk::image_usage::TRANSFER_DST | vk::image_usage::SAMPLED,
            0,
        )?;
        let atlas_img = create_image(
            dev,
            venus,
            ATLAS_W,
            ATLAS_H,
            vk::image_usage::TRANSFER_DST | vk::image_usage::SAMPLED,
            0,
        )?;

        let cmd_pool = venus.alloc_vk_id();
        let cmd_buf = venus.alloc_vk_id();
        let fence_h = venus.alloc_vk_id();
        let desc_layout = venus.alloc_vk_id();
        let desc_pool = venus.alloc_vk_id();
        let pipe_layout = venus.alloc_vk_id();
        let render_pass = venus.alloc_vk_id();
        let framebuffer = venus.alloc_vk_id();
        let vs_mod = venus.alloc_vk_id();
        let fs_mod = venus.alloc_vk_id();
        let pipe_opaque = venus.alloc_vk_id();
        let pipe_blend = venus.alloc_vk_id();

        let bg_set = venus.alloc_vk_id();
        let atlas_set = venus.alloc_vk_id();

        enc.clear();
        commands::encode_create_command_pool(
            &mut enc,
            venus.vk_device,
            venus.queue_family,
            vk::pool_flags::COMMAND_POOL_RESET_COMMAND_BUFFER,
            cmd_pool,
            false,
        );
        commands::encode_allocate_command_buffers(
            &mut enc,
            venus.vk_device,
            cmd_pool,
            &[cmd_buf],
            false,
        );
        commands::encode_create_fence(&mut enc, venus.vk_device, false, fence_h, false);
        commands::encode_create_descriptor_set_layout(
            &mut enc,
            venus.vk_device,
            &[DescriptorSetLayoutBinding {
                binding: 0,
                descriptor_type: vk::descriptor_type::COMBINED_IMAGE_SAMPLER,
                descriptor_count: 1,
                stage_flags: vk::shader_stage::FRAGMENT,
            }],
            desc_layout,
            false,
        );
        commands::encode_create_pipeline_layout(
            &mut enc,
            venus.vk_device,
            &[desc_layout],
            pipe_layout,
            false,
        );
        commands::encode_create_descriptor_pool(
            &mut enc,
            venus.vk_device,
            0,
            64,
            &[DescriptorPoolSize {
                descriptor_type: vk::descriptor_type::COMBINED_IMAGE_SAMPLER,
                count: 64,
            }],
            desc_pool,
            false,
        );
        commands::encode_allocate_descriptor_sets(
            &mut enc,
            venus.vk_device,
            desc_pool,
            &[desc_layout, desc_layout],
            &[bg_set, atlas_set],
            false,
        );
        commands::encode_create_render_pass_single_color(
            &mut enc,
            venus.vk_device,
            vk::format::B8G8R8A8_UNORM,
            None,
            vk::VK_ATTACHMENT_LOAD_OP_LOAD,
            render_pass,
            false,
        );
        commands::encode_create_framebuffer(
            &mut enc,
            venus.vk_device,
            render_pass,
            &[rt_img.vk_view],
            width,
            height,
            framebuffer,
            false,
        );
        commands::encode_create_shader_module(
            &mut enc,
            venus.vk_device,
            COMP_VERT,
            vs_mod,
            false,
        );
        commands::encode_create_shader_module(
            &mut enc,
            venus.vk_device,
            COMP_FRAG,
            fs_mod,
            true,
        );
        venus
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_create_handle_reply(d, vk::cmd::CREATE_SHADER_MODULE)
            })
            .map_err(|_| 1u64)?;

        let vb = [VertexInputBindingDesc {
            binding: 0,
            stride: core::mem::size_of::<CompVertex>() as u32,
            input_rate: 0,
        }];
        let va = [
            VertexInputAttributeDesc {
                location: 0,
                binding: 0,
                format: vk::format::R32G32_SFLOAT,
                offset: 0,
            },
            VertexInputAttributeDesc {
                location: 1,
                binding: 0,
                format: vk::format::R32G32_SFLOAT,
                offset: 8,
            },
            VertexInputAttributeDesc {
                location: 2,
                binding: 0,
                format: vk::format::R32G32B32A32_SFLOAT,
                offset: 16,
            },
            VertexInputAttributeDesc {
                location: 3,
                binding: 0,
                format: vk::format::R32G32B32A32_SFLOAT,
                offset: 32,
            },
            VertexInputAttributeDesc {
                location: 4,
                binding: 0,
                format: vk::format::R32G32B32A32_SFLOAT,
                offset: 48,
            },
        ];

        enc.clear();
        commands::encode_create_graphics_pipeline(
            &mut enc,
            venus.vk_device,
            &GraphicsPipelineDesc {
                vs_module: vs_mod,
                fs_module: fs_mod,
                layout: pipe_layout,
                render_pass,
                topology: 3, // TRIANGLE_LIST
                polygon_mode: 0,
                cull_mode: 0,
                front_face: 0,
                depth_test: false,
                depth_write: false,
                depth_compare: 7,
                blend_enable: false,
                src_color: 1,
                dst_color: 0,
                src_alpha: 1,
                dst_alpha: 0,
                write_mask: 0xf,
                vertex_bindings: &vb,
                vertex_attrs: &va,
            },
            pipe_opaque,
            false,
        );
        commands::encode_create_graphics_pipeline(
            &mut enc,
            venus.vk_device,
            &GraphicsPipelineDesc {
                vs_module: vs_mod,
                fs_module: fs_mod,
                layout: pipe_layout,
                render_pass,
                topology: 3, // TRIANGLE_LIST
                polygon_mode: 0,
                cull_mode: 0,
                front_face: 0,
                depth_test: false,
                depth_write: false,
                depth_compare: 7,
                blend_enable: true,
                src_color: 6, // SRC_ALPHA
                dst_color: 7, // ONE_MINUS_SRC_ALPHA
                src_alpha: 1, // ONE
                dst_alpha: 7, // ONE_MINUS_SRC_ALPHA
                write_mask: 0xf,
                vertex_bindings: &vb,
                vertex_attrs: &va,
            },
            pipe_blend,
            true,
        );
        venus
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_create_pipelines_reply(d, vk::cmd::CREATE_GRAPHICS_PIPELINES)
            })
            .map_err(|_| 2u64)?;

        enc.clear();
        commands::encode_destroy_shader_module(&mut enc, venus.vk_device, vs_mod);
        commands::encode_destroy_shader_module(&mut enc, venus.vk_device, fs_mod);
        commands::encode_update_descriptor_sets(
            &mut enc,
            venus.vk_device,
            &[
                WriteDescriptorSet {
                    dst_set: bg_set,
                    dst_binding: 0,
                    descriptor_type: vk::descriptor_type::COMBINED_IMAGE_SAMPLER,
                    info: DescriptorWriteInfo::Image {
                        sampler: venus.default_sampler,
                        image_view: bg_img.vk_view,
                        image_layout: vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
                    },
                },
                WriteDescriptorSet {
                    dst_set: atlas_set,
                    dst_binding: 0,
                    descriptor_type: vk::descriptor_type::COMBINED_IMAGE_SAMPLER,
                    info: DescriptorWriteInfo::Image {
                        sampler: venus.default_sampler,
                        image_view: atlas_img.vk_view,
                        image_layout: vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
                    },
                },
            ],
        );

        // Initialize image layouts once.
        commands::encode_reset_fences(&mut enc, venus.vk_device, &[fence_h]);
        commands::encode_reset_command_buffer(&mut enc, cmd_buf);
        commands::encode_begin_command_buffer(
            &mut enc,
            cmd_buf,
            vk::VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
        );
        barrier_img(
            &mut enc,
            cmd_buf,
            rt_img.vk_img,
            vk::image_layout::UNDEFINED,
            vk::image_layout::COLOR_ATTACHMENT_OPTIMAL,
            vk::pipeline_stage::TOP_OF_PIPE,
            vk::pipeline_stage::COLOR_ATTACHMENT_OUTPUT,
            0,
            vk::access::COLOR_ATTACHMENT_WRITE,
        );
        barrier_img(
            &mut enc,
            cmd_buf,
            bg_img.vk_img,
            vk::image_layout::UNDEFINED,
            vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
            vk::pipeline_stage::TOP_OF_PIPE,
            vk::pipeline_stage::FRAGMENT_SHADER,
            0,
            vk::access::SHADER_READ,
        );
        barrier_img(
            &mut enc,
            cmd_buf,
            atlas_img.vk_img,
            vk::image_layout::UNDEFINED,
            vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
            vk::pipeline_stage::TOP_OF_PIPE,
            vk::pipeline_stage::FRAGMENT_SHADER,
            0,
            vk::access::SHADER_READ,
        );
        commands::encode_end_command_buffer(&mut enc, cmd_buf);
        commands::encode_queue_submit_single(&mut enc, venus.vk_queue, cmd_buf, fence_h, true);
        venus
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_result_reply(d, vk::cmd::QUEUE_SUBMIT)
            })
            .map_err(|_| 3u64)?;
        VenusServer::wait_fence_loop(
            &mut venus.ring,
            dev,
            venus.vk_device,
            fence_h,
            FENCE_TIMEOUT_NS,
        )?;

        let mut rt = rt_img;
        rt.layout = vk::image_layout::COLOR_ATTACHMENT_OPTIMAL;
        let mut bg = bg_img;
        bg.desc_set = bg_set;
        bg.layout = vk::image_layout::SHADER_READ_ONLY_OPTIMAL;
        let mut atlas = atlas_img;
        atlas.desc_set = atlas_set;
        atlas.layout = vk::image_layout::SHADER_READ_ONLY_OPTIMAL;

        println!("venus-comp : GPU-accelerated desktop compositor active ({}x{})", width, height);

        Ok(Self {
            width,
            height,
            cmd_pool,
            cmd_buf,
            fence_h,
            render_pass,
            framebuffer,
            desc_layout,
            desc_pool,
            pipe_layout,
            pipe_opaque,
            pipe_blend,
            vbo_buf,
            vbo_ptr,
            staging_buf,
            staging_ptr,
            rt_img: rt,
            bg_img: bg,
            atlas_img: atlas,
            surfaces: [None; SURFACES],
        })
    }

    pub(crate) fn attach_surface(
        &mut self,
        dev: &mut Device,
        venus: &mut VenusServer,
        surface: u32,
        ptr: *const u8,
        width: u32,
        height: u32,
    ) -> Result<(), u64> {
        let idx = surface as usize;
        if idx >= SURFACES || width == 0 || height == 0 {
            return Err(1);
        }
        let mut reused_set = None;
        if let Some(old) = self.surfaces[idx].take() {
            reused_set = Some(old.img.desc_set);
            let mut enc = CsEncoder::with_capacity(128);
            commands::encode_destroy_image_view(&mut enc, venus.vk_device, old.img.vk_view);
            commands::encode_destroy_image(&mut enc, venus.vk_device, old.img.vk_img);
            commands::encode_free_memory(&mut enc, venus.vk_device, old.img.vk_mem);
            if let Ok(target) = venus.ring.submit_bytes(dev, enc.as_slice()) {
                let _ = venus.ring.wait_target(dev, target);
            }
        }
        let mut img = create_image(
            dev,
            venus,
            width,
            height,
            vk::image_usage::TRANSFER_DST | vk::image_usage::SAMPLED,
            0,
        )?;
        let desc_set = match reused_set {
            Some(s) => s,
            None => {
                let s = venus.alloc_vk_id();
                let mut enc = CsEncoder::with_capacity(128);
                commands::encode_allocate_descriptor_sets(
                    &mut enc,
                    venus.vk_device,
                    self.desc_pool,
                    &[self.desc_layout],
                    &[s],
                    true,
                );
                venus
                    .ring
                    .call_sync(dev, enc.as_slice(), |d| {
                        commands::decode_create_pipelines_reply(
                            d,
                            vk::cmd::ALLOCATE_DESCRIPTOR_SETS,
                        )
                    })
                    .map_err(|_| 12u64)?;
                s
            }
        };
        let mut enc = CsEncoder::with_capacity(128);
        commands::encode_update_descriptor_sets(
            &mut enc,
            venus.vk_device,
            &[WriteDescriptorSet {
                dst_set: desc_set,
                dst_binding: 0,
                descriptor_type: vk::descriptor_type::COMBINED_IMAGE_SAMPLER,
                info: DescriptorWriteInfo::Image {
                    sampler: venus.default_sampler,
                    image_view: img.vk_view,
                    image_layout: vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
                },
            }],
        );
        let target = venus.ring.submit_bytes(dev, enc.as_slice()).map_err(|_| 13u64)?;
        venus.ring.wait_target(dev, target).map_err(|_| 14u64)?;
        img.desc_set = desc_set;
        self.surfaces[idx] = Some(SurfaceEntry {
            ptr,
            width,
            height,
            hash: 0,
            img,
        });
        Ok(())
    }

    pub(crate) fn detach_surface(
        &mut self,
        venus: &mut VenusServer,
        dev: &mut Device,
        surface: u32,
    ) {
        let idx = surface as usize;
        if idx >= SURFACES {
            return;
        }
        if let Some(old) = self.surfaces[idx].take() {
            let mut enc = CsEncoder::with_capacity(128);
            commands::encode_destroy_image_view(&mut enc, venus.vk_device, old.img.vk_view);
            commands::encode_destroy_image(&mut enc, venus.vk_device, old.img.vk_img);
            commands::encode_free_memory(&mut enc, venus.vk_device, old.img.vk_mem);
            if let Ok(target) = venus.ring.submit_bytes(dev, enc.as_slice()) {
                let _ = venus.ring.wait_target(dev, target);
            }
        }
    }

    pub(crate) fn upload_mask(
        &mut self,
        dev: &mut Device,
        venus: &mut VenusServer,
        at: Rect,
        coverage: &[u8],
    ) -> Result<(), u64> {
        if at.x < 0
            || at.y < 0
            || (at.x as u32) + at.width > ATLAS_W
            || (at.y as u32) + at.height > ATLAS_H
            || at.width == 0
            || at.height == 0
        {
            return Ok(());
        }
        let pixels = (at.width * at.height) as usize;
        if pixels * 4 > STAGING_BYTES || coverage.len() < pixels {
            return Err(1);
        }
        // Expand 8-bit coverage into B8G8R8A8 alpha channel.
        for (i, &cov) in coverage[..pixels].iter().enumerate() {
            let px: u32 = ((cov as u32) << 24) | 0x00ff_ffff;
            // SAFETY: `i * 4 + 4 <= STAGING_BYTES`.
            unsafe {
                self.staging_ptr.cast::<u32>().add(i).write_volatile(px);
            }
        }
        fence(Ordering::Release);

        let mut enc = CsEncoder::with_capacity(512);
        commands::encode_reset_fences(&mut enc, venus.vk_device, &[self.fence_h]);
        commands::encode_reset_command_buffer(&mut enc, self.cmd_buf);
        commands::encode_begin_command_buffer(
            &mut enc,
            self.cmd_buf,
            vk::VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
        );
        barrier_img(
            &mut enc,
            self.cmd_buf,
            self.atlas_img.vk_img,
            vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
            vk::image_layout::TRANSFER_DST_OPTIMAL,
            vk::pipeline_stage::FRAGMENT_SHADER,
            vk::pipeline_stage::TRANSFER,
            vk::access::SHADER_READ,
            vk::access::TRANSFER_WRITE,
        );
        commands::encode_cmd_copy_buffer_to_image(
            &mut enc,
            self.cmd_buf,
            self.staging_buf,
            self.atlas_img.vk_img,
            vk::image_layout::TRANSFER_DST_OPTIMAL,
            &BufferImageCopy {
                buffer_offset: 0,
                buffer_row_length: 0,
                buffer_image_height: 0,
                aspect_mask: vk::aspect::COLOR,
                x: at.x,
                y: at.y,
                width: at.width,
                height: at.height,
            },
        );
        barrier_img(
            &mut enc,
            self.cmd_buf,
            self.atlas_img.vk_img,
            vk::image_layout::TRANSFER_DST_OPTIMAL,
            vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
            vk::pipeline_stage::TRANSFER,
            vk::pipeline_stage::FRAGMENT_SHADER,
            vk::access::TRANSFER_WRITE,
            vk::access::SHADER_READ,
        );
        commands::encode_end_command_buffer(&mut enc, self.cmd_buf);
        commands::encode_queue_submit_single(&mut enc, venus.vk_queue, self.cmd_buf, self.fence_h, true);
        venus
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_result_reply(d, vk::cmd::QUEUE_SUBMIT)
            })
            .map_err(|_| 2u64)?;
        VenusServer::wait_fence_loop(
            &mut venus.ring,
            dev,
            venus.vk_device,
            self.fence_h,
            FENCE_TIMEOUT_NS,
        )
    }

    pub(crate) fn submit(
        &mut self,
        dev: &mut Device,
        venus: &mut VenusServer,
        list: &CommandList<'_>,
    ) -> Result<(), u64> {
        let cmds = list.commands();
        if cmds.is_empty() {
            return Ok(());
        }

        // 1. Collect and upload any dirty surfaces referenced in this batch.
        let mut stg_used = 0usize;
        let mut pending_uploads: Vec<(usize, usize, u32, u32)> = Vec::new();
        for cmd in cmds {
            let sid = match *cmd {
                Command::Image { surface, .. } | Command::ScaledImage { surface, .. } => {
                    surface as usize
                }
                _ => continue,
            };
            if sid >= SURFACES {
                continue;
            }
            if let Some(entry) = self.surfaces[sid].as_mut() {
                let bytes = (entry.width as usize) * (entry.height as usize) * 4;
                let h = hash_surface(entry.ptr, entry.width, entry.height);
                if h != entry.hash || entry.img.layout == vk::image_layout::UNDEFINED {
                    if stg_used + bytes <= STAGING_BYTES
                        && !pending_uploads.iter().any(|(s, ..)| *s == sid)
                    {
                        // SAFETY: `entry.ptr` is valid for `bytes` while attached.
                        unsafe {
                            core::ptr::copy_nonoverlapping(
                                entry.ptr,
                                self.staging_ptr.add(stg_used),
                                bytes,
                            );
                        }
                        // For opaque surfaces, ensure alpha=0xff; for translucent, invert top byte (0=opaque -> 255).
                        let translucent = matches!(
                            *cmd,
                            Command::Image { translucent: true, .. }
                                | Command::ScaledImage { translucent: true, .. }
                        );
                        let px_slice = unsafe {
                            core::slice::from_raw_parts_mut(
                                self.staging_ptr.add(stg_used).cast::<u32>(),
                                (entry.width * entry.height) as usize,
                            )
                        };
                        if translucent {
                            for p in px_slice.iter_mut() {
                                let t = (*p >> 24) & 0xff;
                                let a = 255 - t;
                                *p = (*p & 0x00ff_ffff) | (a << 24);
                            }
                        } else {
                            for p in px_slice.iter_mut() {
                                *p |= 0xff00_0000;
                            }
                        }
                        pending_uploads.push((sid, stg_used, entry.width, entry.height));
                        stg_used += (bytes + 255) & !255;
                        entry.hash = h;
                    }
                }
            }
        }
        if !pending_uploads.is_empty() {
            fence(Ordering::Release);
        }

        // 2. Build vertices and draw operations.
        #[derive(Clone, Copy)]
        enum Op {
            Scissor(Rect),
            Draw {
                first: u32,
                count: u32,
                blend: bool,
                desc_set: u64,
                need_bg_copy: bool,
            },
        }
        let mut ops: Vec<Op> = Vec::with_capacity(cmds.len());
        let mut vtx_count = 0usize;
        let w_f = self.width as f32;
        let h_f = self.height as f32;

        let mut push_quad = |x: f32,
                             y: f32,
                             qw: f32,
                             qh: f32,
                             u0: f32,
                             v0: f32,
                             u1: f32,
                             v1: f32,
                             color: [f32; 4],
                             rect: [f32; 4],
                             params: [f32; 4]|
         -> Option<(u32, u32)> {
            if vtx_count + 6 > MAX_QUADS * 6 {
                return None;
            }
            let x0 = (x / w_f) * 2.0 - 1.0;
            let y0 = (y / h_f) * 2.0 - 1.0;
            let x1 = ((x + qw) / w_f) * 2.0 - 1.0;
            let y1 = ((y + qh) / h_f) * 2.0 - 1.0;
            let verts = [
                CompVertex { pos: [x0, y0], uv: [u0, v0], color, rect, params },
                CompVertex { pos: [x1, y0], uv: [u1, v0], color, rect, params },
                CompVertex { pos: [x1, y1], uv: [u1, v1], color, rect, params },
                CompVertex { pos: [x0, y0], uv: [u0, v0], color, rect, params },
                CompVertex { pos: [x1, y1], uv: [u1, v1], color, rect, params },
                CompVertex { pos: [x0, y1], uv: [u0, v1], color, rect, params },
            ];
            let first = vtx_count as u32;
            // SAFETY: `vtx_count + 6 <= MAX_QUADS * 6`, within `VBO_BYTES`.
            unsafe {
                let dst = self.vbo_ptr.cast::<CompVertex>().add(vtx_count);
                core::ptr::copy_nonoverlapping(verts.as_ptr(), dst, 6);
            }
            vtx_count += 6;
            Some((first, 6))
        };

        for cmd in cmds {
            match *cmd {
                Command::Scissor { rect } => {
                    ops.push(Op::Scissor(rect));
                }
                Command::Clear { color } => {
                    let c = rgba(color, 255);
                    if let Some((first, count)) = push_quad(
                        0.0, 0.0, w_f, h_f, 0.0, 0.0, 0.0, 0.0, c, [0.0; 4], [0.0; 4],
                    ) {
                        ops.push(Op::Draw {
                            first,
                            count,
                            blend: false,
                            desc_set: self.atlas_img.desc_set,
                            need_bg_copy: false,
                        });
                    }
                }
                Command::FillRect { rect, color } => {
                    let c = rgba(color, 255);
                    if let Some((first, count)) = push_quad(
                        rect.x as f32,
                        rect.y as f32,
                        rect.width as f32,
                        rect.height as f32,
                        0.0, 0.0, 0.0, 0.0,
                        c,
                        [0.0; 4],
                        [0.0; 4],
                    ) {
                        ops.push(Op::Draw {
                            first,
                            count,
                            blend: false,
                            desc_set: self.atlas_img.desc_set,
                            need_bg_copy: false,
                        });
                    }
                }
                Command::BlendRect { rect, color, alpha } => {
                    if alpha == 0 {
                        continue;
                    }
                    let c = rgba(color, alpha);
                    if let Some((first, count)) = push_quad(
                        rect.x as f32,
                        rect.y as f32,
                        rect.width as f32,
                        rect.height as f32,
                        0.0, 0.0, 0.0, 0.0,
                        c,
                        [0.0; 4],
                        [0.0; 4],
                    ) {
                        ops.push(Op::Draw {
                            first,
                            count,
                            blend: true,
                            desc_set: self.atlas_img.desc_set,
                            need_bg_copy: false,
                        });
                    }
                }
                Command::Mask { x, y, src, color, alpha } => {
                    if alpha == 0 || src.is_empty() {
                        continue;
                    }
                    let c = rgba(color, alpha);
                    let u0 = src.x as f32 / ATLAS_W as f32;
                    let v0 = src.y as f32 / ATLAS_H as f32;
                    let u1 = (src.x + src.width as i32) as f32 / ATLAS_W as f32;
                    let v1 = (src.y + src.height as i32) as f32 / ATLAS_H as f32;
                    if let Some((first, count)) = push_quad(
                        x as f32,
                        y as f32,
                        src.width as f32,
                        src.height as f32,
                        u0, v0, u1, v1,
                        c,
                        [0.0; 4],
                        [1.0, 0.0, 0.0, 0.0],
                    ) {
                        ops.push(Op::Draw {
                            first,
                            count,
                            blend: true,
                            desc_set: self.atlas_img.desc_set,
                            need_bg_copy: false,
                        });
                    }
                }
                Command::ScaledMask { rect, src, color, alpha } => {
                    if alpha == 0 || rect.is_empty() || src.is_empty() {
                        continue;
                    }
                    let c = rgba(color, alpha);
                    let u0 = src.x as f32 / ATLAS_W as f32;
                    let v0 = src.y as f32 / ATLAS_H as f32;
                    let u1 = (src.x + src.width as i32) as f32 / ATLAS_W as f32;
                    let v1 = (src.y + src.height as i32) as f32 / ATLAS_H as f32;
                    if let Some((first, count)) = push_quad(
                        rect.x as f32,
                        rect.y as f32,
                        rect.width as f32,
                        rect.height as f32,
                        u0, v0, u1, v1,
                        c,
                        [0.0; 4],
                        [1.0, 0.0, 0.0, 0.0],
                    ) {
                        ops.push(Op::Draw {
                            first,
                            count,
                            blend: true,
                            desc_set: self.atlas_img.desc_set,
                            need_bg_copy: false,
                        });
                    }
                }
                Command::Image { x, y, src, surface, alpha, translucent, radius } => {
                    if alpha == 0 || src.is_empty() || (surface as usize) >= SURFACES {
                        continue;
                    }
                    let Some(entry) = self.surfaces[surface as usize] else {
                        continue;
                    };
                    let u0 = src.x as f32 / entry.width as f32;
                    let v0 = src.y as f32 / entry.height as f32;
                    let u1 = (src.x + src.width as i32) as f32 / entry.width as f32;
                    let v1 = (src.y + src.height as i32) as f32 / entry.height as f32;
                    let c = [1.0, 1.0, 1.0, alpha as f32 / 255.0];
                    let r = [x as f32, y as f32, src.width as f32, src.height as f32];
                    let p = [2.0, radius as f32, if translucent { 1.0 } else { 0.0 }, 0.0];
                    if let Some((first, count)) = push_quad(
                        x as f32, y as f32, src.width as f32, src.height as f32,
                        u0, v0, u1, v1, c, r, p,
                    ) {
                        ops.push(Op::Draw {
                            first,
                            count,
                            blend: translucent || alpha < 255 || radius > 0,
                            desc_set: entry.img.desc_set,
                            need_bg_copy: false,
                        });
                    }
                }
                Command::ScaledImage { rect, surface, alpha, translucent, radius } => {
                    if alpha == 0 || rect.is_empty() || (surface as usize) >= SURFACES {
                        continue;
                    }
                    let Some(entry) = self.surfaces[surface as usize] else {
                        continue;
                    };
                    let c = [1.0, 1.0, 1.0, alpha as f32 / 255.0];
                    let r = [rect.x as f32, rect.y as f32, rect.width as f32, rect.height as f32];
                    let p = [2.0, radius as f32, if translucent { 1.0 } else { 0.0 }, 0.0];
                    if let Some((first, count)) = push_quad(
                        rect.x as f32, rect.y as f32, rect.width as f32, rect.height as f32,
                        0.0, 0.0, 1.0, 1.0, c, r, p,
                    ) {
                        ops.push(Op::Draw {
                            first,
                            count,
                            blend: translucent || alpha < 255 || radius > 0,
                            desc_set: entry.img.desc_set,
                            need_bg_copy: false,
                        });
                    }
                }
                Command::Shadow { rect, radius, blur, alpha } => {
                    if alpha == 0 || blur == 0 || rect.is_empty() {
                        continue;
                    }
                    let b = blur as f32;
                    let c = [0.0, 0.0, 0.0, alpha as f32 / 255.0];
                    let r = [rect.x as f32, rect.y as f32, rect.width as f32, rect.height as f32];
                    let p = [3.0, radius as f32, b, 0.0];
                    if let Some((first, count)) = push_quad(
                        rect.x as f32 - b,
                        rect.y as f32 - b,
                        rect.width as f32 + b * 2.0,
                        rect.height as f32 + b * 2.0,
                        0.0, 0.0, 1.0, 1.0,
                        c, r, p,
                    ) {
                        ops.push(Op::Draw {
                            first,
                            count,
                            blend: true,
                            desc_set: self.atlas_img.desc_set,
                            need_bg_copy: false,
                        });
                    }
                }
                Command::Glass { rect, glass, alpha } => {
                    if alpha == 0 || rect.is_empty() {
                        continue;
                    }
                    let tint_a = (glass.tint_amount as f32 / 255.0) * (alpha as f32 / 255.0);
                    let c = [
                        glass.tint.r as f32 / 255.0,
                        glass.tint.g as f32 / 255.0,
                        glass.tint.b as f32 / 255.0,
                        tint_a,
                    ];
                    let r = [rect.x as f32, rect.y as f32, rect.width as f32, rect.height as f32];
                    let frost = match glass.material {
                        corrode_render::glass::Material::Regular => (glass.frost as f32 / 100.0).max(0.5),
                        corrode_render::glass::Material::Clear => 0.35,
                    };
                    let refract = glass.refraction as f32 / 100.0;
                    let p = [4.0, glass.radius as f32, frost, refract];
                    if let Some((first, count)) = push_quad(
                        rect.x as f32,
                        rect.y as f32,
                        rect.width as f32,
                        rect.height as f32,
                        0.0, 0.0, 1.0, 1.0,
                        c, r, p,
                    ) {
                        ops.push(Op::Draw {
                            first,
                            count,
                            blend: true,
                            desc_set: self.bg_img.desc_set,
                            need_bg_copy: true,
                        });
                    }
                }
            }
        }

        // 3. Record command buffer.
        let mut enc = CsEncoder::with_capacity(4096);
        commands::encode_reset_fences(&mut enc, venus.vk_device, &[self.fence_h]);
        commands::encode_reset_command_buffer(&mut enc, self.cmd_buf);
        commands::encode_begin_command_buffer(
            &mut enc,
            self.cmd_buf,
            vk::VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
        );

        for (sid, stg_off, sw, sh) in pending_uploads {
            let entry = self.surfaces[sid].as_mut().unwrap();
            barrier_img(
                &mut enc,
                self.cmd_buf,
                entry.img.vk_img,
                entry.img.layout,
                vk::image_layout::TRANSFER_DST_OPTIMAL,
                vk::pipeline_stage::TOP_OF_PIPE,
                vk::pipeline_stage::TRANSFER,
                0,
                vk::access::TRANSFER_WRITE,
            );
            commands::encode_cmd_copy_buffer_to_image(
                &mut enc,
                self.cmd_buf,
                self.staging_buf,
                entry.img.vk_img,
                vk::image_layout::TRANSFER_DST_OPTIMAL,
                &BufferImageCopy {
                    buffer_offset: stg_off as u64,
                    buffer_row_length: 0,
                    buffer_image_height: 0,
                    aspect_mask: vk::aspect::COLOR,
                    x: 0,
                    y: 0,
                    width: sw,
                    height: sh,
                },
            );
            barrier_img(
                &mut enc,
                self.cmd_buf,
                entry.img.vk_img,
                vk::image_layout::TRANSFER_DST_OPTIMAL,
                vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
                vk::pipeline_stage::TRANSFER,
                vk::pipeline_stage::FRAGMENT_SHADER,
                vk::access::TRANSFER_WRITE,
                vk::access::SHADER_READ,
            );
            entry.img.layout = vk::image_layout::SHADER_READ_ONLY_OPTIMAL;
        }

        let mut in_pass = false;
        let mut cur_scissor = Rect::new(0, 0, self.width, self.height);
        let mut cur_blend: Option<bool> = None;
        let mut cur_desc = 0u64;

        let begin_pass = |enc: &mut CsEncoder, scissor: Rect| {
            commands::encode_cmd_begin_render_pass(
                enc,
                self.cmd_buf,
                self.render_pass,
                self.framebuffer,
                self.width,
                self.height,
                None,
            );
            commands::encode_cmd_set_viewport(
                enc,
                self.cmd_buf,
                [0.0, 0.0, self.width as f32, self.height as f32, 0.0, 1.0],
            );
            commands::encode_cmd_set_scissor(
                enc,
                self.cmd_buf,
                [
                    scissor.x.max(0),
                    scissor.y.max(0),
                    scissor.width as i32,
                    scissor.height as i32,
                ],
            );
            commands::encode_cmd_bind_vertex_buffers(enc, self.cmd_buf, 0, &[self.vbo_buf], &[0]);
        };

        for op in ops {
            match op {
                Op::Scissor(rect) => {
                    let screen = Rect::new(0, 0, self.width, self.height);
                    cur_scissor = rect.intersect(&screen).unwrap_or(Rect::new(0, 0, 0, 0));
                    if in_pass {
                        commands::encode_cmd_set_scissor(
                            &mut enc,
                            self.cmd_buf,
                            [
                                cur_scissor.x.max(0),
                                cur_scissor.y.max(0),
                                cur_scissor.width as i32,
                                cur_scissor.height as i32,
                            ],
                        );
                    }
                }
                Op::Draw { first, count, blend, desc_set, need_bg_copy } => {
                    if need_bg_copy {
                        if in_pass {
                            commands::encode_cmd_end_render_pass(&mut enc, self.cmd_buf);
                            in_pass = false;
                            cur_blend = None;
                            cur_desc = 0;
                        }
                        barrier_img(
                            &mut enc,
                            self.cmd_buf,
                            self.rt_img.vk_img,
                            vk::image_layout::COLOR_ATTACHMENT_OPTIMAL,
                            vk::image_layout::TRANSFER_SRC_OPTIMAL,
                            vk::pipeline_stage::COLOR_ATTACHMENT_OUTPUT,
                            vk::pipeline_stage::TRANSFER,
                            vk::access::COLOR_ATTACHMENT_WRITE,
                            vk::access::TRANSFER_READ,
                        );
                        barrier_img(
                            &mut enc,
                            self.cmd_buf,
                            self.bg_img.vk_img,
                            vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
                            vk::image_layout::TRANSFER_DST_OPTIMAL,
                            vk::pipeline_stage::FRAGMENT_SHADER,
                            vk::pipeline_stage::TRANSFER,
                            vk::access::SHADER_READ,
                            vk::access::TRANSFER_WRITE,
                        );
                        commands::encode_cmd_copy_image(
                            &mut enc,
                            self.cmd_buf,
                            self.rt_img.vk_img,
                            vk::image_layout::TRANSFER_SRC_OPTIMAL,
                            self.bg_img.vk_img,
                            vk::image_layout::TRANSFER_DST_OPTIMAL,
                            [0, 0],
                            [0, 0],
                            [self.width, self.height],
                        );
                        barrier_img(
                            &mut enc,
                            self.cmd_buf,
                            self.rt_img.vk_img,
                            vk::image_layout::TRANSFER_SRC_OPTIMAL,
                            vk::image_layout::COLOR_ATTACHMENT_OPTIMAL,
                            vk::pipeline_stage::TRANSFER,
                            vk::pipeline_stage::COLOR_ATTACHMENT_OUTPUT,
                            vk::access::TRANSFER_READ,
                            vk::access::COLOR_ATTACHMENT_WRITE,
                        );
                        barrier_img(
                            &mut enc,
                            self.cmd_buf,
                            self.bg_img.vk_img,
                            vk::image_layout::TRANSFER_DST_OPTIMAL,
                            vk::image_layout::SHADER_READ_ONLY_OPTIMAL,
                            vk::pipeline_stage::TRANSFER,
                            vk::pipeline_stage::FRAGMENT_SHADER,
                            vk::access::TRANSFER_WRITE,
                            vk::access::SHADER_READ,
                        );
                    }
                    if !in_pass {
                        begin_pass(&mut enc, cur_scissor);
                        in_pass = true;
                    }
                    if cur_blend != Some(blend) {
                        let pipe = if blend { self.pipe_blend } else { self.pipe_opaque };
                        commands::encode_cmd_bind_pipeline(
                            &mut enc,
                            self.cmd_buf,
                            vk::VK_PIPELINE_BIND_POINT_GRAPHICS,
                            pipe,
                        );
                        cur_blend = Some(blend);
                    }
                    if cur_desc != desc_set {
                        commands::encode_cmd_bind_descriptor_sets(
                            &mut enc,
                            self.cmd_buf,
                            vk::VK_PIPELINE_BIND_POINT_GRAPHICS,
                            self.pipe_layout,
                            &[desc_set],
                        );
                        cur_desc = desc_set;
                    }
                    commands::encode_cmd_draw(&mut enc, self.cmd_buf, count, 1, first, 0);
                }
            }
        }

        if in_pass {
            commands::encode_cmd_end_render_pass(&mut enc, self.cmd_buf);
        }
        commands::encode_end_command_buffer(&mut enc, self.cmd_buf);
        commands::encode_queue_submit_single(&mut enc, venus.vk_queue, self.cmd_buf, self.fence_h, true);
        venus
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_result_reply(d, vk::cmd::QUEUE_SUBMIT)
            })
            .map_err(|_| 4u64)?;
        VenusServer::wait_fence_loop(
            &mut venus.ring,
            dev,
            venus.vk_device,
            self.fence_h,
            FENCE_TIMEOUT_NS,
        )
    }

    pub(crate) fn present_to_backing(
        &mut self,
        dev: &mut Device,
        venus: &mut VenusServer,
        rects: &[Rect],
        backing: *mut u8,
        pitch: u32,
    ) -> Result<(), u64> {
        let bounds = Rect::new(0, 0, self.width, self.height);
        let mut union = Rect::new(0, 0, 0, 0);
        for r in rects {
            if let Some(c) = r.intersect(&bounds) {
                union = union.union(&c);
            }
        }
        if union.is_empty() {
            return Ok(());
        }

        let mut enc = CsEncoder::with_capacity(512);
        commands::encode_reset_fences(&mut enc, venus.vk_device, &[self.fence_h]);
        commands::encode_reset_command_buffer(&mut enc, self.cmd_buf);
        commands::encode_begin_command_buffer(
            &mut enc,
            self.cmd_buf,
            vk::VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
        );
        barrier_img(
            &mut enc,
            self.cmd_buf,
            self.rt_img.vk_img,
            vk::image_layout::COLOR_ATTACHMENT_OPTIMAL,
            vk::image_layout::TRANSFER_SRC_OPTIMAL,
            vk::pipeline_stage::COLOR_ATTACHMENT_OUTPUT,
            vk::pipeline_stage::TRANSFER,
            vk::access::COLOR_ATTACHMENT_WRITE,
            vk::access::TRANSFER_READ,
        );
        commands::encode_cmd_copy_image_to_buffer(
            &mut enc,
            self.cmd_buf,
            self.rt_img.vk_img,
            vk::image_layout::TRANSFER_SRC_OPTIMAL,
            self.staging_buf,
            &BufferImageCopy {
                buffer_offset: 0,
                buffer_row_length: 0,
                buffer_image_height: 0,
                aspect_mask: vk::aspect::COLOR,
                x: union.x,
                y: union.y,
                width: union.width,
                height: union.height,
            },
        );
        commands::encode_cmd_pipeline_barrier(
            &mut enc,
            self.cmd_buf,
            vk::pipeline_stage::TRANSFER,
            vk::pipeline_stage::HOST,
            &[(vk::access::TRANSFER_WRITE, vk::access::HOST_READ)],
            &[],
        );
        barrier_img(
            &mut enc,
            self.cmd_buf,
            self.rt_img.vk_img,
            vk::image_layout::TRANSFER_SRC_OPTIMAL,
            vk::image_layout::COLOR_ATTACHMENT_OPTIMAL,
            vk::pipeline_stage::TRANSFER,
            vk::pipeline_stage::COLOR_ATTACHMENT_OUTPUT,
            vk::access::TRANSFER_READ,
            vk::access::COLOR_ATTACHMENT_WRITE,
        );
        commands::encode_end_command_buffer(&mut enc, self.cmd_buf);
        commands::encode_queue_submit_single(&mut enc, venus.vk_queue, self.cmd_buf, self.fence_h, true);
        venus
            .ring
            .call_sync(dev, enc.as_slice(), |d| {
                commands::decode_result_reply(d, vk::cmd::QUEUE_SUBMIT)
            })
            .map_err(|_| 5u64)?;
        VenusServer::wait_fence_loop(
            &mut venus.ring,
            dev,
            venus.vk_device,
            self.fence_h,
            FENCE_TIMEOUT_NS,
        )?;

        fence(Ordering::Acquire);
        let row_bytes = union.width as usize * 4;
        for row in 0..union.height as usize {
            let dst_off = (union.y as usize + row) * pitch as usize + union.x as usize * 4;
            let src_off = row * row_bytes;
            // SAFETY: `union` is clipped to `0..width, 0..height`, and `staging_ptr` holds `row_bytes * union.height`.
            unsafe {
                core::ptr::copy_nonoverlapping(
                    self.staging_ptr.add(src_off),
                    backing.add(dst_off),
                    row_bytes,
                );
            }
        }
        Ok(())
    }
}

fn rgba(c: Color, alpha: u8) -> [f32; 4] {
    [
        c.r as f32 / 255.0,
        c.g as f32 / 255.0,
        c.b as f32 / 255.0,
        alpha as f32 / 255.0,
    ]
}

fn hash_surface(ptr: *const u8, w: u32, h: u32) -> u64 {
    let total = (w as usize) * (h as usize);
    if total == 0 {
        return 0;
    }
    let step = (total / 256).max(1);
    let mut hash = 0xcbf2_9ce4_8422_2325u64 ^ ((w as u64) << 32) ^ (h as u64);
    let mut i = 0usize;
    while i < total {
        // SAFETY: `i < total`, within surface pixels.
        let px = unsafe { ptr.cast::<u32>().add(i).read_volatile() };
        hash ^= px as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
        i += step;
    }
    hash
}

fn spirv_bytes(words: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(words.len() * 4);
    for w in words {
        out.extend_from_slice(&w.to_le_bytes());
    }
    out
}

fn create_image(
    dev: &mut Device,
    venus: &mut VenusServer,
    width: u32,
    height: u32,
    usage: u32,
    desc_set: u64,
) -> Result<GpuImage, u64> {
    let vk_img = venus.alloc_vk_id();
    let vk_view = venus.alloc_vk_id();
    let mut enc = CsEncoder::with_capacity(256);
    commands::encode_create_image(
        &mut enc,
        venus.vk_device,
        width,
        height,
        vk::format::B8G8R8A8_UNORM,
        usage,
        vk_img,
        false,
    );
    commands::encode_get_image_memory_requirements(&mut enc, venus.vk_device, vk_img);
    let reqs = venus
        .ring
        .call_sync(dev, enc.as_slice(), |d| {
            commands::decode_memory_requirements_reply(d, vk::cmd::GET_IMAGE_MEMORY_REQUIREMENTS)
        })
        .map_err(|_| 10u64)?;
    let (vk_mem, _) = venus.alloc_ctx_memory(dev, reqs, vk::memory_property::DEVICE_LOCAL)?;
    enc.clear();
    commands::encode_bind_image_memory(&mut enc, venus.vk_device, vk_img, vk_mem, 0, false);
    commands::encode_create_image_view(
        &mut enc,
        venus.vk_device,
        vk_img,
        vk::format::B8G8R8A8_UNORM,
        vk::aspect::COLOR,
        vk_view,
        true,
    );
    venus
        .ring
        .call_sync(dev, enc.as_slice(), |d| {
            commands::decode_create_handle_reply(d, vk::cmd::CREATE_IMAGE_VIEW)
        })
        .map_err(|_| 11u64)?;
    Ok(GpuImage {
        vk_img,
        vk_mem,
        vk_view,
        desc_set,
        width,
        height,
        layout: vk::image_layout::UNDEFINED,
    })
}

fn barrier_img(
    enc: &mut CsEncoder,
    cmd_buf: u64,
    image: u64,
    old_layout: i32,
    new_layout: i32,
    src_stage: u32,
    dst_stage: u32,
    src_access: u32,
    dst_access: u32,
) {
    commands::encode_cmd_pipeline_barrier(
        enc,
        cmd_buf,
        src_stage,
        dst_stage,
        &[],
        &[ImageBarrier {
            image,
            aspect_mask: vk::aspect::COLOR,
            old_layout,
            new_layout,
            src_access,
            dst_access,
        }],
    );
}
