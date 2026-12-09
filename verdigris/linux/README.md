# Verdigris (Linux Standalone)

Verdigris runs 64-bit Windows (`PE32+`) programs natively on x86-64 Linux in pure Rust — no Wine code, no prefix directory, no background daemon, and no external crates.io dependencies.

## Features (v0.2)

- **PE32+ Loader & Side-by-Side DLLs**: loads Windows `.exe` and `.dll` modules directly into memory with `DIR64`/`HIGHLOW` relocations, name & ordinal imports, forwarder chains, `LoadLibrary*` / `FreeLibrary` / `GetProcAddress`, TLS callbacks, and `VEH` fault recovery.
- **Win32 & CRT (`kernel32.dll`, `msvcrt.dll`, `ucrtbase.dll`, `vcruntime140.dll`)**: console & UTF-16/ANSI file I/O behind Verdigris's pruned `C:\` view, heaps, virtual memory, OS threads, `CRITICAL_SECTION`, `SRWLOCK`, `CONDITION_VARIABLE`, `InitOnceExecuteOnce`, Event/Mutex/Semaphore/`WaitForMultipleObjects`, TLS/FLS, pipes, and file mappings.
- **GUI Windowing & 2D (`user32.dll`, `gdi32.dll`, `msimg32.dll`)**: Win32 window classes, message loops (`DispatchMessage`/`PeekMessage`/`PostMessage`), keyboard/mouse input, GDI brushes/pens/shapes/fonts (`corrode-text` glyphs), DIB/alpha blits over lazy `libX11.so.6` (`--headless` supported) plus `--screenshot` PNG/PPM framebuffer capture.
- **DirectX 3D, OpenGL & Vulkan**:
  - `d3d11.dll` + `dxgi.dll` + `d3dcompiler_47.dll`: COM pipeline, HLSL-subset compiler, DXBC SM4/SM5 bytecode decoder & VM, and pure-Rust software rasterizer (`Surface2D`, perspective-correct interpolation, depth test, blending).
  - `d3d9.dll`: `IDirect3D9` / `IDirect3DDevice9`, fixed-function matrices/lighting, FVF & vertex declarations, `DrawPrimitive*` / `DrawIndexedPrimitive*`.
  - `opengl32.dll`: WGL/GLX bridge via lazy `libGL.so.1` with `extern "win64"` core & modern OpenGL wrappers.
  - `vulkan-1.dll`: ICD `extern "win64"` wrappers via lazy `libvulkan.so.1` translating `VK_KHR_win32_surface` <-> `VK_KHR_xlib_surface`.
- **Registry, Networking, Audio, Input, Shell & Runtime**:
  - `advapi32.dll` + `bcrypt.dll`: persistent Windows registry (`VERDIGRIS_REGISTRY` or `$XDG_DATA_HOME/verdigris/registry.vdf`) & CSPRNG.
  - `ws2_32.dll`: WinSock2 TCP/UDP/`select`/`getaddrinfo` backed by Linux POSIX sockets.
  - `winmm.dll`: multimedia timers and `waveOut*` PCM playback via lazy PulseAudio or headless sink.
  - `xinput1_4.dll`: controller state mapped from `/dev/input/js0..js3`.
  - `shell32.dll`, `ole32.dll`, `shlwapi.dll`, `ntdll.dll`, `version.dll`, `dwmapi.dll`.
- **Modular Rust `Translation` System & Native `.so` Plugins**: list translations with `--translations`, disable built-ins with `--disable ID`, or load custom Rust plugins implementing `verdigris_plugin_init` (`VERDIGRIS_PLUGIN_ABI_VERSION = 1`) with `--plugin PATH` or `VERDIGRIS_PLUGINS`.

## Build & Test

```sh
make build
make test
```

The release binary is placed at `target/x86_64-unknown-linux-gnu/release/verdigris`.

## CLI Overview

```text
verdigris [OPTIONS] PROGRAM.exe [ARGUMENTS...]
  -w, --allow-write PATH   let PROGRAM see and change PATH (repeatable)
  -a, --allow PATH         let PROGRAM see PATH, read-only (repeatable)
  -r, --read-only          nothing PROGRAM sees (files or registry) can change
      --check              load PROGRAM and its DLLs without executing
      --translations       list all built-in and plugin translation modules
      --functions          list all provided Windows functions
      --functions-for DLL  list provided functions for DLL or translation ID
      --disable ID         disable a translation module by ID (repeatable)
      --plugin PATH        load a native Rust .so translation plugin
      --dll-dir DIR        add directory to PE DLL search order (repeatable)
      --headless           run GUI/3D offscreen without opening X11 windows
      --screenshot PATH    save the last presented framebuffer to PATH (.png/.ppm)
      --allow-jit          allow RWX memory allocations for JIT engines
      --trace              log PE loading and import resolution traces
```

For full license details, see MPL-2.0 in the repository root and [packaging/verdigris.1](packaging/verdigris.1).
