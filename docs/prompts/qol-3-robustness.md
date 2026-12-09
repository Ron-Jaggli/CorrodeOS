# Prompt: robustness (resource leaks, hung servers, a flaky self-check)

Paste everything below the line into Claude Code, in a checkout of CorrodeOS.

---

You are working on CorrodeOS (Rust, x86_64, QEMU only; the repo is your working
directory). Build and test only through `./corrode` or the `corrode` MCP tools.
This is kernel work: read the README's capability and IPC sections and the
PROGRESS.md sections named below before editing. Prefer a failing test first.

## 1. Windows run out after about 14 (PROGRESS section 10)

Closed windows give their surface back, but two gaps stay open:

- under `GPU=virtio` the ring-3 driver keeps every surface it was shown mapped,
  so surfaces are not retired and windows run out after about 14;
- each program start still uses frames for its address space that are not
  reclaimed (README: "Not yet: reclaiming frames and stacks").

Start by reproducing: `./corrode churn-test` with `GPU=virtio` and a larger
count. Add a driver call that releases a surface, and make the kernel call it
when a window closes. Then reclaim a stopped task's page tables, frames and
stack, with the guard page too. Prove it by watching the free-frame count before
and after N open/close cycles: it must return to within a small constant, and
the test must fail if it does not. Be careful with anything another CPU or
another task's mapping can still reach; say in PROGRESS.md what you checked.

## 2. A caller waits forever on a server that never answers (section 90)

Section 90 closed the case where a server has ended. A live server that never
answers still keeps its caller waiting; Files waits up to 10 s only because it
has its own limit. Add a call-with-timeout to IPC (a deadline from the monotonic
clock; the call returns a distinct error, and a late reply is dropped safely
without confusing the next call). Use it where a hung driver would freeze the
desktop first (compositor to display driver, Files to the programs it runs).
Test with a server that sleeps forever.

## 3. The clock-against-PIT self-check flips under load (sections 92, 96)

The boot self-check compares the TSC clock to the PIT and can fail on a loaded
host. Do not just widen the number. Work out what it should measure under
virtualisation: take the median of several short samples, or compare over a
window long enough that scheduling noise is a small fraction. Keep it able to
fail on a genuinely wrong TSC frequency. Run the check 20 times under host load
(`stress` in the build container, if present) and report how many pass.

## Rules

- Capabilities and integers only; the syscall gate takes slots, not pointers.
- Each fix gets a test that fails without it. Run the full boot suite on both
  GPUs before the last commit and report counts honestly.
- PROGRESS.md: a section per fix and an honest "Known gap" list; update the
  README's "Not yet" line when a gap closes.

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

**Your files:** kernel memory and task teardown, IPC, the virtio-gpu driver's
surface handling, and the clock self-check. **Not yours:** the menu, dock and
shortcuts (prompt 2), the shell, terminal and vault (prompt 1), `verdigris/`
(prompt 4), and the test runner (prompt 5). Your tests will be slow and heavy:
run one at a time, and do not leave QEMU running.
