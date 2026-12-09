# Prompt: a faster development loop

Paste everything below the line into Claude Code, in a checkout of CorrodeOS.

---

You are working on CorrodeOS (Rust, x86_64, QEMU only; the repo is your working
directory). Never run Corrode on the host; builds and tests go through
`./corrode` (a thin `podman run … make`). This task is about tooling: the
`Makefile`, `./corrode`, `scripts/`, `.gitignore` and `scripts/corrode-mcp.py`.
Do not change kernel behaviour.

## 1. Run fewer tests, quickly

There are about 26 boot tests, and a boot test takes minutes. Add:

- `./corrode test-quick`: map changed paths to the few tests that exercise them
  (kernel/src/switcher.rs → switcher-test, user/terminal → terminal-test, and so
  on), from a small table in the Makefile or a script. Anything unmapped, or a
  change under `abi/`, `kernel/src/ipc*` or `Cargo.toml`, falls back to the full
  list and says so. Print which tests it chose and why.
- `./corrode test-all -j N`: run independent boot tests in parallel. Each needs
  its own build output files and QMP/VNC ports, so check what each test writes
  under `build/` and make it per-test before running two at once. CPUS and
  memory per guest must stay as the README says. Report a PASS/FAIL line per
  test and the total, and exit non-zero on any failure.

Prove it: run the full suite serially and in parallel, and show that the
results agree and the parallel run is faster.

## 2. Housekeeping

- `scripts/__pycache__/` and `.delta/worktrees/` show up as untracked or are
  being grepped through. Add them to `.gitignore`; confirm nothing tracked is
  affected (`git ls-files` first).
- `scripts/corrode-mcp.py`: add a `quick` target to `targets`, and make sure
  `run` caching treats `test-quick` as keyed on the files it chose.
- `docs/prompts/`: leave the existing prompts alone.

## 3. Failures that point at the cause

When a boot test fails, today you read `build/serial.log`. Make the test runner
print the last 30 lines of serial output and the path of the screenshot (if the
test makes one) on failure, and nothing on success. Keep the existing log files
unchanged.

## Rules

- No new dependencies; the build has no crates.io access by design.
- Change nothing under `kernel/`, `user/` or `abi/`.
- Update the README's build-and-run list for each new target, and add a short
  PROGRESS.md section.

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

**Your files:** `Makefile`, `./corrode`, `scripts/` and `.gitignore`. Everyone
else adds test targets, so keep your changes to a table the others can append to
one line at a time, and do not reorder or rename existing targets: other agents
are running them by name right now. Do not change what any existing target
does, only add. Because you make parallel runs possible, test your parallel
mode only inside your own worktree, where it cannot disturb other agents' runs.
