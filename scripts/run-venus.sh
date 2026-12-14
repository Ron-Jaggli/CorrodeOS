#!/usr/bin/env bash
# Opt-in host QEMU runner for VirtIO-GPU Venus (`virglrenderer`) 3D acceleration.
# Keeps `./corrode` container targets untouched and uses unprivileged userspace
# Vulkan/DRM rendering only (`-device virtio-gpu-gl-pci,blob=on,venus=on,hostmem=256M`).
set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MODE="${1:-test}"
MEM="${MEM:-512M}"
CPUS="${CPUS:-4}"
BOOT_TIMEOUT="${BOOT_TIMEOUT:-25}"
ISO="$PROJECT_DIR/build/corrode.iso"
SERIAL_LOG="$PROJECT_DIR/build/venus-serial.log"
QEMU_ERR="$PROJECT_DIR/build/venus-qemu.err"

case "$MODE" in
    test|run) ;;
    *)
        echo "usage: $0 [test|run]" >&2
        exit 2
        ;;
esac

if ! command -v qemu-system-x86_64 >/dev/null 2>&1; then
    echo "run-venus: host qemu-system-x86_64 not found" >&2
    exit 1
fi

"$PROJECT_DIR/corrode" iso

QEMU_ARGS=(
    -M q35
    -m "$MEM"
    -smp "$CPUS"
    -enable-kvm -cpu host
    -cdrom "$ISO" -boot d
    -no-reboot -no-shutdown
    -device edu
    -vga none
    -device "virtio-gpu-gl-pci,blob=on,venus=on,hostmem=256M"
)

if [ "${USB:-0}" = "1" ]; then
    QEMU_ARGS+=(-device qemu-xhci,id=xhci -device usb-kbd,bus=xhci.0 -device usb-tablet,bus=xhci.0)
fi

if [ "$MODE" = "run" ]; then
    SETTINGS_IMG="${STORE:-$PROJECT_DIR/build/settings.img}"
    if [ ! -f "$SETTINGS_IMG" ]; then
        mkdir -p "$(dirname "$SETTINGS_IMG")"
        truncate -s 64K "$SETTINGS_IMG"
    fi
    QEMU_ARGS+=(-drive "file=$SETTINGS_IMG,format=raw,if=none,id=store" -device virtio-blk-pci,drive=store,disable-legacy=on)
    if [ "${NET:-0}" = "1" ]; then
        QEMU_ARGS+=(-netdev user,id=net0 -device virtio-net-pci,netdev=net0,disable-legacy=on)
    else
        QEMU_ARGS+=(-net none)
    fi
    QEMU_ARGS+=(-serial stdio -display gtk,gl=on)
    exec qemu-system-x86_64 "${QEMU_ARGS[@]}"
fi

QEMU_ARGS+=(-net none -serial stdio)

mkdir -p "$PROJECT_DIR/build"
rm -f "$SERIAL_LOG" "$QEMU_ERR"
set +e
timeout --foreground "$BOOT_TIMEOUT" \
    qemu-system-x86_64 "${QEMU_ARGS[@]}" -display egl-headless \
    < /dev/null > >(tee "$SERIAL_LOG") 2> "$QEMU_ERR"
rc=$?
set -e
if [ "$rc" -ne 0 ] && [ "$rc" -ne 124 ]; then
    echo "run-venus: qemu exited unexpectedly with status $rc" >&2
    cat "$QEMU_ERR" >&2 || true
    exit "$rc"
fi

echo "--- checking build/venus-serial.log ---"
grep -a "venus      :" "$SERIAL_LOG" || {
    echo "run-venus: FAIL missing venus adapter initialization log" >&2
    cat "$QEMU_ERR" >&2 || true
    exit 1
}
grep -aq "gpu3d-test : PASS" "$SERIAL_LOG" || {
    echo "run-venus: FAIL missing gpu3d-test : PASS" >&2
    cat "$QEMU_ERR" >&2 || true
    exit 1
}
grep -aq "gpu3d      :.*ring-3 SPIR-V triangle rendered and presented onto surface.*PASS" "$SERIAL_LOG" || {
    echo "run-venus: FAIL kernel surface pixel verification failed" >&2
    cat "$QEMU_ERR" >&2 || true
    exit 1
}
grep -aq "gpu        :.*ring 3 drew the first frame into the device's memory.*PASS" "$SERIAL_LOG" || {
    echo "run-venus: FAIL 2D compositor first-frame check failed" >&2
    exit 1
}
if grep -aE "^(gpu|gpu3d|gpu3d-test|venus) " "$SERIAL_LOG" | grep -aq "FAIL"; then
    echo "run-venus: FAIL detected FAIL line in GPU/Venus logs" >&2
    grep -aE "^(gpu|gpu3d|gpu3d-test|venus) " "$SERIAL_LOG" >&2
    exit 1
fi

echo "run-venus: ALL CHECKS PASSED"
