# CorrodeOS documentation

CorrodeOS is a capability-based microkernel for x86_64, written in Rust. It
boots in QEMU only and has no storage drivers; it is not for real hardware.
This page is the way in to the documents that explain how it works.

## Start here

- [README](../README.md): what it is, how to build and boot it, the layout of
  the source tree, and the design rules.
- [Capabilities](../root/docs/capabilities.txt): the capability model as the
  terminal's own `docs` folder explains it, in plain words.
- [Commands](../root/docs/commands.txt) and [keys](../root/docs/keys.txt): what
  the terminal and desktop understand.

## Design

- [Verdigris design](../verdigris/DESIGN.md): how Windows x86-64 programs run
  on CorrodeOS without Wine, a POSIX layer or a prefix, and which decisions are
  still open.
- [Verdigris](../verdigris/README.md): what runs today, what does not, and how
  to run it.
- [Verdigris threads](../verdigris/THREADS.md): the design for threads, which
  is not built yet.

## How it was built

- [PROGRESS.md](../PROGRESS.md): the numbered build log. Each section says what
  was built, what was checked and how, the choices made, and what is still
  open. Sections 73 to 100 cover Verdigris; section 101 covers `grant`, the
  trusted prompt and `ps`/`kill`/`lspci`/`dmesg`.

## Topics in the README

| Looking for | Read |
|---|---|
| Capability-based security | "Capabilities", "IPC" and "Userspace" in the [README](../README.md#capabilities) |
| Drivers in userspace | "Devices" and "A display driver in ring 3" in the [README](../README.md#devices) |
| Running Windows programs | [Verdigris](../verdigris/README.md) |
| The encrypted, hash-checked boot | "Your files, encrypted: the vault" in the [README](../README.md#your-files-encrypted-the-vault) |
| The software renderer and glass desktop | "On the rendering engine" and "Motion" in the [README](../README.md#on-the-rendering-engine) |

## Contributing

See [CONTRIBUTING.md](../CONTRIBUTING.md).
