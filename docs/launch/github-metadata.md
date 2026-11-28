# GitHub repository metadata

Settings to enter by hand in the repository's About box (the gear icon beside
"About"). Nothing here is applied automatically.

## Description (221 characters; the limit is 350)

```
A capability-based microkernel for x86_64, written from scratch in Rust. Drivers run in ring 3, and Verdigris runs Windows console programs as confined tasks. Boots in QEMU only, no storage drivers: not for real hardware.
```

## Website

Leave empty until there is one. Do not point it at a placeholder.

## Topics

Each one is something the repository does or uses:

| Topic | Backed by |
|---|---|
| `rust` | the whole tree; `rust-toolchain.toml` |
| `operating-system` | the project |
| `kernel` | `kernel/` |
| `microkernel` | drivers and servers in `user/`, a small kernel in `kernel/` |
| `x86-64` | the only target, `x86_64-unknown-none` |
| `osdev` | the usual community tag for hobby OS work |
| `bare-metal` | `no_std`, own GDT, IDT, paging, heap |
| `no-std` | `#![no_std]` in the kernel and the host-tested crates |
| `capability-based-security` | `kernel/src/cap/`, `abi/` |
| `qemu` | the only place it runs; `./corrode run` |
| `limine` | the bootloader, `boot/limine.conf` |
| `uefi` | README "Status": boots on BIOS and UEFI |
| `virtio` | `virtio/`, `user/virtio-gpu/`, `user/virtio-blk/` |
| `pe-loader` | `verdigris/pe/` reads PE files |
| `windows-compatibility` | Verdigris runs Windows console programs |

Dropped from the usual list because the repository does not back them:
`wine` and `proton` (Verdigris is explicitly neither), `arm`, `riscv`,
`aarch64`, `smp-hardware`, `real-hardware`, `linux-compatible`, `posix`,
`gui-toolkit`, `wayland`, `vulkan` (no Vulkan), `networking` (no network
stack) and `filesystem` (no storage drivers).

GitHub allows 20 topics; this is 14.

## Social preview

See [social-preview.md](social-preview.md).
