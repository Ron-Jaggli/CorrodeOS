# Show HN / Reddit draft

Not posted. Edit freely; every claim below is in the README.

**Title:** Show HN: CorrodeOS, a capability microkernel in Rust that runs Windows console programs

**Body:**

CorrodeOS is a from-scratch x86_64 microkernel in Rust. Drivers and the
desktop run in ring 3; programs get authority only through capabilities, and
the syscall gate takes slots, not pointers.

Verdigris, its loader, runs Windows console programs (including C compiled
with mingw-w64) as one confined task each. It is not Wine: no POSIX layer, no
prefix.

What's unfinished, honestly: it has only ever run in QEMU, has no storage
drivers, no USB, no threads in Verdigris, and no exception handling for
Windows programs. Don't put it on hardware.

Build and boot is `./corrode iso` and `./corrode run`, in a podman container.

I'd like feedback on the capability design and on Verdigris's approach.

https://github.com/Ron-Jaggli/CorrodeOS

---

Word count (body, excluding the URL): about 110.
