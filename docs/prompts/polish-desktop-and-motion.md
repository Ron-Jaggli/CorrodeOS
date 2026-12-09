# Prompt: polish the desktop and give it better motion, as formulas

Paste everything below the line into Claude Code, in a checkout of CorrodeOS.
It is written to run unattended for **5 hours**: it keeps its own clock, works
through a checklist one pass at a time, and stops itself. A boot test takes
minutes, so expect on the order of ten to twenty passes. Keep the machine awake
and the disk free (the build and demo captures need a few GB).

---

You are working on CorrodeOS (Rust, x86_64, QEMU only; the repo is your working
directory). Make the desktop look better and move better. The constraint that
matters most is one the project promised and wrote down: **motion is a formula,
not code that steps.** Do not break it.

## The promise, which you must keep

Read these first and quote the rule you are following in each commit message:

- README, "Design rules": **"Nothing ticks on the frame path. Motion is a formula
  sampled by whoever paints, not a service that steps it. A frame that changes
  nothing writes nothing, and a screen where nothing moves wakes nobody."**
- README, "Animation is a formula" and "The clock", then `render/src/anim.rs`
  (`Animation`, `Ease`, `Spring`, `retarget`, `sample`, `end_ns`) and
  `render/src/scene.rs`.

In practice that means:

1. An animation is an `Animation` value: a spring (`Spring`, solved exactly) or a
   fixed-duration curve (`Ease`: linear, smooth, cubic in/out, `cubic-bezier`),
   created once with a start time, and *sampled* at the time a frame is painted.
   No timer task, no per-frame `x += v * dt`, no state that has to be advanced.
2. Describe each motion by its **parameters** (stiffness, damping, duration,
   curve), not by a hand-written loop. Prefer one small table of named motions
   (window open, window close, minimise, snap, dock bounce, dock magnify, menu
   appear, banner in and out, prompt appear, switcher, lock) over constants
   scattered through `kernel/src/input.rs`, `dock.rs`, `banner.rs`,
   `switcher.rs`, `spotlight.rs` and `prompt.rs`. If it suits the existing
   design, let `desktop.conf` carry the tuning (see `theme/`), so a motion can
   be changed without touching code, and show it in Settings only if it is cheap.
3. **Interruptible by construction.** Anything that can be re-aimed while moving
   (a dragged window, a snapping window, dock magnify, a toggled panel) uses
   `retarget`, so position *and* velocity carry over. Never restart from rest.
4. Integer arithmetic only on the kernel's path (Q16.16 at the interface). The
   kernel does not save SSE state across a context switch except as PROGRESS.md
   section 64 describes. Do not add floats to the kernel.
5. A still screen must stay still: when every animation reports `done`, the
   painter sleeps. Check that your changes keep `end_ns` honest and that idle
   screens still paint nothing.

If you find a motion that is currently done another way, say so, and move it to
a formula only if you can show it behaves the same or better.

## What to do

**A. Audit (no changes yet).** List every motion the desktop has today and how it
is made (a formula already, a fixed ease, or something else), with file and
line. Include window open/close/minimise/zoom/snap/resize, dock bounce, running
dots and magnify, menu and popover appear, notification banners, Alt+Tab,
Alt+Space, the lock screen, the permission prompt, Control Center. Run
`./corrode perf-test` first and keep the numbers: dragging a window takes about
5 ms a frame today (PROGRESS.md, sections 47-49, 60-64). Report them.

**B. Motion.** For each motion, choose parameters that feel good, and say why in
one line. Aim for: springs with a little overshoot for things that arrive
(windows, dock, banners), short eases for things that leave, nothing longer
than about 300 ms for a response to input, and nothing that moves without a
reason. Add what is missing (for example a close that mirrors the open, a
minimise that shrinks toward its dock icon, a banner that settles). Keep each
change small and its own commit.

**C. Polish.** Spend the rest on how it looks at rest: spacing and alignment on
the menu bar, dock, window chrome and the prompt; consistent corner radii,
shadows and type sizes; contrast of text on glass; the lock screen and About.
Use the existing theme system (`theme/`, `desktop.conf`) rather than new magic
numbers. Do not redesign the glass renderer. Do not change capabilities, the
syscall boundary or anything outside the desktop's look and motion.

## How you must work

- Work on a new branch off `main` named `motion`. Commit each change on its own
  with a clear message. Do not push and do not open a PR until asked.
- Stay bootable: after each step run `./corrode iso`, `./corrode test`, and the
  boot tests that touch what you changed (`zoom-test`, `fade-test`, `grow-test`,
  `snap-test`, `dock-test`, `minimize-test`, `switcher-test`, `notify-test`,
  `prompt-test`, `lock-test`, `perf-test`). Say which you ran and the result.
  If you could not run one, say so.
- Add a host test for every new curve or table entry in `render` that checks it
  against an independent floating-point reference, as the existing animation
  tests do (README: position agrees to a hundredth of a pixel). A formula with
  no test is not done.
- Do not make perf worse: a drag must stay at or under today's frame time. If a
  change costs more, say how much and why it is worth it.
- Prove it looks right with real captures: `./corrode screenshot`, and
  `./corrode demo-capture` (then `scripts/demo-gif.sh`) for a before/after of
  the motions you changed. Only real frames from QEMU; never mock one up, and
  never claim a motion "feels" better without showing the curve or the frames.
- Document as the project does: add a numbered section to PROGRESS.md (what was
  built, what was checked and how, **Choice:** for decisions, **Open:** for what
  remains), and update the README only where it would otherwise be wrong.
- Be honest about limits. CorrodeOS has only run in QEMU. Say nothing about real
  hardware, other GPUs or perceived smoothness on a machine you did not run it on.

## Time budget: 5 hours, then stop

- **Start the clock first.** Run `date -Iseconds`, write it down, and compute the
  stop time (start + 5 h) and a wrap-up time (start + 4 h 40 min). Add a
  "Motion loop state" section at the bottom of PROGRESS.md (beside the existing
  "Loop state") holding: the start, the wrap-up and stop times, and a checklist
  of the tasks below. Commit it. This file is how you find your place again if
  your context is cut, so keep it current: tick items, note each **Choice:**,
  and record what you ran.
- **One task a pass.** Take the next unticked item, do it completely (build,
  test, boot, commit, tick it), then run `date -Iseconds` again before choosing
  the next. Do not start a task you cannot finish and verify before the wrap-up
  time; pick a smaller one.
- **Order of the checklist:** (1) audit and baseline perf; (2) the motion table
  and where it lives; (3) one pass per motion group, windows first, then dock,
  then menus, popovers and banners, then Alt+Tab, Alt+Space, lock and the
  prompt; (4) polish passes on the menu bar, dock, window chrome and prompt;
  (5) before/after captures and the GIF; (6) PROGRESS.md and README.
- **At the wrap-up time** stop starting new work. Finish and verify what is in
  flight, or revert it cleanly if it is not working (never leave the tree
  broken), then write the final report. **At the stop time, stop**, even if the
  checklist is not empty: leave the unticked items in the file for next time.
- **Never idle to fill the time.** If the checklist is done early, run the full
  suite once, write the report and stop. Five hours is a cap, not a target.
- **If you are stuck** on one item for more than about 40 minutes (a test you
  cannot make pass, a boot you cannot fix), revert to the last commit that
  booted, record the problem under **Open:** and move on to the next item.
- **Do not wait on me.** Make decisions, mark them **Choice:**, and carry on.
  The only things that stop you are the stop time and a change that would
  break the rules above (capabilities, no floats in the kernel, honesty about
  limits). Do not push, merge or open a PR at any point.

## Done when

- Every motion in the audit is either a formula or has a stated reason it is not.
- The tuning lives in one place and a motion can be changed without editing the
  code that plays it.
- Interrupting any motion bends it rather than jumping it (shown by a test or a
  frame sequence).
- Idle screens paint nothing, and `perf-test` is no worse than before.
- `./corrode test` and the boot tests above pass, with their output quoted.
- The stop time has not been passed, and the loop-state file says what was done and what is left.
- You end with: files changed, the diff stat, the before/after perf numbers, and
  anything you could not verify.
