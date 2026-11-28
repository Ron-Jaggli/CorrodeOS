#!/usr/bin/env bash
#
# Boot the ISO in QEMU, drive it with the monitor's real keys and mouse
# through a short demo (open the terminal, ask for `ps`, Allow, run `ps`,
# run a C program with `win`), and screendump it
# over and over into build/demo/ as PNG frames.
# The GIF is assembled on the host from those frames (scripts/demo-gif.sh).
# Run by `make demo-capture`, inside the build container.

set -u
LOG=build/demo/serial.log
OUT=build/demo
rm -rf "$OUT"; mkdir -p "$OUT"

key() { echo "sendkey $1"; sleep 0.15; }
typeline() {
    local text="$1" i c
    for ((i = 0; i < ${#text}; i++)); do
        c="${text:i:1}"
        case "$c" in " ") c=spc ;; "/") c=slash ;; "." ) c=dot ;; "-") c=minus ;; "\"") c=shift-apostrophe ;; esac
        key "$c"
    done
    key ret
}
# A frame is a screendump in the monitor's own PNG format (QEMU 7.1 and
# later). The recorder runs beside the driver and takes them back to back, as
# fast as the monitor answers; a frame's number is its place in time.
record() {
    local f=0 name
    while :; do
        f=$((f + 1)); printf -v name '%s/%04d.png' "$OUT" "$f"
        echo "screendump $name -f png"
        sleep "${FRAME_GAP:-0.1}"
    done
}
latest() { grep -a '^prompt-test:' "$LOG" | tail -1; }
click_allow() {
    local px py x y w h
    read -r px py < <(latest | sed -E 's/.*pointer ([0-9-]+),([0-9-]+) .*/\1 \2/')
    read -r x y w h < <(latest | sed -E 's/.*allow at ([0-9-]+),([0-9-]+) ([0-9]+)x([0-9]+).*/\1 \2 \3 \4/')
    local dx=$((x + w / 2 - px)) dy=$((y + h / 2 - py)) sx sy
    while [ "$dx" -ne 0 ] || [ "$dy" -ne 0 ]; do
        sx=$dx; [ "$sx" -gt 100 ] && sx=100; [ "$sx" -lt -100 ] && sx=-100
        sy=$dy; [ "$sy" -gt 100 ] && sy=100; [ "$sy" -lt -100 ] && sy=-100
        echo "mouse_move $sx $sy"; sleep 0.08
        dx=$((dx - sx)); dy=$((dy - sy))
    done
    sleep 0.6; echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 1.5
}

(
    sleep "${SHOT_DELAY:-8}"
    record & REC=$!
    sleep 1.5                              # the desktop, still
    echo "mouse_move 120 -80"; sleep 0.2
    echo "mouse_move -250 -150"; sleep 0.2; echo "mouse_move -250 -150"; sleep 0.2
    echo "mouse_move -80 0"; sleep 0.5
    echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2.5   # the terminal, from the dock
    # The prompt-test build gives a person five seconds to answer: the click
    # on Allow follows soon after the prompt appears.
    typeline "grant ps"; sleep 1.2
    click_allow; sleep 1.5                 # the trusted prompt, then Allow
    typeline "ps"; sleep 3                 # the running tasks
    typeline "clear"; sleep 1
    typeline "win /programs/c/hello.exe one \"two three\""; sleep 5   # a C program, under Verdigris
    kill $REC; wait $REC 2>/dev/null
    echo quit
) | timeout --foreground 200 qemu-system-x86_64 $QEMU_COMMON \
        -serial file:"$LOG" -monitor stdio > /dev/null 2>&1
ls "$OUT"/*.png | wc -l
