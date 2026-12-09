# Prompt: the NVIDIA driver, stage two -- the GSP boot as tested code, 5 hours

Start it from Claude Code, in this checkout (`/home/gold/Projects/CorrodeOS`),
with one line. `/loop` with no interval paces itself: each firing does one pass
and schedules the next, so a pass that takes 40 minutes is never interrupted
by a timer.

```
/loop Follow /home/gold/Projects/CorrodeOS/docs/prompts/nvidia-5h.md. Work in /home/gold/Projects/CorrodeOS-nvidia. Read "NVIDIA loop state" at the bottom of its PROGRESS.md (start the clock if it is not there), do the next unticked task, then pace the next pass or stop as the file says.
```

The loop re-reads this file every pass, so edits here take effect on the next
one. Keep the machine awake and a few GB of disk free. Stop it early with
`/loop stop` or by interrupting it.

---

You are working on CorrodeOS (Rust, x86_64, QEMU only). Build and test only
through `./corrode` or the `corrode` MCP tools (`run`, `log`, `progress`,
`outline`, `map`, `targets`); never run Corrode on the host.

The target is the RTX 3060 Ti in this machine: GA104, Ampere, GSP firmware
`570.144`. Stage one exists (`nv/`, `user/nvidia/`, commit 0ae4cbb): it
identifies the chip, reads the VBIOS, parses the firmware files and patches
FWSEC, all read-only. Read the README's "On NVIDIA, honestly" and "NVIDIA"
sections and `nv/src/lib.rs` before anything else.

Your job for five hours: **write the next steps of the GSP boot as code that
is tested on the build host against a simulated card, and never touches a real
one.** The road is FWSEC (carve out WPR2) -> Booter on SEC2 (put GSP-RM in
place) -> start GSP -> talk to it over shared-memory queues.

## The rules that cannot bend

1. **The real GPU is off limits.** It drives the desktop. No VFIO, no
   passthrough, no `/dev/nvidia*`, no `nvidia-smi`, no `setpci`, no `modprobe`,
   no reading or writing anything under `/sys/bus/pci/devices/` for it (not
   even its `rom` file), no change to host drivers. The only host contact
   allowed is `scripts/fetch-firmware.sh` reading `/lib/firmware`.
2. **Nothing that can run against a card may write to it.** The program's
   device and BAR0 capabilities stay READ alone; do not widen them, the
   kernel's grant for it, or `abi/` for it. Enforce the rest with types: split
   register access into a read trait and a write trait; the real BAR0 mapping
   in `user/nvidia` implements only the read one; writes exist only on the
   simulator. A sequence that writes is generic over the write trait, so it
   *cannot* be handed the real mapping. Say in PROGRESS.md how you checked this
   (for example a compile-fail test or a grep of every `impl` of the trait).
3. **No code copied.** Read layouts and sequences from
   `ref-ogkm/` (NVIDIA's open-gpu-kernel-modules, MIT/GPL-2.0; e.g.
   `src/nvidia/arch/nvalloc/common/inc/gsp/gsp_fw_wpr_meta.h`,
   `src/nvidia/inc/kernel/gpu/gsp/message_queue_priv.h`) and Nova
   (`drivers/gpu/nova-core`, Linux v6.18, GPL-2.0, read on the web) and write
   your own. Keep OpenRM's structure and register names, and cite the file
   (and struct or function) each layout came from in a doc comment, as `nv/`
   already does. Where the two references disagree, follow Nova as of v6.18
   for the `570.144` files and write down the disagreement.
4. **Firmware is never committed.** Tests that need the real files skip with
   a printed note when `firmware/` is empty, as the existing ones do.
5. **Honesty.** Everything that would touch a card is labelled "written, never
   run on the card". A pass against the simulator proves the code matches *our
   reading of the references*, not that a card agrees; every write-up says so.
   Never claim anything works on hardware.
6. **Parsers and encoders take bytes and check every offset.** No panics on
   any input: each new format gets tests that cut it short and corrupt it a
   byte at a time, as `nv/src/tests.rs` does.

## Where you work

- Create a worktree at `/home/gold/Projects/CorrodeOS-nvidia` on a new branch
  `nvidia`, cut from this checkout's current `HEAD`. Copy `firmware/` into it
  (`cp -r`; it is ignored, never committed). Leave the shared checkout alone:
  its uncommitted changes are someone else's. No switching branches, stashing,
  resetting or cleaning there.
- Stage by explicit path, commit each task on its own, end each message with
  the attribution line this session's instructions give. **Never push, merge
  or open a PR.**
- Other agents may be working in other worktrees. Before taking any number
  that must be unique (an `abi/` slot or endpoint, a PROGRESS section), grep
  every `git worktree list` entry for it. PROGRESS.md and README.md are
  append-only: no renumbering or reformatting of existing sections.
- QEMU boot tests one at a time, and do not stop QEMU processes you did not
  start.

## The checklist, in order

Each item must fit in one pass: code, host tests, `./corrode test`, the boot
tests it touches, commit, tick. If one is too big, split it in the state file
and do the first half.

1. **Setup and baseline.** Worktree, branch, firmware copied. Run
   `./corrode test` and the boot that prints the `nvidia :` lines; quote them.
   Write the loop-state section (below) and commit it.
2. **Register access as traits, and a simulated GA104.** `nv::bar` with the
   read and write traits; `nv::sim` (host tests only, or behind a feature the
   kernel image never enables): a register file with GA104's identity, boot
   progress and video-memory size, the hand-built VBIOS behind the PROM
   window, and a log of every access. Move stage one's probe out of
   `user/nvidia/src/main.rs` into `nv` as a function over the read trait;
   `user/nvidia` calls it. Test: probing the simulator gives the expected
   chip, size and FWSEC descriptor, **and the log holds zero writes**.
3. **The framebuffer layout.** From the video-memory size, compute where
   everything goes (Nova's `FbLayout`): VGA workspace, the FRTS region, WPR2
   and its heap sized for GA10x, the GSP boot and ELF regions, the non-WPR
   heap. Pure arithmetic; tests with the numbers for an 8 GiB card worked by
   hand in a comment, plus overflow and tiny-memory cases that return errors.
4. **`GspFwWprMeta`.** Encode it from the layout and the parsed firmware
   (bootloader descriptor, GSP ELF sections, signatures). Test the byte size
   and each field's offset against the header in `ref-ogkm`.
5. **Radix3 page tables for the GSP image.** Build LibOS's three-level table
   over the GSP-RM ELF in pages. Test on a synthetic image and, when present,
   on the real 62 MiB file (level counts, first and last entries).
6. **Falcon operations over the traits.** Reset, IMEM/DMEM load, the GA10x
   heavy-secure boot parameters, start, wait for halt with a deadline,
   mailbox read. Timeouts come from a clock trait and return errors, never
   spin forever. The simulator models a falcon just enough to halt and
   answer; tests assert the exact write sequence against the one written out
   from the references in the test.
7. **Booter.** Pick and patch its signature by fuse version (as FWSEC's is),
   and a load plan for SEC2 over the falcon code. Tests with the real
   `booter_load` file.
8. **The whole boot as a dry run.** FWSEC-FRTS -> Booter -> GSP start, run
   end to end against the simulator with the real firmware files on the
   host, producing a transcript of every register access. Then in QEMU:
   `user/nvidia` with no card runs the same dry run in ring 3 against an
   in-memory simulator and prints one PASS line (writes, reads, last step
   reached). Add a boot test for it (`nvidia-test`) if none exists.
9. **GSP message queues.** The command and message rings in shared memory:
   `GSP_MSG_QUEUE_ELEMENT`, the checksum, the RPC header, sequence numbers,
   wraparound. Host tests with a loopback "GSP" that answers; corrupted and
   short elements are refused, not crashed on.
10. **The first RPCs, encoded.** `GSP_SET_SYSTEM_INFO` and `SET_REGISTRY`, as
    bytes, tested against the reference struct sizes. Encoding only.
11. **What arming would take.** A short design note in PROGRESS.md, no code
    that enables anything: which capabilities a write stage needs (BAR0
    write, DMA memory, an interrupt), how `grant` (section 101) would hand
    them out, what a first real run would need from the user (a second GPU or
    a machine whose display is not on this card), and what could go wrong.
12. **Write-up.** A numbered PROGRESS.md section (next free number: what was
    built, what was checked and how, **Choice:**, **Open:**, and **Known
    gap**), the README's NVIDIA section updated where it would otherwise be
    wrong, and the full host suite plus both-GPU boot suite run once, counts
    quoted honestly.

## Time budget: 5 hours, then stop

- **Start the clock first.** In the first pass, run `date -Iseconds`, and
  write the start, a wrap-up time (start + 4 h 40 min) and a stop time
  (start + 5 h) into a section `## NVIDIA loop state` at the bottom of the
  worktree's PROGRESS.md, with the checklist above as `[ ]` items. Commit it.
  That section is how every later pass finds its place when context is cut:
  tick items, note each **Choice:**, and record what you ran.
- **Every pass:** `date -Iseconds`; read the state section; if past the stop
  time, go to the end; otherwise take the next unticked item, finish and
  verify it, commit, tick it, then schedule the next firing with
  `ScheduleWakeup` at the minimum delay (60 s), passing the `/loop` line above
  verbatim as `prompt`. Do not start an item you cannot finish and verify
  before the wrap-up time; take a smaller one or split it.
- **At the wrap-up time** start nothing new: finish or cleanly revert what is
  in flight (never leave the tree broken), then do item 12 if it is not done.
- **At the stop time, or when the checklist is done,** write the final report
  and end the loop with `ScheduleWakeup` `stop: true`. Five hours is a cap,
  not a target: never idle to fill it.
- **Stuck on one item for about 40 minutes** (a test you cannot make pass, a
  boot you cannot fix): revert to the last commit that built and booted,
  record it under **Open:**, move on.
- **Do not wait on me.** Decide, mark it **Choice:**, carry on. Stop and wait
  only if a step would break a rule above, or needs a decision with security
  weight (anything that would widen what ring 3 or the driver may do).

## Done when

- The read/write split holds: no path from the real BAR0 to a write, and the
  probe's simulator log shows zero writes.
- Items 3-10 each have host tests, against the real firmware where it exists,
  and the dry run passes on the host and in a QEMU boot.
- `./corrode test` and the boot tests pass on both GPUs, with output quoted.
- The final report lists: commits, diff stat, test counts before and after,
  what was skipped or blocked, and plainly that none of it has run on a card.
