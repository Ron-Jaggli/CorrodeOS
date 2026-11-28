# v0.1: release notes (draft, not published)

**QEMU only. Not for real hardware.** CorrodeOS has only ever booted in QEMU
and has no storage drivers.

First tagged release of CorrodeOS, a capability-based microkernel for x86_64
written in Rust, with the Verdigris loader for Windows console programs.

## What works

Each item names the target that checks it. Run `./corrode <target>` after
building the image (see the README's Quick start). The results below are from a
run on the `publicity` branch on 2026-11-28 with KVM, at commit `d82a51c`
plus the working-tree Makefile change noted in the report.

- **The desktop and terminal boot and take real keys and mouse.**
  `terminal-test` opens the terminal from the dock, edits and recalls lines,
  and reads a file (`echo`, `uname`, `history`, `free`, `cat | wc`). It prints
  what the terminal said and writes `build/terminal.png`; it does not
  assert pass or fail, so read the output.
- **Windows console programs run (Verdigris).** `win-test`: 20 checks PASS, 0
  FAIL. They cover programs run to their end, a never-ending program being
  stopped, each program seeing only its own folder, command lines quoted as
  typed, a compiled `dir.exe`, a fault told as Windows tells it, C programs
  built by mingw-w64 gcc (`args`, `printf`, `heap`, `files`, `strings`,
  `stdout`, `bigstack`) passing their own checks, a program moved from where
  its linker put it, a non-program refused, and no tasks or memory left behind
  between runs.
- **A prompt no program can answer.** `prompt-test`: 14 checks PASS, 0 FAIL.
  Deny, no answer, keys and Escape all hand over nothing; a click on Allow
  grants `ps` and `dmesg`; `revoke` takes it back; `kill 0` is refused without a
  prompt; a `kill` of the terminal's own task is allowed and carried out.

## Not done

- Never run on real hardware. No storage drivers (the only disk is QEMU's
  virtio disk).
- Verdigris: no threads, no exceptions, no other DLLs or `LoadLibrary`, no
  writing files, no `stdin`.
- Files in the vault are read-only while running.
- `./corrode clippy` fails on `render/src/software.rs` (known).

See [PROGRESS.md](../../PROGRESS.md) for what each part was checked by and
what is still open.
