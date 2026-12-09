# Prompt: desktop small fixes (window list, Alt+, without a dock, titles, clock)

Paste everything below the line into Claude Code, in a checkout of CorrodeOS.

---

You are working on CorrodeOS (Rust, x86_64, QEMU only; the repo is your working
directory). Build and test only through `./corrode` or the `corrode` MCP tools.
Read the README's "Design rules" and "Customizing the desktop" first. Motion is a
formula sampled by whoever paints (`render/src/anim.rs`): any new movement uses
`Animation` and `retarget`, never a per-frame step.

Four small fixes, one commit each. Each starts from a "Known gap" already
written in PROGRESS.md; find it with `progress(query=...)` and strike or update
that line when you close it.

## 1. A window list in the menu

The menu has no "Show All Windows" or list of open windows (search `Show All
Windows`). Add one: each open window as a row with its icon and title, the
focused one marked, minimized ones dimmed; Return or a click raises and
restores it. It must reuse the switcher's data, not a second list that can
disagree. Keyboard reachable.

## 2. Alt+, with the dock off

With `dock = off`, Alt+, can only focus a Settings window that is already open.
Make it start Settings itself. Find how the dock launches a program and reuse
that path without needing the dock to exist. Test with `dock = off` in
`desktop.conf`.

## 3. Windows that say which one they are

A window's title is whatever its program says, so two terminals look alike in
the switcher and the new list. Number duplicates ("Terminal", "Terminal 2")
at display time in the kernel, without changing what the program sent. When one
closes, titles do not renumber under the user mid-session.

## 4. Clock from the RTC

There is no NTP, so the clock starts from a guess and drifts. Read the CMOS
RTC once at boot to seed wall-clock time; keep the monotonic TSC clock as the
only thing motion uses. Handle BCD versus binary and 12 versus 24 hour from the
status register. Test with QEMU's `-rtc base=` set to a fixed date and check
the panel clock.

## Rules

- Integer-only kernel path; no floats.
- Every change keeps a still screen still (nothing paints when nothing moves).
- A boot test for each, and run the existing full suite on both GPUs before the
  last commit; report PASS/FAIL counts honestly.
- A PROGRESS.md section per fix; update the README if a shortcut or a
  `desktop.conf` key changes.

## Working alongside four other agents

Four other agents are working on this repository at the same time, each on a
different one of the five QOL prompts in this directory. Assume anything you did
not write may be someone else's in-progress work.

- **Work in your own git worktree and branch**, cut from the current branch tip,
  not in the shared checkout. Do not switch branches, reset, stash, rebase or
  clean in the shared checkout, and never touch files outside your worktree.
- **Stage by explicit path** (`git add path ...`), never `git add -A` or `-a`.
  Commit only your own files. Never push, and never merge another agent's branch.
- **PROGRESS.md and README.md are shared and append-only.** Do not renumber or
  reformat existing sections. Write your section last, once, and expect to
  resolve a conflict there by keeping both sides. If the next section number is
  taken, use the next free one.
- **Numbers that must be unique** (syscall numbers, window-server call numbers
  such as `window::HISTORY`, capability or endpoint ids in `abi/src/lib.rs`):
  before using one, grep the other worktrees (`git worktree list`) and the
  shared checkout for it, and pick one clear of all of them. Say which you took
  in your commit message.
- **Build output and ports are per worktree.** Check that `build/`, the QMP and
  serial sockets and the VNC port do not collide with a run in another
  worktree; if a test uses a fixed port, pick a free one by environment
  variable rather than editing the shared default. Do not delete another
  worktree's `build/`, and do not stop QEMU processes you did not start.
- **Cargo.lock, Cargo.toml and the Makefile** are touched by everyone: change
  them only if your task needs it, keep the diff to the lines you need, and do
  not run `cargo update`.
- If you find a bug outside your files, write it down in your final report
  instead of fixing it.

**Your files:** the menu, dock, switcher, panel clock and `kernel/src/input.rs`
shortcut handling. **Not yours:** the clipboard shortcuts Alt+C and Alt+V
(prompt 1 owns them; do not bind them), the terminal and Settings programs
(prompt 1), and memory, IPC and the boot self-checks (prompt 3). The RTC read
goes in its own small module so it does not collide with the self-check edit in
prompt 3.
