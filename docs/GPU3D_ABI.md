# CorrodeOS `gpu3d` ABI (`corrode_abi::gpu3d` & `corrode-gpu3d`)

Driver-agnostic capability/IPC contract and shared-memory wire protocol for hardware 3D acceleration in CorrodeOS.

Both `user/virtio-gpu` (via VirtIO-GPU Venus) and native GPU drivers such as `user/nvidia` implement this exact interface behind a capability-gated kernel broker (`kernel/src/gpu3d.rs`), so ring-3 clients and future `verdigris/linux/src/gfx/` backends work unchanged across drivers.

---

## 1. Security Model & Authority Flow

1. **No ambient GPU access.** Clients never touch PCI config space, device MMIO BARs, physical addresses, or VirtIO/GSP queues.
2. **Brokered send-only endpoint.** The kernel spawns the `gpu3d` broker holding `READ` on `GPU3D_ENDPOINT` and forwards validated calls to the active GPU driver (`gpu::SERVE`). Clients receive a send-only (`Rights::WRITE`, without `Rights::GRANT` for `grant gpu3d`) capability:
   - Grants slot: `corrode_abi::grants::GPU3D = 6`, failure code `grants::NO_GPU3D = 9`, terminal slot `app::GRANTED_GPU3D = 17`.
   - Standalone clients / tests: `gpu3d::SERVICE = 0`, `POOL = 1`, `LOG = 2`, `HEAP = 3`, `SHMEM = 4`, `SURFACE = 5`.
3. **Explicit shared memory.** Clients allocate their own command/staging memory via `SYS_ALLOC` on their `POOL` (`gpu3d::DEFAULT_SHMEM_PAGES = 512` = 2 MiB default), map it with `SYS_MAP`, and pass a `MEMORY` capability (`READ | WRITE`) on `OPEN_CTX`.
4. **W^X & SPIR-V as data.** Shaders are strictly opaque SPIR-V data bytes (`magic = 0x0723_0203`, length >= 20, multiple of 4 bytes) copied out of `shmem`. `NO_EXECUTE` stays enforced on all data, shmem, and device-memory mappings.
5. **Context isolation.** The kernel broker tracks `ctx_id -> caller_task_id` and rejects `QUERY_CAPS(ctx != 0)`, `SUBMIT`, `WAIT_FENCE`, `PRESENT_SURFACE`, and `CLOSE_CTX` for any `ctx_id` not owned by the caller.

---

## 2. Capability Slots (Driver & Client)

### `corrode_abi::gpu` additions (in `user/virtio-gpu`)
| Constant | Slot / Value | Purpose |
|---|---|---|
| `gpu::POOL` | `48` | Kernel-issued memory pool (`1024` pages) for driver heap |
| `gpu::HEAP` | `49` | Mapped driver heap (`512` pages initial) |
| `gpu::INCOMING` | `50` | Scratch receive slot for transferred caps (`SURFACE`, `MEMORY`, `WINDOW`) |
| `gpu::CTX_SHMEM_BASE` | `52` | Client shmem slots `52..=59` (`MAX_CTXS = 8`) |

### `corrode_abi::gpu3d` constants
- Labels: `OPEN_CTX = 140`, `QUERY_CAPS = 141`, `SUBMIT = 142`, `WAIT_FENCE = 143`, `PRESENT_SURFACE = 144`, `CLOSE_CTX = 145`
- Limits: `MAX_FRAMES_IN_FLIGHT = 2`, `ADAPTER_NAME_MAX = 64`, `DEFAULT_SHMEM_PAGES = 512`
- Present flags: `PRESENT_FLAG_COMMIT = 1 << 0`, `FULLSCREEN_SURFACE_SLOT = u32::MAX`

---

## 3. Tiered Capability Flags

`QUERY_CAPS` returns a bitmask so drivers (especially `user/nvidia`) can bring up tiers incrementally:

| Flag | Bit | Required Ops |
|---|---|---|
| `CAP_CLEAR_PRESENT` | `1 << 0` | `CreateTexture`, `DestroyTexture`, `Clear`, `ReadbackTexture`, `Present` / `PRESENT_SURFACE` |
| `CAP_COPY_DMA` | `1 << 1` | `CreateBuffer`, `DestroyBuffer`, `UploadBuffer`, `ReadbackBuffer`, `UploadTexture`, `CopyBuffer`, `CopyTexture`, `Blit` |
| `CAP_DRAW_3D` | `1 << 2` | `CreateShader` (`Vertex`/`Fragment`), `CreateGraphicsPipeline`, `Draw`, `DrawIndexed` |
| `CAP_COMPUTE` | `1 << 3` | `CreateShader` (`Compute`), `CreateComputePipeline`, `Dispatch` |

---

## 4. IPC Register Protocol

All calls go through `SYS_CALL` (`corrode_rt::call` / `call_with`). Every answer carries `label = STATUS_OK (0)` and `word 0 = gpu3d::status::*`.

### Status codes (`corrode_abi::gpu3d::status`)
- `OK = 0`, `UNSUPPORTED = 1`, `INVALID = 2`, `NO_MEMORY = 3`, `BAD_CTX = 4`, `BAD_RESOURCE = 5`, `TIMEOUT = 6`, `DEVICE_LOST = 7`, `BUSY = 8`, `TOO_MANY_CTXS = 9`.

### `OPEN_CTX` (`140`)
- **Capability transferred**: `MEMORY` (`READ | WRITE`)
- **Request words**: `[shmem_bytes, flags, 0, 0]` (`shmem_bytes == 0` uses mapped length)
- **Reply words**: `[status, ctx_id, max_frames_in_flight, mapped_bytes]`

### `QUERY_CAPS` (`141`)
- **Request words**: `[ctx_id, part_or_offset, 0, 0]`
- When `ctx_id == 0`:
  - `part == 0` -> `[status, caps_mask, vram_mib, name_len]`
  - `part == 1` -> `[name[0..8], name[8..16], name[16..24], name[24..32]]` (LE bytes)
  - `part == 2` -> `[name[32..40], name[40..48], name[48..56], name[56..64]]` (LE bytes)
- When `ctx_id != 0`:
  - Writes the 84-byte `AdapterCaps` struct (`name: [u8; 64]`, `vram_mib: u32`, `caps: u32`, `max_frames_in_flight: u32`, `vendor_id: u32`, `device_id: u32`) to `ctx` shmem at `part_or_offset` and answers `[status, caps_mask, vram_mib, name_len]`.

### `SUBMIT` (`142`)
- **Request words**: `[ctx_id, cmd_offset, cmd_len, fence_id]`
  - `fence_id != 0`; at most `MAX_FRAMES_IN_FLIGHT = 2` fences in flight per context.
- **Reply words**: `[status, fence_id, failed_cmd_index, detail]`

### `WAIT_FENCE` (`143`)
- **Request words**: `[ctx_id, fence_id, timeout_ns, 0]`
- **Reply words**: `[status, fence_id, 0, 0]`

### `PRESENT_SURFACE` (`144`)
- **Capability transferred**: `SURFACE` or `WINDOW` (`WRITE`)
- **Request words**: `[ctx_id, tex_id, fence_id, flags]`
  - If `flags & PRESENT_FLAG_COMMIT != 0`, the driver commits the full presented rectangle after copying pixels (`XRGB8888`, converting from `R8G8B8A8Unorm` if needed).
- **Reply words**: `[status, width, height, 0]`

### `CLOSE_CTX` (`145`)
- **Request words**: `[ctx_id, 0, 0, 0]`
- **Reply words**: `[status, 0, 0, 0]`

---

## 5. Wire Command Stream (`corrode-gpu3d`)

Little-endian, 4-byte aligned records inside client shared memory `[cmd_offset .. cmd_offset + cmd_len]`.

### Stream Header (16 bytes)
```text
0x00 u32 magic       = 0x3344_5047 ("GPD3")
0x04 u32 version     = 1
0x08 u32 cmd_count   (<= 4096)
0x0c u32 total_bytes (== cmd_len)
```

### Record Header (8 bytes + payload padded to 4 bytes)
```text
0x00 u16 opcode      (1..=19)
0x02 u16 flags       (0)
0x04 u32 payload_len (unpadded payload byte count)
```

### Command Opcodes & Payloads
1. `CREATE_BUFFER (1)`: `id: u32, usage: u32, size: u64`
2. `DESTROY_BUFFER (2)`: `id: u32`
3. `UPLOAD_BUFFER (3)`: `id: u32, dst_offset: u64, shmem_offset: u64, len: u64`
4. `READBACK_BUFFER (4)`: `id: u32, src_offset: u64, shmem_offset: u64, len: u64`
5. `CREATE_TEXTURE (5)`: `id: u32, width: u32, height: u32, format: u32, usage: u32`
6. `DESTROY_TEXTURE (6)`: `id: u32`
7. `UPLOAD_TEXTURE (7)`: `id: u32, x: u32, y: u32, width: u32, height: u32, row_pitch: u32, shmem_offset: u64`
8. `READBACK_TEXTURE (8)`: `id: u32, x: u32, y: u32, width: u32, height: u32, row_pitch: u32, shmem_offset: u64`
9. `CREATE_SHADER (9)`: `id: u32, stage: u32 (1=VS,2=FS,3=CS), spirv_offset: u64, spirv_len: u32`
10. `CREATE_GRAPHICS_PIPELINE (10)`:
    `id, vs_id, fs_id, color_fmt, depth_fmt, topology, fill_mode, cull_mode, front_ccw, depth_test, depth_write, depth_func, blend_enable, src_col, dst_col, src_alpha, dst_alpha, write_mask, n_bindings, n_attrs` (`20 * u32`), then `n_bindings * (binding, stride, input_rate: u32)`, then `n_attrs * (location, binding, format, offset: u32)`
11. `CREATE_COMPUTE_PIPELINE (11)`: `id: u32, cs_id: u32, uniform_count: u32, storage_count: u32, texture_count: u32`
12. `CLEAR (12)`: `tex_id: u32, color: [f32; 4], depth: f32, clear_flags: u32`
13. `DRAW (13)`: `pipeline_id, color_tex, depth_tex: u32`, `viewport: [f32; 6]`, `scissor: [i32; 4]`, `vertex_count, instance_count, first_vertex, first_instance: u32`, `vertex_buffers`, `uniform_buffers`, `sampled_textures`
14. `DRAW_INDEXED (14)`: `pipeline_id, color_tex, depth_tex: u32`, `viewport: [f32; 6]`, `scissor: [i32; 4]`, `index_buffer: u32`, `index_offset: u64`, `index_u16: u32`, `index_count, instance_count, first_index: u32`, `vertex_offset: i32`, `first_instance: u32`, `vertex_buffers`, `uniform_buffers`, `sampled_textures`
15. `DISPATCH (15)`: `pipeline_id: u32`, `groups: [u32; 3]`, `uniform_buffers`, `storage_buffers`, `sampled_textures`
16. `COPY_BUFFER (16)`: `src_id: u32, src_offset: u64, dst_id: u32, dst_offset: u64, len: u64`
17. `COPY_TEXTURE (17)`: `src_id, src_x, src_y, dst_id, dst_x, dst_y, width, height: u32`
18. `BLIT (18)`: `src_id: u32, src_rect: [i32; 4], dst_id: u32, dst_rect: [i32; 4], linear: u32`
19. `PRESENT (19)`: `tex_id: u32, surface_slot: u32, fence_id: u64`

Where list encodings are:
- `vertex_buffers`: `count: u32`, then `count * (buffer_id: u32, pad: u32, offset: u64)`
- `uniform_buffers` / `storage_buffers`: `count: u32`, then `count * (binding: u32, buffer_id: u32, offset: u64, range: u64)`
- `sampled_textures`: `count: u32`, then `count * (binding: u32, tex_id: u32)`

`Format` values: `0=None`, `1=R8G8B8A8Unorm`, `2=B8G8R8A8Unorm`, `3=D32Sfloat`, `4=R32Sfloat`, `5=R32G32Sfloat`, `6=R32G32B32Sfloat`, `7=R32G32B32A32Sfloat`.
