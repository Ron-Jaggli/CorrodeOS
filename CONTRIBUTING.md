# Contributing to CorrodeOS

CorrodeOS is a hobby capability microkernel for x86_64, written in Rust. It
boots in QEMU only and is not for real hardware. Contributions of code, tests,
docs and bug reports are welcome.

## Build and test

You need podman (or Docker, with `ENGINE=docker`). Everything runs in a
container whose only host mount is this directory, so you do not need a Rust
toolchain on the host.

```sh
podman build -t corrode-dev docker/   # once
./corrode iso                         # build the bootable ISO
./corrode check                       # cargo check
./corrode test                        # unit tests on the build host
```

`./corrode test` covers the crates that have no kernel in them: render, text,
gfx, pci, elf, pe, virtio, nv, input, heap, line, shell, theme, seal, vault,
view and the C runtime's tests.

The boot tests start QEMU, drive it with real keys and mouse through the
monitor, and check what the OS said. Run the ones that touch your change:

```sh
./corrode boot-test       # headless boot, serial to build/serial.log
./corrode user-test       # ring 3 cannot read kernel memory
./corrode terminal-test   # the terminal: edit and recall lines, read a file
./corrode win-test        # Verdigris: every Windows test program, from the terminal
./corrode prompt-test     # the trusted prompt, answered every way a person can
```

The full list is in the README's [Build and run](README.md#build-and-run).
Use `NO_KVM=1` if `/dev/kvm` is not available; boot tests are slower then.

Known to fail at HEAD: `./corrode clippy` stops at
[`render/src/software.rs`](render/src/software.rs) (`image` takes too many
arguments). See the first starter issue below.

## What a good change looks like

- **Documentation and code move together.** The README sections and
  [PROGRESS.md](PROGRESS.md) say what was built, how it was checked, and what
  is still open. Update them for what you change, and mark open items **Open:**
  and decisions **Choice:**, as the existing entries do.
- **Test what you claim.** A new behaviour gets a host unit test where the code
  can run on the host, and a boot test where it cannot.
- **No new dependencies.** The build has no network, and `Cargo.lock` lists only
  this project's own crates. Say why in the change if you think one is needed.
- **Keep to the design rules** in the README's "Design rules" section: a small
  kernel, drivers and servers in userspace, authority only through
  capabilities.
- **Be honest in docs.** CorrodeOS has never run on real hardware. Do not write
  that something works on hardware, or add a benchmark, that you did not
  measure.

New files are under the project's license, MPL-2.0 (see `Cargo.toml`).

## Starter issues

Each of these is an open item recorded in [PROGRESS.md](PROGRESS.md). The full
text of each, ready to paste into a GitHub issue, is in
[docs/launch/starter-issues.md](docs/launch/starter-issues.md).

1. **Make `./corrode clippy` pass.** One function in the software renderer
   takes too many arguments (PROGRESS.md, section 101). Small, self-contained,
   and the host tests cover it.
2. **Exceptions in Verdigris.** The loader ignores `.pdata`, so a fault in a
   Windows program cannot be unwound; it ends the program (PROGRESS.md,
   section 91; `verdigris/README.md`, "Not yet"). A larger piece of work in
   `verdigris/pe` and `verdigris/kernel32`.
3. **Write files from the terminal.** The files the terminal sees are read-only,
   and changes made while running are not saved (README, "Your files, encrypted:
   the vault", "Not covered yet"). Needs a design first.

## Porting to a device

Open a *Device port request* issue with the make and model. The README's
["Porting to your device"](README.md#porting-to-your-device) says on what terms.

## Reporting a bug

Open a *Bug report* issue. Say what you ran (the `./corrode` command), what you
expected and what happened, and attach `build/serial.log` if the target wrote
one.
