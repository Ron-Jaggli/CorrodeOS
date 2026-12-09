# Runs INSIDE the corrode-dev container. Don't invoke this on the host --
# use ./corrode, which sets the container up correctly.

PROFILE   ?= release
LIMINE_DIR ?= /opt/limine
ISO        := build/corrode.iso
ISO_ROOT   := build/iso_root
MEM        ?= 512M
# Cores handed to the guest. More than one is the point of the SMP code; set
# CPUS=1 to check the kernel still comes up on a uniprocessor.
CPUS       ?= 4
BOOT_TIMEOUT ?= 30
# Where a boot test writes the logs it shares a name for with the others
# (serial.log, the *-lines.log files). `build` for one test on its own;
# scripts/test-run.sh gives each test it runs beside others a directory
# under build/par/ so they do not overwrite one another.
OUT        ?= build

ifeq ($(PROFILE),release)
  CARGO_FLAGS := --release
  KERNEL := target/x86_64-unknown-none/release/corrode
else
  CARGO_FLAGS :=
  KERNEL := target/x86_64-unknown-none/debug/corrode
endif

# Cargo features to enable, e.g. FEATURES=fault-test. Feature changes force a
# rebuild on their own, so no cache-busting needed.
FEATURES ?=
ifneq ($(FEATURES),)
  CARGO_FLAGS += --features $(FEATURES)
endif

# KVM if the container was given the device, plain TCG otherwise. Either way
# QEMU sees no host disk and no passthrough hardware, and no host network
# either unless NET=1 asks for one (below).
ACCEL := $(shell [ -w /dev/kvm ] && echo "-enable-kvm -cpu host" || echo "-cpu qemu64")

# The machine QEMU pretends to be. q35 has PCI Express and an MCFG table;
# MACHINE=pc is the older board with neither, which is how the port-pair
# path to configuration space gets booted at all.
MACHINE ?= q35
# Extra devices for one run, e.g. a bridge with something behind it. Emulated
# ones only: nothing here may name a host device.
QEMU_EXTRA ?=
# Devices every run gets. `edu` is QEMU's teaching device: a megabyte of
# registers and an interrupt it raises when told to, which is exactly enough
# to check that a ring 3 task can be handed a device and nothing else.
QEMU_DEVICES ?= -device edu
# The display card. `std` is QEMU's plain VGA, which the kernel draws on
# through the firmware's framebuffer. `virtio` is a virtio GPU, which a
# driver in ring 3 takes over: the same frames, by another road.
GPU ?= std
# NET=1: the guest gets a network card, and through it the internet. The card
# is a virtio-net device on QEMU's user-mode network: a NAT built into QEMU,
# with a DHCP server, a name server and a gateway of its own at 10.0.2.2.
# It needs no privileges and no host devices; what the guest can reach is
# what the container can reach, so ./corrode only allows it with NET=1 too.
# Without it the guest has no card at all, as it has always been.
NET ?=
# GUESTFWD: extra user-mode network options, for a test that wants the guest
# to reach something QEMU runs for it (see scripts/net-test.sh).
NET_EXTRA ?=
net_flags = -netdev user,id=net0$(NET_EXTRA) -device virtio-net-pci,netdev=net0,disable-legacy=on

# A raw disk image to keep settings on between boots, attached as a virtio
# disk; none by default, so no test's theme leaks into the next one's.
# `run` and `run-gui` keep theirs in build/settings.img.
STORE ?=
SETTINGS_IMG := build/settings.img
store_flags = -drive file=$(1),format=raw,if=none,id=store \
              -device virtio-blk-pci,drive=store,disable-legacy=on

# USB=1: an xHCI controller with QEMU's USB keyboard and tablet on it,
# emulated: nothing here may name a host device. QEMU hands keys to the USB
# keyboard once it exists, and a tablet takes positions, which the PS/2
# mouse cannot: what reaches the desktop then came through the USB driver.
USB ?=
usb_flags = -device qemu-xhci,id=xhci -device usb-kbd,bus=xhci.0 -device usb-tablet,bus=xhci.0

QEMU_BASE := -M $(MACHINE) -m $(MEM) -smp $(CPUS) \
             -cdrom $(ISO) -boot d \
             $(if $(filter-out 0,$(NET)),$(net_flags),-net none) \
             -no-reboot -no-shutdown \
             -vga $(GPU) $(ACCEL) $(QEMU_DEVICES) $(QEMU_EXTRA) \
             $(if $(STORE),$(call store_flags,$(STORE))) \
             $(if $(USB),$(usb_flags))

QEMU_COMMON := $(QEMU_BASE) -display none
QEMU_FLAGS  := $(QEMU_COMMON) -serial stdio

# VNC display number; :0 is TCP 5900, which is what ./corrode publishes.
VNC_DISPLAY ?= 0


.PHONY: clock-load-test frames-test tmp-test clipboard-test complete-test rtc-test windowlist-test nodock-test input-test terminal-test close-test dock-test minimize-test settings-test churn-test shortcut-test resize-test files-test scrollback-test switcher-test cursor-test search-test reveal-test notify-test control-test lock-test snap-test history-test keys-test menu-test dock-menu-test title-test dock-windows-test double-click-test tile-test show-desktop-test shell-test magnify-test magnify-setting-test store-test passcode-test passcode-hash seal-test surfaces-test fade-test usb-test pe-test verify-test vault-test rekey-test win-test files-run-test grow-test zoom-test prompt-test demo-capture window-test net-test net-test-run
.PHONY: test-quick test-all
.PHONY: all kernel user kernel32 iso vault-iso vault-disk run-vault run run-gui boot-test fault-test wx-test stack-test user-test screenshot specimen engine-shot check test fmt clippy clean-artifacts

all: iso

kernel:
	cargo build -p corrode-kernel $(CARGO_FLAGS)
	@scripts/check-image.sh $(KERNEL)

# Ring 3 programs: drivers, and the two that exist to be boot checks. Each is
# an ordinary ELF executable, put on the ISO as a Limine module so it is in
# RAM before the kernel starts.
#
# They are built with different flags from the kernel -- their own linker
# script, no kernel code model -- and cargo applies a target's flags to every
# crate built for it. RUSTFLAGS in the environment replaces the ones in
# .cargo/config.toml outright, and a separate target directory stops the two
# sets of flags from invalidating each other's build of the crates they share.
USER_PROGRAMS := edu fault virtio-gpu virtio-blk virtio-net blob-reader gpu3d-test nvidia ps2 xhci terminal panel settings about files control lock menu fileview
USER_TARGET   := target/user
USER_BIN      := $(USER_TARGET)/x86_64-unknown-none/release
USER_RUSTFLAGS := -C relocation-model=static -C strip=debuginfo \
                  -C link-arg=-T$(CURDIR)/user/user.ld

user:
	RUSTFLAGS="$(USER_RUSTFLAGS)" cargo build --release --target-dir $(USER_TARGET) \
	    $(foreach program,$(USER_PROGRAMS),-p corrode-$(program))

check:
	cargo check $(CARGO_FLAGS)

clippy:
	cargo clippy $(CARGO_FLAGS) -- -D warnings

# The render and text crates have no kernel in them, so their tests run on the build host
# with std and floating point -- which is the point: the integer animation
# formulas are checked against a float reference they share no code with.
HOST_TARGET := $(shell rustc -vV | sed -n 's/^host: //p')

test:
	cargo test -p corrode-render -p corrode-text -p corrode-gfx -p corrode-pci -p corrode-elf -p corrode-pe -p corrode-virtio -p corrode-gpu3d -p corrode-venus -p corrode-netstack -p corrode-nv -p corrode-input -p corrode-heap -p corrode-line -p corrode-shell -p corrode-theme -p corrode-seal -p corrode-vault -p corrode-view -p corrode-crt-tests --target $(HOST_TARGET)

# The NVIDIA crate's tests alone, with what they print: the layouts and
# transcripts computed from the real firmware files when firmware/ has them.
nv-test:
	cargo test -p corrode-nv --target $(HOST_TARGET) -- --nocapture --test-threads=1

# The boot tests, chosen or all, with a PASS/FAIL line each and the evidence
# for a failure. The table of what each test exercises is scripts/tests.tbl.
#   ./corrode test-quick           the tests for what changed (SINCE=ref for a range)
#   ./corrode test-all [-j N]      every test, N boot tests at a time
test-quick:
	@bash scripts/test-run.sh quick
test-all:
	@bash scripts/test-run.sh all

# What a title bar of glass costs the software renderer, built optimised.
glass-bench:
	cargo test --release -p corrode-render --target $(HOST_TARGET) glass_bench -- --ignored --nocapture

# The 3D engine's demo scene, drawn on the build host at each preset, for
# judging by eye. Built optimised, so the times it prints mean something.
engine-shot:
	@mkdir -p build
	@ENGINE_SHOT=$(CURDIR)/build cargo test -q --release -p corrode-gfx \
	    --target $(HOST_TARGET) shot -- --ignored --nocapture
	@for f in build/engine-*.ppm; do \
	    pnmtopng $$f > $${f%.ppm}.png 2>/dev/null && rm -f $$f; \
	done
	@echo "wrote build/engine-*.png"

# A sheet of the built-in typeface, for judging the glyph table by eye.
specimen:
	@mkdir -p build
	@SPECIMEN=$(CURDIR)/build/specimen.pgm cargo test -q -p corrode-text \
	    --target $(HOST_TARGET) specimen -- --ignored > /dev/null
	@pnmtopng build/specimen.pgm > build/specimen.png 2>/dev/null
	@rm -f build/specimen.pgm
	@echo "wrote build/specimen.png"

fmt:
	cargo fmt --all

$(KERNEL): kernel

# A large file for the boot to carry and one task to read: 32 MiB of
# numbered sixteen-byte records, standing in for GPU firmware. Made once; it
# never changes.
TEST_BLOB := build/test.blob
$(TEST_BLOB):
	@mkdir -p build
	seq -f '%015.0f' 0 2097151 > $@

# Firmware, if scripts/fetch-firmware.sh has put any in firmware/. Never
# committed: it is NVIDIA's, under its own licence, and comes from
# linux-firmware. Each file found is one more module.
FIRMWARE := $(shell find firmware -type f -name '*.bin' 2>/dev/null | sort)

# The files a terminal can read: root/, packed as a ustar archive the
# bootloader loads like any other module. Sorted, with owners and times
# fixed, so the same tree always makes the same bytes.
ROOT_TAR := build/root.tar
READER_EXE := build/reader.exe
SPIN_EXE := build/spin.exe
DIR_EXE := build/dir.exe
FAULT_EXE := build/fault.exe
HELLO_C_EXE := build/hello-c.exe
# The C test corpus: each program checks itself against values written by
# hand, prints "NAME: N of M checks passed", and exits with its failures.
C_TESTS := args printf heap files strings stdout bigstack
C_TEST_EXES := $(C_TESTS:%=build/c/%.exe)
# Staged, not scored as C tests: threads.exe, which Verdigris refuses for
# imports it does not have (win --why), and two that fault (null.exe
# writes through a null pointer, illegal.exe executes ud2).
C_EXTRA_EXES := build/c/threads.exe build/c/null.exe build/c/illegal.exe
# A program with a window, built for the GUI subsystem (-mwindows).
WINDOW_EXE := build/c/window.exe
ROOT_FILES := $(shell find root 2>/dev/null)
# With reader.exe at /programs/reader, spin.exe (which never ends) at
# /programs/spin, fault.exe (which faults) at /programs/fault and dir.exe
# (compiled, not assembled) at /programs/dir, for the terminal's `win`:
# after
# every other top folder, so none of them moves in Files.
$(ROOT_TAR): $(ROOT_FILES) $(READER_EXE) $(SPIN_EXE) $(DIR_EXE) $(FAULT_EXE) $(HELLO_C_EXE) $(C_TEST_EXES) $(C_EXTRA_EXES) $(WINDOW_EXE) verdigris/c/lines.txt
	@mkdir -p build
	@rm -rf build/root_staged && cp -r root build/root_staged
	@mkdir -p build/root_staged/programs/reader && cp $(READER_EXE) build/root_staged/programs/reader/reader.exe
	@mkdir -p build/root_staged/programs/spin && cp $(SPIN_EXE) build/root_staged/programs/spin/spin.exe
	@mkdir -p build/root_staged/programs/fault && cp $(FAULT_EXE) build/root_staged/programs/fault/fault.exe
	@mkdir -p build/root_staged/programs/dir && cp $(DIR_EXE) build/root_staged/programs/dir/dir.exe
	@mkdir -p build/root_staged/programs/c && cp $(HELLO_C_EXE) build/root_staged/programs/c/hello.exe
	@cp $(C_TEST_EXES) $(C_EXTRA_EXES) $(WINDOW_EXE) verdigris/c/lines.txt build/root_staged/programs/c/
	tar --format=ustar --sort=name --owner=0 --group=0 --numeric-owner \
	    --mtime=@0 --mode=u+rw,go+r,go-w -C build/root_staged -cf $@ .

# Verdigris's first Windows program, a PE file written byte by byte by a
# script: no Windows toolchain. See verdigris/DESIGN.md.
HELLO_EXE := build/hello.exe
$(HELLO_EXE): verdigris/scripts/hello-exe.sh
	@mkdir -p build
	bash verdigris/scripts/hello-exe.sh $@

# Phase 2: a console program that calls kernel32, and Verdigris's kernel32,
# linked at its own address by its own script -- so built apart from the
# user programs, which share user/user.ld.
CONSOLE_EXE := build/console.exe
$(CONSOLE_EXE): verdigris/scripts/console-exe.sh
	@mkdir -p build
	bash verdigris/scripts/console-exe.sh $@

# Phase 3: a program that reads files through its view, assembled whole --
# headers and all -- by GNU as.
$(READER_EXE): verdigris/scripts/reader-exe.sh verdigris/scripts/reader-exe.S
	@mkdir -p build
	bash verdigris/scripts/reader-exe.sh $@

$(DIR_EXE): verdigris/scripts/dir-exe.sh verdigris/dir/src/main.rs
	@mkdir -p build
	bash verdigris/scripts/dir-exe.sh $@

# A C program compiled the ordinary way, by mingw-w64's gcc with no flags of
# Verdigris's: it imports msvcrt.dll and kernel32.dll and starts through
# mingw's own start-up code. A test program only; Verdigris is Rust.
$(HELLO_C_EXE): verdigris/c/hello.c
	@mkdir -p build
	x86_64-w64-mingw32-gcc -O2 -s -o $@ $<

# The corpus. __USE_MINGW_ANSI_STDIO=0 keeps printf and the rest msvcrt's
# (mingw would link its own formatter); -fno-builtin keeps gcc from working
# string calls out itself, so they reach msvcrt.
build/c/%.exe: verdigris/c/%.c verdigris/c/check.h
	@mkdir -p build/c
	x86_64-w64-mingw32-gcc -O2 -s -fno-builtin -Wall -Wextra -Wno-format -Wno-stringop-truncation \
	    -D__USE_MINGW_ANSI_STDIO=0 -o $@ $<

# The program with a window: the GUI subsystem, so the kernel hands it the
# window server, and it imports user32.dll and gdi32.dll as well.
$(WINDOW_EXE): verdigris/c/window.c verdigris/c/check.h
	@mkdir -p build/c
	x86_64-w64-mingw32-gcc -O2 -s -mwindows -Wall -Wextra -Wno-format -D__USE_MINGW_ANSI_STDIO=0 -o $@ $<

$(SPIN_EXE): verdigris/scripts/reader-exe.sh verdigris/scripts/spin-exe.S
	@mkdir -p build
	bash verdigris/scripts/reader-exe.sh $@ spin-exe.S

$(FAULT_EXE): verdigris/scripts/reader-exe.sh verdigris/scripts/fault-exe.S
	@mkdir -p build
	bash verdigris/scripts/reader-exe.sh $@ fault-exe.S

KERNEL32_TARGET := target/verdigris
KERNEL32 := $(KERNEL32_TARGET)/x86_64-unknown-none/release/kernel32
KERNEL32_RUSTFLAGS := -C relocation-model=static -C strip=debuginfo \
                      -C link-arg=-T$(CURDIR)/verdigris/kernel32/kernel32.ld

kernel32:
	RUSTFLAGS="$(KERNEL32_RUSTFLAGS)" cargo build --release --target-dir $(KERNEL32_TARGET) \
	    -p corrode-kernel32

iso: $(KERNEL) user kernel32 $(TEST_BLOB) $(ROOT_TAR) $(HELLO_EXE) $(CONSOLE_EXE) $(READER_EXE)
	@rm -rf $(ISO_ROOT)/boot/programs $(ISO_ROOT)/boot/firmware $(ISO_ROOT)/boot/files
	@mkdir -p $(ISO_ROOT)/boot/limine $(ISO_ROOT)/boot/programs $(ISO_ROOT)/boot/firmware $(ISO_ROOT)/boot/files $(ISO_ROOT)/EFI/BOOT
	cp $(KERNEL) $(ISO_ROOT)/boot/corrode
	cp $(foreach program,$(USER_PROGRAMS),$(USER_BIN)/$(program)) $(ISO_ROOT)/boot/programs/
	cp $(HELLO_EXE) $(ISO_ROOT)/boot/programs/hello.exe
	cp $(CONSOLE_EXE) $(ISO_ROOT)/boot/programs/console.exe
	cp $(READER_EXE) $(ISO_ROOT)/boot/programs/reader.exe
	cp $(KERNEL32) $(ISO_ROOT)/boot/programs/kernel32
	cp $(TEST_BLOB) $(ISO_ROOT)/boot/firmware/test.blob
	cp $(ROOT_TAR) $(ISO_ROOT)/boot/files/root.tar
	@for file in $(FIRMWARE); do \
	    mkdir -p $(ISO_ROOT)/boot/$$(dirname $$file); cp $$file $(ISO_ROOT)/boot/$$file; \
	done
	@# The configuration is boot/limine.conf plus one line for each module,
	@# so the list of what gets loaded is the list of what was built.
	@{ cat boot/limine.conf; \
	   for program in $(USER_PROGRAMS); do \
	       echo "    module_path: boot():/boot/programs/$$program"; \
	   done; \
	   echo "    module_path: boot():/boot/programs/hello.exe"; \
	   echo "    module_path: boot():/boot/programs/console.exe"; \
	   echo "    module_path: boot():/boot/programs/reader.exe"; \
	   echo "    module_path: boot():/boot/programs/kernel32"; \
	   echo "    module_path: boot():/boot/firmware/test.blob"; \
	   echo "    module_path: boot():/boot/files/root.tar"; \
	   for file in $(FIRMWARE); do \
	       echo "    module_path: boot():/boot/$$file"; \
	   done; } > $(ISO_ROOT)/boot/limine/limine.conf
	@# Hashes on every path, the config's hash enrolled into Limine.
	LIMINE_DIR=$(LIMINE_DIR) bash scripts/seal-iso.sh $(ISO_ROOT) $(ISO)
	@echo "built $(ISO)"

# Limine boots only what was built (scripts/seal-iso.sh). Copies of the
# ISO's tree, each packed as it is, not sealed again: the copy untouched,
# which must boot (so packing is not what stops the others); a byte of the
# kernel changed, and a byte of a program, which Limine must refuse by
# name; and the config with one hash taken off, which must stop Limine
# before it reads a line of it -- the config's own hash, enrolled, no
# longer matches.
VERIFY_TIMEOUT ?= 8
verify-test: iso
	@rm -rf build/verify_root build/verify.iso build/verify-*.log
	@for case in none kernel program config; do \
	    rm -rf build/verify_root && cp -r $(ISO_ROOT) build/verify_root; \
	    case $$case in \
	    kernel)  printf '\x90' | dd of=build/verify_root/boot/corrode bs=1 seek=4096 conv=notrunc status=none ;; \
	    program) printf '\x90' | dd of=build/verify_root/boot/programs/terminal bs=1 seek=4096 conv=notrunc status=none ;; \
	    config)  sed -i '0,/#[0-9a-f]*$$/s/#[0-9a-f]*$$//' build/verify_root/boot/limine/limine.conf ;; \
	    esac; \
	    LIMINE_DIR=$(LIMINE_DIR) bash scripts/seal-iso.sh --pack-only build/verify_root build/verify.iso; \
	    timeout --foreground $(VERIFY_TIMEOUT) qemu-system-x86_64 \
	        $(subst $(ISO),build/verify.iso,$(QEMU_FLAGS)) < /dev/null > build/verify-$$case.log 2>&1 || true; \
	done
	@rm -rf build/verify_root build/verify.iso
	@grep -aq "^Corrode v" build/verify-none.log \
	    && echo "verify-test: the tree as built boots             PASS" \
	    || echo "verify-test: the tree as built boots             FAIL"
	@grep -aq "hash for URI .boot():/boot/corrode. does not match" build/verify-kernel.log \
	    && ! grep -aq "^Corrode v" build/verify-kernel.log \
	    && echo "verify-test: a changed kernel is refused         PASS" \
	    || echo "verify-test: a changed kernel is refused         FAIL"
	@grep -aq "hash for URI .boot():/boot/programs/terminal. does not match" build/verify-program.log \
	    && ! grep -aq "^Corrode v" build/verify-program.log \
	    && echo "verify-test: a changed program is refused        PASS" \
	    || echo "verify-test: a changed program is refused        FAIL"
	@! grep -aq "limine: Loading\|^Corrode v" build/verify-config.log \
	    && echo "verify-test: an edited config is refused         PASS" \
	    || echo "verify-test: an edited config is refused         FAIL"

# Interactive boot. Ctrl-A X to quit QEMU.
run: iso
	@test -f $(SETTINGS_IMG) || truncate -s 1M $(SETTINGS_IMG)
	qemu-system-x86_64 $(QEMU_FLAGS) $(if $(STORE),,$(call store_flags,$(SETTINGS_IMG)))

# Live framebuffer over VNC, serial still on stdout.
#
# QEMU binds the VNC socket on all interfaces *inside the container*, because
# podman's published-port forwarding arrives on the container's veth, not its
# loopback. Exposure is clamped on the host side instead: ./corrode publishes it
# to 127.0.0.1 only, so nothing outside this machine can reach it.
run-gui: iso
	@echo "VNC listening -- connect to 127.0.0.1:590$(VNC_DISPLAY)"
	@test -f $(SETTINGS_IMG) || truncate -s 1M $(SETTINGS_IMG)
	qemu-system-x86_64 $(QEMU_BASE) -vnc :$(VNC_DISPLAY) -serial stdio \
	    $(if $(STORE),,$(call store_flags,$(SETTINGS_IMG)))

# Non-interactive boot for CI and for the agent loop: capture serial, give up
# after BOOT_TIMEOUT seconds (the kernel halts rather than exiting, so a
# timeout is the expected way this ends, not a failure).
boot-test: iso
	@echo "booting for $(BOOT_TIMEOUT)s, serial -> $(OUT)/serial.log"
	@timeout --foreground $(BOOT_TIMEOUT) \
	    qemu-system-x86_64 $(QEMU_FLAGS) < /dev/null \
	    | tee $(OUT)/serial.log; \
	  status=$$?; \
	  if [ $$status -ne 0 ] && [ $$status -ne 124 ]; then exit $$status; fi
	@echo "--- serial log captured ---"

# NVIDIA, stage two: with no card, the driver runs the whole GSP boot in
# ring 3 against a simulated GA104 and the real firmware files, and says
# PASS if it reached the end writing only falcon registers. Never a card.
# Needs the firmware on the boot medium (scripts/fetch-firmware.sh).
nvidia-test: iso
	@timeout --foreground $(BOOT_TIMEOUT) \
	    qemu-system-x86_64 $(QEMU_FLAGS) < /dev/null > build/serial.log 2>&1 || true
	@grep -a "^nvidia " build/serial.log || echo "nvidia-test: nothing from the NVIDIA driver"
	@if [ -z "$(FIRMWARE)" ]; then \
	    echo "nvidia-test: no firmware on the boot medium; the dry run was skipped  SKIP"; \
	else \
	    grep -aq "^nvidia     : ring 3 booted a simulated GA104, end to end *PASS" build/serial.log \
	        && echo "nvidia-test: ring 3 dry run of the GSP boot reached its end    PASS" \
	        || echo "nvidia-test: ring 3 dry run of the GSP boot reached its end    FAIL"; \
	fi
	@! grep -a "^nvidia " build/serial.log | grep -aq "FAIL" \
	    && echo "nvidia-test: no nvidia check failed                          PASS" \
	    || echo "nvidia-test: no nvidia check failed                          FAIL"

# Verdigris, phases 1 and 2: boot and check hello.exe loaded, mapped as
# its sections ask, said its line through the log, and exited, and that a
# damaged copy was refused; then that console.exe's imports were bound to
# kernel32 and its WriteFile reached the log.
pe-test: iso
	@timeout --foreground $(BOOT_TIMEOUT) \
	    qemu-system-x86_64 $(QEMU_FLAGS) < /dev/null > $(OUT)/serial.log 2>&1 || true
	@grep -a "^verdigris \|^hello.exe \|^console.exe\|^reader.exe \|^fileview " $(OUT)/serial.log || echo "pe-test: nothing from Verdigris"
	@grep -aq "^hello.exe  : hello from a PE, over int 0x80" $(OUT)/serial.log \
	    && echo "pe-test: a Windows program said its line             PASS" \
	    || echo "pe-test: a Windows program said its line             FAIL"
	@grep -aq "^console.exe: hello from kernel32, via WriteFile" $(OUT)/serial.log \
	    && echo "pe-test: ...and one through kernel32's WriteFile     PASS" \
	    || echo "pe-test: ...and one through kernel32's WriteFile     FAIL"
	@test $$(grep -a "^verdigris " $(OUT)/serial.log | grep -ac "PASS") -eq 13 \
	    && ! grep -a "^verdigris " $(OUT)/serial.log | grep -aq "FAIL" \
	    && echo "pe-test: the kernel's 13 Verdigris checks pass       PASS" \
	    || echo "pe-test: the kernel's 13 Verdigris checks pass       FAIL"
	@# Phase 3: reader.exe, in /docs, allowed /etc/motd besides. Whole
	@# lines are matched, so without the serial port's carriage returns.
	@tr -d '\r' < $(OUT)/serial.log > $(OUT)/pe-lines.log
	@motd=$$(head -1 root/etc/motd); keys=$$(head -1 root/docs/keys.txt); \
	grep -aqxF "reader.exe : keys.txt: $$keys" $(OUT)/pe-lines.log \
	    && grep -aqxF "reader.exe : c:/Etc/MOTD: $$motd" $(OUT)/pe-lines.log \
	    && grep -aqxF "reader.exe : ..\..\etc\motd: $$motd" $(OUT)/pe-lines.log \
	    && test $$(grep -acxF "reader.exe : GetFileSize and the next ReadFile agree" $(OUT)/pe-lines.log) -eq 4 \
	    && echo "pe-test: reader.exe reads what it may, any spelling  PASS" \
	    || echo "pe-test: reader.exe reads what it may, any spelling  FAIL"
	@grep -aqxF 'reader.exe : C:\etc\desktop.conf: not there (2, ERROR_FILE_NOT_FOUND)' $(OUT)/pe-lines.log \
	    && grep -aqxF 'reader.exe : C:\etc\nothing.txt: not there (2, ERROR_FILE_NOT_FOUND)' $(OUT)/pe-lines.log \
	    && grep -aqxF 'reader.exe : C:\home\hello.txt: not there (3, ERROR_PATH_NOT_FOUND)' $(OUT)/pe-lines.log \
	    && grep -aqxF 'reader.exe : D:\etc\motd: not there (3, ERROR_PATH_NOT_FOUND)' $(OUT)/pe-lines.log \
	    && echo "pe-test: ...the rest is absent, as a missing name is PASS" \
	    || echo "pe-test: ...the rest is absent, as a missing name is FAIL"
	@grep -aqxF 'reader.exe : C:\etc\motd, to write: read-only (19, ERROR_WRITE_PROTECT)' $(OUT)/pe-lines.log \
	    && echo "pe-test: ...and nothing it sees can be written       PASS" \
	    || echo "pe-test: ...and nothing it sees can be written       FAIL"
	@# Listings: each search's names on one line, then why it ended.
	@listed() { grep -aF "reader.exe : $$1: " $(OUT)/pe-lines.log | sed 's/.*: //' | tr '\n' ' '; }; \
	end='no more (18, ERROR_NO_MORE_FILES) '; \
	test "$$(listed 'C:\*')" = "docs\ etc\ $$end" \
	    && test "$$(listed 'C:\etc\*')" = ".\ ..\ motd $$end" \
	    && test "$$(listed 'c:/docs/*.TXT')" = "$$(cd root/docs && LC_ALL=C ls *.txt | tr '\n' ' ')$$end" \
	    && test "$$(listed 'C:\etc\m?td')" = "motd $$end" \
	    && echo "pe-test: a search shows only what the view shows    PASS" \
	    || echo "pe-test: a search shows only what the view shows    FAIL"
	@grep -aqxF 'reader.exe : C:\etc\desktop.c*: not there (2, ERROR_FILE_NOT_FOUND)' $(OUT)/pe-lines.log \
	    && grep -aqxF 'reader.exe : C:\home\*: not there (3, ERROR_PATH_NOT_FOUND)' $(OUT)/pe-lines.log \
	    && echo "pe-test: ...and finds a hidden name as a missing one PASS" \
	    || echo "pe-test: ...and finds a hidden name as a missing one FAIL"
	@# The current directory: moved, followed by a relative open, shown and
	@# made full only as C:\ paths.
	@motd=$$(head -1 root/etc/motd); \
	grep -aqxF 'reader.exe : current directory: C:\docs' $(OUT)/pe-lines.log \
	    && grep -aqxF 'reader.exe : SetCurrentDirectoryW(..\etc): done' $(OUT)/pe-lines.log \
	    && grep -aqxF 'reader.exe : current directory: C:\etc' $(OUT)/pe-lines.log \
	    && grep -aqxF "reader.exe : motd: $$motd" $(OUT)/pe-lines.log \
	    && grep -aqxF 'reader.exe : GetFullPathNameW(..\home\hello.txt): C:\home\hello.txt, file part hello.txt' $(OUT)/pe-lines.log \
	    && grep -aqxF 'reader.exe : GetFullPathNameW(..\..\..\x): C:\x, file part x' $(OUT)/pe-lines.log \
	    && grep -aqxF 'reader.exe : SetCurrentDirectoryW(C:\home): not there (2, ERROR_FILE_NOT_FOUND)' $(OUT)/pe-lines.log \
	    && grep -aqxF 'reader.exe : SetCurrentDirectoryW(C:\etc\motd): not a directory (267, ERROR_DIRECTORY)' $(OUT)/pe-lines.log \
	    && grep -aqxF 'reader.exe : current directory: C:\' $(OUT)/pe-lines.log \
	    && echo "pe-test: the current directory moves inside the view PASS" \
	    || echo "pe-test: the current directory moves inside the view FAIL"
	@# Every path it was given -- current directories, full paths -- is a
	@# C:\ path; a real one would start with `/`.
	@given=$$(grep -aE '^reader.exe : (current directory|GetFullPathNameW\([^)]*\)): ' $(OUT)/pe-lines.log \
	          | sed 's/^[^:]*: [^:]*: //'); \
	test $$(printf '%s\n' "$$given" | grep -c .) -eq 5 \
	    && ! printf '%s\n' "$$given" | grep -vq '^C:\\[^/]*$$' \
	    && echo "pe-test: ...and every path it is given is a C:\ one PASS" \
	    || echo "pe-test: ...and every path it is given is a C:\ one FAIL"

# Boot, let the kernel settle, then dump the framebuffer through the QEMU
# monitor. This is how we verify the renderer actually put pixels where it
# claims -- serial output only proves the code ran.
screenshot: iso
	@rm -f build/frame.ppm build/frame.png
	@( sleep $(SHOT_DELAY); echo "screendump build/frame.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 60 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@test -s build/frame.ppm || { echo "screendump produced nothing"; exit 1; }
	@pnmtopng build/frame.ppm > build/frame.png 2>/dev/null
	@rm -f build/frame.ppm
	@echo "wrote build/frame.png"

SHOT_DELAY ?= 6

# Boot, then type and move the mouse through the QEMU monitor, as a person
# at the keyboard would: the PS/2 driver in ring 3 hears it, and the serial
# log and build/input.png show what reached the screen. QEMU's `sendkey`
# and `mouse_move` drive the emulated controller, not the host's devices.
INPUT_KEYS ?= shift-h i spc t h e r e ret
input-test: iso
	@rm -f build/input.ppm build/input.png
	@( sleep $(SHOT_DELAY); \
	   for key in $(INPUT_KEYS); do echo "sendkey $$key"; sleep 0.2; done; \
	   echo "mouse_move 120 -80"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 0.3; \
	   echo "sendkey o"; sleep 0.2; echo "sendkey k"; sleep 0.5; \
	   echo "mouse_move -250 -150"; sleep 0.2; echo "mouse_move -250 -150"; sleep 0.2; \
	   echo "mouse_move -80 0"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   for key in h e l p ret e c h o spc w i n d o w ret m e m ret; do \
	       echo "sendkey $$key"; sleep 0.15; done; sleep 0.5; \
	   echo "mouse_move 200 70"; sleep 0.3; \
	   echo "mouse_button 1"; sleep 0.3; \
	   echo "mouse_move 150 120"; sleep 0.3; echo "mouse_move 150 120"; sleep 0.3; \
	   echo "mouse_button 0"; sleep 1; \
	   echo "screendump build/input.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^(input|ps2|panel|terminal) " $(OUT)/serial.log || echo "input-test: nothing from the input path"
	@test -s build/input.ppm && pnmtopng build/input.ppm > build/input.png 2>/dev/null && rm -f build/input.ppm && echo "wrote build/input.png" || true

# Open Files from the dock, then work it from the keyboard: down twice to
# etc, Return to open it, down to desktop.conf. build/files.png shows its
# preview, scrolled down nine lines by three turns of the wheel.
files-test: iso
	@rm -f build/files.ppm build/files.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -84 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   for key in down down ret down; do echo "sendkey $$key"; sleep 0.6; done; \
	   echo "mouse_move 150 -300"; sleep 0.5; \
	   for n in 1 2 3; do echo "mouse_move 0 0 -1"; sleep 0.4; done; \
	   echo "screendump build/files.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^(dock|files) " $(OUT)/serial.log || echo "files-test: nothing from Files"
	@grep -q "^files      : /etc (3 items)" $(OUT)/serial.log \
	    && echo "files-test: opened /etc from the keyboard            PASS" \
	    || echo "files-test: opened /etc from the keyboard            FAIL"
	@grep -q "now says Files - etc" $(OUT)/serial.log \
	    && echo "files-test: the title bar names the folder           PASS" \
	    || echo "files-test: the title bar names the folder           FAIL"
	@test -s build/files.ppm && pnmtopng build/files.ppm > build/files.png 2>/dev/null && rm -f build/files.ppm && echo "wrote build/files.png" || true

# Open Files from the dock and run a Windows program from it: down four to
# /programs, in, down to dir, in, down to dir.exe, Return. Its output is
# in the preview (build/files-run.png) and the log; it saw its folder
# alone, as for the terminal's `win`.
files-run-test: iso
	@rm -f build/files-run.ppm build/files-run.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -84 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   for key in down down down down ret down down ret down ret; do echo "sendkey $$key"; sleep 0.6; done; sleep 3; \
	   echo "screendump build/files-run.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@tr -d '\r' < $(OUT)/serial.log > $(OUT)/files-run-lines.log
	@grep -a "^files      : dir.exe\|^desktop    : /programs/dir" $(OUT)/files-run-lines.log || echo "files-run-test: nothing from dir.exe"
	@size=$$(stat -c %s $(DIR_EXE)) \
	    && grep -aqxF 'desktop    : /programs/dir/dir.exe started for Files, seeing /programs/dir alone' $(OUT)/files-run-lines.log \
	    && grep -aqxF "files      : dir.exe: dir.exe  $$size" $(OUT)/files-run-lines.log \
	    && grep -aqxF "files      : dir.exe: 1 files, $$size bytes" $(OUT)/files-run-lines.log \
	    && grep -aqxF 'files      : dir.exe: ended after 2 lines' $(OUT)/files-run-lines.log \
	    && grep -aqE '^verdigris  : moved from 0x140000000 to 0x400000, [1-9][0-9]* relocations$$' $(OUT)/files-run-lines.log \
	    && echo "files-run-test: Return on dir.exe ran it, its folder alone PASS" \
	    || echo "files-run-test: Return on dir.exe ran it, its folder alone FAIL"
	@test -s build/files-run.ppm && pnmtopng build/files-run.ppm > build/files-run.png 2>/dev/null && rm -f build/files-run.ppm && echo "wrote build/files-run.png" || true

# Open a terminal from the dock, fill it with help twice, then turn the
# wheel back four notches. build/scrollback.png shows older output with a
# scroller.
scrollback-test: iso
	@rm -f build/scrollback.ppm build/scrollback.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   for round in 1 2; do for key in h e l p ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 0.5; done; \
	   echo "mouse_move 0 -420"; sleep 0.5; \
	   for n in 1 2 3 4; do echo "mouse_move 0 0 1"; sleep 0.3; done; sleep 0.5; \
	   echo "screendump build/scrollback.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^terminal .*lines back" $(OUT)/serial.log || echo "scrollback-test: the terminal never scrolled"
	@grep -q "^terminal   : 12 lines back" $(OUT)/serial.log \
	    && echo "scrollback-test: the wheel scrolled the terminal back  PASS" \
	    || echo "scrollback-test: the wheel scrolled the terminal back  FAIL"
	@test -s build/scrollback.ppm && pnmtopng build/scrollback.ppm > build/scrollback.png 2>/dev/null && rm -f build/scrollback.ppm && echo "wrote build/scrollback.png" || true

# Open Files, Terminal and Settings from the dock, then Alt+Tab twice. The
# first is a plain tap: letting go of Alt at once brings Terminal -- the
# window behind Settings -- to the front. The second is held, and
# build/switcher.png shows the panel mid-hold. (QEMU sends no keys at all
# after one held with `sendkey ... HOLD`, so the held one comes last.)
switcher-test: iso
	@rm -f build/switcher.ppm build/switcher.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -84 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   for step in 1 2; do echo "mouse_move 56 0"; sleep 0.3; \
	     echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; done; \
	   echo "mouse_move 300 -300"; sleep 0.5; \
	   echo "sendkey alt-tab"; sleep 1; \
	   echo "sendkey alt-tab 3000"; sleep 5; \
	   echo "screendump build/switcher.ppm"; sleep 1.5; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^desktop .*switch" $(OUT)/serial.log || echo "switcher-test: no switcher"
	@grep -q "^desktop    : switched to window 2" $(OUT)/serial.log \
	    && test "$$(grep -c '^desktop    : switcher up, 3 windows' $(OUT)/serial.log)" = 2 \
	    && echo "switcher-test: Alt+Tab showed three and switched     PASS" \
	    || echo "switcher-test: Alt+Tab showed three and switched     FAIL"
	@test -s build/switcher.ppm && pnmtopng build/switcher.ppm > build/switcher.png 2>/dev/null && rm -f build/switcher.ppm && echo "wrote build/switcher.png" || true

# Open a terminal from the dock and hover its right edge, then its
# bottom-right corner: the pointer turns into resize arrows, the corner's
# in build/cursor.png.
cursor-test: iso
	@rm -f build/cursor.ppm build/cursor.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "mouse_move 104 -229"; sleep 0.2; echo "mouse_move 0 -229"; sleep 0.8; \
	   echo "mouse_move 0 154"; sleep 0.8; \
	   echo "screendump build/cursor.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "pointer is now" $(OUT)/serial.log || echo "cursor-test: the pointer never changed"
	@grep -q "pointer is now Across" $(OUT)/serial.log \
	    && grep -q "pointer is now Falling" $(OUT)/serial.log \
	    && echo "cursor-test: resize arrows over an edge and a corner  PASS" \
	    || echo "cursor-test: resize arrows over an edge and a corner  FAIL"
	@test -s build/cursor.ppm && pnmtopng build/cursor.ppm > build/cursor.png 2>/dev/null && rm -f build/cursor.ppm && echo "wrote build/cursor.png" || true

# Alt+Space for search, type "s" -- Settings, which starts with it, then
# Files, which has one -- and press Return: Settings opens.
# build/search.png shows the field before Return.
search-test: iso
	@rm -f build/search.ppm build/search.png
	@( sleep $(SHOT_DELAY); \
	   echo "sendkey alt-spc"; sleep 0.8; echo "sendkey s"; sleep 0.8; \
	   echo "screendump build/search.ppm"; sleep 1.5; \
	   echo "sendkey ret"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^desktop .*search|^dock .*Settings" $(OUT)/serial.log || echo "search-test: no search"
	@grep -q 'search "s" opens Settings' $(OUT)/serial.log \
	    && grep -q "dock       : started Settings" $(OUT)/serial.log \
	    && echo "search-test: Alt+Space, s, Return opened Settings    PASS" \
	    || echo "search-test: Alt+Space, s, Return opened Settings    FAIL"
	@test -s build/search.ppm && pnmtopng build/search.ppm > build/search.png 2>/dev/null && rm -f build/search.ppm && echo "wrote build/search.png" || true

# Alt+Space, type "mot" and press Return: Files opens on /etc with motd
# picked and previewed, in build/reveal.png.
reveal-test: iso
	@rm -f build/reveal.ppm build/reveal.png
	@( sleep $(SHOT_DELAY); \
	   echo "sendkey alt-spc"; sleep 0.8; \
	   for key in m o t; do echo "sendkey $$key"; sleep 0.4; done; \
	   echo "sendkey ret"; sleep 2.5; \
	   echo "screendump build/reveal.ppm"; sleep 1.5; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^desktop .*search|^files " $(OUT)/serial.log || echo "reveal-test: no search"
	@grep -q "^files      : showing /etc/motd" $(OUT)/serial.log \
	    && echo "reveal-test: search found motd and Files showed it   PASS" \
	    || echo "reveal-test: search found motd and Files showed it   FAIL"
	@test -s build/reveal.ppm && pnmtopng build/reveal.ppm > build/reveal.png 2>/dev/null && rm -f build/reveal.ppm && echo "wrote build/reveal.png" || true

# Open a terminal from the dock and run notify twice. The first banner
# slides in at the top right and leaves by itself after four seconds; the
# second, in build/notify.png, is clicked away.
notify-test: iso
	@rm -f build/notify.ppm build/notify.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   for key in n o t i f y spc s t a r t e d ret; do echo "sendkey $$key"; sleep 0.1; done; \
	   sleep 5.5; \
	   for key in n o t i f y spc b u i l d spc d o n e ret; do echo "sendkey $$key"; sleep 0.1; done; \
	   sleep 1.2; echo "screendump build/notify.ppm"; sleep 1; \
	   echo "mouse_move 230 -350"; sleep 0.2; echo "mouse_move 200 -340"; sleep 0.3; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^notify |notification" $(OUT)/serial.log || echo "notify-test: no notification"
	@grep -q "^notify     : Terminal: build done" $(OUT)/serial.log \
	    && grep -q "notification from Terminal shown" $(OUT)/serial.log \
	    && grep -q "notification dismissed" $(OUT)/serial.log \
	    && test "$$(grep -c 'notification gone' $(OUT)/serial.log)" = 2 \
	    && echo "notify-test: one banner timed out, one was clicked   PASS" \
	    || echo "notify-test: one banner timed out, one was clicked   FAIL"
	@test -s build/notify.ppm && pnmtopng build/notify.ppm > build/notify.png 2>/dev/null && rm -f build/notify.ppm && echo "wrote build/notify.png" || true

# Click the menu bar clock for Control Center, turn Dark Mode off from it
# (build/control.png), then click the clock again: it closes.
control-test: iso
	@rm -f build/control.ppm build/control.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move 280 -193"; sleep 0.2; echo "mouse_move 280 -193"; sleep 0.4; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "mouse_move -155 60"; sleep 0.4; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "screendump build/control.ppm"; sleep 1; \
	   echo "mouse_move 155 -60"; sleep 0.4; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^control |popover|Control Center" $(OUT)/serial.log || echo "control-test: no Control Center"
	@grep -q "^control    : Dark Mode turned Off" $(OUT)/serial.log \
	    && grep -q "^control    : closed" $(OUT)/serial.log \
	    && test "$$(grep -c '^control    : open' $(OUT)/serial.log)" = 1 \
	    && echo "control-test: clock opened it, toggled, clock closed it PASS" \
	    || echo "control-test: clock opened it, toggled, clock closed it FAIL"
	@test -s build/control.ppm && pnmtopng build/control.ppm > build/control.png 2>/dev/null && rm -f build/control.ppm && echo "wrote build/control.png" || true

# Open a terminal, lock with Alt+L, try Alt+Tab and Alt+Space under the
# lock (neither may answer), screenshot it (build/lock.png), then Return
# unlocks. Then Alt+L again and unlock by clicking the button.
lock-test: iso
	@rm -f build/lock.ppm build/lock.png build/lock-fade.ppm build/lock-fade.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "sendkey alt-l"; sleep 1.5; \
	   echo "sendkey alt-tab"; sleep 0.3; echo "sendkey alt-spc"; sleep 0.3; echo "sendkey x"; sleep 0.8; \
	   echo "screendump build/lock.ppm"; sleep 1; \
	   echo "sendkey ret"; sleep 0.06; echo "screendump build/lock-fade.ppm"; sleep 1.2; \
	   echo "sendkey alt-l"; sleep 1.5; \
	   echo "mouse_move 0 -60"; sleep 0.4; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^lock |covered|switcher up|search up" $(OUT)/serial.log || echo "lock-test: no lock screen"
	@test "$$(grep -c '^lock       : locked' $(OUT)/serial.log)" = 2 \
	    && test "$$(grep -c '^lock       : unlocked' $(OUT)/serial.log)" = 2 \
	    && ! grep -q "switcher up\|search up" $(OUT)/serial.log \
	    && echo "lock-test: locked twice, shortcuts held off, unlocked twice PASS" \
	    || echo "lock-test: locked twice, shortcuts held off, unlocked twice FAIL"
	@test -s build/lock.ppm && pnmtopng build/lock.ppm > build/lock.png 2>/dev/null && rm -f build/lock.ppm && echo "wrote build/lock.png" || true
	@test -s build/lock-fade.ppm && pnmtopng build/lock-fade.ppm > build/lock-fade.png 2>/dev/null && rm -f build/lock-fade.ppm && echo "wrote build/lock-fade.png" || true

# Open a terminal and drag it by its bar to the left edge: a preview
# shows the left half (build/snap.png), and letting go snaps it there.
# Then drag it to the right edge and let go: the right half.
snap-test: iso
	@rm -f build/snap.ppm build/snap.png build/snapped.ppm build/snapped.png build/unsnapped.ppm build/unsnapped.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "mouse_move -64 -218"; sleep 0.2; echo "mouse_move -64 -218"; sleep 0.2; echo "mouse_move -64 -219"; sleep 0.4; \
	   echo "mouse_button 1"; sleep 0.3; \
	   echo "mouse_move -200 0"; sleep 0.2; echo "mouse_move -200 0"; sleep 0.2; echo "mouse_move -60 0"; sleep 0.8; \
	   echo "screendump build/snap.ppm"; sleep 0.8; \
	   echo "mouse_button 0"; sleep 1.2; \
	   echo "mouse_move 300 -49"; sleep 0.4; \
	   echo "mouse_button 1"; sleep 0.3; \
	   for step in 1 2 3 4 5; do echo "mouse_move 220 0"; sleep 0.2; done; sleep 0.6; \
	   echo "mouse_button 0"; sleep 1.2; \
	   echo "screendump build/snapped.ppm"; sleep 1; \
	   echo "mouse_move -300 0"; sleep 0.4; \
	   echo "mouse_button 1"; sleep 0.3; \
	   echo "mouse_move -200 120"; sleep 0.2; echo "mouse_move -100 60"; sleep 0.6; \
	   echo "mouse_button 0"; sleep 1.2; \
	   echo "screendump build/unsnapped.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "snapped|is now" $(OUT)/serial.log || echo "snap-test: nothing snapped"
	@grep -q "snapped Left" $(OUT)/serial.log && grep -q "snapped Right" $(OUT)/serial.log \
	    && echo "snap-test: dragged to the left half, then the right  PASS" \
	    || echo "snap-test: dragged to the left half, then the right  FAIL"
	@test "$$(grep -c 'unsnapped to 600x340' $(OUT)/serial.log)" = 2 \
	    && grep "is now" $(OUT)/serial.log | tail -1 | grep -q "600x340" \
	    && echo "snap-test: dragged away, back to its own size       PASS" \
	    || echo "snap-test: dragged away, back to its own size       FAIL"
	@test -s build/snap.ppm && pnmtopng build/snap.ppm > build/snap.png 2>/dev/null && rm -f build/snap.ppm && echo "wrote build/snap.png" || true
	@test -s build/snapped.ppm && pnmtopng build/snapped.ppm > build/snapped.png 2>/dev/null && rm -f build/snapped.ppm && echo "wrote build/snapped.png" || true
	@test -s build/unsnapped.ppm && pnmtopng build/unsnapped.ppm > build/unsnapped.png 2>/dev/null && rm -f build/unsnapped.ppm && echo "wrote build/unsnapped.png" || true

# Two notifications from the terminal, then Control Center from the clock:
# its Notifications card lists both, newest first (build/history.png).
history-test: iso
	@rm -f build/history.ppm build/history.png build/history-cleared.ppm build/history-cleared.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   for key in n o t i f y spc b u i l d spc d o n e ret; do echo "sendkey $$key"; sleep 0.1; done; sleep 0.5; \
	   for key in n o t i f y spc a l l spc t e s t s spc p a s s e d ret; do echo "sendkey $$key"; sleep 0.1; done; sleep 0.5; \
	   echo "mouse_move 280 -248"; sleep 0.2; echo "mouse_move 280 -248"; sleep 0.2; echo "mouse_move 280 -248"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "screendump build/history.ppm"; sleep 1; \
	   echo "mouse_move -24 178"; sleep 0.2; echo "mouse_move -24 178"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 0.8; \
	   echo "screendump build/history-cleared.ppm"; sleep 1; \
	   for key in right right ret; do echo "sendkey $$key"; sleep 0.4; done; sleep 0.8; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^notify |recent notifications" $(OUT)/serial.log || echo "history-test: nothing"
	@grep -q "^control    : 2 recent notifications" $(OUT)/serial.log \
	    && echo "history-test: Control Center listed both notifications PASS" \
	    || echo "history-test: Control Center listed both notifications FAIL"
	@grep -q "^control    : cleared the notifications" $(OUT)/serial.log \
	    && grep -q "recent notifications cleared" $(OUT)/serial.log \
	    && grep -q "^control    : the card resizes for 0 notification(s)" $(OUT)/serial.log \
	    && echo "history-test: Clear emptied the list                 PASS" \
	    || echo "history-test: Clear emptied the list                 FAIL"
	@grep -q "^control    : Glass turned Clear" $(OUT)/serial.log \
	    && echo "history-test: the Glass tile went on to Clear        PASS" \
	    || echo "history-test: the Glass tile went on to Clear        FAIL"
	@test -s build/history.ppm && pnmtopng build/history.ppm > build/history.png 2>/dev/null && rm -f build/history.ppm && echo "wrote build/history.png" || true
	@test -s build/history-cleared.ppm && pnmtopng build/history-cleared.ppm > build/history-cleared.png 2>/dev/null && rm -f build/history-cleared.ppm && echo "wrote build/history-cleared.png" || true

# A window zooms in from a little smaller as it opens: Terminal from the dock, a
# screenshot a moment in (build/zoom-in.png) and once it has settled
# (build/zoom.png).
zoom-test: iso
	@rm -f build/zoom-in.ppm build/zoom-in.png build/zoom.ppm build/zoom.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.05; echo "mouse_button 0"; sleep 0.02; \
	   echo "screendump build/zoom-in.ppm"; sleep 1.5; \
	   echo "screendump build/zoom.ppm"; sleep 0.5; echo quit ) \
	  | timeout --foreground 60 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "zooms in" $(OUT)/serial.log || echo "zoom-test: no window opened"
	@grep -q "^desktop    : window [0-9]* zooms in from [0-9]*%" $(OUT)/serial.log \
	    && echo "zoom-test: the terminal zoomed in as it opened        PASS" \
	    || echo "zoom-test: the terminal zoomed in as it opened        FAIL"
	@test -s build/zoom-in.ppm && pnmtopng build/zoom-in.ppm > build/zoom-in.png 2>/dev/null && rm -f build/zoom-in.ppm || true
	@test -s build/zoom.ppm && pnmtopng build/zoom.ppm > build/zoom.png 2>/dev/null && rm -f build/zoom.ppm && echo "wrote build/zoom.png" || true

# An image like the ISO but for lines added to its /etc/desktop.conf:
# $(call conf_iso,NAME,LINES) makes build/NAME.iso (LINES as printf takes them).
define conf_iso
	@rm -rf build/$(1)_root build/$(1)_iso_root build/$(1).iso
	@cp -r root build/$(1)_root && printf '$(2)' >> build/$(1)_root/etc/desktop.conf
	@cp -r $(ISO_ROOT) build/$(1)_iso_root
	@tar --format=ustar --sort=name --owner=0 --group=0 --numeric-owner \
	    --mtime=@0 --mode=u+rw,go+r,go-w -C build/$(1)_root -cf build/$(1)_iso_root/boot/files/root.tar .
	@LIMINE_DIR=$(LIMINE_DIR) bash scripts/seal-iso.sh build/$(1)_iso_root build/$(1).iso > /dev/null 2>&1
endef

# `dock = off`, and Alt+, still brings Settings: started through the
# launcher the dock would have asked; Alt+, again only focuses it.
# build/nodock.png is the desktop with Settings and no dock.
nodock-test: iso
	$(call conf_iso,nodock,\ndock = off\n)
	@rm -f build/nodock.ppm build/nodock.png
	@( sleep $(SHOT_DELAY); \
	   echo "sendkey alt-comma"; sleep 2; echo "sendkey alt-comma"; sleep 1.5; \
	   echo "screendump build/nodock.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(subst $(ISO),build/nodock.iso,$(QEMU_COMMON)) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -aE "^(desktop|settings|dock) " $(OUT)/serial.log | grep -v "PASS\|pointer moved" | tail -8
	@! grep -aq "^dock       : " $(OUT)/serial.log \
	    && test "$$(grep -ac '^desktop    : starting Settings without a dock' $(OUT)/serial.log)" = 1 \
	    && grep -aq "^settings   : " $(OUT)/serial.log \
	    && echo "nodock-test: Alt+, starts Settings with the dock off   PASS" \
	    || echo "nodock-test: Alt+, starts Settings with the dock off   FAIL"
	@test -s build/nodock.ppm && pnmtopng build/nodock.ppm > build/nodock.png 2>/dev/null && rm -f build/nodock.ppm && echo "wrote build/nodock.png" || true

# /tmp: written in a terminal, seen in Files. "mkdir /tmp/notes", "cp
# /etc/motd /tmp/notes", then "touch /README" (refused: read-only, so no
# third write). Files from the dock: down to tmp (after docs, etc, home,
# programs), Return, Return into notes: "/tmp/notes (1 items)".
# build/tmp.png is Files showing it beside the terminal.
TMP_TYPE := m k d i r spc slash t m p slash n o t e s ret \
            c p spc slash e t c slash m o t d spc slash t m p slash n o t e s ret \
            t o u c h spc slash shift-r shift-e shift-a shift-d shift-m shift-e ret
tmp-test: iso
	@rm -f build/tmp.ppm build/tmp.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   for key in $(TMP_TYPE); do echo "sendkey $$key"; sleep 0.12; done; sleep 1; \
	   echo "mouse_move -56 0"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   for key in down down down down down ret down ret; do echo "sendkey $$key"; sleep 0.6; done; sleep 1; \
	   echo "screendump build/tmp.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -aE "^tmp |^files      : /tmp|^terminal   : [$$] (mkdir|cp|touch)" $(OUT)/serial.log || echo "tmp-test: nothing"
	@test "$$(grep -ac '^tmp        : task [0-9]* wrote /tmp' $(OUT)/serial.log)" = 2 \
	    && grep -aq "^files      : /tmp/notes (1 items)" $(OUT)/serial.log \
	    && echo "tmp-test: written in the terminal, seen in Files      PASS" \
	    || echo "tmp-test: written in the terminal, seen in Files      FAIL"
	@test -s build/tmp.ppm && pnmtopng build/tmp.ppm > build/tmp.png 2>/dev/null && rm -f build/tmp.ppm && echo "wrote build/tmp.png" || true

# Verdigris failing usefully, in a terminal in /programs/c: `win --list`
# (what Verdigris has, from kernel32's export table), `win --why
# threads.exe` (every import it lacks, nothing run), `win threads.exe`
# (refused, with the same list), then `win null.exe` and `win illegal.exe`,
# which fault: each says where, as module + offset (build/winwhy.png).
WINWHY_CD := c d spc slash p r o g r a m s slash c ret
WINWHY_LIST := w i n spc minus minus l i s t ret
WINWHY_WHY := w i n spc minus minus w h y spc t h r e a d s dot e x e ret
WINWHY_REFUSED := w i n spc t h r e a d s dot e x e ret
WINWHY_NULL := w i n spc n u l l dot e x e ret
WINWHY_ILLEGAL := w i n spc i l l e g a l dot e x e ret
winwhy-test: iso
	@rm -f build/winwhy.ppm build/winwhy.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   for line in "$(WINWHY_CD)" "$(WINWHY_LIST)" "$(WINWHY_WHY)" "$(WINWHY_REFUSED)" "$(WINWHY_NULL)" "$(WINWHY_ILLEGAL)"; do \
	       for key in $$line; do echo "sendkey $$key"; sleep 0.12; done; sleep 3; \
	   done; \
	   echo "screendump build/winwhy.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 120 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -aE "^terminal   : win|^win-watch" $(OUT)/serial.log | cut -c1-150 || echo "winwhy-test: nothing"
	@grep -aqE "^terminal   : win --list: [1-9][0-9]* functions" $(OUT)/serial.log \
	    && test "$$(grep -acE '^terminal   : win: /programs/c/threads.exe: [1-9][0-9]* imports Verdigris does not have' $(OUT)/serial.log)" = 2 \
	    && ! grep -aq "^desktop    : /programs/c/threads.exe started" $(OUT)/serial.log \
	    && echo "winwhy-test: --list, --why and a refusal say what lacks PASS" \
	    || echo "winwhy-test: --list, --why and a refusal say what lacks FAIL"
	@grep -aqE "^win-watch  : null.exe: fault at null.exe\+0x[0-9a-f]+, writing 0x0" $(OUT)/serial.log \
	    && grep -aqE "^win-watch  : illegal.exe: fault at illegal.exe\+0x[0-9a-f]+[[:space:]]*$$" $(OUT)/serial.log \
	    && grep -aqE "^terminal   : win: illegal.exe faulted: illegal instruction" $(OUT)/serial.log \
	    && echo "winwhy-test: a fault says where, as module + offset    PASS" \
	    || echo "winwhy-test: a fault says where, as module + offset    FAIL"
	@test -s build/winwhy.ppm && pnmtopng build/winwhy.ppm > build/winwhy.png 2>/dev/null && rm -f build/winwhy.ppm && echo "wrote build/winwhy.png" || true

# The clipboard. In a terminal: "echo ab", Alt+C copies the line, Ctrl+C
# drops it, Alt+V twice types it back twice, Return runs "echo abecho ab".
# Then Settings, its Change passcode row: "1234" typed, Alt+C refused (a
# passcode field never copies out), Alt+V pastes "echoab" into it
# (build/clipboard.png): the clipboard still holds only the terminal's.
CLIPBOARD_TYPE := e c h o spc a b alt-c ctrl-c alt-v alt-v ret
clipboard-test: iso
	@rm -f build/clipboard.ppm build/clipboard.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   for key in $(CLIPBOARD_TYPE); do echo "sendkey $$key"; sleep 0.3; done; sleep 1; \
	   echo "mouse_move 56 0"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2.5; \
	   echo "mouse_move -144 -69"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 0.5; \
	   for key in 1 2 3 4 alt-c alt-v; do echo "sendkey $$key"; sleep 0.3; done; sleep 1; \
	   echo "screendump build/clipboard.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 60 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -aE "^clipboard|^terminal   : (\\$$|copied|pasted)|^settings   : (copy|pasted)" $(OUT)/serial.log || echo "clipboard-test: nothing"
	@grep -aqE "^terminal   : [$$] echo abecho ab[[:space:]]*$$" $(OUT)/serial.log \
	    && echo "clipboard-test: Alt+C, Alt+V in the terminal           PASS" \
	    || echo "clipboard-test: Alt+C, Alt+V in the terminal           FAIL"
	@grep -aq "^settings   : copy refused" $(OUT)/serial.log \
	    && grep -aq "^settings   : pasted 6 characters into the passcode field" $(OUT)/serial.log \
	    && test "$$(grep -ac '^clipboard  : holds' $(OUT)/serial.log)" = 1 \
	    && echo "clipboard-test: a passcode field pastes, never copies   PASS" \
	    || echo "clipboard-test: a passcode field pastes, never copies   FAIL"
	@test -s build/clipboard.ppm && pnmtopng build/clipboard.ppm > build/clipboard.png 2>/dev/null && rm -f build/clipboard.ppm && echo "wrote build/clipboard.png" || true

# Tab completes paths as well as command names: "cat /et", Tab (a folder:
# "/etc/", no space), "mo", Tab (a file: "/etc/motd "), Return. The line
# that ran is in the log, and build/complete.png shows the terminal.
COMPLETE_KEYS := c a t spc slash e t tab m o tab ret
complete-test: iso
	@rm -f build/complete.ppm build/complete.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   for key in $(COMPLETE_KEYS); do echo "sendkey $$key"; sleep 0.15; done; sleep 1; \
	   echo "screendump build/complete.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 60 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -a "^terminal   : \\$$" $(OUT)/serial.log || echo "complete-test: the terminal ran nothing"
	@grep -aqE "^terminal   : [$$] cat /etc/motd[[:space:]]*$$" $(OUT)/serial.log \
	    && echo "complete-test: Tab completed a folder, then a file      PASS" \
	    || echo "complete-test: Tab completed a folder, then a file      FAIL"
	@test -s build/complete.ppm && pnmtopng build/complete.ppm > build/complete.png 2>/dev/null && rm -f build/complete.ppm && echo "wrote build/complete.png" || true

# The wall clock comes from the CMOS RTC: QEMU's set to a fixed date,
# Pi Day 2027 at 21:26:53 UTC, a Sunday. The kernel reads it once at boot
# ("rtc : 2027-03-14 21:26:5x UTC"); the menu bar shows "Sun 14 Mar  21:2x"
# (build/rtc.png). The modes the chip can keep (BCD or binary, 12 or 24
# hour) are host-tested in theme/src/clock.rs: QEMU only offers one.
RTC_BASE := 2027-03-14T21:26:53
rtc-test: iso
	@rm -f build/rtc.ppm build/rtc.png
	@( sleep $(SHOT_DELAY); sleep 1; echo "screendump build/rtc.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 60 qemu-system-x86_64 $(QEMU_COMMON) -rtc base=$(RTC_BASE) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -a "^rtc " $(OUT)/serial.log || echo "rtc-test: the kernel said nothing about the clock"
	@grep -aqE "^rtc        : 2027-03-14 21:2[67]:[0-9][0-9] UTC" $(OUT)/serial.log \
	    && echo "rtc-test: the wall clock is the RTC's fixed date        PASS" \
	    || echo "rtc-test: the wall clock is the RTC's fixed date        FAIL"
	@test -s build/rtc.ppm && pnmtopng build/rtc.ppm > build/rtc.png 2>/dev/null && rm -f build/rtc.ppm && echo "wrote build/rtc.png" || true

# A terminal from the dock and one from the desktop menu's New Terminal
# (a second click on the dock's icon only brings the first forward): the
# second is shown as "Terminal 2". The menu lists both under Windows, in
# Alt+Tab's order, the front one marked (build/windowlist.png); Up wraps
# to the last row, the first terminal, and Return raises it. It exits; the
# next terminal takes the free number ("Terminal") and the other keeps
# "Terminal 2" (build/windowlist-after.png).
WINDOWLIST_MENU := echo "mouse_button 2"; sleep 0.2; echo "mouse_button 0"; sleep 1.5
windowlist-test: iso
	@rm -f build/windowlist*.ppm build/windowlist*.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   echo "mouse_move 250 -125"; sleep 0.2; echo "mouse_move 250 -125"; sleep 0.5; \
	   $(WINDOWLIST_MENU); echo "sendkey down"; sleep 0.3; echo "sendkey ret"; sleep 2; \
	   $(WINDOWLIST_MENU); echo "screendump build/windowlist.ppm"; sleep 1; \
	   echo "sendkey up"; sleep 0.3; echo "sendkey ret"; sleep 1.5; \
	   for key in e x i t ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 1.5; \
	   $(WINDOWLIST_MENU); echo "sendkey down"; sleep 0.3; echo "sendkey ret"; sleep 2; \
	   $(WINDOWLIST_MENU); echo "screendump build/windowlist-after.ppm"; sleep 1; \
	   echo "sendkey esc"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -aE "shown as|^menu       : picked|the menu brought|window [0-9]* closed" $(OUT)/serial.log || echo "windowlist-test: nothing"
	@test "$$(grep -ac 'is shown as "Terminal 2"' $(OUT)/serial.log)" = 1 \
	    && test "$$(grep -ac 'is shown as "Terminal"' $(OUT)/serial.log)" = 2 \
	    && echo "windowlist-test: a second terminal is Terminal 2, kept   PASS" \
	    || echo "windowlist-test: a second terminal is Terminal 2, kept   FAIL"
	@grep -aqE "^menu       : picked Terminal( - .*)?$$" $(OUT)/serial.log \
	    && grep -aq "^desktop    : the menu brought window [0-9]* forward" $(OUT)/serial.log \
	    && grep -aq "^desktop    : window [0-9]* closed" $(OUT)/serial.log \
	    && echo "windowlist-test: the menu lists windows; Return raises  PASS" \
	    || echo "windowlist-test: the menu lists windows; Return raises  FAIL"
	@for s in windowlist windowlist-after; do test -s build/$$s.ppm && pnmtopng build/$$s.ppm > build/$$s.png 2>/dev/null && rm -f build/$$s.ppm && echo "wrote build/$$s.png"; done; true

# A window fading shows no line under its title bar. The frame behind a
# titled window is the bar and one corner's radius more, reaching under
# the top of the body; a body half faded would show that edge through it.
# A copy of the ISO with animations at a twentieth of their speed
# (build/fade.iso), so the fades are seconds long: a terminal from the
# dock, a screenshot as it zooms in (build/fade-open.png, by eye), and
# once it has settled one as Alt+Q fades it out (build/fade.png), where
# it is still (motion.window_close = instant: the shrink would move the
# strip it measures): the first window is at (120, 90). scripts/rim.sh measures
# the steepest step down the body's margin under the bar; an edge there
# is tens of levels, smooth is a few.
FADE_ISO := build/fade.iso
RIM_MOST ?= 6
fade-test: iso
	@rm -rf build/fade_root build/fade_iso_root $(FADE_ISO) build/fade*.ppm build/fade*.png
	@cp -r root build/fade_root && printf '\nanimation_speed = 5\nmotion.window_close = instant\n' >> build/fade_root/etc/desktop.conf
	@cp -r $(ISO_ROOT) build/fade_iso_root
	@tar --format=ustar --sort=name --owner=0 --group=0 --numeric-owner \
	    --mtime=@0 --mode=u+rw,go+r,go-w -C build/fade_root -cf build/fade_iso_root/boot/files/root.tar .
	@LIMINE_DIR=$(LIMINE_DIR) bash scripts/seal-iso.sh build/fade_iso_root $(FADE_ISO)
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 0.35; \
	   echo "screendump build/fade-open.ppm"; sleep 8; \
	   echo "screendump build/fade-settled.ppm"; sleep 1; \
	   echo "sendkey alt-q"; sleep 0.8; \
	   echo "screendump build/fade.ppm"; sleep 5; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(subst $(ISO),$(FADE_ISO),$(QEMU_COMMON)) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -q "^theme      : read /etc/desktop.conf" $(OUT)/serial.log || echo "fade-test: the slowed desktop.conf was not read"
	@echo "fade-test: steepest step settled $$(scripts/rim.sh build/fade-settled.ppm 120 90), fading $$(scripts/rim.sh build/fade.ppm 120 90) (most $(RIM_MOST))"
	@grep -aq "desktop    : window .* closed" $(OUT)/serial.log \
	    && [ "$$(scripts/rim.sh build/fade.ppm 120 90 | cut -d' ' -f1 | cut -d. -f1)" -le $(RIM_MOST) ] \
	    && [ "$$(scripts/rim.sh build/fade-settled.ppm 120 90 | cut -d' ' -f1 | cut -d. -f1)" -le $(RIM_MOST) ] \
	    && echo "fade-test: no rim under the bar of a fading window    PASS" \
	    || echo "fade-test: no rim under the bar of a fading window    FAIL"
	@for shot in fade-open fade-settled fade; do test -s build/$$shot.ppm && pnmtopng build/$$shot.ppm > build/$$shot.png 2>/dev/null && rm -f build/$$shot.ppm; done; echo "wrote build/fade.png"

# Control Center's notifications card grows while it is open. A terminal
# sleeps, with two notifications queued behind the sleep; Control Center
# opens with none; they arrive, Control Center is told at once, and the
# card grows to show them well before its own 20 s look.
# build/grow-before.png and build/grow.png.
grow-test: iso
	@rm -f build/grow-before.ppm build/grow-before.png build/grow.ppm build/grow.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   for key in s l e e p spc 8 ret; do echo "sendkey $$key"; sleep 0.1; done; \
	   for key in n o t i f y spc l a t e spc o n e ret; do echo "sendkey $$key"; sleep 0.1; done; \
	   for key in n o t i f y spc l a t e spc t w o ret; do echo "sendkey $$key"; sleep 0.1; done; sleep 0.3; \
	   echo "mouse_move 280 -248"; sleep 0.2; echo "mouse_move 280 -248"; sleep 0.2; echo "mouse_move 280 -248"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "screendump build/grow-before.ppm"; sleep 6; \
	   echo "screendump build/grow.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^control |^notify " $(OUT)/serial.log || echo "grow-test: no Control Center"
	@grep -q "^control    : 0 recent notifications" $(OUT)/serial.log \
	    && echo "grow-test: Control Center opened with none             PASS" \
	    || echo "grow-test: Control Center opened with none             FAIL"
	@grep -q "^control    : the card resizes for 2 notification(s)" $(OUT)/serial.log \
	    && grep -q "^control    : now " $(OUT)/serial.log \
	    && echo "grow-test: and grew for the two that came after        PASS" \
	    || echo "grow-test: and grew for the two that came after        FAIL"
	@test "$$(grep -c '^control    : told of a new notification' $(OUT)/serial.log)" = 2 \
	    && echo "grow-test: told of each one as it came, not at 20 s    PASS" \
	    || echo "grow-test: told of each one as it came, not at 20 s    FAIL"
	@test -s build/grow-before.ppm && pnmtopng build/grow-before.ppm > build/grow-before.png 2>/dev/null && rm -f build/grow-before.ppm || true
	@test -s build/grow.ppm && pnmtopng build/grow.ppm > build/grow.png 2>/dev/null && rm -f build/grow.ppm && echo "wrote build/grow.png" || true

# Control Center from the keyboard: the clock opens it, arrows walk to
# the 24-Hour tile (build/keys.png), Return flips it, Escape closes.
keys-test: iso
	@rm -f build/keys.ppm build/keys.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move 280 -193"; sleep 0.2; echo "mouse_move 280 -193"; sleep 0.4; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   for key in down down down right; do echo "sendkey $$key"; sleep 0.3; done; sleep 0.5; \
	   echo "screendump build/keys.ppm"; sleep 1; \
	   echo "sendkey ret"; sleep 0.8; echo "sendkey esc"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^control " $(OUT)/serial.log || echo "keys-test: no Control Center"
	@grep "^control    : keyboard on" $(OUT)/serial.log | tail -1 | grep -q "24-Hour" \
	    && grep -q "^control    : 24-Hour turned" $(OUT)/serial.log \
	    && grep -q "^control    : closed from the keyboard" $(OUT)/serial.log \
	    && echo "keys-test: arrows, Return and Escape in Control Center PASS" \
	    || echo "keys-test: arrows, Return and Escape in Control Center FAIL"
	@test -s build/keys.ppm && pnmtopng build/keys.ppm > build/keys.png 2>/dev/null && rm -f build/keys.ppm && echo "wrote build/keys.png" || true

# Right-click the desktop: the menu opens at the pointer. Hover Next
# Wallpaper (build/menu.png, lit in the accent) and click it; then open
# the menu again and click outside it to close it (build/menu-after.png).
menu-test: iso
	@rm -f build/menu.ppm build/menu.png build/menu-after.ppm build/menu-after.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_button 2"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "mouse_move 40 80"; sleep 0.8; \
	   echo "screendump build/menu.ppm"; sleep 1; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "mouse_move -200 -100"; sleep 0.4; \
	   echo "mouse_button 2"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "mouse_move -150 0"; sleep 0.4; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.2; \
	   echo "screendump build/menu-after.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^menu |right click|popover closed" $(OUT)/serial.log || echo "menu-test: no menu"
	@test "$$(grep -c '^menu       : open' $(OUT)/serial.log)" = 2 \
	    && grep -q "^menu       : picked Next Wallpaper" $(OUT)/serial.log \
	    && grep -q "^menu       : closed" $(OUT)/serial.log \
	    && echo "menu-test: right-click menu picked, then closed      PASS" \
	    || echo "menu-test: right-click menu picked, then closed      FAIL"
	@test -s build/menu.ppm && pnmtopng build/menu.ppm > build/menu.png 2>/dev/null && rm -f build/menu.ppm && echo "wrote build/menu.png" || true
	@test -s build/menu-after.ppm && pnmtopng build/menu-after.ppm > build/menu-after.png 2>/dev/null && rm -f build/menu-after.ppm && echo "wrote build/menu-after.png" || true

# Frame timing: drag a terminal around for a few seconds with glass
# Regular, then Clear, then Off (Control Center's Glass tile from the
# keyboard). $(OUT)/serial.log has a "paint" line every two seconds of
# drawing; the "Glass turned" lines mark where each run starts.
DRAG_LOOP = for i in $$(seq 30); do echo "mouse_move 12 6"; sleep 0.04; done; \
	   for i in $$(seq 30); do echo "mouse_move -12 -6"; sleep 0.04; done
perf-test: iso
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   for step in 1 2 3; do echo "mouse_move -31 -218"; sleep 0.2; done; echo "mouse_move -1 -1"; sleep 0.5; \
	   for glass in regular clear off; do \
	     sleep 2.5; echo "mouse_button 1"; sleep 0.2; $(DRAG_LOOP); $(DRAG_LOOP); echo "mouse_button 0"; sleep 2.5; \
	     for step in 1 2 3 4; do echo "mouse_move 170 -22"; sleep 0.2; done; sleep 0.3; \
	     echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.2; \
	     for key in right right ret esc; do echo "sendkey $$key"; sleep 0.4; done; sleep 0.8; \
	     for step in 1 2 3 4; do echo "mouse_move -170 22"; sleep 0.2; done; \
	   done; echo quit ) \
	  | timeout --foreground 150 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^paint |Glass turned" $(OUT)/serial.log || echo "perf-test: no frames"

# Settings, then a terminal that types "quit Settings": the terminal holds
# no shell endpoint, and the window server's refuses the call, so Settings
# stays (build/shell.png).
shell-test: iso
	@rm -f build/shell.ppm build/shell.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move 28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "mouse_move -56 0"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   for key in q u i t spc shift-s e t t i n g s ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 1.5; \
	   echo "screendump build/shell.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "started|refused call|quit asked|\\$$ quit|window .* closed" $(OUT)/serial.log || echo "shell-test: nothing"
	@grep -q "refused call 77 from task" $(OUT)/serial.log \
	    && ! grep -q "quit asked" $(OUT)/serial.log \
	    && ! grep -q "^settings   : closed" $(OUT)/serial.log \
	    && echo "shell-test: the terminal could not quit Settings  PASS" \
	    || echo "shell-test: the terminal could not quit Settings  FAIL"
	@test -s build/shell.ppm && pnmtopng build/shell.ppm > build/shell.png 2>/dev/null && rm -f build/shell.ppm && echo "wrote build/shell.png" || true

# Sealing from ring 3: a terminal types `seal` and is refused, holding no
# sealer; then Alt+L, and the lock screen seals and opens a message with
# its own, through the secure core. Return unlocks.
seal-test: iso
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   for key in s e a l ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 1; \
	   echo "sendkey alt-l"; sleep 1.5; \
	   echo "sendkey ret"; sleep 1.2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "seal|^lock " $(OUT)/serial.log | grep -v "^seal  *:" || echo "seal-test: nothing"
	@grep -q "^terminal   : seal: refused (Empty)" $(OUT)/serial.log \
	    && echo "seal-test: the terminal holds no sealer and is refused PASS" \
	    || echo "seal-test: the terminal holds no sealer and is refused FAIL"
	@grep -q "^lock       : sealed and opened 23 bytes (51 sealed)" $(OUT)/serial.log \
	    && ! grep -q "^lock       : sealing:" $(OUT)/serial.log \
	    && echo "seal-test: the lock screen sealed and opened its own  PASS" \
	    || echo "seal-test: the lock screen sealed and opened its own  FAIL"

# A terminal and Files from the dock, then Alt+D: both go
# (build/show-desktop.png); Alt+D again brings both back.
show-desktop-test: iso
	@rm -f build/show-desktop.ppm build/show-desktop.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "mouse_move -56 0"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "sendkey alt-d"; sleep 1.2; \
	   echo "screendump build/show-desktop.ppm"; sleep 1; \
	   echo "sendkey alt-d"; sleep 1.2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "ShowDesktop|desktop    : .*(minimized|showing|back from)" $(OUT)/serial.log || echo "show-desktop-test: nothing"
	@grep -q "showing the desktop, 2 window" $(OUT)/serial.log \
	    && grep -q "2 window(s) back from the desktop" $(OUT)/serial.log \
	    && echo "show-desktop-test: Alt+D put both away and back  PASS" \
	    || echo "show-desktop-test: Alt+D put both away and back  FAIL"
	@test -s build/show-desktop.ppm && pnmtopng build/show-desktop.ppm > build/show-desktop.png 2>/dev/null && rm -f build/show-desktop.ppm && echo "wrote build/show-desktop.png" || true

# A terminal from the dock, then Alt+Left (build/tile.png), Alt+Right,
# Alt+Up and Alt+Down: left half, right half, the screen, and back.
tile-test: iso
	@rm -f build/tile.ppm build/tile.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   echo "sendkey alt-left"; sleep 1.2; \
	   echo "screendump build/tile.ppm"; sleep 1; \
	   for key in alt-right alt-up alt-down; do echo "sendkey $$key"; sleep 1.2; done; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "shortcut|snapped|zoomed|is now" $(OUT)/serial.log || echo "tile-test: nothing"
	@grep -q "snapped Left" $(OUT)/serial.log && grep -q "snapped Right" $(OUT)/serial.log \
	    && grep -q "snapped Fill" $(OUT)/serial.log \
	    && test "$$(grep 'is now' $(OUT)/serial.log | tail -1 | grep -o '[0-9]*x[0-9]*')" = "600x340" \
	    && echo "tile-test: Alt+arrows snapped, Alt+Down put it back PASS" \
	    || echo "tile-test: Alt+arrows snapped, Alt+Down put it back FAIL"
	@test -s build/tile.ppm && pnmtopng build/tile.ppm > build/tile.png 2>/dev/null && rm -f build/tile.ppm && echo "wrote build/tile.png" || true

# A terminal from the dock; two slow clicks on its title bar do nothing,
# then a double click zooms it (build/double-click.png).
double-click-test: iso
	@rm -f build/double-click.ppm build/double-click.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   for step in 1 2 3; do echo "mouse_move -31 -218"; sleep 0.2; done; echo "mouse_move -1 -1"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.05; echo "mouse_button 0"; sleep 0.8; \
	   echo "mouse_button 1"; sleep 0.05; echo "mouse_button 0"; sleep 1; \
	   echo "mouse_button 1"; sleep 0.05; echo "mouse_button 0"; sleep 0.1; \
	   echo "mouse_button 1"; sleep 0.05; echo "mouse_button 0"; sleep 1.5; \
	   echo "screendump build/double-click.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "on a title bar|double click|zoomed" $(OUT)/serial.log || echo "double-click-test: nothing"
	@test "$$(grep -c 'double click on a title bar' $(OUT)/serial.log)" -eq 1 \
	    && test "$$(grep -c 'desktop    : window .* zoomed' $(OUT)/serial.log)" -eq 1 \
	    && echo "double-click-test: only the quick pair zoomed     PASS" \
	    || echo "double-click-test: only the quick pair zoomed     FAIL"
	@test -s build/double-click.ppm && pnmtopng build/double-click.ppm > build/double-click.png 2>/dev/null && rm -f build/double-click.ppm && echo "wrote build/double-click.png" || true

# A terminal from the dock, then cd /etc: its title bar becomes
# "Terminal - /etc" (build/title.png).
title-test: iso
	@rm -f build/title.ppm build/title.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   for key in c d spc slash e t c ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 1.5; \
	   echo "screendump build/title.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "now says|^terminal   : \\$$ cd" $(OUT)/serial.log || echo "title-test: nothing"
	@grep -q "now says Terminal - /[[:space:]]*$$" $(OUT)/serial.log \
	    && grep -q "now says Terminal - /etc" $(OUT)/serial.log \
	    && echo "title-test: the title bar follows the terminal's folder PASS" \
	    || echo "title-test: the title bar follows the terminal's folder FAIL"
	@test -s build/title.ppm && pnmtopng build/title.ppm > build/title.png 2>/dev/null && rm -f build/title.ppm && echo "wrote build/title.png" || true

# Two terminals, the first in /etc; the Terminal icon's menu lists both
# by folder (build/dock-windows.png), and picking /etc brings it forward.
dock-windows-test: iso
	@rm -f build/dock-windows.ppm build/dock-windows.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 2; \
	   for key in c d spc slash e t c ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 1; \
	   for step in 1 2 3; do echo "mouse_move -147 -248"; sleep 0.2; done; sleep 0.3; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   for step in 1 2 3; do echo "mouse_move 147 248"; sleep 0.2; done; sleep 0.5; \
	   echo "mouse_button 2"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "screendump build/dock-windows.ppm"; sleep 1; \
	   echo "mouse_move 0 -149"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^menu |now says|brought window" $(OUT)/serial.log || echo "dock-windows-test: nothing"
	@grep -q "^menu       : picked /etc" $(OUT)/serial.log \
	    && grep -q "brought window .* forward" $(OUT)/serial.log \
	    && echo "dock-windows-test: the dock menu listed and raised a window PASS" \
	    || echo "dock-windows-test: the dock menu listed and raised a window FAIL"
	@test -s build/dock-windows.ppm && pnmtopng build/dock-windows.ppm > build/dock-windows.png 2>/dev/null && rm -f build/dock-windows.ppm && echo "wrote build/dock-windows.png" || true

# Two terminals from the dock, then a right click on its Terminal icon:
# the app's menu opens above it (build/dock-menu.png); Quit Terminal
# closes both windows.
dock-menu-test: iso
	@rm -f build/dock-menu.ppm build/dock-menu.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   for step in 1 2 3; do echo "mouse_move -147 -248"; sleep 0.2; done; sleep 0.3; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   for step in 1 2 3; do echo "mouse_move 147 248"; sleep 0.2; done; sleep 0.5; \
	   echo "mouse_button 2"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "screendump build/dock-menu.ppm"; sleep 1; \
	   echo "mouse_move 0 -53"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^menu |in the dock|quit asked|window .* closed|started Terminal" $(OUT)/serial.log || echo "dock-menu-test: nothing"
	@grep -q "^menu       : picked Quit Terminal" $(OUT)/serial.log \
	    && grep -q "quit asked 2 window" $(OUT)/serial.log \
	    && echo "dock-menu-test: Quit from the dock closed every terminal PASS" \
	    || echo "dock-menu-test: Quit from the dock closed every terminal FAIL"
	@test -s build/dock-menu.ppm && pnmtopng build/dock-menu.ppm > build/dock-menu.png 2>/dev/null && rm -f build/dock-menu.ppm && echo "wrote build/dock-menu.png" || true

# Open a terminal from the dock and drag its bottom-right corner 200 by 100
# pixels bigger, in four steps; then drag its top-left corner 60 by 40
# bigger, the window moving to keep its bottom right where it is.
# build/resize.png shows the result.
resize-test: iso
	@rm -f build/resize.ppm build/resize.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "mouse_move 104 -304"; sleep 0.5; echo "mouse_button 1"; sleep 0.3; \
	   for step in 1 2 3 4; do echo "mouse_move 50 25"; sleep 0.3; done; \
	   echo "mouse_button 0"; sleep 1; \
	   echo "mouse_move -400 -230"; sleep 0.3; echo "mouse_move -394 -233"; sleep 0.5; echo "mouse_button 1"; sleep 0.3; \
	   for step in 1 2; do echo "mouse_move -30 -20"; sleep 0.3; done; \
	   echo "mouse_button 0"; sleep 1; \
	   echo "screendump build/resize.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "is now|^terminal   : resized" $(OUT)/serial.log | tail -3 || true
	@grep -q "is now 800x440" $(OUT)/serial.log \
	    && echo "resize-test: dragged the corner to 800x440            PASS" \
	    || echo "resize-test: dragged the corner to 800x440            FAIL"
	@grep -q "is now 860x480" $(OUT)/serial.log \
	    && echo "resize-test: dragged the top left to 860x480          PASS" \
	    || echo "resize-test: dragged the top left to 860x480          FAIL"
	@test -s build/resize.ppm && pnmtopng build/resize.ppm > build/resize.png 2>/dev/null && rm -f build/resize.ppm && echo "wrote build/resize.png" || true

# Open a terminal and About from the dock, then work the windows from the
# keyboard: Alt+Tab to the terminal, Alt+M it away, Alt+comma for Settings,
# Alt+Q to close Settings, Alt+Tab to bring the terminal back.
shortcut-test: iso
	@rm -f build/shortcut.ppm build/shortcut.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "mouse_move 112 0"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   for key in alt-tab alt-m alt-comma; do echo "sendkey $$key"; sleep 1.5; done; \
	   echo "sendkey alt-q"; sleep 1.5; echo "sendkey alt-tab"; sleep 1.5; \
	   echo "screendump build/shortcut.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^(input|dock|desktop|settings) " $(OUT)/serial.log | grep -v "PASS\|pointer moved" || echo "shortcut-test: nothing from the desktop"
	@grep -q "minimized" $(OUT)/serial.log && grep -q "started Settings" $(OUT)/serial.log \
	    && grep -q "^settings   : closed" $(OUT)/serial.log && grep -q "restored" $(OUT)/serial.log \
	    && echo "shortcut-test: switch, minimize, settings, close        PASS" \
	    || echo "shortcut-test: switch, minimize, settings, close        FAIL"
	@test -s build/shortcut.ppm && pnmtopng build/shortcut.ppm > build/shortcut.png 2>/dev/null && rm -f build/shortcut.ppm && echo "wrote build/shortcut.png" || true

# The boot's clock-against-PIT self-check under host load: RUNS boots
# (20) with every CPU the container sees kept busy, and how many pass.
# A measurement, not one of the suite's tests: it loads the machine.
RUNS ?= 20
clock-load-test: iso
	@QEMU_FLAGS="$(QEMU_FLAGS)" RUNS=$(RUNS) OUT=$(OUT)/clock-load bash scripts/clock-load.sh

# Memory comes back: a terminal from the dock, `exit`, CHURN_ROUNDS times,
# and the free frames the kernel counts as each window opens (by then the
# last terminal's task has been reaped). The first half warms up: the heap
# grows, and under GPU=virtio the surface pool grows by a surface or three
# (a new window can open before the painter has had the driver forget the
# last one's). Over the second half the count must stay within
# FRAMES_SLACK: a leak of one frame a round fails it over fifteen rounds.
CHURN_ROUNDS ?= 30
FRAMES_SLACK ?= 8
FRAMES_HALF = $(shell echo $$(( $(CHURN_ROUNDS) / 2 )))
frames-test: iso
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   for round in $$(seq $(CHURN_ROUNDS)); do \
	       echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.2; \
	       for key in e x i t ret; do echo "sendkey $$key"; sleep 0.1; done; sleep 0.8; \
	   done; echo quit ) \
	  | timeout --foreground 240 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -ao "^frames     : [0-9]* free as window" $(OUT)/serial.log | awk '{print $$3}' > $(OUT)/frames-free.txt
	@n=$$(wc -l < $(OUT)/frames-free.txt); \
	 first=$$(sed -n 1p $(OUT)/frames-free.txt); half=$$(sed -n $(FRAMES_HALF)p $(OUT)/frames-free.txt); last=$$(tail -1 $(OUT)/frames-free.txt); \
	 echo "frames-test: $$n windows; free frames at the 1st $$first, the $(FRAMES_HALF)th $$half, the last $$last"; \
	 test "$$n" -ge $(CHURN_ROUNDS) && test -n "$$half" && test $$(( half - last )) -le $(FRAMES_SLACK) \
	    && echo "frames-test: free frames come back after every window  PASS" \
	    || echo "frames-test: free frames come back after every window  FAIL"

# Open a terminal from the dock and type exit in it, twenty times: more
# windows than there are surfaces, so it passes only if a closed window's
# surface goes to the next one.
churn-test: iso
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   for round in $$(seq 20); do \
	       echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.2; \
	       for key in e x i t ret; do echo "sendkey $$key"; sleep 0.1; done; sleep 0.8; \
	   done; \
	   echo "screendump build/churn.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 150 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@echo "churn-test: $$(grep -c 'dock       : started Terminal' $(OUT)/serial.log) started, $$(grep -c 'desktop    : window .* closed' $(OUT)/serial.log) closed"
	@test "$$(grep -c 'desktop    : window .* closed' $(OUT)/serial.log)" = 20 \
	    && echo "churn-test: twenty windows opened and closed           PASS" \
	    || echo "churn-test: twenty windows opened and closed           FAIL"
	@test -s build/churn.ppm && pnmtopng build/churn.ppm > build/churn.png 2>/dev/null && rm -f build/churn.ppm && echo "wrote build/churn.png" || true

# More windows at once than the renderer once had surfaces for (16, one
# the wallpaper's): twenty terminals, each opened from the desktop's menu
# (right-click a corner no window reaches, Down to New Terminal, Return),
# build/surfaces.png with all of them up, then Quit from the Terminal
# icon's menu (Up wraps round to Quit) closes every one.
surfaces-test: iso
	@rm -f build/surfaces.ppm build/surfaces.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move 250 -125"; sleep 0.2; echo "mouse_move 250 -125"; sleep 0.5; \
	   for window in $$(seq 20); do \
	       echo "mouse_button 2"; sleep 0.2; echo "mouse_button 0"; sleep 1.2; \
	       echo "sendkey down"; sleep 0.2; echo "sendkey ret"; sleep 1.6; \
	   done; \
	   echo "screendump build/surfaces.ppm"; sleep 2; \
	   echo "mouse_move -250 125"; sleep 0.2; echo "mouse_move -250 125"; sleep 0.2; \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 2"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "sendkey up"; sleep 0.2; echo "sendkey ret"; sleep 4; echo quit ) \
	  | timeout --foreground 180 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@echo "surfaces-test: at most $$(grep -ao 'opened, [0-9]* open' $(OUT)/serial.log | awk '{print $$2}' | sort -n | tail -1) windows open; $$(grep -ao 'quit asked [0-9]* window' $(OUT)/serial.log)"
	@! grep -aq "would not take the surface\|no window" $(OUT)/serial.log \
	    && grep -aq "quit asked 20 window" $(OUT)/serial.log \
	    && echo "surfaces-test: twenty terminals open at once             PASS" \
	    || echo "surfaces-test: twenty terminals open at once             FAIL"
	@test "$$(sed -n '/quit asked 20 window/,$$p' $(OUT)/serial.log | grep -ac 'desktop    : window .* closed')" -ge 20 \
	    && echo "surfaces-test: Quit closed all twenty                    PASS" \
	    || echo "surfaces-test: Quit closed all twenty                    FAIL"
	@test -s build/surfaces.ppm && pnmtopng build/surfaces.ppm > build/surfaces.png 2>/dev/null && rm -f build/surfaces.ppm && echo "wrote build/surfaces.png" || true

# USB: QEMU's xHCI controller with its keyboard and tablet (USB=1's
# devices), driven by QMP rather than the human monitor, since only QMP can
# send a tablet's absolute positions. `qmp` turns lines of the form
# `key a b`, `at X Y` (pixels on the 1280x800 screen, rounded up so the
# kernel's scaling lands on the same pixel), `click`, `shot FILE` and
# `wait S` into commands.
#
# The test types a line, then clicks the panel's terminal button with the
# tablet and types a command into the terminal it opens.
qmp = { echo '{"execute":"qmp_capabilities"}'; \
        while read -r verb a b; do case $$verb in \
          key) for k in $$a $$b; do echo "{\"execute\":\"send-key\",\"arguments\":{\"keys\":[$$(echo $$k | sed 's/-/ /g' | awk '{for(i=1;i<=NF;i++) printf "%s{\"type\":\"qcode\",\"data\":\"%s\"}", (i>1?",":""), $$i}')]}}"; sleep 0.15; done ;; \
          at) echo "{\"execute\":\"input-send-event\",\"arguments\":{\"events\":[{\"type\":\"abs\",\"data\":{\"axis\":\"x\",\"value\":$$(( (a * 32767 + 1278) / 1279 ))}},{\"type\":\"abs\",\"data\":{\"axis\":\"y\",\"value\":$$(( (b * 32767 + 798) / 799 ))}}]}}" ;; \
          click) for down in true false; do echo "{\"execute\":\"input-send-event\",\"arguments\":{\"events\":[{\"type\":\"btn\",\"data\":{\"down\":$$down,\"button\":\"left\"}}]}}"; sleep 0.2; done ;; \
          shot) echo "{\"execute\":\"screendump\",\"arguments\":{\"filename\":\"$$a\"}}" ;; \
          wait) sleep $$a ;; \
        esac; done; echo '{"execute":"quit"}'; }

usb-test: iso
	@rm -f build/usb.ppm build/usb.png
	@( echo "wait $(SHOT_DELAY)"; echo "key $(INPUT_KEYS)"; echo "wait 1"; \
	   echo "at 180 20"; echo "wait 0.5"; echo "click"; echo "wait 2"; \
	   echo "key e c h o spc u s b ret"; echo "wait 1"; \
	   echo "shot build/usb.ppm"; echo "wait 1" ) | $(qmp) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) $(usb_flags) \
	      -serial file:$(OUT)/serial.log -qmp stdio > /dev/null 2>&1 || true
	@grep -aE "^(usb|xhci) " $(OUT)/serial.log || echo "usb-test: nothing from USB"
	@grep -aq "^xhci       : controller up: reset, rings set, a no-op command answered" $(OUT)/serial.log \
	    && echo "usb-test: the controller is up and takes commands     PASS" \
	    || echo "usb-test: the controller is up and takes commands     FAIL"
	@grep -aqE "^xhci       : port [0-9]+: .*, a keyboard: " $(OUT)/serial.log \
	    && echo "usb-test: the keyboard is addressed and configured    PASS" \
	    || echo "usb-test: the keyboard is addressed and configured    FAIL"
	@grep -aqE "^xhci       : port [0-9]+: .*, a HID device: " $(OUT)/serial.log \
	    && echo "usb-test: the tablet is addressed and configured      PASS" \
	    || echo "usb-test: the tablet is addressed and configured      FAIL"
	@grep -aqE "^xhci       : slot [0-9]+: the first report, 8 bytes" $(OUT)/serial.log \
	    && grep -aq '^input      : line "Hi there"' $(OUT)/serial.log \
	    && echo "usb-test: typing on the USB keyboard reaches the desk PASS" \
	    || echo "usb-test: typing on the USB keyboard reaches the desk FAIL"
	@grep -aqE "^xhci       : slot [0-9]+: reading a tablet's reports" $(OUT)/serial.log \
	    && grep -aq "^input      : click at (180, 20) on a window" $(OUT)/serial.log \
	    && echo "usb-test: the tablet clicks where it was put         PASS" \
	    || echo "usb-test: the tablet clicks where it was put         FAIL"
	@grep -aq "^panel      : started a terminal" $(OUT)/serial.log \
	    && grep -aq '^terminal   : \$$ echo usb' $(OUT)/serial.log \
	    && echo "usb-test: ...opening a terminal that takes a command PASS" \
	    || echo "usb-test: ...opening a terminal that takes a command FAIL"
	@test -s build/usb.ppm && pnmtopng build/usb.ppm > build/usb.png 2>/dev/null && rm -f build/usb.ppm && echo "wrote build/usb.png" || true

# Open Settings from the dock and change the look three times while it runs:
# Light, the Dunes wallpaper, a blue accent. build/settings.png shows the
# result.
settings-test: iso
	@rm -f build/settings.ppm build/settings.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move 28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   echo "mouse_move -80 -515"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   echo "mouse_move -52 114"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   echo "mouse_move -218 -76"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   echo "mouse_move 406 477"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   echo "screendump build/settings.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^(input|dock|desktop|settings|theme) " $(OUT)/serial.log | grep -v PASS || echo "settings-test: nothing from the desktop"
	@test "$$(grep -c '^theme      : changed' $(OUT)/serial.log)" = 3 \
	    && echo "settings-test: the look changed three times           PASS" \
	    || echo "settings-test: the look changed three times           FAIL"
	@test -s build/settings.ppm && pnmtopng build/settings.ppm > build/settings.png 2>/dev/null && rm -f build/settings.ppm && echo "wrote build/settings.png" || true

# Start a terminal from the dock, minimize it with its yellow button, bring
# it back from the dock, then zoom it with its green one. build/minimize.png
# shows it centred.
minimize-test: iso
	@rm -f build/minimize.ppm build/minimize.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   echo "mouse_move -452 -654"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 1; \
	   echo "mouse_move 452 654"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 1; \
	   echo "mouse_move -432 -654"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 1.5; \
	   echo "mouse_move 300 200"; sleep 0.5; \
	   echo "screendump build/minimize.ppm"; sleep 2; \
	   echo "mouse_move -412 -250"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 1.5; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^(input|dock|desktop) " $(OUT)/serial.log | grep -v PASS || echo "minimize-test: nothing from the desktop"
	@grep -q "minimized" $(OUT)/serial.log && grep -q "restored" $(OUT)/serial.log && grep -q "zoomed" $(OUT)/serial.log \
	    && grep -q "is now 1264x640" $(OUT)/serial.log && grep -q "is now 600x340" $(OUT)/serial.log \
	    && echo "minimize-test: minimized, restored and zoomed          PASS" \
	    || echo "minimize-test: minimized, restored and zoomed          FAIL"
	@test -s build/minimize.ppm && pnmtopng build/minimize.ppm > build/minimize.png 2>/dev/null && rm -f build/minimize.ppm && echo "wrote build/minimize.png" || true

# Boot, start a terminal from the dock's first icon, then click the second.
# build/dock.png shows the dock with the terminal's running dot under it.
dock-test: iso
	@rm -f build/dock.ppm build/dock.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   echo "mouse_move 56 0"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 0.3; \
	   echo "screendump build/dock.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^(input|dock|terminal|desktop) " $(OUT)/serial.log | grep -v PASS || echo "dock-test: nothing from the desktop"
	@grep -q "dock       : started Terminal" $(OUT)/serial.log \
	    && echo "dock-test: the dock started a terminal                    PASS" \
	    || echo "dock-test: the dock started a terminal                    FAIL"
	@test -s build/dock.ppm && pnmtopng build/dock.ppm > build/dock.png 2>/dev/null && rm -f build/dock.ppm && echo "wrote build/dock.png" || true

# Boot and rest the pointer on the dock's Terminal icon: it grows, its
# neighbours a little, the dock widens, and a click on it still starts a
# terminal. build/magnify.png shows it grown.
magnify-test: iso
	@rm -f build/magnify.ppm build/magnify.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 1.2; \
	   echo "screendump build/magnify.ppm"; sleep 1; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^dock " $(OUT)/serial.log | grep -v PASS || echo "magnify-test: nothing from the dock"
	@grep -q "dock       : Terminal grows to 67 px" $(OUT)/serial.log \
	    && echo "magnify-test: the icon under the pointer grows            PASS" \
	    || echo "magnify-test: the icon under the pointer grows            FAIL"
	@grep -q "dock       : started Terminal" $(OUT)/serial.log \
	    && echo "magnify-test: and a click on it still starts it           PASS" \
	    || echo "magnify-test: and a click on it still starts it           FAIL"
	@test -s build/magnify.ppm && pnmtopng build/magnify.ppm > build/magnify.png 2>/dev/null && rm -f build/magnify.ppm && echo "wrote build/magnify.png" || true

# Open Settings from the dock, set Magnify to Large, then rest on the dock's
# Terminal icon: it grows to 170% now, 81 px. build/magnify-large.png.
magnify-setting-test: iso
	@rm -f build/magnify-large.ppm build/magnify-large.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move 28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   echo "mouse_move -29 -250"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   echo "mouse_move -27 250"; sleep 1.2; \
	   echo "screendump build/magnify-large.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^(dock|theme) " $(OUT)/serial.log | grep -v PASS || echo "magnify-setting-test: nothing from the desktop"
	@grep -q "^theme      : changed" $(OUT)/serial.log \
	    && echo "magnify-setting-test: Settings changed the look         PASS" \
	    || echo "magnify-setting-test: Settings changed the look         FAIL"
	@grep -q "dock       : Terminal grows to 81 px" $(OUT)/serial.log \
	    && echo "magnify-setting-test: and the dock now grows to 170%     PASS" \
	    || echo "magnify-setting-test: and the dock now grows to 170%     FAIL"
	@test -s build/magnify-large.ppm && pnmtopng build/magnify-large.ppm > build/magnify-large.png 2>/dev/null && rm -f build/magnify-large.ppm && echo "wrote build/magnify-large.png" || true

# Settings survive a reboot. Boot with a fresh disk, open Settings from the
# dock and pick Light; then boot again with the same disk and touch
# nothing: the desktop comes up light. build/store.png is the second boot.
STORE_TEST_IMG := build/store-test.img
store-test: iso
	@rm -f $(STORE_TEST_IMG) build/store.ppm build/store.png && truncate -s 1M $(STORE_TEST_IMG)
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move 28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   echo "mouse_move -40 -258"; sleep 0.2; echo "mouse_move -41 -258"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) $(call store_flags,$(STORE_TEST_IMG)) \
	      -serial file:build/store-first.log -monitor stdio > /dev/null 2>&1 || true
	@( sleep $(SHOT_DELAY); sleep 1; \
	   echo "screendump build/store.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) $(call store_flags,$(STORE_TEST_IMG)) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -hE "^(store|theme) " build/store-first.log $(OUT)/serial.log | grep -v PASS || echo "store-test: nothing from the store"
	@grep -q "^store      : the disk keeps no theme yet" build/store-first.log \
	    && echo "store-test: a fresh disk keeps no theme                PASS" \
	    || echo "store-test: a fresh disk keeps no theme                FAIL"
	@grep -q "^store      : kept the theme on the disk" build/store-first.log \
	    && echo "store-test: picking Light keeps it on the disk         PASS" \
	    || echo "store-test: picking Light keeps it on the disk         FAIL"
	@grep -q "^store      : read the theme kept on the disk (light)" $(OUT)/serial.log \
	    && echo "store-test: and the next boot comes up light           PASS" \
	    || echo "store-test: and the next boot comes up light           FAIL"
	@grep -q "the disk's driver holds its device, its memory, and nothing else[[:space:]]*PASS" $(OUT)/serial.log \
	    && echo "store-test: the driver holds only its device           PASS" \
	    || echo "store-test: the driver holds only its device           FAIL"
	@test -s build/store.ppm && pnmtopng build/store.ppm > build/store.png 2>/dev/null && rm -f build/store.ppm && echo "wrote build/store.png" || true

# The vault (corrode_vault, kernel/src/vault.rs): the root directory
# sealed on the disk under the passcode, and a boot medium without it.
#
#   ./corrode vault-disk VAULT_PASSCODE=2468   seal root/ into build/vault.img
#   ./corrode run-vault                        boot it: the lock screen first
#
# vault-iso is the ISO's tree less boot/files/root.tar, sealed again by
# scripts/seal-iso.sh, so Limine still checks every file it loads.
VAULT_ISO := build/vault.iso
VAULT_IMG ?= build/vault.img
VAULT_PASSCODE ?=
vault-iso: iso
	@rm -rf build/vault_iso_root $(VAULT_ISO) && cp -r $(ISO_ROOT) build/vault_iso_root
	@rm -f build/vault_iso_root/boot/files/root.tar
	@sed -i '/boot():\/boot\/files\/root.tar/d' build/vault_iso_root/boot/limine/limine.conf
	@LIMINE_DIR=$(LIMINE_DIR) bash scripts/seal-iso.sh build/vault_iso_root $(VAULT_ISO)
	@rm -rf build/vault_iso_root
	@echo "built $(VAULT_ISO): the kernel and programs, no files"

vault-disk: $(ROOT_TAR)
	@test -n "$(VAULT_PASSCODE)" || { echo "vault-disk: give VAULT_PASSCODE=<4 to 32 characters>"; exit 1; }
	@VAULT_TAR=$(CURDIR)/$(ROOT_TAR) VAULT_DISK=$(abspath $(VAULT_IMG)) VAULT_PASSCODE=$(VAULT_PASSCODE) \
	    cargo test -q --release -p corrode-vault --target $(HOST_TARGET) seal_the_root \
	    -- --ignored --nocapture 2>&1 | grep '^vault-disk' \
	    || { echo "vault-disk: could not seal $(ROOT_TAR)"; exit 1; }

run-vault: vault-iso
	@test -f $(VAULT_IMG) || { echo "run-vault: no $(VAULT_IMG); make one with vault-disk"; exit 1; }
	qemu-system-x86_64 $(subst $(ISO),$(VAULT_ISO),$(QEMU_FLAGS)) $(call store_flags,$(VAULT_IMG))

# A fresh vault sealed with Rust4ever -- letters, a capital, a digit -- and
# booted from the vault ISO. The lock screen must be up at boot with no
# files given to anyone; 1111 is refused; Rust4ever, typed with Shift for
# the R, opens it, and a terminal from the dock then has files
# (build/vault-locked.png at boot, build/vault.png after). A second boot of
# a copy with one sealed byte changed: Rust4ever opens nothing.
VAULT_TEST_IMG := build/vault-test.img
VAULT_TEST_KEYS := shift-r u s t 4 e v e r ret
vault-test: vault-iso
	@rm -f $(VAULT_TEST_IMG) build/vault-bad.img build/vault*.ppm build/vault*.png build/vault-*.log
	@$(MAKE) -s vault-disk VAULT_IMG=$(VAULT_TEST_IMG) VAULT_PASSCODE=Rust4ever
	@cp $(VAULT_TEST_IMG) build/vault-bad.img && printf '\x5a' \
	    | dd of=build/vault-bad.img bs=1 seek=$$((4096 + 512 + 700)) conv=notrunc status=none
	@( sleep $(SHOT_DELAY); sleep 1; echo "screendump build/vault-locked.ppm"; sleep 0.5; \
	   for key in 1 1 1 1 ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 2; \
	   for key in $(VAULT_TEST_KEYS); do echo "sendkey $$key"; sleep 0.15; done; sleep 3; \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 3; \
	   echo "screendump build/vault.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(subst $(ISO),$(VAULT_ISO),$(QEMU_COMMON)) \
	      $(call store_flags,$(VAULT_TEST_IMG)) -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@( sleep $(SHOT_DELAY); sleep 1; \
	   for key in $(VAULT_TEST_KEYS); do echo "sendkey $$key"; sleep 0.15; done; sleep 3; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(subst $(ISO),$(VAULT_ISO),$(QEMU_COMMON)) \
	      $(call store_flags,build/vault-bad.img) -serial file:build/vault-bad.log -monitor stdio > /dev/null 2>&1 || true
	@grep -ahE "^(vault|files|lock) " $(OUT)/serial.log | grep -v PASS || echo "vault-test: nothing from the vault"
	@! grep -aq "Loading module .boot():/boot/files/root.tar" $(OUT)/serial.log \
	    && echo "vault-test: the boot medium carries no files          PASS" \
	    || echo "vault-test: the boot medium carries no files          FAIL"
	@grep -aq "^vault      : the root directory is sealed on the disk" $(OUT)/serial.log \
	    && grep -aq "^files      : sealed on the disk until the passcode is given" $(OUT)/serial.log \
	    && grep -aq "^lock " $(OUT)/serial.log \
	    && echo "vault-test: sealed at boot, lock screen up, no files  PASS" \
	    || echo "vault-test: sealed at boot, lock screen up, no files  FAIL"
	@awk '/^desktop    : a wrong passcode/ {wrong = 1} /^vault      : opened/ {exit !wrong} END {if (!wrong) exit 1}' $(OUT)/serial.log \
	    && echo "vault-test: a wrong passcode is refused first         PASS" \
	    || echo "vault-test: a wrong passcode is refused first         FAIL"
	@grep -aq "^vault      : opened" $(OUT)/serial.log \
	    && grep -aq "give the launcher the terminal's files[[:space:]]*PASS" $(OUT)/serial.log \
	    && grep -aq "^terminal   : [0-9]* files and directories" $(OUT)/serial.log \
	    && echo "vault-test: the right one opens it; files reach apps  PASS" \
	    || echo "vault-test: the right one opens it; files reach apps  FAIL"
	@grep -aq "^desktop    : a wrong passcode" build/vault-bad.log \
	    && ! grep -aq "^vault      : opened" build/vault-bad.log \
	    && echo "vault-test: one byte changed on disk: nothing opens   PASS" \
	    || echo "vault-test: one byte changed on disk: nothing opens   FAIL"
	@test $$(grep -a "^vault " $(OUT)/serial.log | grep -ac "PASS") -eq 4 \
	    && ! grep -a "^vault " $(OUT)/serial.log | grep -aq "FAIL" \
	    && echo "vault-test: the kernel's four vault checks pass       PASS" \
	    || echo "vault-test: the kernel's four vault checks pass       FAIL"
	@for shot in vault-locked vault; do \
	    test -s build/$$shot.ppm && pnmtopng build/$$shot.ppm > build/$$shot.png 2>/dev/null && rm -f build/$$shot.ppm; \
	done; true

# Changing the vault's passcode in Settings. A vault sealed with
# Rust4ever, opened; Settings from the dock; its Passcode row clicked;
# Rust4ever, then Corrode5 twice. build/rekey-settings.png shows the row
# asking, build/rekey.png the answer. The next boot: Rust4ever is refused,
# Corrode5 opens the vault and a terminal has files.
REKEY_IMG := build/rekey-test.img
rekey-test: vault-iso
	@rm -f $(REKEY_IMG) build/rekey*.ppm build/rekey*.png build/rekey-*.log
	@$(MAKE) -s vault-disk VAULT_IMG=$(REKEY_IMG) VAULT_PASSCODE=Rust4ever
	@( sleep $(SHOT_DELAY); sleep 1; \
	   for key in $(VAULT_TEST_KEYS); do echo "sendkey $$key"; sleep 0.15; done; sleep 3; \
	   echo "mouse_move 28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2.5; \
	   echo "mouse_move -184 -105"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 0.5; \
	   for key in $(VAULT_TEST_KEYS); do echo "sendkey $$key"; sleep 0.15; done; sleep 1.5; \
	   echo "screendump build/rekey-settings.ppm"; sleep 0.5; \
	   for key in shift-c o r r o d e 5 ret shift-c o r r o d e 5 ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 4; \
	   echo "screendump build/rekey.ppm"; sleep 0.5; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(subst $(ISO),$(VAULT_ISO),$(QEMU_COMMON)) \
	      $(call store_flags,$(REKEY_IMG)) -serial file:build/rekey-first.log -monitor stdio > /dev/null 2>&1 || true
	@( sleep $(SHOT_DELAY); sleep 1; \
	   for key in $(VAULT_TEST_KEYS); do echo "sendkey $$key"; sleep 0.15; done; sleep 2; \
	   for key in shift-c o r r o d e 5 ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 3; \
	   echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 3; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(subst $(ISO),$(VAULT_ISO),$(QEMU_COMMON)) \
	      $(call store_flags,$(REKEY_IMG)) -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -ahE "^(vault|settings|desktop) " build/rekey-first.log $(OUT)/serial.log | grep -v PASS || echo "rekey-test: nothing"
	@grep -aq "^vault      : sealed again under the new passcode" build/rekey-first.log \
	    && grep -aq "^settings   : the passcode changed" build/rekey-first.log \
	    && echo "rekey-test: Settings changed it, the old one first    PASS" \
	    || echo "rekey-test: Settings changed it, the old one first    FAIL"
	@awk '/^desktop    : a wrong passcode/ {wrong = 1} /^vault      : opened/ {exit !wrong} END {if (!wrong) exit 1}' $(OUT)/serial.log \
	    && echo "rekey-test: next boot, the old passcode is refused    PASS" \
	    || echo "rekey-test: next boot, the old passcode is refused    FAIL"
	@grep -aq "^vault      : opened" $(OUT)/serial.log \
	    && grep -aq "^terminal   : [0-9]* files and directories" $(OUT)/serial.log \
	    && echo "rekey-test: and the new one opens the files           PASS" \
	    || echo "rekey-test: and the new one opens the files           FAIL"
	@for shot in rekey-settings rekey; do \
	    test -s build/$$shot.ppm && pnmtopng build/$$shot.ppm > build/$$shot.png 2>/dev/null && rm -f build/$$shot.ppm; \
	done; true

# A passcode in the clear in desktop.conf, rewritten as a salted hash, in
# place; the rest of the file is kept as it was. PASSCODE_CONF names
# another file.
PASSCODE_CONF ?= $(CURDIR)/root/etc/desktop.conf
passcode-hash:
	@PASSCODE_CONF=$(PASSCODE_CONF) cargo test -q --release -p corrode-theme \
	    --target $(HOST_TARGET) hash_the_passcode -- --ignored --nocapture 2>&1 | grep '^passcode-hash'

# The lock screen with a passcode. A copy of the ISO whose desktop.conf
# has `passcode = 2468` (build/passcode.iso; the real one is untouched),
# hashed by passcode-hash first unless PASSCODE_FORM=plain.
# Lock with Alt+L; a wrong code is refused, the right one unlocks. Lock
# again: three wrong in a row and even the right one is refused for a
# while. build/passcode-dots.png shows two digits typed, build/passcode.png
# the wait.
PASS_ISO := build/passcode.iso
passcode-test: iso
	@rm -rf build/pass_root build/pass_iso_root $(PASS_ISO) build/passcode.ppm build/passcode.png build/passcode-dots.ppm build/passcode-dots.png
	@cp -r root build/pass_root && printf '\npasscode = 2468\n' >> build/pass_root/etc/desktop.conf
	@if [ "$(PASSCODE_FORM)" != plain ]; then $(MAKE) -s passcode-hash PASSCODE_CONF=$(CURDIR)/build/pass_root/etc/desktop.conf; fi
	@cp -r $(ISO_ROOT) build/pass_iso_root
	@tar --format=ustar --sort=name --owner=0 --group=0 --numeric-owner \
	    --mtime=@0 --mode=u+rw,go+r,go-w -C build/pass_root -cf build/pass_iso_root/boot/files/root.tar .
	@LIMINE_DIR=$(LIMINE_DIR) bash scripts/seal-iso.sh build/pass_iso_root $(PASS_ISO)
	@( sleep $(SHOT_DELAY); \
	   echo "sendkey alt-l"; sleep 1.5; \
	   echo "sendkey ret"; sleep 0.3; \
	   for key in 1 1 1 1 ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 0.5; \
	   echo "sendkey 2"; sleep 0.15; echo "sendkey 4"; sleep 0.5; \
	   echo "screendump build/passcode-dots.ppm"; sleep 1; \
	   echo "sendkey backspace"; sleep 0.15; echo "sendkey backspace"; sleep 0.15; \
	   for key in 2 4 6 8 ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 1.5; \
	   echo "sendkey alt-l"; sleep 1.5; \
	   for round in 1 2 3; do for key in 1 1 1 1 ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 0.3; done; \
	   for key in 2 4 6 8 ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 0.8; \
	   echo "screendump build/passcode.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(subst $(ISO),$(PASS_ISO),$(QEMU_COMMON)) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^lock |passcode" $(OUT)/serial.log || echo "passcode-test: no lock screen"
	@grep -q "^theme      : read /etc/desktop.conf, with a lock screen passcode" $(OUT)/serial.log \
	    && echo "passcode-test: the passcode is read                     PASS" \
	    || echo "passcode-test: the passcode is read                     FAIL"
	@if [ "$(PASSCODE_FORM)" = plain ]; then want='in the clear'; else want=hashed; fi; \
	    ! grep -q '^passcode = 2468' build/pass_root/etc/desktop.conf || [ "$(PASSCODE_FORM)" = plain ] \
	    && grep -q "with a lock screen passcode ($$want" $(OUT)/serial.log \
	    && printf 'passcode-test: %-41sPASS\n' "read $$want, kept as a hash" \
	    || printf 'passcode-test: %-41sFAIL\n' "read $$want, kept as a hash"
	@test "$$(grep -c '^lock       : wrong passcode' $(OUT)/serial.log)" = 4 \
	    && echo "passcode-test: four wrong codes are refused             PASS" \
	    || echo "passcode-test: four wrong codes are refused             FAIL"
	@test "$$(grep -c '^lock       : unlocked' $(OUT)/serial.log)" = 1 \
	    && echo "passcode-test: the right one unlocks, once              PASS" \
	    || echo "passcode-test: the right one unlocks, once              FAIL"
	@grep -q "^lock       : too many tries" $(OUT)/serial.log \
	    && echo "passcode-test: after three wrong, even it must wait     PASS" \
	    || echo "passcode-test: after three wrong, even it must wait     FAIL"
	@test -s build/passcode-dots.ppm && pnmtopng build/passcode-dots.ppm > build/passcode-dots.png 2>/dev/null && rm -f build/passcode-dots.ppm || true
	@test -s build/passcode.ppm && pnmtopng build/passcode.ppm > build/passcode.png 2>/dev/null && rm -f build/passcode.ppm && echo "wrote build/passcode.png" || true

# Boot, open two terminals from the panel's button, close the one on top
# with its title bar's close button and the other by typing exit. Both
# windows should go; build/close.png shows the desktop they leave.
close-test: iso
	@rm -f build/close.ppm build/close.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move -230 -190"; sleep 0.2; echo "mouse_move -230 -190"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   echo "mouse_move 0 120"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 1.5; \
	   echo "mouse_move 220 160"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 0.5; \
	   for key in e x i t ret; do echo "sendkey $$key"; sleep 0.15; done; sleep 1.5; \
	   echo "screendump build/close.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^(input|panel|terminal|desktop) " $(OUT)/serial.log || echo "close-test: nothing from the desktop"
	@test "$$(grep -c 'window .* closed' $(OUT)/serial.log)" = 2 \
	    && echo "close-test: both windows closed                             PASS" \
	    || echo "close-test: both windows closed                             FAIL"
	@test -s build/close.ppm && pnmtopng build/close.ppm > build/close.png 2>/dev/null && rm -f build/close.ppm && echo "wrote build/close.png" || true

# Boot, open the terminal from the panel's button (the moves add up to the
# button from where the pointer starts), and use its prompt: Tab to
# complete, arrows to edit mid-line and to recall history, Ctrl+U to throw a
# line away, and a pipe that reads one of the files from root/.
# build/terminal.png shows what it made of it.
# Windows programs from the terminal (`win`): reader.exe by its full path;
# again from its folder, by a relative one; and a file that is not a
# program. Run from its folder it sees that folder alone, so of all it
# looks for, only itself is there. build/win.png is the terminal after.
WIN_KEYS := w i n spc slash p r o g r a m s slash r e a d e r slash r e a d e r dot e x e \
            spc o n e spc shift-apostrophe t w o spc t h r e e shift-apostrophe ret
WIN_AGAIN_KEYS := c d spc slash p r o g r a m s slash r e a d e r ret \
                  w i n spc r e a d e r dot e x e ret
WIN_BAD_KEYS := w i n spc slash e t c slash m o t d ret
WIN_SPIN_KEYS := w i n spc slash p r o g r a m s slash s p i n slash s p i n dot e x e ret
# dir.exe, compiled: its whole folder (C:\, a root, so no . or ..), then a
# pattern nothing matches.
WIN_DIR_KEYS := w i n spc slash p r o g r a m s slash d i r slash d i r dot e x e ret
WIN_DIR_NONE_KEYS := up spc x shift-8 dot t x t ret
# fault.exe, which reads address 0.
WIN_FAULT_KEYS := w i n spc slash p r o g r a m s slash f a u l t slash f a u l t dot e x e ret
# hello.exe, a C program compiled by mingw-w64's gcc (verdigris/c/hello.c):
# through msvcrt.dll's start-up, with arguments, then without.
WIN_C_KEYS := w i n spc slash p r o g r a m s slash c slash h e l l o dot e x e \
              spc o n e spc shift-apostrophe t w o spc t h r e e shift-apostrophe ret
WIN_C_BARE_KEYS := w i n spc slash p r o g r a m s slash c slash h e l l o dot e x e ret
# The corpus (verdigris/c): args.exe with arguments that take Windows'
# whole quoting rule (an empty one, a backslash before a quote, one at the
# end, quotes inside), typed with the shell's single quotes:
#   win /programs/c/args.exe plain 'two words' '' 'a\"b' 'C:\dir name\' 'say "hi"' 7
WIN_ARGS_KEYS := w i n spc slash p r o g r a m s slash c slash a r g s dot e x e spc p l a i n spc apostrophe t w o spc w o r d s apostrophe \
                 spc apostrophe apostrophe spc apostrophe a backslash shift-apostrophe b apostrophe \
                 spc apostrophe shift-c shift-semicolon backslash d i r spc n a m e backslash apostrophe \
                 spc apostrophe s a y spc shift-apostrophe h i shift-apostrophe apostrophe spc 7 ret
WIN_CORPUS_KEYS := $(foreach p,args printf heap files strings stdout bigstack,w i n spc slash p r o g r a m s slash c slash $(shell echo $(p) | sed 's/./& /g') dot e x e ret)
# Frames a `win` run may keep once the next one has started: none. Its
# tasks are given back, and so is the memory it and its view shared.
WIN_RUN_FRAMES ?= 0
# A Windows program with a window (verdigris/c/window.c, GUI subsystem):
# `win` it from the terminal, type at it, click in it, move the pointer
# over it, then click its close button. build/window.png is the desktop
# with its window, as it was before the close.
WINDOW_KEYS := w i n spc slash p r o g r a m s slash c slash w i n d o w dot e x e ret
# To the screen's top left corner and then to a place: the window opens at
# 160,126 with its client area from 160,154.
WINDOW_HOME := for n in 1 2 3 4 5 6 7 8; do echo "mouse_move -250 -150"; sleep 0.1; done
window-test: iso
	@rm -f build/window.ppm build/window.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move 120 -80"; sleep 0.2; \
	   echo "mouse_move -250 -150"; sleep 0.2; echo "mouse_move -250 -150"; sleep 0.2; \
	   echo "mouse_move -80 0"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   for key in $(WINDOW_KEYS); do echo "sendkey $$key"; sleep 0.12; done; sleep 5; \
	   for key in a b spc; do echo "sendkey $$key"; sleep 0.2; done; sleep 0.5; \
	   $(WINDOW_HOME); echo "mouse_move 300 300"; sleep 0.3; echo "mouse_move 4 4"; sleep 0.3; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 1.5; \
	   echo "screendump build/window.ppm"; sleep 1; \
	   $(WINDOW_HOME); echo "mouse_move 180 139"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.2; echo "mouse_button 0"; sleep 3; echo quit ) \
	  | timeout --foreground 180 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:build/serial.log -monitor stdio > /dev/null 2>&1 || true
	@tr -d '\r' < build/serial.log > build/window-lines.log
	@grep -a "^window.exe \|^terminal   : win\|may not title" build/window-lines.log | cut -c1-160
	@grep -aqxF "terminal   : win: window.exe opened a window after 0 lines" build/window-lines.log \
	    && grep -aqxF "window.exe : window.exe: setup 10 of 10 checks passed" build/window-lines.log \
	    && echo "window-test: a GUI program opens a window, the terminal goes on PASS" \
	    || echo "window-test: a GUI program opens a window, the terminal goes on FAIL"
	@grep -aqxF "window.exe : window.exe: WM_SIZE 420 x 320" build/window-lines.log \
	    && grep -aqxF "window.exe : window.exe: WM_PAINT 1" build/window-lines.log \
	    && grep -aqxF "window.exe : window.exe: tick 3" build/window-lines.log \
	    && echo "window-test: it is sized, painted and its timer ticks     PASS" \
	    || echo "window-test: it is sized, painted and its timer ticks     FAIL"
	@grep -aqxF "window.exe : window.exe: key down vk 0x41" build/window-lines.log \
	    && grep -aqxF "window.exe : window.exe: char 'a'" build/window-lines.log \
	    && grep -aqxF "window.exe : window.exe: char ' '" build/window-lines.log \
	    && grep -aqxF "window.exe : window.exe: pointer at 140,146" build/window-lines.log \
	    && grep -aqxF "window.exe : window.exe: click 1 at 144,150" build/window-lines.log \
	    && echo "window-test: keys, characters, pointer and click arrive   PASS" \
	    || echo "window-test: keys, characters, pointer and click arrive   FAIL"
	@grep -aqxF "window.exe : window.exe: WM_CLOSE" build/window-lines.log \
	    && grep -aqE "^window.exe : window.exe: WM_DESTROY after [0-9]+ paints, 1 clicks, [0-9]+ ticks$$" build/window-lines.log \
	    && grep -aqxF "window.exe : window.exe: the loop ended with 0, WM_QUIT code 7" build/window-lines.log \
	    && echo "window-test: the close button ends it through WM_CLOSE     PASS" \
	    || echo "window-test: the close button ends it through WM_CLOSE     FAIL"
	@test -s build/window.ppm && pnmtopng build/window.ppm > build/window.png 2>/dev/null && rm -f build/window.ppm; true

win-test: iso
	@rm -f build/win.ppm build/win.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move 120 -80"; sleep 0.2; \
	   echo "mouse_move -250 -150"; sleep 0.2; echo "mouse_move -250 -150"; sleep 0.2; \
	   echo "mouse_move -80 0"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   for key in $(WIN_KEYS); do echo "sendkey $$key"; sleep 0.12; done; sleep 3; \
	   for key in $(WIN_AGAIN_KEYS); do echo "sendkey $$key"; sleep 0.12; done; sleep 3; \
	   for key in $(WIN_BAD_KEYS); do echo "sendkey $$key"; sleep 0.12; done; sleep 1.5; \
	   for key in up up ret; do echo "sendkey $$key"; sleep 0.12; done; sleep 2.5; \
	   for run in 1 2 3 4 5; do for key in up ret; do echo "sendkey $$key"; sleep 0.12; done; sleep 2.5; done; \
	   for key in $(WIN_SPIN_KEYS); do echo "sendkey $$key"; sleep 0.12; done; sleep 13; \
	   for key in up up ret; do echo "sendkey $$key"; sleep 0.12; done; sleep 2.5; \
	   for key in $(WIN_DIR_KEYS); do echo "sendkey $$key"; sleep 0.12; done; sleep 2.5; \
	   for key in $(WIN_DIR_NONE_KEYS); do echo "sendkey $$key"; sleep 0.12; done; sleep 2.5; \
	   for key in $(WIN_FAULT_KEYS); do echo "sendkey $$key"; sleep 0.12; done; sleep 2.5; \
	   for key in $(WIN_C_KEYS); do echo "sendkey $$key"; sleep 0.12; done; sleep 3; \
	   for key in $(WIN_C_BARE_KEYS); do echo "sendkey $$key"; sleep 0.12; done; sleep 3; \
	   for key in $(WIN_ARGS_KEYS); do echo "sendkey $$key"; sleep 0.12; done; sleep 3; \
	   for key in $(WIN_CORPUS_KEYS); do echo "sendkey $$key"; sleep 0.12; [ $$key = ret ] && sleep 4; done; \
	   echo "screendump build/win.ppm"; sleep 1; echo quit ) \
	  | timeout --foreground 360 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@tr -d '\r' < $(OUT)/serial.log > $(OUT)/win-lines.log
	@grep -a "^terminal   : win\|^desktop    : /programs\|^desktop    : task" $(OUT)/win-lines.log || echo "win-test: nothing from win"
	@test $$(grep -acxF 'desktop    : /programs/reader/reader.exe started for the terminal, seeing /programs/reader alone' $(OUT)/win-lines.log) -eq 9 \
	    && test $$(grep -acE '^terminal   : win: reader.exe ended after [0-9]+ lines$$' $(OUT)/win-lines.log) -eq 9 \
	    && echo "win-test: the terminal ran it 9 times, to its end    PASS" \
	    || echo "win-test: the terminal ran it 9 times, to its end    FAIL"
	@grep -aqxF 'terminal   : win: spin.exe: spinning, and never ending' $(OUT)/win-lines.log \
	    && grep -aqxF 'terminal   : win: spin.exe ran 10 seconds and was stopped' $(OUT)/win-lines.log \
	    && echo "win-test: a program that never ends is stopped      PASS" \
	    || echo "win-test: a program that never ends is stopped      FAIL"
	@grep -aqxF 'terminal   : win: reader.exe: C:\*: reader.exe' $(OUT)/win-lines.log \
	    && grep -aqxF 'terminal   : win: reader.exe: current directory: C:\' $(OUT)/win-lines.log \
	    && grep -aqxF 'terminal   : win: reader.exe: keys.txt: not there (2, ERROR_FILE_NOT_FOUND)' $(OUT)/win-lines.log \
	    && grep -aqxF 'terminal   : win: reader.exe: c:/Etc/MOTD: not there (3, ERROR_PATH_NOT_FOUND)' $(OUT)/win-lines.log \
	    && echo "win-test: its output came back; it saw its folder alone PASS" \
	    || echo "win-test: its output came back; it saw its folder alone FAIL"
	@grep -aqxF 'terminal   : win: reader.exe: command line: C:\reader.exe one "two three"' $(OUT)/win-lines.log \
	    && test $$(grep -acxF 'terminal   : win: reader.exe: command line: C:\reader.exe' $(OUT)/win-lines.log) -eq 8 \
	    && echo "win-test: it gets its command line, quoted as typed PASS" \
	    || echo "win-test: it gets its command line, quoted as typed FAIL"
	@size=$$(stat -c %s $(DIR_EXE)) \
	    && grep -aqxF "terminal   : win: dir.exe: dir.exe  $$size" $(OUT)/win-lines.log \
	    && grep -aqxF "terminal   : win: dir.exe: 1 files, $$size bytes" $(OUT)/win-lines.log \
	    && grep -aqxF 'terminal   : win: dir.exe: dir: x*.txt: error 2' $(OUT)/win-lines.log \
	    && grep -aqxF 'terminal   : win: dir.exe ended after 1 lines, exit code 1' $(OUT)/win-lines.log \
	    && echo "win-test: a compiled program lists its folder      PASS" \
	    || echo "win-test: a compiled program lists its folder      FAIL"
	@grep -aqxF 'terminal   : win: fault.exe: reading address 0' $(OUT)/win-lines.log \
	    && grep -aqxF 'terminal   : win: fault.exe faulted: access violation (0xc0000005), after 1 lines' $(OUT)/win-lines.log \
	    && echo "win-test: a fault is told as Windows tells it      PASS" \
	    || echo "win-test: a fault is told as Windows tells it      FAIL"
	@c='terminal   : win: hello.exe: '; \
	grep -aqxF "$${c}hello from C: 3 arguments" $(OUT)/win-lines.log \
	    && grep -aqxF "$${c}argv[0] = [C:\hello.exe]" $(OUT)/win-lines.log \
	    && grep -aqxF "$${c}argv[1] = [one]" $(OUT)/win-lines.log \
	    && grep -aqxF "$${c}argv[2] = [two three]" $(OUT)/win-lines.log \
	    && grep -aqxF 'terminal   : win: hello.exe ended after 9 lines, exit code 2' $(OUT)/win-lines.log \
	    && grep -aqxF "$${c}hello from C: 1 arguments" $(OUT)/win-lines.log \
	    && grep -aqxF 'terminal   : win: hello.exe ended after 7 lines' $(OUT)/win-lines.log \
	    && echo "win-test: a C program gets argc, argv and its exit code PASS" \
	    || echo "win-test: a C program gets argc, argv and its exit code FAIL"
	@c='terminal   : win: hello.exe: '; \
	test $$(grep -acxF "$${c}printf:    42|-7   |003.1|beef|ok" $(OUT)/win-lines.log) -eq 2 \
	    && test $$(grep -acxF "$${c}fprintf: +7 4000000000 0002.500 1.234568e+04 0.0001 Z    ab xy %" $(OUT)/win-lines.log) -eq 2 \
	    && test $$(grep -acxF "$${c}heap: malloc and free, calloc zeroed yes, last byte 64" $(OUT)/win-lines.log) -eq 2 \
	    && test $$(grep -acxF "$${c}thread-local: 42" $(OUT)/win-lines.log) -eq 2 \
	    && test $$(grep -acxF "$${c}atexit ran" $(OUT)/win-lines.log) -eq 2 \
	    && echo "win-test: ...and its C runtime prints, allocates, exits PASS" \
	    || echo "win-test: ...and its C runtime prints, allocates, exits FAIL"
	@w='terminal   : win: '; \
	grep -aqxF "$${w}args.exe: args: 9 of 9 checks passed" $(OUT)/win-lines.log \
	    && grep -aqE "^$${w}args.exe ended after [0-9]+ lines, exit code 7$$" $(OUT)/win-lines.log \
	    && grep -aqxF "$${w}args.exe: args: 2 of 2 checks passed" $(OUT)/win-lines.log \
	    && echo "win-test: args.exe: Windows' quoting whole, and exit codes PASS" \
	    || echo "win-test: args.exe: Windows' quoting whole, and exit codes FAIL"
	@w='terminal   : win: '; for n in printf heap files strings bigstack; do \
	  grep -aqE "^$${w}$$n.exe: $$n: ([1-9][0-9]*) of \1 checks passed$$" $(OUT)/win-lines.log \
	    && grep -aqE "^$${w}$$n.exe ended after [0-9]+ lines$$" $(OUT)/win-lines.log \
	    && echo "win-test: $$n.exe: every check passed, exit code 0  PASS" \
	    || { echo "win-test: $$n.exe: every check passed, exit code 0  FAIL"; grep -aE "^$${w}$$n.exe(: FAIL|: $$n:| ended)" $(OUT)/win-lines.log | head -8; }; done
	@w='terminal   : win: stdout.exe'; \
	grep -aqxF "$${w}: stdout: 16 of 16 checks passed" $(OUT)/win-lines.log \
	    && grep -aqxF "$${w} ended after 31 lines" $(OUT)/win-lines.log \
	    && grep -aqxF "$${w}: putchar wraps: A" $(OUT)/win-lines.log \
	    && grep -aqxF "$${w}: stderr: printf 2" $(OUT)/win-lines.log \
	    && grep -aqxF "$${w}: fwrite: abcd" $(OUT)/win-lines.log \
	    && grep -aqxF "$${w}: after the long line" $(OUT)/win-lines.log \
	    && grep -aqxF "$${w}: part one, part two" $(OUT)/win-lines.log \
	    && grep -aqxF "$${w}: last words, no line feed" $(OUT)/win-lines.log \
	    && grep -aqE "^$${w}: long: (0123456789){10}" $(OUT)/win-lines.log \
	    && echo "win-test: stdout.exe: streams, a long line, a part line at exit PASS" \
	    || { echo "win-test: stdout.exe: streams, a long line, a part line at exit FAIL"; grep -aE "^$${w}(: FAIL|: stdout:| ended)" $(OUT)/win-lines.log | head -8; }
	@test $$(grep -acE '^verdigris  : moved from 0x140000000 to 0x400000, [1-9][0-9]* relocations$$' $(OUT)/win-lines.log) -eq 12 \
	    && echo "win-test: it was moved from where its linker put it PASS" \
	    || echo "win-test: it was moved from where its linker put it FAIL"
	@grep -aqxF 'terminal   : win: /etc/motd: not a program Verdigris runs' $(OUT)/win-lines.log \
	    && echo "win-test: a file that is not a program is refused   PASS" \
	    || echo "win-test: a file that is not a program is refused   FAIL"
	@grep -aE "^desktop    : [0-9]+ frames (free|of)" $(OUT)/win-lines.log | grep -oE '[0-9]+ frames( free)?' | tr '\n' ' '; echo
	@grep -aoE '^desktop    : [0-9]+ frames of finished' $(OUT)/win-lines.log | grep -oE '[0-9]+' \
	    | awk '{ back += $$1 } END { exit back < 7 * 100 }' \
	    && echo "win-test: each run gets back the last one's tasks   PASS" \
	    || echo "win-test: each run gets back the last one's tasks   FAIL"
	@# reader.exe's runs, the last after spin.exe was stopped and reaped.
	@grep -aA1 -xF 'desktop    : /programs/reader/reader.exe started for the terminal, seeing /programs/reader alone' $(OUT)/win-lines.log \
	    | grep -aoE '^desktop    : [0-9]+ frames free' | grep -oE '[0-9]+' | tail -n +2 \
	    | awk 'NR > 1 && last - $$1 > $(WIN_RUN_FRAMES) { bad = 1 } { last = $$1 } END { exit bad || NR != 8 }' \
	    && echo "win-test: a run keeps no memory once it is over     PASS" \
	    || echo "win-test: a run keeps no memory once it is over     FAIL"
	@test $$(grep -aoE ', [0-9]+ memory objects$$' $(OUT)/win-lines.log | sort -u | wc -l) -eq 1 \
	    && echo "win-test: the memory objects in use stay as many    PASS" \
	    || echo "win-test: the memory objects in use stay as many    FAIL"
	@test -s build/win.ppm && pnmtopng build/win.ppm > build/win.png 2>/dev/null && rm -f build/win.ppm; true

TERMINAL_KEYS ?= e c tab h i ret \
                 u n a m e spc minus a ret \
                 u tab ctrl-u \
                 up up ret \
                 e c o spc w o r l d home right right h ret \
                 h i s tab ret \
                 f r e e ret \
                 c a t spc slash e t c slash m o t d spc shift-backslash spc w c spc minus w ret
terminal-test: iso
	@rm -f build/terminal.ppm build/terminal.png
	@( sleep $(SHOT_DELAY); \
	   echo "mouse_move 120 -80"; sleep 0.2; \
	   echo "mouse_move -250 -150"; sleep 0.2; echo "mouse_move -250 -150"; sleep 0.2; \
	   echo "mouse_move -80 0"; sleep 0.5; \
	   echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2; \
	   for key in $(TERMINAL_KEYS); do echo "sendkey $$key"; sleep 0.15; done; sleep 1; \
	   echo "screendump build/terminal.ppm"; sleep 2; echo quit ) \
	  | timeout --foreground 90 qemu-system-x86_64 $(QEMU_COMMON) \
	      -serial file:$(OUT)/serial.log -monitor stdio > /dev/null 2>&1 || true
	@grep -E "^terminal " $(OUT)/serial.log || echo "terminal-test: the terminal said nothing"
	@test -s build/terminal.ppm && pnmtopng build/terminal.ppm > build/terminal.png 2>/dev/null && rm -f build/terminal.ppm && echo "wrote build/terminal.png" || true

# The trusted prompt, answered every way a person can answer it: Deny, no
# answer, keys, Escape, Allow, with the monitor's real keys and mouse. The
# test build says where the buttons are; the normal one never does.
prompt-test:
	$(MAKE) FEATURES=prompt-test iso
	QEMU_COMMON="$(QEMU_COMMON)" SHOT_DELAY=$(SHOT_DELAY) bash scripts/prompt-test.sh

# A short demo for the README's GIF: screendumps into build/demo/. The GIF
# itself is made on the host by scripts/demo-gif.sh.
# Built with the prompt-test feature, which names the prompt's buttons on the
# serial log so the script can click Allow; the screen looks the same.
demo-capture:
	$(MAKE) FEATURES=prompt-test iso
	QEMU_COMMON="$(QEMU_COMMON)" SHOT_DELAY=$(SHOT_DELAY) bash scripts/demo-capture.sh

# The network, used from the terminal: a card on QEMU's user-mode NAT, a page
# served to the guest by scripts/net-httpd.sh through guestfwd, and then a
# machine with no card at all. The prompt is answered as prompt-test does.
NET_TEST_FWD := ,guestfwd=tcp:10.0.2.100:80-cmd:scripts/net-httpd.sh
net-test:
	$(MAKE) FEATURES=prompt-test iso
	$(MAKE) --no-print-directory NET=1 NET_EXTRA="$(NET_TEST_FWD)" net-test-run
net-test-run:
	QEMU_COMMON="$(QEMU_COMMON)" QEMU_COMMON_NONET="$(subst $(net_flags),-net none,$(QEMU_COMMON))" SHOT_DELAY=$(SHOT_DELAY) bash scripts/net-test.sh

# Boot with the deliberate page fault enabled and capture what the handler says.
fault-test:
	$(MAKE) FEATURES=fault-test boot-test

# Prove W^X: writing to .text must trap.
wx-test:
	$(MAKE) FEATURES=wx-test boot-test

# Prove stack guard pages: overflowing a task stack must trap.
stack-test:
	$(MAKE) FEATURES=stack-test boot-test

# Prove the ring boundary: a ring 3 task reading kernel memory must trap.
user-test:
	$(MAKE) FEATURES=user-test boot-test

# Only ever removes build output this Makefile created.
clean-artifacts:
	rm -rf build target

# Real frames of one motion (SCENARIO=open|close|minimize|restore), as PPM in
# build/motion-SCENARIO/ with the time each was asked for: how a motion is
# judged here. scripts/motion-gif.sh turns a set into a GIF.
SCENARIO ?= open
FRAMES ?= 24
motion-capture: iso
	@bash scripts/motion-capture.sh $(SCENARIO) build/motion-$(SCENARIO) $(FRAMES) -- $(QEMU_COMMON)
