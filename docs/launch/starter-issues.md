# Starter issues

Three issues to open on GitHub once the repository is public. Each is an open
item the project already records. Nothing here has been filed. Suggested label
for all: `good first issue` for the first, `help wanted` for the other two.

---

## 1. Make `./corrode clippy` pass

**Where:** `render/src/software.rs`, `fn image` (around line 456).

`./corrode clippy` runs `cargo clippy -- -D warnings` and fails on this
function: it takes eight arguments, one more than clippy's
`too_many_arguments` limit. PROGRESS.md, section 101, records it as failing on
HEAD before any recent change.

**Done when**
- `./corrode clippy` passes.
- `./corrode test` still passes; the render crate's host tests cover drawing
  images, including the translucent and rounded cases.
- No behaviour change: `./corrode screenshot` and `./corrode perf-test` give
  the same picture and similar frame times.

**Hint:** group the arguments that travel together (destination, source and
scissor are rectangles; `alpha`, `translucent` and `radius` describe how to
blend) into a small struct, or whatever fits how `Command::Image` already
carries them.

---

## 2. Exceptions in Verdigris

**Where:** `verdigris/pe`, `verdigris/kernel32`, `verdigris/DESIGN.md`.

A Windows program that faults is stopped; there is no way for it to catch the
fault. The loader ignores the `.pdata` section, so a fault in a compiled
program cannot be unwound (PROGRESS.md, section 91, "Open"), and
`verdigris/README.md` lists exceptions under "Not yet". Programs built with
`panic=abort` and no SEH do not need it. C++ programs with `try`/`catch`, and
anything using structured exception handling, do.

**Done when**
- The loader reads `.pdata` (the unwind tables) and rejects a malformed one
  like every other table it reads; add host tests in `verdigris/pe` against
  malformed and fuzzed files, as the existing ones do.
- A fault in a test program is delivered to a handler the program installed,
  and an unhandled one still ends the program as it does today.
- A new test program under `verdigris/c` or `verdigris/scripts` exercises it,
  and `./corrode win-test` checks it.
- `verdigris/README.md` and `DESIGN.md` say what is and is not supported.

This is the largest of the three. Open the issue as a design discussion first;
`verdigris/DESIGN.md` lists the decisions that are still open.

---

## 3. Write files from the terminal

**Where:** `user/terminal`, `shell/`, `user/virtio-blk`, `vault/`, the kernel's
file service.

The files the terminal and Files see are read-only. With the vault they live
encrypted on the disk, sealed whole by `vault-disk`; changes made while running
are not written back (README, "Your files, encrypted: the vault", "Not covered
yet"). `./corrode` has no `>` redirection to a file, and Verdigris programs
cannot write files either.

**Done when** (a first step is enough)
- A short design in the issue: which capability lets a task write, to which
  files, and how a write reaches the disk without leaving the vault's
  guarantees (a changed byte opens nothing; the header naming the current copy
  is written last).
- A host-tested piece first: the shell's redirection parsing in `shell/`, or
  the vault's write path in `vault/`.
- `./corrode vault-test` and `./corrode rekey-test` still pass.

**Not in scope:** real storage drivers. The only disk is QEMU's virtio disk.
