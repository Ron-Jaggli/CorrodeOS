# Prompt: the daily annoyances (saved settings, writable scratch, clipboard, terminal)

Paste everything below the line into Claude Code, in a checkout of CorrodeOS.

---

You are working on CorrodeOS (Rust, x86_64, QEMU only; the repo is your working
directory). Never run Corrode on the host: build and test through `./corrode`
(or the `corrode` MCP tools: `overview` first, `run`, `log`, `shot`, `progress`,
`outline`). Read the README's "Corrode never runs on the host" and "Design
rules" before changing anything.

Goal: fix the four things a person hits every session. Do them in this order,
one commit each, and stop after each to run the relevant boot tests.

## 1. Settings that survive a reboot

PROGRESS.md records "no persistence of settings across boots" (section 33-ish;
search `persist`) and the root filesystem as read-only. Find where Settings
keeps theme, dock and motion choices, and where the vault (see README, "Your
files, encrypted") writes to disk. Save the settings through the vault's
existing sealed write path, not a new disk driver. If there is no vault, say so
in the log and keep today's behaviour. The passcode-change flow (section 80)
writes the new copy before the header: copy that order, so a failure partway
leaves the old settings intact. Add a boot test that changes a setting, reboots
the same disk, and checks it came back.

## 2. A writable scratch directory

The shell has no `mkdir`, `rm`, `cp`, `mv` or `touch` because the root is
read-only. Add a RAM-backed `/tmp` that terminal and Files can both see, gone at
reboot, and say that in `help`. Then add those five commands in
`shell/src/commands.rs`, working only under `/tmp` and refusing elsewhere with
the same read-only message the shell uses today. Host unit tests in `shell/`
(`./corrode test`) for every command, including a refusal.

## 3. Clipboard

There is none. Add one window-server call (follow how `window::HISTORY` was
added) that holds one text item in the kernel, capped at a small size. Alt+C and
Alt+V stand in for Cmd, as the other shortcuts do; document them next to Alt+Q
and Alt+Tab in the README's customizing section. Wire it into the terminal's
input line and the Settings passcode fields. Passcode fields must NOT copy out:
a paste into them is allowed, a copy from them is refused. Boot test: type in
the terminal, copy, paste, check the line.

## 4. Terminal polish

Add tab completion for command names and paths, a `history` builtin and `clear`.
`&` is refused on purpose today; leave that alone. Completion must not read a
file the shell could not `cat`.

## Rules

- Capabilities only: no new syscall that takes a pointer.
- Integer arithmetic on the kernel's path; no floats.
- Nothing ticks on the frame path; a screen where nothing moves wakes nobody.
- Every feature gets a boot or unit test that can fail, run on both GPUs where
  it paints (`GPU=virtio`).
- Add a PROGRESS.md section per item, with a "Known gap" list that is honest,
  and update the README's build-and-run list for any new `./corrode` target.
- Stop and ask if an item needs a design decision PROGRESS.md has not made.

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

**Your files:** `shell/`, `user/terminal`, `user/settings`, the vault code, and
the window-server clipboard call. **Not yours:** `kernel/src/input.rs` and the
menu and dock (prompt 2), memory and IPC code (prompt 3), `verdigris/` and the
`win` command (prompt 4; if you add a command to `shell/src/commands.rs`, do not
touch the `win` entry), and the Makefile test targets (prompt 5).
