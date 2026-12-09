# Prompt: Verdigris (Windows programs) that fail usefully

Paste everything below the line into Claude Code, in a checkout of CorrodeOS.

---

You are working on CorrodeOS (Rust, x86_64, QEMU only; the repo is your working
directory). Build and test only through `./corrode` or the `corrode` MCP tools.
Read `verdigris/README.md` and `verdigris/DESIGN.md` first. Its rule is: a call
that is not implemented refuses the program at load, by name, and no stub
pretends. Keep it. Everything here is about making the refusals easier to
understand and port against, not about faking more of Windows.

## 1. Say why a program was refused

When `win PATH` (PROGRESS section 85) refuses a program, the reason lands in the
kernel log. Show it where the person is looking: the terminal. List every missing
import as `dll!name`, grouped by DLL, sorted, with a count, and say which are
the only ones blocking (all of them, since there are no stubs). Add `win --why
PATH` that does the same without running anything, and `win --list` that lists
the exports Verdigris does have, by DLL, so someone porting a program can check
before building. Generate the list from the export tables in
`verdigris/linux/src/exports.rs` and kernel32, not a second hand-written list
that can drift. Unit-test the formatting on the host.

## 2. Faults that can be explained

A Windows program that faults cannot be unwound: `.pdata` is ignored. Do not
implement SEH. Do report better: on a fault, print the faulting address as
module + offset (or "outside any module"), the exception kind, and the program's
last imported function it called if the loader can know it. The task is still
stopped, and nothing else stops, as today. Test with a program that
dereferences null, and one that executes an illegal instruction, built from
`verdigris/c/`.

## 3. Where a person's allowlists are kept

DESIGN.md and section 97 list "where a person's allowlists are kept" as open.
Do not decide it alone: write a one-page proposal in `verdigris/DESIGN.md`
with two or three options (a file in the vault, a `desktop.conf` section, a
kernel-held list set from Settings), what each needs from persistence, and what
each costs. Recommend one. Do not implement it, and stop for a decision.

## Rules

- No new function is added to kernel32 just to make a program load; the
  refusal list is the product.
- Integer-only kernel path; capabilities only.
- Tests that can fail; the full boot suite on both GPUs before the last commit.
- PROGRESS.md: a section per item; update `verdigris/README.md` for `win`'s new
  flags.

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

**Your files:** `verdigris/` and the `win` command's code in the shell and
terminal. **Not yours:** the other shell commands (prompt 1), kernel memory and
IPC (prompt 3), and anything in the Makefile except a new test target you add on
its own line. Prompt 3 may change task teardown: if your fault report needs
that code, read it, do not edit it, and say what you needed.
