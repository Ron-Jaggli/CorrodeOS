# Verdigris

Windows x86-64 programs on CorrodeOS. Not Wine and not Proton: a
compatibility layer written for this kernel, on its capabilities and IPC.
It has no Linux system calls, no POSIX layer and no prefix. A Windows program
is one CorrodeOS task. It holds only what a native program in its place would
hold, and it sees the real files through a pruned view: its own folder, plus
whatever it was allowed. Everything else is absent, not denied.

[DESIGN.md](DESIGN.md) is the design, with the decisions taken and the ones
still open. CorrodeOS's PROGRESS.md (sections 73 to 100) is the log of
how it was built.

## What runs today

Console programs, including C programs compiled the ordinary way by
mingw-w64's gcc: `verdigris/c` holds six, test programs only, and five of
them check themselves (arguments and exit codes, printf, the heap under
load, reading files, string.h and stdlib.h), 145 checks that all pass. A program
loads, is moved if it was linked elsewhere, has its imports bound by the
kernel, and starts in kernel32 as on Windows: its TLS callbacks run, then
its entry, and what that returns is its exit code. It runs in ring 3 seeing
its own folder as `C:\`, reads its TEB and PEB through `gs` as Windows code
does, is stopped if it runs past 10 s, and is told how it ended.

- **kernel32**: start-up, files through the view (`CreateFileW`,
  `ReadFile`, `FindFirstFileW` and the rest), standard output, the command
  line, the process heap, thread-local slots, critical sections and
  semaphores (for one thread), UTF-8 code-page conversion, `Sleep`, the
  performance counter and the wall clock, the program's own module and
  name. 48 functions.
- **msvcrt**, in Rust: what a mingw-built program's start-up and a console
  program use: `__getmainargs` (Microsoft's argument rules), `_initterm`,
  `atexit`/`exit`, the standard streams, reading files (`fopen`, `fgets`,
  `fread`, ...), the `printf` family (its own formatter), `malloc`/`free`,
  string.h, `strtol`, `qsort`, `rand`, ctype, `time`, the C locale. 83
  functions and 4 variables.
- **user32 and gdi32**, in Rust, in the same image: a program built for the
  GUI subsystem gets a window on the desktop. Windows and messages (the
  class, `CreateWindowEx`, `GetMessage`/`PeekMessage`, `WM_PAINT`, `WM_TIMER`,
  keys, mouse, wheel, resize, close), device contexts on the window's pixels
  or on bitmaps, brushes, pens, fonts (Corrode's one face), text, lines,
  rectangles, ellipses, polygons, `BitBlt`, `StretchDIBits`. About 150
  functions. See `verdigris/c/window.c`.
- **Not yet**: threads (designed in [THREADS.md](THREADS.md), not built),
  exceptions (a fault ends the program), other DLLs and `LoadLibrary`,
  writing files, `stdin`, an environment, wildcard arguments; child windows
  and the built-in controls (`BUTTON`, `EDIT`), menus, dialogs, a real
  `MessageBox` (it is logged), the clipboard, `WM_MOUSELEAVE`, Direct3D.

From the CorrodeOS terminal: `win /programs/c/hello.exe one "two three"`,
or `win /programs/dir/dir.exe`. In Files, select a `.exe` and press
Return. A program with windows (`win /programs/c/window.exe`) opens them on
the desktop, and the terminal goes on.

## On Linux

The same layer also runs on Linux, as a program of its own: `verdigris/linux`,
with an installer. It loads Windows console programs into its own process and
backs kernel32 and msvcrt with Linux's files, terminal and clocks. It is not
a sandbox there (the program is native code), only a faithful port of the
file view's rules and of the calls. See [linux/README.md](linux/README.md).

When it will not run, `win` says why. A program that imports a function
Verdigris does not have is refused at load, by name, and every such
import is listed, as `dll!name`, by DLL with a count: Verdigris has no
stubs, so each one alone refuses it.

- `win --why PATH`: the same list, without running anything.
- `win --list`: every function Verdigris has, by DLL, read from the export
  table the loader binds imports from, so it cannot disagree with it.
  Check a program's imports against it before building it.

A program that faults is stopped, as before, and the terminal (or Files)
shows where: `fault at null.exe+0x2788, writing 0x0` -- the program and the
offset, or a function of kernel32's, or "outside any module" -- and the
last import it called when that can be known (when it faulted inside
kernel32). `/programs/c/threads.exe` (refused: no threads yet),
`null.exe` and `illegal.exe` are there to try.

## Layout

```
verdigris/
  DESIGN.md        the design
  pe/              corrode-pe: reads a PE file, checks it whole, gives its
                   segments, fixups (relocations, bound imports) and entry;
                   host-tested against malformed and fuzzed files
  view/            corrode-view: the pruned view, Windows paths, searches;
                   host-tested
  fileview/        the ring 3 service holding one program's view
  kernel32/        Verdigris's kernel32, in Rust (a CorrodeOS image at a
                   fixed address carrying an export table, not a PE DLL yet)
  dir/             dir.exe, a test program built by rustc and rust-lld
  c/               C test programs built by mingw-w64's gcc: hello.c and
                   the self-checking corpus (check.h, lines.txt)
  crt-tests/       host tests for kernel32's formatter and argument split
  scripts/         the other test programs: hello.exe and console.exe written
                   byte by byte, reader/spin/fault.exe assembled by GNU as,
                   and dir-exe.sh
```

Outside this folder, in CorrodeOS, and staying there:

- `kernel/src/verdigris.rs`: the boot checks for phases 1 to 3, starting a
  program with its view (`start_windows`), `window::RUN` (`run_windows`),
  and the watcher that reports how a program ended.
- `kernel/src/task/user.rs`: loading a PE (`load_pe`, `load_windows`: the
  TEB, PEB and TLS block too). It shares its image building with the ELF
  loader, so it lives beside it. A task's GS base is kept per task in
  `kernel/src/task/mod.rs`.
- `abi/src/lib.rs`: `verdigris` (slots and addresses) and `view` (the
  view's calls).
- `user/rt/src/win.rs`: the run protocol the terminal and Files use.

## Can it be a project of its own?

As a folder of its own, yes. As a project independent of CorrodeOS, no.
Every part below the cut speaks CorrodeOS's IPC and holds its capabilities,
and the loader runs in its kernel. What it needs from CorrodeOS is small and
named above: `abi`, `user/rt`, `elf` (for `pe`), `shell` (for `view`'s
pattern matching) and the kernel's half.

## Building and testing

Everything goes through CorrodeOS's `./corrode`:

```sh
./corrode test       # host tests, corrode-pe and corrode-view among them
./corrode pe-test    # boot: phases 1-3, the kernel's checks and reader.exe
./corrode win-test   # boot: `win` in the terminal, every test program
./corrode files-run-test
```

Add `GPU=virtio` for the other GPU. Both must pass on both.

## Licence

MPL-2.0, as CorrodeOS. No Wine code is in any file here. DESIGN.md
section 5 says how Wine's PE DLLs may be used later, as separate LGPL files.
