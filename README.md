# CorrodeOS: a Rust capability microkernel for x86_64 that runs Windows console programs

[![License: MPL-2.0](https://img.shields.io/badge/license-MPL--2.0-blue)](Cargo.toml)
[![Language: Rust](https://img.shields.io/badge/language-Rust-orange)](rust-toolchain.toml)
[![Platform: x86_64, QEMU only](https://img.shields.io/badge/platform-x86__64%20(QEMU%20only)-lightgrey)](#quick-start)

![CorrodeOS in QEMU, a 30-second recording: the pointer opens the terminal from the dock, `grant ps` brings up a permission prompt drawn by the kernel, a click on Allow lets `ps` list the running tasks, and `win` runs a Windows C program, hello.exe, under Verdigris.](docs/img/demo.gif)

*A real recording: about 300 screendumps taken from QEMU while `./corrode demo-capture` typed and clicked with real keys and mouse. Nothing is drawn or edited. The prompt is drawn by the kernel, and only a click on Allow grants `ps`. Made with `scripts/demo-gif.sh`.*

> **Status: QEMU only. Not for real hardware.** CorrodeOS has only ever booted
> in QEMU and has no storage drivers. Don't flash it to a USB stick or
> dual-boot it. See [Corrode never runs on the host](#corrode-never-runs-on-the-host).

**CorrodeOS** is a from-scratch, bare-metal Rust operating system: a small
capability-based microkernel for x86_64 with a glass desktop, and
**Verdigris**, a loader that runs Windows console programs on it without Wine,
a POSIX layer or ambient authority.

## Why look at this

- **Capability-based security, all the way down.** Objects, rights and a
  per-task capability space live in [`kernel/src/cap/`](kernel/src/cap/). The
  ring 3 syscall gate takes capability slots and no pointers
  ([`kernel/src/syscall.rs`](kernel/src/syscall.rs)); `./corrode user-test`
  proves a ring 3 task cannot read kernel memory.
- **A real microkernel split.** The keyboard and mouse driver, the virtio GPU
  and disk drivers and the NVIDIA probe are ring 3 programs under
  [`user/`](user/). A faulting program is stopped, not the machine.
- **Run Windows programs.** [Verdigris](verdigris/README.md) loads PE
  executables, including C programs compiled by mingw-w64 gcc, as one
  CorrodeOS task each, seeing only a pruned view of the files. Try it with
  `./corrode win-test`; the design is in [verdigris/DESIGN.md](verdigris/DESIGN.md).
- **A prompt no program can fake.** `grant ps` in the terminal asks the kernel,
  which draws the prompt itself and hands over one capability only on a click
  on Allow ([`kernel/src/prompt.rs`](kernel/src/prompt.rs),
  `./corrode prompt-test`).
- **No dependencies, and a lot of tests.** `Cargo.lock` lists only this
  project's own crates, so the build needs no network. `./corrode test` runs
  the host unit tests; dozens of `*-test` targets boot the OS in QEMU and
  check what it did.

## Quick start

You need **podman** (or Docker, with `ENGINE=docker`). Everything builds and
runs inside a container whose only host mount is this directory. `/dev/kvm`
is used if present; without it set `NO_KVM=1`.

**The easy way:**

```sh
./corrode try
```

That builds the build image if it is missing (the first time needs the network to
pull the Rust base image), builds the ISO, boots it, and opens a VNC viewer on
the desktop if `vncviewer` is installed. Otherwise it tells you to connect one
to `127.0.0.1:5900`. Close the viewer, or press Ctrl-C, to stop.

**Step by step**, if you want to see each command:

```sh
podman build -t corrode-dev docker/   # once; pulls the Rust base image
./corrode iso                         # build the bootable ISO
./corrode run                         # boot it in QEMU, serial on stdout (Ctrl-A X to quit)
```

`./corrode run` has no screen: its output is the serial console. To see the
desktop, run `./corrode run-gui` and connect a VNC viewer to `127.0.0.1:5900`.
[Build and run](#build-and-run) lists every target and option.

More: [documentation index](docs/README.md) · [contributing](CONTRIBUTING.md) ·
[progress log](PROGRESS.md) · [Verdigris](verdigris/README.md)

## Rust operating system, built for speed and security

A capability-based microkernel for x86_64, written from scratch in Rust.

Two goals: speed and security. A small privileged kernel (memory, threads,
interrupts, capabilities, IPC) and everything else — drivers, the GPU stack, the
compositor — in userspace. A crashing GPU driver should take down a process, not
the machine.

## Corrode never runs on the host

It builds in a container and boots in QEMU. That's the only place it runs.

The container gets exactly one host mount — this directory — and one host device,
`/dev/kvm`, for CPU virtualisation. No GPU passthrough, no VFIO, no USB, no host
block devices. QEMU's only disk is the ISO we just built, and its network is
`-net none` — no network card at all — unless you ask for one with `NET=1`
(see [The network](#the-network)). Nothing on the host is shared either way.

It is not ready for real hardware yet: it has only ever run in QEMU, and it
has no storage drivers. Don't flash it to a USB stick or dual-boot it until it
says otherwise here.

## Porting to your device

CorrodeOS is a hobby project, built to be as portable as possible. The aim is
for it to run on almost any retail device that meets its minimum requirements.

If you'd like it on a device it doesn't support yet, open an issue with the
make and model. I'll look into whether a port is feasible and, if it is, on
what terms:

- **Temporary install: free.** A port that runs alongside the device's existing
  system, without replacing it, may be done free of charge as time allows.
- **Permanent install: sponsored.** A full port meant to replace the existing
  system is a substantial piece of work. A small sponsorship (around $20) funds
  about a month of work towards it, after which I'll report back on progress.
  If you need more info make an issue or email me

Ports are best-effort. Some devices can't be supported at all, for example
where the bootloader is locked or the hardware is undocumented. A month of work
is a start towards a permanent install, not a guarantee of one. Installing
permanently usually means unlocking the bootloader, which typically wipes the
device and may void its warranty.

## Build and run

Everything goes through `./corrode`, which is a thin wrapper around
`podman run … make`. Build the image once:

```sh
podman build -t corrode-dev docker/
```

Then:

```sh
./corrode iso         # build the bootable ISO
./corrode run         # boot it in QEMU, serial on stdout (Ctrl-A X to quit)
./corrode boot-test   # headless boot, serial captured to build/serial.log
./corrode run-gui     # boot with a live framebuffer over VNC on 127.0.0.1:5900
./corrode screenshot  # boot and dump the framebuffer to build/frame.png
./corrode fault-test  # boot into a deliberate page fault
./corrode wx-test     # boot and prove .text is not writable
./corrode user-test   # boot and prove ring 3 cannot read kernel memory
./corrode input-test  # boot, type and move the mouse through QEMU, check what arrived
./corrode terminal-test # boot, open the terminal, edit and recall lines, read a file, to build/terminal.png
./corrode win-test    # boot, run every Windows test program from the terminal with `win` (Verdigris)
./corrode prompt-test # boot, answer the kernel's trusted prompt every way a person can, with real keys and mouse
./corrode verify-test # boot ISOs with a changed kernel, program and config: each refused
./corrode vault-test  # the files sealed on the disk: lock screen first, wrong passcode, changed byte
./corrode rekey-test  # change the passcode in Settings; the next boot takes only the new one
./corrode check       # cargo check
./corrode test        # render, text, gfx, pci, elf, virtio, netstack, nv, input, heap, line and shell unit tests, on the build host
./corrode test-quick  # only the boot tests for what changed (scripts/tests.tbl); SINCE=ref for a range
./corrode test-all -j 4 # every test, four boot tests at a time; PASS/FAIL per test, a failure's serial tail
./corrode clock-load-test # boot 20 times with every CPU busy: how often the clock self-check passes
./corrode specimen    # draw a sheet of the typeface to build/specimen.png
./corrode shell       # drop into the build container
```

Env knobs: `CPUS=n` for guest cores (default 4; `CPUS=1` for uniprocessor),
`ENGINE=docker`, `NO_KVM=1` to force TCG, `NET=1` to give the guest a network
card and the container the network behind it (off by default — there are no
crates.io dependencies, so the build genuinely doesn't need it), `MACHINE=pc` for QEMU's older board
 (off by default — there are no crates.io dependencies,
so the build genuinely doesn't need it), `MACHINE=pc` for QEMU's older board
with no PCI Express, `USB=1` to add QEMU's emulated xHCI controller with a USB keyboard and tablet,
`GPU=virtio` to give QEMU a virtio GPU instead of its
plain VGA (the compositor's frames then go through a ring 3 driver), and
`QEMU_EXTRA='-device …'` to plug emulated devices in for one run.

## The network

Corrode can reach the internet. It is off until you ask:

```
NET=1 ./corrode run-gui        # or run, or boot-test
```

`NET=1` does two things, and both are needed: it gives the build container a
network (`./corrode` otherwise starts it with `--network=none`), and it gives
the guest a virtio network card on QEMU's *user-mode* network, a NAT built into
QEMU that hands out an address (10.0.2.15), a gateway (10.0.2.2) and a name
server (10.0.2.3). It needs no root and no host devices, and what the guest
reaches is what the container reaches, through the container's own connection.
The guest cannot be reached from outside.

Inside, a ring 3 driver (`user/virtio-net`) runs the card and a small TCP/IP
stack (`netstack/`: Ethernet, ARP, IPv4, ICMP, UDP, DHCP, DNS, TCP, HTTP/1.0,
written from scratch like the rest). It holds its card, its queue memory, a
heap and an endpoint, and nothing else. The terminal gets to talk to it only
when you say so, through the same kind of prompt as `grant ps`:

```
> grant net            # a prompt; click Allow
> ifconfig             # address, gateway, name server
> ping 10.0.2.2        # four echo requests
> nslookup example.com
> fetch http://example.com/ | head
> revoke net           # take it back
```

**What it does not do:** `https`. That needs TLS, and there is none yet; `fetch`
says so by name rather than send a plain request to a port that wants a
handshake. No IPv6, nothing listens, and no lease renewal. Every `fetch` is a
page of up to 96 KiB, shown as text.

`make net-test` boots with a card and drives all of this from the terminal
(the page it fetches is served to the guest by QEMU itself, so the test needs
no network), then boots with no card and checks that `grant net` is refused.

## Your files, encrypted: the vault

Normally the files the terminal and Files see (`root/`, packed as a tar)
ride on the ISO, readable by anyone who has it. With a vault they live on
the disk instead, encrypted under your passcode, and the ISO carries only
the kernel and the programs.

```sh
./corrode vault-disk VAULT_PASSCODE=Rust4ever   # seal root/ into build/vault.img
./corrode run-vault                             # boot it
```

`VAULT_IMG=path` seals into another image. A passcode is 4 to 32
printable characters: letters, digits and symbols, but no space and no
`#`.

What happens at boot:

1. Limine checks every file it loads (the kernel and each program) against
   a hash in its config, and the config against a hash built into Limine
   itself. Anything changed after the build stops the boot. `verify-test`
   proves it.
2. The kernel finds the vault on the disk and puts the lock screen up first.
   No program gets any files.
3. The right passcode makes the key (PBKDF2-HMAC-SHA-256, 200 000 rounds)
   and opens the files (AES-128-CCM). A wrong one, or a disk with a single
   changed byte, opens nothing. Three wrong tries cost a 30-second wait.
4. Then the terminal and Files get the files, and that passcode locks the
   screen from then on.

To change it, open Settings and use the last row, **Passcode**: the current
passcode, then the new one twice. The files are encrypted again under the
new one, written beside the old copy. The header that says which copy is
current is written last, so a failure partway through still leaves the
old passcode working.

What it protects against, and what it doesn't:

- **Someone with the disk** sees only ciphertext. How long that holds
  depends on the passcode: four digits fall to a few hours of guessing,
  while a long passcode with letters is far out of reach.
- **Someone who swaps the boot medium** can't boot a changed kernel past
  Limine's check, and a disk with a vault never takes its files from the
  boot medium. Limine itself is the part that has to be trusted; on real
  hardware, Secure Boot with your own key signs it.
- **Not covered yet:**
  - The opened files stay in memory until shutdown. Locking the screen
    stops people at the keyboard; it does not encrypt them again.
  - The files are read-only: the vault is sealed whole by `vault-disk`,
    and changes made while running are not written back.
  - There is no TPM and no recovery code. A forgotten passcode means the
    files are gone.
  - The CPU needs AES-NI. Without KVM, QEMU's plain `qemu64` model has
    none; `NO_KVM=1 QEMU_EXTRA='-cpu max' ./corrode run-vault` emulates it.
  - The theme kept in the disk's first sector is not encrypted. It is
    only colours.

## Customizing the desktop

The desktop is liquid glass in the spirit of macOS Tahoe, with Plasma's
habit of letting you change everything. There are three ways to change it,
easiest first.

**1. Settings, while it runs.** Click the cog in the dock. Every row applies
at once to the whole desktop: wallpaper, glass, every window's frame and
buttons, the dock, and the colours inside every open program. With a disk
it is kept: `./corrode run` and `run-gui` attach `build/settings.img`, and
whatever was last picked comes back next boot, over the file below (delete
the image to go back to the file). Any other target boots without a disk,
or give one with `STORE=path/to/image`; without one, a reboot goes back to
the file, since the root filesystem is a read-only tar on the ISO.

**2. `root/etc/desktop.conf`, for the look it boots with.** One `key =
value` a line, `#` for comments. Edit it, then `./corrode iso` (or `./corrode
run`). A line that makes no sense is skipped and the rest still apply, so a
typo cannot break the desktop. The file explains every key; in short:

| Key | Values | What it does |
|---|---|---|
| `preset` | `corrode` `tahoe` `tahoe-light` `breeze` `crystal` `plain` | Where to start; later lines override it |
| `appearance` | `dark` `light` | Text, surfaces, wallpaper tone |
| `accent` | `#rrggbb` | Focused title bars, highlights, the panel's name |
| `glass` | `regular` `clear` `off` | Frosted, see-through-and-bent, or solid |
| `refraction` | `0`-`120` | How hard the glass's edge bends what is behind it |
| `frost` | `0`-`200` | How frosted `regular` glass is, in percent |
| `tint` / `tint_amount` | `none` or `#rrggbb` / `0`-`255` | A colour wash over every pane, and how much |
| `corner_radius` | pixels | Window corners |
| `buttons` | `left` `right` | macOS's traffic lights, or Plasma's order on the right |
| `wallpaper` | `aurora` `ribbons` `dunes` `gradient` | Drawn at boot from three colours |
| `wallpaper_colors` | three `#rrggbb` | The wallpaper's colours |
| `dock` / `dock_size` | `on` `off` / pixels | The dock and its icon size |
| `bounce` | `on` `off` | Dock icons jump when they start something |
| `magnify` | `on` `off`, or `100`-`200` | How big a dock icon grows under the pointer, in percent; `on` is 140 |
| `shadows` | `on` `off` | Window shadows |
| `animation_speed` | percent, `0` for none | Every animation's pace |
| `motion.NAME` | `spring RESPONSE_MS DAMPING_PERCENT`, `ease MS CURVE`, or `instant` | One named motion's parameters (`motion.window_open`, `motion.banner_out`, ... the table is `render/src/motion.rs`); `CURVE` is `linear` `smooth` `in` `out` `inout` `standard`. A line that does not parse is skipped |
| `timezone` | `UTC`, `+5`, `-8`, `+05:30` | The menu bar clock's offset from the machine's (UTC) clock |
| `clock` | `24h` `12h` | The menu bar clock's hours |
| `passcode` | 4 to 32 printable characters (letters, digits, symbols; no space, no `#`), or the hash `./corrode passcode-hash` writes | The lock screen (Alt+L) asks for it. Only the desktop checks it; three wrong tries in a row and it waits 30 s. `./corrode passcode-hash` rewrites one in the clear as a salted PBKDF2 hash, so the ISO no longer shows it. A few digits are easy to guess offline and keep a passer-by out, not a thief; a long one with letters is what holds up when someone has the files. With a vault (below) the vault's passcode is the lock screen's |

A preset plus a line or two is usually all you need:

```
preset = breeze
accent = #3daee9
corner_radius = 6
```

**3. The code, for new presets or looks.** Presets are plain `Theme` values
in `theme/src/lib.rs` (`PRESETS`). Add one there and it works in the file
and in Settings' preset row. Wallpapers are integer-only functions in
`theme/src/wallpaper.rs`. The glass itself is `render/src/glass.rs`, a
fixed-point port of the optics of [Glass-HQ's liquid glass](https://liquid-glass.glassapp.dev)
(MIT). `./corrode test` checks all three on the build host.

### Using the desktop

Shortcuts use Alt where macOS uses Cmd:

| Keys | What they do |
|---|---|
| **Alt+Tab** / **Alt+Shift+Tab** | The window switcher: hold Alt, Tab to move along, let go to switch (it brings back minimized windows), Escape to cancel |
| **Alt+Space** | Search apps and files: type, Up/Down, Return opens an app or shows a file in Files, Escape closes |
| **Alt+Q**, **Alt+W**, **Alt+F4** | Close the window in front |
| **Alt+M** / **Alt+Z** | Minimize / zoom the window in front |
| **Alt+,** | Settings (started even with the dock off) |
| **Alt+C** / **Alt+V** | Copy / paste: the terminal copies its input line and pastes into it; a passcode field takes a paste but never copies. One piece of text, up to 1 KiB, gone at shutdown |
| **Alt+L** | Lock the screen |
| **Alt+Left** / **Alt+Right** / **Alt+Up** | Snap the window in front to the left or right half, or fill the screen |
| **Alt+Down** | Put a snapped or zoomed window back |
| **Alt+D** | Show the desktop: every window away, and again to bring them back |
| **Tab** (terminal) | Complete a command's name, or a path: a folder with `/`, a file with a space |
| **/tmp** (terminal, Files) | The one writable folder: `mkdir`, `touch`, `cp`, `mv`, `rm` work there and nowhere else. In memory, up to 64 KiB, gone at reboot |

**The desktop menu** (right-click the desktop) ends with every open window,
in Alt+Tab's order: click one, or Up/Down and Return, to bring it forward.
A second window with the same title is shown as "Terminal 2", and keeps
that number until it closes.

**Windows.** Drag a title bar to move a window, and its edges or corners
to resize it. Drag it to the left or right edge of the screen to snap it to
that half, or to the top to fill the screen; a glass preview shows where it
will land. Dragging a snapped window away gives it back its size, and the
green zoom button puts it back where it was. Double-click a title bar to zoom, as the
green button does.

**Control Center.** Click the clock at the right of the menu bar. Tiles
for Dark Mode, Glass, the dock, shadows, motion and the 24-hour clock, the
accent colours, Lock and a way into Settings, and below them the last three
notifications. Arrow keys, Return/Space and Escape work too. Click anywhere
else (or the clock again) to close it.

**Menus.** Right-click the desktop for New Terminal, Open Files, Next
Wallpaper, Light/Dark Appearance, Settings, Lock Screen and About.
Right-click a dock icon for its open windows (by what each says after
its title, such as a terminal's folder; pick one to bring it forward), New
Window, and, while it runs, Quit (which closes all its windows). The item under the pointer lights up; Up/Down and
Return work too.

**Notifications** slide in at the top right with the sending program's
name and dock icon, for four seconds or until clicked. From the terminal,
`notify TEXT` sends one.

**The lock screen** puts the whole desktop under glass with the date and
time large; Return or the unlock button gets back. There are no accounts
yet, so there is no password: it hides the screen rather than securing it.

### For programs

Programs follow the look on their own: a window is sent `window::THEME`
when it opens and whenever the look changes (`Event::Theme` in the `ui`
crate). Settings changes the look with `corrode_ui::set_theme`. `corrode_ui::notify(text)` posts a notification, and
`corrode_ui::notifications()` reads back the recent ones. `corrode_ui::subtitle(text)`
puts text after the window's title, as the terminal and Files show their
folder ("Terminal - /etc", "Files - etc"); the dock and Quit still go by the title alone. Window flags
choose the kind of window: `TRANSLUCENT` (glass behind the program's
clear pixels), `RESIZABLE`, `POPOVER` (no title bar, under the menu bar,
closed by a click elsewhere; with `MENU`, at the pointer instead) and
`COVER` (the whole screen, above everything, with every key, as the lock
screen is).

Calls that reach past a program's own windows go to the **shell**
endpoint (`app::SHELL`), which only Settings, Control Center and the menu
are given: changing the look, quitting, listing and raising other apps'
windows, reading notifications, and the menu's context
(`window::SHELL_ONLY`). The window server's own endpoint, which every
program holds, answers those with `window::DENIED`. In the terminal,
`quit Settings` shows both refusals, and `caps` lists what it does hold.

## Layout

```
kernel/          the privileged kernel
  src/limine.rs    hand-rolled Limine boot protocol bindings
  src/serial.rs    16550 UART on COM1 — the console until there's better
  src/sync.rs      SpinLock — interrupts are live, so this is load-bearing
  src/acpi.rs      just enough ACPI to find the interrupt controllers
  src/arch/        GDT, IDT, LAPIC, I/O APIC, PIC, PIT, port I/O, MSRs
  src/mm/frame.rs  physical frame allocator
  src/mm/paging.rs four-level page tables, W^X
  src/mm/heap.rs   kernel heap — coalescing free list
  src/task/        tasks and the preemptive scheduler
  src/cap/         capabilities — objects, rights, capability spaces
  src/ipc.rs       synchronous IPC — endpoints, call/reply, reply capabilities
  src/syscall.rs   the ring 3 boundary — capability slots in, no pointers
  src/task/user.rs user address space — aliased code pages, user stacks
  src/smp.rs       starting the other CPUs, and setting one core aside
  src/secure_core.rs  that core: a key in a register, reached through a mailbox
  src/seal.rs      sealing for Settings and the lock screen, by that core
  src/screen_log.rs   under hw-log, the boot log on the firmware's framebuffer
  src/efi_log.rs      under efi-log, the boot log kept in UEFI variables
  src/surface.rs   pixels a task draws and the compositor shows
  src/pci.rs       the PCI bus: what is on it, and devices as capabilities
  src/device.rs    a device's registers, mapped into the task that holds them
  src/irq.rs       device interrupts, as messages to whoever holds the line
  src/ports.rs     I/O ports, read and written for whoever holds a range
  src/input.rs     keyboard and mouse events, and the window manager
  src/windows.rs   windows: a surface to draw in and a queue of events
  src/dock.rs      the dock: icons, the bounce, the running dots, labels
  src/look.rs      the theme, and the table of motions desktop.conf may change
  src/switcher.rs  Alt+Tab's panel of windows
  src/spotlight.rs Alt+Space: search for apps and files
  src/banner.rs    a notification on screen
  src/prompt.rs    the trusted prompt: a question only the kernel can draw or the person answer
  src/grants.rs    the service `grant` asks: one capability, only on a click on Allow
  src/report.rs    what the kernel knows as text (tasks, PCI, log), for a task that was allowed
  src/notify.rs    notifications waiting to be shown, and the last few
  src/context.rs   what was right-clicked, for the menu program
  src/rtc.rs       the CMOS clock, read once, for the menu bar's time
  src/modules.rs   files the bootloader left in RAM
  src/memory.rs    memory a task can map and tell a device about
  src/remote.rs    a Renderer that is a call to a driver in ring 3
  src/blob.rs      a file from the boot medium, for one task to read
  src/time.rs      monotonic nanosecond clock, off the TSC
  src/arch/x86_64/cpu.rs  which CPU is this
  src/arch/x86_64/topology.rs  which CPUs share a core
  build.rs         makes cargo notice linker.ld changes
  linker.ld        higher-half layout at -2GB, page-aligned sections
render/          the rendering interface
  src/lib.rs       Renderer trait, POD command lists
  src/software.rs  software rasteriser (the reference backend)
  src/anim.rs      animation as closed-form functions of time
  src/damage.rs    which pixels are stale
  src/blend.rs     alpha blending, exact, two multiplies a pixel
  src/scene.rs     layers, and the least repainting that keeps up with them
  src/wire.rs      commands as bytes, for a renderer in another process
gfx/             the 3D engine: integer-only, software, not yet on screen
theme/           the desktop's look: Theme, presets, desktop.conf, wallpapers, the clock's format
seal/            AES-CCM over any block cipher, for the secure core's sealing; host-tested
text/            the text engine
  src/lib.rs       strings to coverage: measuring, placing, inking
  src/font.rs      the typeface, as pen strokes you can read and edit
abi/             the numbers kernel and programs agree on: syscalls, errors, slots
elf/             reading a program file, tested on the build host against liars
user/            ring 3 programs, each an ELF file loaded as a Limine module
  rt/              the runtime: entry, syscalls, devices, println!, panics
  edu/             a driver for QEMU's teaching device
  ps2/             the keyboard and mouse driver
  xhci/            a USB host controller driver: QEMU's emulated USB keyboard and tablet, under USB=1
  ui/              a window to draw rectangles and text in, and its events
  terminal/        a terminal: corrode-shell, a few commands of its own, line editing, history
  panel/           the menu bar: a launcher button, the app in front, the clock
  settings/        Settings: every part of the look, applied at once
  about/           About CorrodeOS
  files/           Files: places, a list, a preview
  control/         Control Center: quick toggles, accents, recent notifications
  lock/            the lock screen
  menu/            the right-click menus, for the desktop and dock icons
  fault/           a program that faults on purpose
  virtio-gpu/      a display driver: the compositor's frames, on a virtio GPU
  virtio-blk/      the disk: the theme in its first sector, and the vault's sectors for the kernel
  blob-reader/     reads 32 MiB it was handed at boot, and says what was in it
  nvidia/          NVIDIA stage one: identify the card, read its VBIOS, change nothing;
                   with no card, a dry run of stage two against a simulated GA104
  user.ld          where a program's segments go
virtio/          virtqueues and virtio GPU commands, tested against a pretend device
nv/              NVIDIA chips, VBIOS and firmware files as data, and the GSP boot as code
                 run only against a simulated card; tested on the build host
pci/             PCI configuration space as arithmetic, tested on the build host
input/           scancodes and mouse packets to key presses and movements
line/            a prompt's line: cursor, history, Ctrl chords, Tab completion
shell/           a shell: pipes, lists, variables, globs, and ls/cat/grep/sort and kin
root/            the files the terminal can read, packed into a tar at build time
vault/           the vault: that tar sealed on the disk under the passcode, as data and tests
heap/            the allocator: the kernel's heap and every program's
verdigris/       Windows programs on CorrodeOS: its own README.md and DESIGN.md
  linux/           the same layer as a Linux program, installable: `./install.sh`
  pe/              reading a PE file, tested on the build host against liars
  view/            the pruned view of the files a Windows program sees
  fileview/        the ring 3 service that serves one program's view
  kernel32/        Verdigris's kernel32, in Rust
  dir/             dir.exe, a Windows program built by rustc and rust-lld
  scripts/         the test programs, written byte by byte or assembled
  src/lib.rs       headers, BARs, capability lists, MSI, what a driver may write
  src/mcfg.rs      the ACPI table that says where configuration space is
boot/limine.conf lets Limine find the kernel
docker/          the build environment
scripts/         seal-iso.sh — packs every ISO with Limine checking a hash of each file
                 check-image.sh — guards against orphan sections
                 flash-usb.sh — write a FEATURES=hw-log ISO to a USB stick, checking hard first
                 fetch-firmware.sh — NVIDIA GSP firmware into firmware/, never committed
```

## Design rules

**Capabilities, not identity.** No root, no ambient authority. A task can act on
an object only if it holds a capability for it, and rights only ever narrow when
a capability is passed on. A syscall that asks "who is the caller" instead of
"what does the caller hold" is a bug. If a feature seems to need ambient
authority, that's a design smell worth raising before it's built.

**`unsafe` is a budget.** Every `unsafe` block carries a `// SAFETY:` comment
stating the invariant it relies on and why it holds. If that comment can't be
written honestly, the code is wrong. Push `unsafe` down into small auditable
primitives (`arch::x86_64::port`) and keep the layers above it safe.

**The GPU sits behind a trait.** `Renderer` has a working software backend. A
hardware backend is an optimisation, never a requirement — nothing may be written
that only compiles or only boots on a machine with a particular GPU.

**Nothing ticks on the frame path.** Motion is a formula sampled by whoever
paints, not a service that steps it. A frame that changes nothing writes
nothing, and a screen where nothing moves wakes nobody. If a feature seems to
need a task whose job is to run every frame, that is the smell.

**Storage is for loading, not for running.** The kernel and everything it
starts are in RAM before the first instruction executes, and nothing on the
path from input to pixels may wait on a disk. The machine this is for has a
cheap NVMe drive whose worst-case latency is far worse than its average; the
desktop has to be unable to notice.

**Stay bootable.** Prefer increments that keep it booting over rewrites that
leave it broken for days. Anything touching boot, paging or interrupts gets
built *and* booted in QEMU before it's called done.

## On the rendering engine

The `Renderer` interface is shaped like Metal in the places Metal got it right,
and deliberately unlike it in one:

- Command lists are **plain data and own no device state**. Recording borrows
  nothing from the renderer, so N threads record N lists with no synchronisation
  and no per-queue serialisation. Metal ties a command buffer to a queue at
  creation and to ordering by creation order; here ordering is stated explicitly
  at submit, which is the only place it matters.
- Commands are **POD** — no pointers, no vtables, no lifetimes. A command list
  can be memcpy'd, sent over IPC to a userspace driver task, replayed, or lowered
  to a different backend. That's what makes a userspace GPU driver able to sit
  behind the same trait as the software rasteriser.
- **No allocation.** Storage is caller-provided, so this works today in a kernel
  with no heap and unchanged later in userspace.

### On NVIDIA, honestly

Turing and newer route everything through signed GSP firmware. There is no public
ISA documentation. Nouveau took well over a decade to get partway. The GSP-RM
path is real, but it is a multi-year subproject, not a checkbox — planning should
not assume it's close.

Where it stands is in "NVIDIA" below, and the short version is: **no NVIDIA
code here has ever run on an NVIDIA card.** QEMU does not emulate one and the
only one available is driving the developer's desktop. What can be tested
without a card is tested on the build host; what cannot is marked "written,
never run on the card", and means it.

## Status

Boots under Limine on BIOS and UEFI. Serial console on COM1. Own GDT + TSS with
IST1 for double faults, and a 48-vector IDT built on naked stubs that normalise
every trap into one `TrapFrame`. PIC remapped to 0x20, PIT ticking at 100 Hz,
interrupts live. Physical frame allocator over the Limine memory map, with the
free list stitched through the free frames themselves. Our own four-level page
tables, replacing Limine's. Software renderer paints the framebuffer.

A monotonic nanosecond clock off the TSC. Animations that are closed-form
functions of that clock -- easing curves and damped springs, integer-only --
and a painter that repaints only the pixels they made stale. Frames are composed
in a back buffer and shown whole, colours blend, and a scene of layers works out
what to repaint and when there is nothing to. This is the layer a compositor
stands on; see "Motion" below.

Text: a second engine, separate from the renderer, that turns strings into
anti-aliased coverage at any size from a built-in stroke typeface. The renderer
draws coverage through a mask atlas in any colour. See "Text" below.

A window: a ring 3 task holding one capability, to a surface, draws pixels
into memory it shares with the compositor and says which ones changed. The
kernel shows them as a layer and repaints what was named. See "Windows" below.

A kernel heap at PML4 slot 320, so `alloc` types (`Box`, `Vec`, `String`) work.
The MADT is parsed for the interrupt controllers; the local APIC timer drives a
100 Hz tick and the I/O APIC routes device lines, with the 8259s masked off.

A preemptive round-robin scheduler over kernel threads, each with its own
guard-paged stack, running on every CPU the firmware reports.

Capabilities: objects, rights, and a per-task capability space.

Synchronous IPC over endpoints, with call/reply and one-shot reply
capabilities. A console server holds the only writable console capability and
answers clients that hold nothing but a send-only endpoint.

Userspace: tasks that run in ring 3, each in its own address space, reaching
the kernel only through one syscall gate that takes capability slots and no
pointers. Ring 3 tasks can be clients *and* servers — the kernel calls into a
userspace service and gets an answer back. `./corrode user-test` proves a ring 3
task cannot read kernel memory.

The PCI bus: every function found at boot, through ECAM or the legacy ports,
and a device's configuration space and each of its BARs as capability
objects. A ring 3 task holding those can map the device's registers and
block until it interrupts, and holds nothing else. See "Devices" below.

A display driver in ring 3: with a virtio GPU present, the compositor's
`Renderer` is a call to a program that draws the frames into memory its
device scans out. See "A display driver in ring 3" below.

Firmware: tens of megabytes on the boot medium, in RAM before the kernel
starts, handed to one task as a read-only capability. See "Firmware" below.

Programs: ring 3 tasks loaded from ELF files the bootloader put in RAM,
written in Rust against a small runtime. A driver is one of these, and a
program that faults is stopped without stopping anything else. See
"Programs" below.

A desktop: a PS/2 keyboard and mouse driver in ring 3, a pointer, a window
manager that focuses, raises and drags windows, and two programs -- a panel
with a launcher button and a clock, and a terminal -- that ask for their own
windows and memory. See "The desktop" below.

A finished program's frames and page tables are given back, and its kernel
stack and its windows' surfaces go to the next program that needs them
(`./corrode frames-test`: thirty windows opened and closed, and the free
frames come back to the same count).

Not yet: migrating a task between CPUs; freeing kernel stacks and surfaces
outright rather than reusing them, which needs a TLB shootdown.

### Motion

Six pieces, each small, that a desktop needs before it has a single window.

#### Animation is a formula

An `Animation` answers one question: where is this value at time `t`. Nothing
steps it. The usual design integrates a spring a frame at a time, which makes
the motion depend on the frame rate -- miss a frame and it either takes one big
step and overshoots or simply runs slow, and the machines that miss frames are
the ones this is for. Sampling a formula has no such failure: a slow machine
draws fewer points on exactly the same curve.

The spring is the damped oscillator `x'' = -w²(x - target) - 2zwx'`, solved
exactly in all three regimes. The equation is linear, so every motion is a sum
of two basis responses -- released one unit away at rest, and kicked from the
target at one unit per second:

```
z < 1   h = E (cos wd·t + (z/s) sin wd·t)     k = E sin(wd·t) / wd
z = 1   h = E (1 + wt)                        k = E t
z > 1   h = a e1 + b e2                       k = (e1 - e2) / (2ws)

position = target + d0·h(t) + v0·k(t)
```

with `s = sqrt(|1 - z²|)`, `wd = ws`, `E = e^(-zwt)`. Keeping `h` and `k` apart
is what lets a spring start from any position *and* any velocity, which is the
operation a desktop performs constantly: a window sent somewhere new before it
has finished getting to the last place. `retarget` reads position and velocity
off the old formula and starts a new one from them, so the motion bends instead
of jumping or stopping dead.

Because the motion is known in closed form, so is when it ends. The duration of
a spring is not a parameter; it is the first instant an upper bound on the
distance from the target drops under half a device unit, found once when the
animation is created. Past that instant it reports its target exactly and
`done`, and the painter can stop.

Fixed-duration curves are there too -- linear, smoothstep, cubic in/out, and
the CSS `cubic-bezier()` -- each returning its slope along with its value, so
an eased animation can be retargeted into a spring with the right velocity.

All of it is integer arithmetic: Q16.16 at the interface, Q30 inside, with
`e^-x`, `sin`, `cos` and `sqrt` built from shifts and multiplies. That is not
thrift. The kernel does not save SSE state across a context switch, so a float
in ring 0 is corrupted by the first preemption. `./corrode test` checks the
result against a floating-point Runge-Kutta integration of the differential
equation -- a reference that knows the physics and shares no code with the
solution -- and position agrees to a hundredth of a pixel.

An `Animation` is `Copy` and holds no pointers, for the same reason a `Command`
does. A client can describe a motion once, send it over IPC, and never be
scheduled again while the compositor plays it.

#### The clock

The scheduling tick is a 10 ms grid: fine for deciding whose turn it is, useless
for motion. `time::now_ns` reads the TSC: one instruction, with no interrupt,
no lock and no MMIO behind it. Its rate is measured
at boot against PIT channel 2 over 50 ms, then *checked* over the separate
one-second window `timer check` already spends:

```
clock      : tsc at 3395 MHz, not advertised as invariant
clock check: 1.00s wall -> 1000074 us by the monotonic clock
```

If calibration fails it falls back to the tick -- coarse, still monotonic.

Known gap: the rate is measured once. On a CPU without an invariant TSC it
drifts when the core changes frequency, which nothing here asks it to do yet.

#### Damage

A `Damage` is up to eight non-overlapping rectangles of stale pixels. The
painter replays the scene under a `Scissor` for each one, so a frame costs the
pixels that changed rather than the screen. On a software renderer that is the
whole performance story: at 1280x800 a full repaint is 4 MB of writes, and the
boot screen's block moving is 10 to 20 KB.

```
paint      : 720 wakeups, 310 painted, 38530 KiB shown, 71132 KiB drawn (2880000 KiB had each one repainted)
```

Those 410 wakeups that painted nothing are the scheduling tick the kernel takes
anyway. There is no animation task and no frame timer behind them.

Known gap: frames are paced by the 100 Hz tick rather than by the display,
because nothing here can see vblank without a GPU driver.

#### The back buffer

Commands draw into ordinary RAM, and `Renderer::present` copies the damaged
rectangles to the screen. It is 4 MB at 1280x800 and it pays for itself twice.

A stale region is repainted by clearing it and drawing everything in it back to
front. Done on the screen, the display can scan out the cleared state, which is
flicker. Done off it, only finished rows ever reach the glass.

And blending reads what is underneath. Firmware maps video memory
write-combined: fast to fill, very slow to read back. With a back buffer the
screen is only ever written.

```
backbuffer : 4000 KiB at 0xffffa00040000000, the screen is only ever written
```

It is mapped a gigabyte above the kernel heap, in the same PML4 slot, so the
pages appear in every address space without touching one. If the machine
cannot spare the frames the renderer draws straight onto the screen instead --
uglier, still correct.

`present` takes the damage rather than flipping a surface, so showing a frame
costs what changed in it, the same as drawing it did.

#### Blending

```
out = (src·a + dst·(255 - a)) / 255        rounded to nearest, per channel
```

The divide is the part that goes wrong. Shifting by 8 instead is the usual
shortcut, and it makes white over white come out 254: a fade that never quite
arrives and a seam wherever it meets something it should match. For any `x` up
to 65535, `round(x / 255) = (t + (t >> 8)) >> 8` with `t = x + 128`, exactly --
two shifts and two adds.

A channel's sum never exceeds `255·255 + 128`, which fits in 16 bits. So a pixel
is split into its even and odd bytes, each pair in the two halves of one 32-bit
word, and each pair goes through the formula in one multiply with no carry able
to cross between channels. Whatever depends only on the colour and the opacity
is worked out once per rectangle. That leaves two multiplies a pixel, no divide
and no SIMD, which is what a kernel that does not save vector state can afford.

`./corrode test` checks all 16.7 million combinations of source, destination
and opacity against the formula in floating point.

Known gap: blending is done on gamma-encoded values, as most compositors do by
default. A half fade from black to white is darker than the true midpoint.
Doing it in linear light is two table lookups per channel per pixel.

#### The scene

A `Layer` is a rectangle of colour whose position, size and opacity are each an
`Animation`. A `Scene` is a stack of them, and it has one operation: `frame`
asks every formula where it is now, compares the answers with what it last put
on the glass, and repaints the difference.

That comparison is the scheduling model. The scene does not care how long it
has been since it was last asked, so nothing has to run at a rate. A frame in
which nothing moved submits no commands at all. `animating_until` says when the
last formula goes quiet, so a painter can sleep through a still screen instead
of polling one. And a client that sets a layer moving hands over a description
of the motion, not a stream of positions -- it need not be scheduled again.

A stale rectangle is repainted bottom-up, but bottom is not always the
background. If an opaque layer covers the whole of the stale rectangle, nothing
under it can show, so painting starts there. Under a maximised window the
wallpaper is never drawn again, whatever moves on top.

```
paint      : 720 wakeups, 310 painted, 38530 KiB shown, 71132 KiB drawn (2880000 KiB had each one repainted)
```

The test that matters drives a scene through 1500 random steps -- layers added,
removed, sprung about and faded, frames arriving at irregular intervals -- and
after every one compares the screen with a fresh scene painted from scratch at
that instant. Damage, culling, blending and presenting all have to be right for
those to match, and breaking any one of them fails it.

`Scene::raise` puts a layer back on top, and `Scene::layers_at` says what is
under a pixel, top first -- the two questions a window manager asks of a
click. An id is a slot that never changes; what restacking rearranges is a
separate order, and a raised layer is repainted whole.

The randomised test above had a weakness until restacking was added to it: a
removed layer's slot is never reused, so its twelve-slot scene filled after
twelve additions and the rest of the run was spent on an empty one. It now
has room for every layer it adds, and raises them as it goes.

Known gaps: a layer that grows or moves damages its whole old and new
rectangles, though for a flat colour only the edges changed.

### Windows

A layer can be pixels instead of a colour: a **surface**, which is memory a
client draws into. This is the first thing to cross the ring boundary in bulk,
and it does it without a pointer crossing.

```
window     : the painter's first commit is its whole surface     PASS
window     : the kernel reads the pixels ring 3 wrote            PASS
window     : both are looking at the same memory                 PASS
window     : a later commit names only what was redrawn          PASS
```

#### Shared, not sent

A surface is a run of physical frames mapped twice: read-only in the kernel
half, where the renderer reads them, and in the lower half of whichever task
holds a capability to it. There is no copy from the client to the compositor:
the pixels go from where they were drawn into the back buffer, like anything
else. A window that is opaque and on a screen with the usual layout is copied
a row at a time and never looked at.

Two syscalls, both taking a capability slot and numbers in registers:

- `SYS_MAP` -- put this surface in my address space. The kernel chooses the
  address and *returns* it with the size. The syscall boundary still takes no
  pointers; this is one going the other way. READ gets a mapping, WRITE makes
  it writable, and it is never executable.
- `SYS_COMMIT` -- I have redrawn this rectangle. Needs WRITE: only whoever can
  draw can claim to have.

A commit is advice about when to look, not a statement the kernel relies on.
The rectangle is clipped to the surface before anything uses it, so any four
numbers are safe, and a client that lies gets a window that is out of date.
The compositor reads whatever is in the pixels and trusts none of it: a
client writing while it reads can tear a picture and cannot do anything else,
because the address and size came from the kernel.

#### The first commit is the window appearing

Nothing is on screen for a surface until its client commits. An empty window
is never shown, and no one has to say "map me": the layer is added, fading in
on a curve and rising on a spring, the first time there is something in it.
After that a commit becomes `Scene::damage` on that layer -- the one way the
glass goes stale without a formula having moved, since the scene never reads
pixels and so has to be told.

Commits wake nobody. One sets a rectangle under a lock; the painter takes it
when it next paints. A client that draws a thousand times between frames
costs one repaint of the union.

The division of labour is the point. The client in the boot screen draws a
picture once and then keeps a strip of it moving, a column at a time; where
the window *is* on the screen is not its business, and the compositor moves
it with the client not scheduled at all.

```
paint      : 716 wakeups, 585 painted, 75586 KiB shown, 145060 KiB drawn (2864000 KiB had each one repainted)
```

More frames are painted than before there was a window, because something
now changes every tick, and almost nothing more is drawn: each of those
frames is a column 16 pixels tall.

That client is ring 3 assembly with no clock syscall, so it takes its time
from `rdtsc`: the column it should have reached is a function of the
timestamp, not of how many times it has been round its loop. Scheduled late,
it draws the columns it missed and commits them as one rectangle.

Known gaps: surfaces are made by the kernel at boot and never destroyed --
there is no compositor service to ask for one. The client draws into the
memory the compositor reads, so a repaint can catch a frame half drawn; the
cure is two buffers and a swap on commit. A surface has no transparency of
its own. A commit is found at the next scheduling tick rather than waking the
painter, which is the same gap as pacing by the tick. And the 3D engine in
`gfx/` produces exactly these pixels but nothing connects the two yet.

### The desktop

```
desktop    : start the panel with four capabilities              PASS
panel      : up, 1280 pixels wide
input      : click at (180, 20) on a window
panel      : started a terminal
terminal   : open, 600x340
terminal   : $ help
input      : click at (380, 90) on a title bar
```

`./corrode input-test` does all of that from QEMU's monitor: it clicks the
panel's Terminal button, types `help`, `echo window` and `mem` into the
terminal that opens, and drags it by its title bar. `build/input.png` is the
result.

#### What a program is given

A desktop program starts holding four capabilities, in the slots
`corrode_abi::app` names: a send-only endpoint to the **window server**, a
**pool** of memory, the **log**, and -- for the panel alone -- an endpoint to
the **launcher**. Everything else it has, it made from those.

- **Memory.** A `Pool` is a budget of pages shared by every copy of the
  capability. `SYS_ALLOC` spends some of it on fresh, zeroed memory and puts
  a `Memory` capability to it in a slot the caller names; nothing can add
  pages to a pool. The runtime's `heap::init` buys pages this way and hands
  them to `corrode-heap` -- the allocator the kernel's own heap uses, moved
  into a crate of its own and tested on the build host with twenty thousand
  random allocations checked byte by byte against a model.
- **A window.** One call to the window server; the answer carries a `Window`
  capability. WRITE maps the window's pixels and commits them, as for a
  surface. READ waits on it.
- **Time.** `SYS_CLOCK` reads the monotonic clock and `SYS_SLEEP` sleeps to a
  deadline. Neither takes a capability: ring 3 can read the timestamp counter
  anyway, so a clock hands out nothing a program could not measure. A sleeper
  is woken on the first scheduling tick past its deadline.

#### Waiting on a window

`SYS_WAIT` waits for a window's next event -- a key while it has the
keyboard, a click on it, gaining or losing the keyboard -- *or* for a
deadline, whichever is first. That one call is all the waiting a simple
program needs. The terminal waits for ever. The panel waits for a click or
the next whole second, redraws its clock, and is not scheduled in between.

The painter pushes events and never waits for a program to take them. A
window holds sixty-four; past that they are dropped, so a program that stops
listening costs nobody but itself.

#### The window manager

The painter places a new window -- staggered, rising into place on a spring
as it fades in -- with a title bar the program does not draw. Clicking a
window gives it the keyboard and brings it to the front; its bar turns rust.
Dragging the bar moves it. Clicking anything else takes the keyboard away,
and keys go back to the boot screen's typed line. A docked window -- the
panel -- has no bar, is as wide as the screen, and is kept above every other
window. What is under the pointer is `Scene::layers_at`, and the pointer is
kept on top with `Scene::raise`.

#### Starting programs

The launcher is a kernel task holding an endpoint only the panel was given.
Asked for a terminal, it loads the program and gives it the standard four
capabilities, derived from its own -- so it can hand out only what it holds,
and a program can start nothing it was not given a way to ask for.

Known gaps at this point (windows can now be closed, resized and
minimised, and a program that exits gives its window back: see PROGRESS.md):
windows could not be closed, resized or minimised, and a program
could not exit cleanly and give its window back. Eight surfaces in all, one of
them the boot screen's painter. No window titles: the bar is a handle, not a
label. Keys reach the focused window as key codes and characters, US layout.
The terminal's commands are built in, because there is no filesystem to find
others on. A pool is fixed at start; nothing yet takes memory back.

### Input

The keyboard and mouse are a ring 3 driver like any other, holding five
capabilities: the PS/2 controller's data port, its command port, one
interrupt line, an endpoint to the compositor and one to the log.

```
ps2        : keyboard up, mouse up
input      : the driver found a keyboard                         PASS
input      : line "Hi there"
input      : the pointer moved to (760, 320)
input      : click at (760, 320) on a layer
```

`./corrode input-test` produces those last lines: QEMU's monitor types
`shift-h i spc t h e r e ret`, moves the mouse and clicks, and the serial log
says what reached the scene. It drives QEMU's emulated controller, never the
host's devices.

#### Ports are a capability too

The controller is reached through I/O ports, and ring 3 has none: IOPL is 0
and there is no permission bitmap. An **`IoPorts`** capability names a range,
and `SYS_PORT_IN` and `SYS_PORT_OUT` do the access in the kernel after
checking it falls inside. The driver gets port 0x60 and port 0x64 as two
ranges of one, so the ports between them -- 0x61 gates the speaker and
reports memory parity errors -- are out of its reach. A system call per byte
is slow and does not matter at the rate keys move.

#### Two devices, one line

The keyboard is ISA interrupt 1 and the mouse ISA interrupt 12. Both mean
"read port 0x60", and the status register says which device the byte is
from, so `irq::create_isa` routes both through the I/O APIC to the same
line: one wait covers both, where two lines would mean waiting on one while
the other went unheard. The I/O APIC is now kept after boot for this, behind
a lock, and only edge-triggered lines are accepted -- a level-triggered one
acknowledged before the driver has read the device would fire for ever.

#### Decoding is a crate

`input/` turns bytes into meaning with no machine in sight: scancode set 1
with `0xE0` extended keys, the fake shifts keyboards wrap around some of
them, Pause's six bytes swallowed whole, per-side modifiers, Caps Lock
turning over once per press however long it auto-repeats; and three-byte
mouse packets with nine-bit signed motion and overflow, resynchronised on
the bit that marks a packet's first byte. The tests feed it random bytes and
require it to recover.

#### Into the scene

A kernel task holds the receive half of the driver's endpoint and queues what
arrives; the painter takes the queue when it wakes. Mouse movements with the
same buttons held are added together in the queue, so a fast mouse cannot
crowd out a key press. The scene gets a pointer -- a white arrow over a dark
outline, two mask layers moving together, raised above anything added after
it -- and one line of typed text drawn into the atlas, which grew to 512 rows
to hold them.

Known gaps: keys go to the one typed line, because which window should get
them is a window manager's decision and there is none yet. US layout only.
At this point there was no USB, so on most real laptops and desktops this
would have been the firmware's PS/2 emulation or nothing. (An xHCI driver
for QEMU's emulated USB keyboard and tablet came later: see PROGRESS.md, 72.) The pointer has no acceleration, and the cursor and
line only exist on the boot screen.

### Devices

The road to a GPU driver in userspace starts with the kernel knowing what is
plugged in and being able to hand one device, and nothing else, to one task.

#### The bus is read once

```
pci        : ECAM at 0xb0000000 for buses 0..=255 (ACPI MCFG), 39 pages mapped
pci        : 00:00.0 8086:29c0 host bridge
pci        : 00:01.0 1234:1111 VGA controller, bar0 16384 KiB at 0xfd000000, bar2 4 KiB at 0xfebf0000, rom 64 KiB
pci        : 00:1f.2 8086:2922 SATA controller, bar4 32 ports at 0xc040, bar5 4 KiB at 0xfebf1000, msi
pci        : 5 function(s) on 1 bus(es)
```

Configuration space is reached through ECAM where ACPI's MCFG table says
there is one, and through ports 0xCF8/0xCFC otherwise. A function's 4 KiB is
mapped, uncached, when the scan first reaches it, so the mapping costs what
is plugged in rather than 256 MiB of page tables. The scan starts at bus 0
and follows bridges down, keeping a bit per bus so a bridge that names its
own bus cannot send it round in a circle.

On a machine with both mechanisms each function's identity is read through
both and compared. They share nothing below the decoder -- one is a memory
read, the other two port instructions under a lock -- so agreement means
something, in the way two timers counted against a third do:

```
pci check  : ECAM and the port pair agree on every function      PASS
```

`MACHINE=pc ./corrode boot-test` boots QEMU's older board, which has no
MCFG, and is how the port path gets run on its own.

#### The decoding lives where it can be tested

`pci/` is a crate with no kernel in it. A BAR does not say how big it is:
the size is found by writing all ones and seeing which bits stuck, and a
64-bit BAR is two registers that have to be sized together. Capability lists
are a chain of one-byte pointers inside the device's own registers, exactly
as trustworthy as the device. Those are the parts that are easy to get
subtly wrong, and none of them needs a machine. `./corrode test` runs them
against a device made of an array, which hard-wires the low bits of a BAR to
zero and clears status bits written as one, as the specification says a real
one does.

Accesses carry their width. The status register is write-one-to-clear and
shares a doubleword with the command register, so building a 16-bit write
out of a 32-bit read and write acknowledges every error the device had
latched. The first test this crate failed was its own bounds check, which
added a width to an offset before comparing it: an overflow, on a number
that will arrive from ring 3.

#### A device is a capability, and so is each BAR

Nothing takes a bus address. A task cannot ask for "07:00.0": it holds a
capability to a device or it does not, and a task that holds none cannot
find out what is on the bus at all.

- **`PciDevice`** is one function's configuration space. READ reads its
  registers. WRITE writes the ones that are a driver's to write.
- **`DeviceMemory`** is one BAR. It is a separate object on purpose, so a
  task can be given a device's registers without its configuration space.

Holding a device is not holding the bus. Three kinds of register decide where
a device sits among the others, and the kernel keeps those whatever rights a
capability carries: the BARs and the ROM address, because moving a device's
memory is how it gets put on top of someone else's; the MSI and MSI-X
capabilities, because the message in them names a vector on a CPU, and a
driver that could write one could raise any interrupt in the machine; and
everything in a bridge. A write to one of those is `Invalid`, a new error
that means the capability is good and the request is not -- kept apart from
`InsufficientRights` because no right would have made it legal.

```
pci check  : a read-only device capability cannot write          PASS
pci check  : the command register is the holder's to write       PASS
pci check  : a BAR is not, whatever rights are held              PASS
```

#### Registers in ring 3

`SYS_MAP` on a `DeviceMemory` capability does what it does on a surface: the
kernel picks the address, maps the BAR there, and returns the address and
the length. READ gets a mapping, WRITE makes it writable, and it is uncached
and never executable. The address is a function of which BAR it is, so
asking twice gives the same answer. No task ever names a physical address,
and a task with no `DeviceMemory` capability can reach no device at all --
`in` and `out` still fault, as they always did.

Two more syscalls, `SYS_CONFIG_READ` and `SYS_CONFIG_WRITE`, take a
`PciDevice` slot, an offset, a width and a value in registers. The offset
and width are numbers from ring 3 and are treated as that.

If a device keeps its MSI-X table behind a BAR, the pages holding the table
are left out of the mapping. The driver finds a hole there.

#### An interrupt is a message nobody had to send

A driver in ring 3 cannot take an interrupt. It can wait for one, and what
it waits on is an **`Interrupt`** capability, received on with the same
`SYS_RECV` that receives from an endpoint. The hardware is the sender, so
the message comes from nobody (`rdi` is all ones) and carries one number:
how many times the device has signalled since the holder last asked.

Only message signalled interrupts. An MSI is the device writing a word to
an address the local APIC listens on; the word is the vector and the address
picks the CPU, so there is no shared line, no polarity and nothing to mask
around the handler. The kernel writes that message into the device and a
driver cannot, which is the point of keeping those registers back.

The handler adds one to a counter and makes the waiter runnable. A message
with nobody waiting is not lost -- the next receive returns at once -- and a
thousand of them are one number, so a device that storms cannot spend kernel
memory. The line is aimed at the CPU its task is pinned to, so the handler
runs where the waiter does and switches to it on the way out instead of
leaving it for the next tick.

The proof is QEMU's `edu` device, which every run now has plugged in, and a
driver for it -- since "Programs" below, an ordinary Rust program -- holding
five capabilities: the device, its BAR, its interrupt, an endpoint to report
on and one to log to.

```
device     : ring 3 read 1234:11e8 from its configuration space
device     : ring 3 cannot move its device's BAR                 PASS
device     : ring 3 turned on decoding and bus mastering         PASS
device     : 1024 KiB of registers at 0x10200000000 in ring 3, identifying as 0x010000ed
device     : ring 3 wrote one, and the device answered           PASS
device     : that address is the BAR, by its page tables         PASS
device     : an interrupt arrived in ring 3 as a message         PASS
device     : ring 3 asked for 10!, slept, and was woken with 3628800
device     : the device interrupted when its work was done       PASS
device     : two interrupts were taken, and no more              PASS
```

The second interrupt is the one that matters. The first is raised by a
register write, synchronously. The second arrives when the device has
finished computing, on its own time, with the task blocked in the kernel
and nothing polling.

Known gaps: no legacy INTx, so a device with neither MSI nor MSI-X has no
interrupt here. `edu` has plain MSI; the MSI-X path is run by the virtio GPU
driver below. One line per message and they are never handed back. One waiter
per line, and a task cannot wait for an interrupt *or* a message from a
client in one receive -- that wants a line bound to an endpoint. A waiter
on a different CPU from the one its line is aimed at is found at that
core's next tick. Device memory is mapped uncached; a framebuffer wants
write-combining, which needs the PAT set up.

Known gaps: one segment, and only the buses firmware already numbered -- a
bridge left at bus 0 is recorded and not descended into, and nothing assigns
BARs the firmware did not. I/O-port BARs are listed and are not objects: ring
3 has IOPL 0 and no way to be given a port. The command register is the
driver's, and that includes the bus-master bit: **there is no IOMMU support,
so a driver that can make its device do DMA can reach all of physical
memory.** The capability model bounds what a driver can ask the kernel for;
it does not yet bound what the driver's hardware can do on its behalf. No
hotplug, no AML, no power management.

### Programs

A driver is not part of the kernel, so it should not be built with it. A
**program** is an ELF executable, compiled on its own against a small
runtime, carried on the ISO as a Limine module and so in RAM before the
kernel's first instruction. The kernel reads the file, builds an address
space from it, and starts a task there holding nothing.

```
module     : /boot/programs/edu -- 23 KiB at 0x1fca9000
module     : /boot/programs/fault -- 5 KiB at 0x1fca3000
program    : its pages carry the permissions its file asked for  PASS
program    : no page of it is writable and executable            PASS
program    : it runs from its own frames, not the file's         PASS
...
edu        : 10! is 3628800, says the device (and it is right)
```

#### The loader trusts nothing it reads

The ELF reader is `elf/`, a crate with no kernel in it, because it is a
parser of untrusted input running in ring 0 and every way a file can lie
should be a test on the build host. It accepts one shape: a 64-bit x86-64
executable linked at fixed addresses, with no dynamic section and no
interpreter, whose loadable segments each lie wholly inside the user image
range, share no page with one another, and are never writable and executable
at once. `Elf::parse` checks all of it before anything is described, so the
kernel's loader has exactly one way to fail -- running out of memory -- and
no file can make it map anything anywhere it should not. Offsets and lengths
from the file are checked arithmetic throughout; the tests include a table
offset that wraps, a segment whose end wraps, and every single-byte
corruption of a real header, none of which may panic.

Segments are copied into fresh, zeroed frames rather than mapped from the
module. The file stays as the bootloader left it, and a program writing its
own data writes nobody's file.

#### The runtime

`user/rt` is what a program has instead of a standard library: `_start`,
the system call instruction written once, the calls as functions taking
slots and returning `Result`, `println!`, and a panic handler. Its device
module wraps the three capabilities a driver holds -- configuration space
(implementing the same `ConfigSpace` trait the kernel scans with, so the
`pci` crate's decoding runs unchanged in ring 3), registers with every access
bounds-checked against the length the kernel reported, and an interrupt to
wait on. There is no allocator.

Every function takes a slot number, because there is nothing else to name
things by. A program handed nothing can call all of it and every call fails
the same way.

The numbers both sides must agree on -- system calls, error codes, object
kinds, rights bits, the slots and labels of the protocols spoken at boot --
moved to `abi/`, which the kernel and the runtime both build against. Two
copies of a syscall number is a bug no compiler finds.

Programs are built with their own flags and their own linker script, and
cargo applies a target's flags to every crate built for it, so the Makefile
builds them with `RUSTFLAGS` set -- which replaces `.cargo/config.toml`'s
outright -- into a separate target directory. The ISO's `limine.conf` is
`boot/limine.conf` plus a `module_path` line for each program built.

#### Printing is a capability, still

There is no console in ring 3. A program given a send-only endpoint to the
**log** -- a kernel task holding the receive half and a console capability
-- can send it text, thirty-two bytes a message, and the log prints each
line under the name of the task that sent it. The kernel knows who sent a
message, so a program cannot print as someone else. A program not given the
endpoint has `println!` and it does nothing.

#### A fault stops the task, not the machine

An exception taken in ring 3 is now that task's problem: it is reported and
the task is finished, and the machine carries on. The test is a program
that reads a kernel address and was given no capabilities at all:

```
*** TASK FAULT ***
vector     : 14 (page fault)
error code : 0x5
rip        : 0x000000000040000a  cs : 0x23
cr2        : 0xffffffff80000000
cause      : protection violation on read in user mode
stopped    : task 12 (fault); everything else carries on
program    : a program that faults is stopped                    PASS
program    : and the machine is not                              PASS
```

A fault in ring 0 still halts every CPU, as it should. A program can also
end itself with `SYS_EXIT`; the runtime calls it when `main` returns.

Two additions to the system call ABI came with this, both ones it had
already pointed to: a reply can carry a capability, by `r12` and `r13` as a
send does, and a call names in `r14` where a capability in its answer should
land.

Known gaps: nothing a finished task held is reclaimed -- frames, stack,
capabilities -- and a task blocked on one waits for good. The older ring 3
checks are still naked assembly in the kernel image, because they predate
the loader and prove things about the boundary that do not need a program.
Programs are started by boot code that knows each one's slots; there is no
general way yet for one program to start another.

### A display driver in ring 3

`Renderer` was shaped from the start so that a GPU driver could sit behind
it in another process: commands are plain data, own no device state, and
can be memcpy'd. This is that, for the one GPU that can be driven entirely
inside an emulator. `GPU=virtio ./corrode boot-test` gives QEMU a virtio GPU,
and the boot scene -- unchanged, not told -- is drawn by a ring 3 program and
scanned out by the device:

```
gpu        : virtio GPU at 00:01.0, starting its driver in ring 3
gpu        : memory gives up physical addresses only with WRITE  PASS
gpu        : the driver holds its device, its memory, and nothing else PASS
virtio-gpu : 1280x800 on 1 display(s), woken by the device's interrupt
gpu        : the driver set the device up and reported a mode    PASS
gpu        : ring 3 drew the first frame into the device's memory PASS
gpu        : and the device interrupted when it had copied it    PASS
```

`GPU=virtio ./corrode screenshot` is the rest of the proof: the kernel never
touches the firmware's framebuffer in this mode, so a picture on the screen
can only have come through the driver and the device.

Without a virtio GPU -- on any machine that is not an emulator, today --
nothing changes: the compositor draws on the firmware's framebuffer as it
always has. The GPU is not required, and the code that draws does not know
which it has.

#### Memory a device can reach

Everything a GPU driver needs from the system, a virtio GPU needs too:
configuration space, registers, an interrupt -- MSI-X this time -- and
memory the device reads and writes by DMA, along with the physical
addresses of that memory, which nothing else in the system is ever told.

That last is a new object. A **`Memory`** capability names a run of frames:
READ maps them, WRITE makes the mapping writable and lets the holder ask,
with `SYS_PHYSICAL`, where one of its pages physically is. The asymmetry is
deliberate. A physical address is good for one thing, having a device write
there, so asking needs the right to write. And it is only ever the address
of a page the capability already covers: "where is page N of what I hold",
never "what is at address X".

The frames are not contiguous and need not be. Every structure the driver
gives the device fits in a page or is described page by page -- the screen's
backing goes to the device as a list of runs, adjacent pages merged.

#### The frame path

The kernel's side is `RemoteRenderer`, a `Renderer` whose every method is an
IPC call to the driver, with the bulk in memory the two share: command
records in the format of `render::wire` (a Rust enum's layout is not a
format two separately built programs can agree on, so the format is written
out and tested), coverage for the mask atlas, rectangles to present. The
driver decodes the records and draws them with the same `SoftwareRenderer`
the kernel would have used, straight into the device's backing memory --
the host sees nothing until a transfer, so that memory already is a back
buffer. Presenting is a batch: one `TRANSFER_TO_HOST_2D` per damaged
rectangle and one `RESOURCE_FLUSH` over their union, a single doorbell, and
the driver asleep on its interrupt until the device has done all of it.

A window's pixels reach the driver the way they reached the kernel's
renderer, except as a capability: the compositor hands the driver a
read-only copy of the surface capability in the call, and the driver maps
it.

The virtio parts -- the split virtqueue, the PCI capability walk, every GPU
command's layout -- are `virtio/`, tested on the build host against a device
played by the test. The queue's tests run seventy thousand requests through
a four-entry ring so every index wraps, and feed it a device that names
descriptors it was never given.

#### Calls switch straight to the callee

A call from the compositor to the driver made the driver runnable and then
waited for the scheduler's rotation to reach it. On one CPU with a task that
never yields, that is a whole tick each way, twice a frame. Now IPC hands
the CPU over: a call marks the server to run next on that core, a reply
marks the client, and the rotation resumes after. The driver is started on
the compositor's CPU so that this applies.

```
GPU=virtio CPUS=1, before:  paint : 59 wakeups, 59 painted ...
GPU=virtio CPUS=1, after:   paint : 152 wakeups, 152 painted ...
```

#### A deadlock that was always there

Two boots in twelve stopped dead while making the driver's memory. The
scheduler asked for the kernel's page table root on every switch to a
kernel task -- from the timer interrupt -- and that root lived behind the
kernel mapper's lock, which boot code held with interrupts on. Mapping 8 MiB
of screen a page at a time made the window wide enough for a tick to land in
it, and the CPU spun on a lock it held itself. The root is now a lock-free
atomic, and the mapper's lock, like every other lock a system call or an
interrupt can reach, is only held with interrupts off. Twelve in twelve
since.

Known gaps: the compositor calls the driver synchronously, so a driver that
hangs or faults freezes the screen -- the machine carries on, and nothing
yet notices and falls back to the firmware's framebuffer. Frames are still
paced by the tick, not by the display. The driver takes the first display
it is told about, at the size it is told, once; a resize or hotplug is not
listened for. Its memory is made by the kernel at boot and sized for at most
1920 by 1080. The handoff only works within a CPU: making another core
reschedule needs an IPI the kernel does not send yet. And the driver, like
every driver here, can program its device to DMA anywhere: there is no
IOMMU support.

### Firmware

A GPU of the generation this project is for will not run without tens of
megabytes of signed NVIDIA firmware, which its driver does not interpret,
only loads. The design rules say where that comes from: the boot medium,
read by the bootloader before the kernel runs, because nothing on the path
from input to pixels may wait on a disk. A Limine module is exactly that.

What the kernel adds is who may see it. A **`Blob`** capability names one
module. READ maps it into the holder read-only and never executable,
whatever rights the capability carries -- it is the bootloader's one copy,
shared, and nobody gets to change it under anybody else. The frames mapped
are the module's own; tens of megabytes are not copied to be looked at.

A blob gives up no physical address. A driver whose device must read
firmware by DMA copies it into `Memory` it holds with WRITE and tells the
device about that, so a device can never be pointed at the shared copy.

The boot check carries a stand-in, because QEMU needs no NVIDIA firmware:
32 MiB of numbered sixteen-byte records, made by the build, every page
different from every other so a page out of place changes the hash. The
kernel hashes it through the direct map; a ring 3 program holding nothing
but the blob and two endpoints hashes it through its own mapping. The two
share no code.

```
blob       : 32 MiB in RAM before the kernel started, at 0x1dc27000
blob       : hand one task READ, though WRITE was asked for       PASS
blob       : ring 3 read 32 MiB and hashed it to 0xd315e038c0d473a5
blob       : and read what the bootloader loaded                 PASS
blob       : the pages are the module's own, not a copy          PASS
blob       : and no page of it is writable                       PASS
blob       : a blob gives up no physical address                 PASS
```

#### The real thing

`scripts/fetch-firmware.sh` puts the GSP firmware for the RTX 3060 Ti
(GA104, release 570.144) in `firmware/`: copied from `/lib/firmware` by
default, decompressing `.xz` or `.zst` as distributions ship it, from any
linux-firmware tree given as an argument, or downloaded from kernel.org
with `--download`. It only reads files and writes into this directory.
`firmware/` is in `.gitignore`: the files are NVIDIA's, redistributed in
linux-firmware under NVIDIA's licence, and are never committed here. Every
`.bin` found under it becomes a module on the next ISO:

```
module     : /boot/firmware/nvidia/ga104/gsp/booter_load-570.144.bin -- 60 KiB at 0x1dc13000
module     : /boot/firmware/nvidia/ga104/gsp/gsp-570.144.bin -- 62082 KiB at 0x19f52000
```

Known gaps: a blob is never given back, so its frames stay out of the
allocator for good even after the one task that needed it has copied what
it needed. 1 GiB is the most one can be. Nothing checks a firmware file's
signature or version before a driver gets it -- that is the driver's job,
and the GPU's, which checks the signature itself.

### NVIDIA

The target is an RTX 3060 Ti: GA104, Ampere, GSP firmware era. The road is
the one Nova and nouveau take on that generation -- identify the chip, read
the VBIOS for FWSEC, run FWSEC to carve out WPR2, run Booter on SEC2 to put
GSP-RM in place, start GSP, and talk to the resource manager inside it over
shared-memory queues -- and every step of it is somewhere a mistake is
silent until a card hangs.

So the work is split by what can be checked where.

#### What the build host checks

`nv/` is a crate with no kernel and no card in it: register decoding, the
VBIOS walk, the firmware file formats, and the FWSEC patch. Its tests run
against a hand-built VBIOS laid out the way the references describe one --
a PCI-AT image with a BIT table, an EFI image to be skipped, a FWSEC image
with a PMU lookup table, a version 3 descriptor, two signatures and a DMEM
mapper -- and against **the real firmware files** when
`scripts/fetch-firmware.sh` has put them in `firmware/`:

```
booter_load: 60416 byte payload, 2 signature(s) of Some(384) bytes, fuse 1, engines 0x1, ucode 3, 1 app(s), patch at 0x8a10
bootloader: 24576 byte payload, code at 0x1800+0x2900, data at 0x800+0x1000, manifest at 0x0, app version 0x0
gsp: image 62052 KiB, ga10x signatures 4096 bytes
```

Every parser takes the whole input as bytes and checks every offset in it;
the tests corrupt headers a byte at a time and cut files short, and nothing
may panic.

#### Stage one: look, change nothing

`user/nvidia` is the driver's first stage. **Written, never run on the
card.** With a card it reads the configuration header and stops if memory
decoding is off (turning it on would be a change), maps BAR0, reads
`NV_PMC_BOOT_0` and `NV_PMC_BOOT_42` and names the chip -- GA104 is
architecture 0x17, implementation 4 -- stopping at all ones, which is a card
not answering. It reads how far the card's own boot firmware got and how much
video memory it found, copies the VBIOS out through the PROM window at BAR0 +
0x300000, image by image, and walks it as far as the FWSEC descriptor.

Read-only is not a promise the program makes; it is what it was given. Its
device and BAR0 capabilities carry READ alone, so configuration space cannot
be written and BAR0 is mapped read-only. A write would fault and stop it.
Reads of BAR0 are what Nova does at probe and are believed harmless, but a
read of a device register is not guaranteed to have no effect, and that is
the one thing this stage cannot rule out by construction.

What QEMU does run is the program's other half. It is handed the firmware
files as blobs when the boot medium carries them, and parses them in ring 3
with the same crate the host tests check:

```
nvidia     : no card; starting the driver for its 4 firmware file(s) alone
nvidia     : booter_load: 59 KiB for SEC2 (engines 0x1, ucode 3), 2 signature(s), fuse version 1
nvidia     : bootloader: RISC-V, 10 KiB code, 4 KiB data
nvidia     : gsp: GSP-RM image 60 MiB, 4096 bytes of Ampere signatures
nvidia     : ring 3 parsed every firmware file it was handed     PASS
```

#### Stage two: the GSP boot, run only against a simulated card

**Written, never run on the card.** `nv` now holds the rest of the road as
code: the framebuffer layout (`fb`), `GspFwWprMeta` (`wpr`), the radix3
tables over the GSP-RM image (`radix3`), falcon reset, DMA load, boot ROM
parameters and boot (`falcon`), Booter signed for the chip's fuses
(`booter`), the whole boot from FWSEC-FRTS to the GSP's RISC-V core coming
up (`boot`), the command and message queues (`msgq`), and the first two
RPCs, `GSP_SET_SYSTEM_INFO` and `SET_REGISTRY`, as bytes (`rpc`).

It cannot be pointed at a card by mistake, and that is a matter of types.
Register access is two traits: `BarRead`, and `BarWrite` on top of it.
Every sequence that changes a register takes a `BarWrite`; the real BAR0
mapping in `user/nvidia` implements `BarRead` alone, so handing it to one
is a compile error (a `compile_fail` doctest shows it). The only `BarWrite`
in the tree is the simulator's (`nv::sim`), and a host test reads every
Rust file in the workspace to keep it so. The driver's capabilities are
still READ alone.

The simulator is a register file with a GA104's identity, falcons modelled
just far enough to be driven, and a clock for deadlines. The card's side of
the boot -- WPR2 appearing after FWSEC, the RISC-V core coming up after
Booter -- is scripted, not emulated. So a pass shows the steps happen in
the order and with the values our reading of Nova and OpenRM gives, and
nothing about what a card does with them. Layouts are checked against
OpenRM's headers themselves: a test-only reader lays out the C structs from
`ref-ogkm/` when it is checked out (ignored, like `firmware/`).

On the build host, with the real `570.144` files, the boot reaches its last
step in 3877 register accesses -- 3115 reads, 762 writes, every write in the
GSP's or SEC2's falcon registers -- and writes the transcript to
`build/nvidia-dry-run.log`. In QEMU there is no card, so the driver runs the
same boot in ring 3 against the simulator (`./corrode nvidia-test`):

```
nvidia     : dry run: 3115 reads, 762 writes (0 outside the falcons), last step done
nvidia     : ring 3 booted a simulated GA104, end to end         PASS
```

Where Nova and OpenRM disagree it is written down where it matters; the
two that would bite: Nova v6.19 wraps its command-queue write pointer with a
mask (0x3f) where OpenRM wraps modulo 63 pages -- this follows OpenRM -- and
the two fill the registry table's `size` and a DWORD entry's `length`
differently -- this follows OpenRM, and no card has said which it minds.
What arming a write stage would take, and what could go wrong (DMA with no
IOMMU first), is a design note in PROGRESS.md, with no code behind it.

#### Where the protocol came from

No code is copied. Layouts were read from Nova (`drivers/gpu/nova-core`,
GPL-2.0) as of Linux v6.18 -- the last version that reads the `570.144`
`.bin` files linux-firmware ships; later Nova moved to a TLV packaging --
and from NVIDIA's open-gpu-kernel-modules (MIT/GPL-2.0), whose structure
names Nova and this crate both keep so the next reader can find them there.
Specifically: `NV_PMC_BOOT_0/42` fields and chipset numbers, the IFR header,
image, PCIR, NPDE, BIT and PMU-lookup layouts, the FWSEC V3 descriptor and
DMEM-mapper FRTS command, the fuse-to-signature rules, `nvfw_bin_hdr`, the
HS v2 header family, `RM_RISCV_UCODE_DESC`, and the GSP ELF section names,
from Nova; one oddity -- VBIOS pointers that skip the EFI image -- kept
exactly as Nova has it, because getting it "right" would be guessing.

Known gaps: everything that touches a card is untested, which is most of
what matters. The VBIOS is read only through the PROM window; the fallbacks
other drivers have (PRAMIN, ACPI, the ROM BAR) are not written. FWSEC
version 2 descriptors (Turing) are not handled. Beyond reading, the boot is
written (stage two, above) but has run only against the simulator: no
register of a card has ever been written.

### Text

There are two engines and they do not know about each other. The **text
engine** (`text/`) turns a string into *coverage*: one byte per pixel saying how
much of it the letters cover. The **renderer** takes coverage and puts a colour
through it. What passes between them is a block of bytes, which is what a glyph
atlas is on a GPU and what would cross an IPC boundary between a client and a
compositor.

#### Letters are distances

A glyph is not an outline to fill. It is the path a pen takes, and a pixel is
inked by how far its centre is from that path:

```
coverage = clamp(r + 1/2 - d, 0, 1)
```

`d` is the distance to the nearest stroke and `r` is half the stroke's
thickness. Inside the stroke that is 1, outside it is 0, and over the one pixel
at the edge it ramps -- which is the anti-aliasing, with no supersampling. Ends
and joins are round because "within `r` of the path" is round there.

Size and weight are just numbers in that formula. There are no bitmaps to scale
and no hinting tables: 11 pixels and 300 pixels are the same path against a
different `r`, and bold is a bigger `r`. Alongside a segment `ab` the distance
from `p` is `|ap x ab| / |ab|` with `|ab|` found once per segment, so most
pixels cost a multiply and a divide; only the round ends need a square root.

Curves are quarter turns: the rational quadratic with weight `sqrt(1/2)` on the
corner, which is exactly a quarter ellipse, so four make a true circle. They
are drawn as short segments whose count grows with the square root of the size,
which is what keeps the flats under a hundredth of a pixel.

All of it is integer arithmetic in 1/64 pixel, into memory the caller supplies.

#### The typeface

`text/src/font.rs` is printable ASCII as text you can read:

```
g(10, "M0,17 L0,0 M0,7 A0,12 5,12 A10,12 10,7 L10,0"),     // h
```

Move, line, and arc-around-a-corner on a grid with the baseline at 0, x-height
12 and capitals at 16. `./corrode specimen` draws the whole set to
`build/specimen.png`, which is how a change to a letter gets judged.

`./corrode test` draws strings and compares every pixel against the same
formula in floating point, with arcs as true conics. They agree to 4% of a
pixel's coverage, which is a sixty-fourth of a pixel in position.

#### Drawing it

The renderer keeps a **mask atlas**: bytes of coverage it owns. `upload_mask`
copies a block in and `Command::Mask` draws a block in a colour at an opacity.
The command names the block by position, so it is still plain data. A scene
layer can be a mask instead of a solid rectangle, and then everything that
applies to a layer applies to text -- the boot screen's name fades in and rises
on a spring using the same formulas that move the block.

```
text check : letters are inked only inside what was measured    PASS
text check : a stem is as thick as its weight says, to 1/10 px   PASS
mask atlas : 1024x256, 256 KiB
```

Known gaps: printable ASCII, one line, no kerning, one typeface. A string is
drawn whole and uploaded as one block; a desktop wants each glyph drawn once
and cached in the atlas. Changing size means drawing again, so text cannot yet
be zoomed smoothly as a layer. And real font files -- TrueType outlines, which
compatibility will need -- are a second rasteriser feeding the same coverage,
not a replacement for this one.

### W^X

The kernel image is mapped a page at a time with one permission set per
section: `.text` is read+execute, `.rodata` is read-only+NX, `.data`/`.bss` are
read+write+NX. Nothing is ever both writable and executable.

This only works because three things line up, and all three are easy to get
silently wrong:

- the linker script pads each section to a 4 KiB boundary, so permissions have
  somewhere to change;
- `EFER.NXE` is on, or bit 63 of a page table entry is reserved rather than
  meaningful;
- `CR0.WP` is on, or ring 0 ignores read-only pages entirely and the whole
  thing is decorative.

`./corrode wx-test` writes to `.text` and asserts it traps.

### The heap

A first-fit free list, sorted by address and **coalesced on free**. The sorting
is what makes coalescing possible — adjacent blocks can only be recognised as
adjacent if they are neighbours in the list too.

The usual toy version skips coalescing. That works in a demo and then fragments
without bound in anything long-running: free a thousand 16-byte blocks and you
can no longer satisfy a 32-byte request despite having the space. Merging on
insert costs one comparison and removes the failure mode entirely.

Allocated blocks carry no header — `dealloc` gets the `Layout` back, so the size
is recomputed rather than stored, and per-allocation overhead is zero bytes.

### Orphan sections

`kernel/linker.ld` names `.got`, `.got.plt` and `.data.rel.ro` explicitly. A
section the script does not mention becomes an *orphan*: lld places it after
everything, past `__kernel_end`, outside the range `init_paging()` maps. It
links fine and then page-faults at runtime nowhere near the cause.

`scripts/check-image.sh` runs on every build and fails if any allocatable
section lands outside `[__kernel_start, __kernel_end)`.

Relatedly, `kernel/build.rs` exists solely to tell cargo that `linker.ld` is an
input. Without it, editing the linker script does not trigger a relink and you
debug a stale binary.

### Interrupt controllers

The local APIC timer is the scheduling tick. It has no fixed frequency — it
counts at the bus clock over a programmable divisor — so it is calibrated at
boot against PIT channel 2, which is polled and needs no interrupts of its own.
On QEMU that measures ~62.5 MHz, i.e. 1 GHz / 16, which is a useful sanity check
on the calibration.

The PIT is *also* kept running and routed through the I/O APIC. That is
deliberate redundancy for testing: two counters fed by two different delivery
paths, so `timer check` can show that the local APIC and the I/O APIC are each
working. A single timer could not distinguish "delivery works" from "this one
timer works".

Routing honours the MADT's interrupt source overrides. QEMU remaps ISA IRQ0 onto
GSI 2, and ignoring that is the classic reason a correctly programmed timer
never fires.

The 8259s are masked once the APIC is up, but they are still *remapped* first: a
masked PIC can emit a spurious IRQ7, and on its power-on vector that arrives
looking like a double fault.

### Capabilities

A task can act on an object only if it holds a capability for it. No root, no
uid, no "is this the kernel asking". Every operation answers *what does the
caller hold*, never *who is the caller*.

A capability is an unforgeable reference plus a rights set. Tasks never see the
reference — they name capabilities by slot index into their own capability
space, so a task cannot even describe an object it was not given. A newly
spawned task's cspace is empty: whatever it can do, its parent handed over
explicitly.

**Rights only ever narrow.** `Rights` has no `union`, `insert`, or `with`
operation. There is no code path anywhere that adds a right to a capability, so
amplification is not prevented by a check that someone could forget to write —
it is unrepresentable. Derivation takes a mask and intersects it; asking for
more than you hold gets you less, and you are told what you actually received.

`GRANT` is the right that governs handing a capability to *another* task. A task
can hold `rw-` and use it freely while being structurally unable to spread it.

Printing is the deliberate example. In most kernels console output is ambient
authority — any code can print. Here a task needs a Console capability with
WRITE, and a task with an empty cspace has no way to produce output at all. The
kernel's own boot log still writes straight to the serial port, because the
kernel is not a protection domain; tasks are.

`cap::mint` creates authority over an object from nothing and is the one place
that can. It should have no callers outside boot-time seeding. Every capability
over an object descends from those mints by copying and narrowing.

`cap::reply_capability` is the only other constructor, and it is deliberately
not a second `mint`: it confers no authority over any object, only the right to
unblock one specific caller once. See the IPC section below.

Known gap: dropping the last capability to a `Frame` does not return it to the
allocator. Reclaiming safely means knowing nothing still maps it, which needs
mapping metadata this kernel does not keep — recorded rather than papered over
with a `Drop` that would be wrong in general.

### IPC

A send and a receive meet at an endpoint. Whichever arrives first blocks until
the other shows up, and the message is copied straight between the two tasks'
control blocks. The kernel never buffers a message and never allocates one, so
there is no queue to size, no queue to exhaust, and no way for one task to spend
another's kernel memory by sending to a peer that is not listening.

Endpoints are objects, so the two directions are separate rights: `WRITE` means
*may send*, `READ` means *may receive*. Handing a client a send-only capability
and the server a receive-only one on the same endpoint is what stops a client
impersonating the server by listening on its own endpoint. Sending a capability
inside a message requires `GRANT` on the capability being sent — the same rule
as handing one over directly, because that is exactly what it is.

#### Reply capabilities

A one-way send tells the sender its message was taken and nothing more. A
service has to answer, and how it answers is the whole security question: the
server must be able to reply to *the client that asked*, without being handed a
general capability to talk to that client whenever it likes.

`call` sends and then blocks. The kernel hands the receiver a **reply
capability** naming that one parked caller, and `reply` spends it. It is
one-shot twice over, by two independent mechanisms:

- it is deleted from the server's capability space on a successful reply;
- it carries the call's sequence number, so a copy kept behind goes stale the
  moment the caller is released, and the same task's *next* call gets a
  different number.

The second is what matters. Consuming the slot alone would be defeated by
`cap::copy`, which needs no `GRANT` because copying within your own space
normally grants nothing new. Here it would — the right to interrupt a client
long after the exchange it was trusted with — so the token, not the slot, is
what carries the expiry. A boot check copies a reply capability, spends the
original, and confirms the copy is dead.

Reply capabilities are issued with `WRITE` and no `GRANT`: the right to answer
your client is not yours to pass to someone else.

Being answered needs no authority a client did not already have, so `call`
requires exactly what `send` does. A client is already blocked; the reply is the
other half of a send it was entitled to make.

#### Refusing a call

A receiver names the slot its reply capability should land in. Passing none
declares a server that does one-way work only, and a call that reaches it is
*refused*: the caller gets `CapError::Refused` rather than parking forever, and
the sends queued behind it are still served. The same refusal happens if the
nominated slot is full — the delivery is declined whole rather than half-made,
so a caller is never blocked on an answer that structurally cannot come.

Only the caller is told. A server is never woken by a request it has already
declared it does not handle.

The caller distinguishes "answered" from "refused" with no extra state:
`reply` clears the caller's `awaiting_reply` and installs the message in one
uninterruptible step, so finding that flag cleared with nothing delivered can
only mean the other outcome.

Known gap: a caller blocked in `call` waits forever if the server simply never
replies. The honest fixes are a timeout or a fault-handler capability and
neither exists yet. Note what it is not — the caller picked that server by
holding a capability to its endpoint, so it is a service you trusted failing
you, not something any task can do to any other.

### Userspace

A ring 3 task is not a different kind of object. It is a task whose initial
trap frame names user selectors: `iretq` into a CS with RPL 3 is the privilege
drop, and there is no other mechanism involved. It starts with an **empty
capability space**, like every other task, which for a user task is the whole
point — it cannot print, cannot send, and cannot name a single object until its
parent hands something over.

Three things have to line up, and each is easy to get quietly wrong:

- every user page carries the USER bit, and the CPU ANDs that bit down the
  entire walk — so `descend` propagates it to interior entries. Widening an
  interior entry is safe in the other direction: a kernel leaf underneath still
  has to carry USER itself, and does not;
- the TSS `rsp0` is updated on **every context switch**, not once at spawn.
  There is one TSS and one pointer in it, and it has to name whichever task is
  about to run, or a trap from ring 3 lands on somebody else's stack;
- IOPL stays 0 in the initial rflags, so a user task executing `in` or `out`
  takes a #GP rather than talking to a device directly.

The one IDT gate ring 3 may enter is the syscall vector, which is the only
entry with DPL 3. A user task executing `int` on anything else takes a #GP
instead of reaching a handler never meant for it. Hardware-delivered interrupts
ignore DPL, so keeping every other gate at DPL 0 costs nothing.

`./corrode user-test` puts a ring 3 task in front of a kernel address and
requires the read to fault. It reports error code 0x5 — protection violation,
user mode — with `cs 0x23`, `ss 0x1b` and CR2 holding the kernel address it
reached for, and the task is stopped while the machine carries on. Without that test the ring boundary is a claim about descriptor
bits rather than an observed property.

#### The syscall boundary takes no pointers

(One has since crossed it, outward: `SYS_MAP` returns the address the kernel
chose for a surface, or for a device's registers. See "Windows" and
"Devices". Nothing a caller says is dereferenced.)

A syscall that takes a user pointer must validate it: in range, mapped,
user-accessible, and still all three when the kernel dereferences it. That
check is a classic place to get owned, and nothing here needs it. An IPC message
is a label and four words, so it crosses the boundary **by value, in registers**.
The kernel never follows a pointer the caller supplied, because the caller
cannot supply one.

That is a forcing function rather than a permanent restriction. Bulk transfer,
when it is needed, should be a shared Frame the receiver already holds a
capability for — authority it was granted, not an address it asserted.

The fourth argument goes in `r10` rather than `rcx`. Nothing requires that
today, since entry is through an `int` gate that preserves rcx, but `syscall`
clobbers rcx with the return address; using r10 now means fast syscalls later
will not change the ABI under existing user code.

Syscalls arrive through the ordinary trap path rather than `syscall`/`sysret`.
The stubs already normalise every entry into one `TrapFrame`, which is also what
a context switch saves and restores — so a syscall that blocks in IPC is just a
frame handed to somebody else, with no second entry path to keep in sync. Fast
syscalls are an optimisation to make against a mechanism that already works.

#### Where user code comes from

(Since "Programs" above, mostly from ELF files. What follows is how the
first ring 3 checks still work.)

Before there was a loader, a user program was a function in the
kernel image whose frames are mapped a second time at a user address, read and
execute, never writable. It follows that such a function must be entirely
self-contained: a call to another kernel function, or a `&str` in `.rodata`,
would be a reference to an address ring 3 cannot reach. The compiler has no way
to be told that, which is why user programs here are naked assembly — not for
speed, but because it is the only way to be certain the code touches nothing
but its own page and its own stack.

The demo task holds exactly one capability, a send-only endpoint. It is denied
when it calls through an empty slot, and the only way it can report that denial
is to say so through the capability it does hold. It then makes a real call and
gets an answer back. The check that it was genuinely in ring 3 reads the CS the
**CPU** wrote into the trap frame, which is the one claim the measured code
could not have faked.

#### Capabilities are usable from ring 3, not just holdable

Ring 3 gets `SYS_COPY` and `SYS_DELETE`, and a send or a call can carry a
capability, named by two more registers — `r12` for the slot, `r13` for the mask
to narrow it by. Without those a user task could use what it was handed and
nothing else: it could not narrow a capability before passing it on, which is
the operation the entire model is built around. A userspace driver has to be
able to give a client authority over one thing without giving away its own.

Every rule holds unchanged on this side of the boundary, because it is the same
code enforcing it. The demo task asks to copy its own endpoint capability with
*every* right requested, holds `-w-`, and gets `-w-` back. It then tries to pass
that copy on, has no `GRANT`, and is refused — and since a failed send transmits
nothing, it has to report that refusal in a second message that carries no
capability at all. Finally it hands over a `Frame` it *was* given with `GRANT`,
narrowed on the way out to read-only, and the kernel confirms what arrived.

A mask crossing the boundary is raw bits, which is worth being precise about. It
is not a rights set a task holds; it is an argument to a narrowing operation
that intersects. A caller setting every bit still receives exactly what it
already had, and there is deliberately no inverse — no way to turn bits into the
rights *on* a capability — so the only thing a fabricated mask can do is ask for
too much and be given less. Unknown bits are dropped rather than rejected, so
bits that gain meaning later cannot be requested by a program compiled before
they existed.

#### Servers in ring 3

A client is the easy half. The architecture only pays off when the *services*
are unprivileged too — a driver is a task that receives requests, acts, and
answers — so ring 3 gets `SYS_RECV` and `SYS_REPLY` as well.

A receiver nominates two more slots than a client: one for a capability
transferred with a message, one for the capability that answers a call. What a
receive deliberately does not report is whether a reply capability arrived. The
receiver named the slot, so it can ask what is in it with `SYS_IDENTIFY` —
which is the capability-shaped question anyway, and costs no register in an ABI
whose only spare ones, `rcx` and `r11`, are exactly the two fast syscalls
clobber.

The demo inverts the usual direction: the **kernel** is the client and a ring 3
task is the server. That is the microkernel argument at its sharpest — the
privileged side asking an unprivileged task to do work, with no way to do it
except by holding a capability to that task's endpoint.

The service holds its endpoint **receive-only**, and proves it: before
answering, it tries to send on the endpoint it serves, and reports the refusal
in the reply it sends back, since a task with no console has no other way to
report on itself. A server that could send on its own endpoint could answer its
clients by impersonating one of them. It still replies, because a reply
capability is separate authority the kernel issues per call — exactly the
separation reply capabilities exist to provide, now demonstrated across the ring
boundary rather than only within the kernel.

#### One address space each

Every user task gets its own PML4, forked from the kernel's so that the upper
256 entries — and only those — are copied. Both spaces then point at the *same*
lower-level kernel tables, which is what lets a trap taken in ring 3 land on a
mapped kernel stack whichever space was installed, and means a kernel mapping
added later appears in every space at once because the table it is written into
is shared.

The exception is a kernel mapping that needs a *new* PML4 entry: that writes
into one top-level table only, and spaces forked earlier will not see it.
Nothing does that today — the direct map, heap, stack area and kernel image each
occupy one slot, all established at boot before any user space exists — but it
would stop being true if the stack area ever outgrew its 512 GiB slot.

Because the lower half starts empty, user addresses are **fixed rather than
handed out from a cursor**. Every user task has its code at 0x400000 and its
stack at the same place, backed by different memory. One task cannot name
another's stack, because in its own address space that address means its own.

CR3 is written only when the incoming task's space differs from the installed
one. Writing it flushes every non-global TLB entry, so doing it on a switch that
changes nothing would throw the kernel's translations away a few hundred times a
second for nothing.

The check for this walks the page tables rather than observing behaviour. Two
tasks that happen not to collide prove nothing, and arranging a collision to
watch it fail means racing them; reading the tables answers the actual question,
which is whether one address means different memory over there:

```
address    : user 0x10004000 -> 0x1fbe6000 in one space, 0x1fbd9000 in the other
```

A kernel address is checked the other way, and must resolve identically in both.

#### Frames handed to ring 3 are wiped

A frame just off the free list holds whatever its last owner left there —
including the allocator's own list pointers, since the free list is threaded
through the free frames themselves. Mapping one into ring 3 without clearing it
is a kernel memory disclosure through a mapping we created on purpose, so every
user stack frame is zeroed through the HHDM before it is mapped. It also means
the null return address at the top of a fresh user stack is already there.

### SMP

Limine has already taken every application processor through reset, real mode
and into 64-bit long mode, and parked each one spinning on a `goto_address`
field. Writing a function pointer there starts it. That is worth not
reimplementing: the alternative is INIT-SIPI-SIPI and a hand-written real-mode
trampoline copied below 1 MiB, which is a lot of fragile code to own for no gain
over what the bootloader already did.

An AP arrives on the *bootloader's* page tables and stack. Several things that
look global turn out to be per-CPU registers that have to be set again on every
core, and missing one fails in a way that looks like anything but the cause:

- `EFER.NXE`. Miss it and bit 63 of a page table entry goes back to being
  reserved, so every NX page faults **on that core and nowhere else**.
- `CR0.WP`. Miss it and W^X is decorative on that core alone.
- `GDTR`, `IDTR`, `TR`, and the local APIC's enable bit, task priority and
  spurious vector.

Entry is a naked function because of an ordering constraint: the kernel stack we
allocated for an AP lives in the kernel half of *our* address space, which the
bootloader's tables do not have. CR3 has to be loaded before the stack can be
switched, and between those two instructions there is no usable stack, so
nothing may be pushed, called or spilled.

Each CPU gets its own TSS — `rsp0` names the kernel stack for whatever is
running *on that CPU* — and its own double-fault stack, because two cores can
double-fault at once and sharing one IST stack turns two diagnosable faults into
one unreadable mess. Every descriptor is built on the bootstrap processor before
any AP starts, so no CPU is ever editing a GDT another is using.

#### Tasks are pinned, and that is the whole safety argument

The scheduler is per-CPU: each core has its own `current`, its own idle task,
and picks only from tasks assigned to it. Tasks are assigned round-robin at
spawn and never move.

Pinning is not a simplification to be undone later for performance; it is what
makes this safe. Between storing a task's `saved_rsp` and actually leaving its
stack, a CPU is *still executing on that stack* — the call frame for the
dispatch routine is sitting below the saved frame. A second CPU that picked the
task up in that window would resume it onto a stack the first core is still
using, and the two would write over each other. The window is small and the
corruption is silent, which is the worst combination.

Migration therefore needs a handshake for exactly that window: a per-task flag
saying "a CPU is still on this stack", which any core wanting the task spins on
before touching it. Pinning removes the window instead — one task, one CPU, so
no two cores are ever near the same stack. The cost is no load balancing, and
that is the honest trade recorded here rather than a gap nobody noticed.

The same reasoning is why a task now starts in a `New` state and needs an
explicit `start`. On one CPU it was enough to spawn a task with interrupts
disabled and grant it capabilities before re-enabling them. With more than one
CPU that guarantees nothing, because masking interrupts binds only the core
doing it, and another core can pick the task up meanwhile. Making "may run" an
explicit step is the only version that actually holds.

#### Measuring it

A total tick count cannot tell four cores ticking correctly from one core
ticking four times as fast, so ticks are counted per CPU and checked against
PIT channel 2, polled — the same independent reference `timer_check` uses, for
the same reason. A core that reports itself online and then goes quiet looks
perfectly healthy from the bootstrap processor, right up until a task pinned to
it never runs again:

```
smp check  : 200000us wall -> cpu0=20 cpu1=20 cpu2=20 cpu3=20 (expect ~20 each)
```

For the same reason the wall clock is one core's tick count rather than the sum.
Every CPU ticks at `TICK_HZ`, so a total advances N times too fast — a
throughput measure wearing a clock's clothes.

#### Two bugs SMP exposed

Both were correct on one CPU and wrong the moment there were two, and neither
would have been found by reasoning about the new code alone.

**Breaking the console lock.** The trap and panic paths steal the console lock,
because the faulting CPU may be the one holding it and waiting for itself is a
silent hang exactly when a message matters most. That argument is *explicitly*
uniprocessor — "we never return, so the interrupted print is never resumed" —
and on more than one core it rips the lock out from under a core that is still
writing. The result is two writers on one UART:

```
c*h*e*c kU N H:A NcDlLieEDnt T sReAnPd  r*e*n*d
```

The lock now records which CPU holds it, and is only broken by its owner; one
held elsewhere is waited for instead.

**A fatal trap stopped one core, not the machine.** `halt_forever` halts the CPU
that calls it, so the others carried on running tasks and printing over the
report. An unhandled trap and a panic now broadcast a halt IPI first, using the
"all excluding self" destination shorthand so there is no CPU list to get wrong.
The honest limit: a fixed IPI is not taken by a core that has interrupts
disabled, so this stops cores running normally, not one wedged inside a critical
section. Stopping those needs an NMI, which brings its own re-entrancy problems.

### The scheduler

Preemptive round-robin over kernel threads. No userspace yet, so every task runs
in ring 0 and shares the address space; what differs is a stack and a saved
register set.

The context switch is one idea: **the interrupt frame is the saved context**.
`common_stub` already pushes every register on entry and pops them on exit, and
`iretq` reloads RSP as well as RIP. So a switch is just `trap_dispatch`
returning a pointer to a *different* frame — the epilogue that was going to
restore the interrupted task restores the next one instead. There is no separate
switch routine and no second copy of the register-save code to drift out of sync
with the first.

`yield_now()` raises a software interrupt rather than calling the scheduler
directly, so voluntary and involuntary switches go through exactly one path.

Locks shared with interrupt handlers are taken inside
`arch::x86_64::without_interrupts`. Taking one with interrupts enabled invites a
handler to fire mid-critical-section and spin forever on a lock its own
interruptee holds.

That includes the console. It is easy to read the serial lock as a formality —
one CPU, and a print is short — and it is the one that actually bites. A task
preempted mid-`println!` keeps the lock while it is descheduled; the next
context to want it with interrupts disabled then spins on a holder the
scheduler cannot resume, and the machine stops dead mid-line, nowhere near the
cause. `serial::_print` therefore runs entirely inside `without_interrupts`, so
nothing is ever descheduled owning the console. For the same reason `spawn`
logs the stack it just mapped *after* dropping the scheduler lock, rather than
being the one place in the kernel that takes the console lock underneath it.

### Stack guard pages

Every task stack is a mapped range with an **unmapped page directly below it**.
That is why stacks are not heap allocations: an overrun hits the guard and
faults at the instruction responsible, instead of quietly corrupting whatever
the allocator put underneath.

An overflow surfaces as a **double fault**, not a page fault — the stack is
already unusable, so the CPU cannot push the page-fault frame and the fault
faults. That report only exists because the #DF gate uses IST1 and gets a
known-good stack; without it this is a triple fault and an instant reset with
nothing printed. CR2 still holds the address of the original fault, so the
handler prints it.

Stacks are never reclaimed. Ranges are handed out by bumping a cursor, so a
system that spawned and exited many tasks would eventually exhaust the region.
Fixing it needs a free list plus a way to know no CPU is still running on the
stack; neither matters while tasks are created once at boot.

### Self-checks

These run on every boot, so a regression shows up immediately rather than three
subsystems later: an `int3` that must trap *and resume*, a frame alloc/free
round-trip that must balance, a heap exercise that must both balance its bytes
and collapse back to a single free block, a timer check that counts both tick
sources against one second of polled wall time, and sixty-nine capability, IPC,
ring 3 and SMP checks covering narrowing, denial, type confusion, the GRANT rule,
the rendezvous in both orderings, capability transfer, reply-capability expiry,
call refusal, a user task being denied, answered and confirmed to have been in
ring 3, a ring 3 task narrowing and handing over a capability under the same
rules the kernel follows, a ring 3 server answering a call from the kernel while
unable to send on the endpoint it serves, and two user tasks proving by
page-table walk that one address means different memory in each of them, and
every online CPU taking its own timer ticks. The monotonic clock is checked
against the PIT, and six animation checks confirm on the target itself what the
host tests establish against a reference: a spring starts and ends where it
should, overshoots only when underdamped, keeps position and velocity through a
retarget, and gives the same answer whatever order it is sampled in. Fourteen PCI checks cover the
scan agreeing with itself through two mechanisms, and a device and a BAR as
capabilities: what reads, what writes, what is refused and why. Seventeen
device checks hand QEMU's test device to a ring 3 task and confirm it read its
identity, was refused its BAR, mapped its registers where the kernel chose,
and was woken twice by interrupts and no more. Eight program checks load real
ELF files from modules, compare every page's permissions with what the file
asked for, and stop a program that faults without stopping the machine. With
a virtio GPU, eight more start its driver in ring 3 and confirm the first
frame reached the device's memory and the device interrupted when it had
copied it. Eight blob checks hand 32 MiB from the boot medium to one ring 3
task read-only and confirm it read what the bootloader loaded, from the
module's own frames. With firmware on the boot medium, two NVIDIA checks hand
the driver's first stage what it may look at, read-only, and confirm it parsed
every firmware file in ring 3. Three
blend checks confirm a fade is exact at both ends and seamless over its own
colour, two text checks that letters stay inside the block measured for them
and a stroke is the thickness its weight says, and two scene checks that the
first frame paints everything and a second look at the same instant paints
nothing.

That last one earns its place. Deriving "elapsed seconds" from a tick counter
and then using it to judge that same counter is circular, and hides exactly the
case where a timer runs at the wrong rate — which is how a broken calibration
went unnoticed until it was measured against something independent.

Four more are opt-in: `./corrode fault-test` takes a
deliberate page fault in the kernel to exercise trap reporting, `./corrode
wx-test` is described above, `./corrode stack-test` overflows a task stack to
prove the guard pages work -- those three end the boot -- and `./corrode
user-test` has a ring 3 task read a kernel address to prove it cannot.
