#!/usr/bin/env bash
#
# Boot the ISO in QEMU, drive it with the monitor's real keys and mouse
# through a short demo (open the terminal, ask for `ps`, Allow, run `ps`,
# run a C program with `win`), and screendump each step into build/demo/.
# The GIF is assembled on the host from those frames (scripts/demo-gif.sh).
# Run by `make demo-capture`, inside the build container.

set -u
LOG=build/demo/serial.log
OUT=build/demo
rm -rf "$OUT"; mkdir -p "$OUT"
n=0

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
shot() { n=$((n + 1)); printf -v name '%s/%02d.ppm' "$OUT" "$n"; echo "screendump $name"; sleep 2.5; }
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
    shot                                   # the desktop
    echo "mouse_move 120 -80"; sleep 0.2
    echo "mouse_move -250 -150"; sleep 0.2; echo "mouse_move -250 -150"; sleep 0.2
    echo "mouse_move -80 0"; sleep 0.5
    echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2.5
    shot                                   # the terminal, from the dock
    # The prompt-test build gives a person five seconds to answer, so the
    # frame is taken at once (no shot's long wait) and Allow is clicked right
    # after it.
    typeline "grant ps"; sleep 1
    n=$((n + 1)); printf -v name '%s/%02d.ppm' "$OUT" "$n"; echo "screendump $name"; sleep 0.4
    click_allow; sleep 1                   # the trusted prompt, then Allow
    typeline "ps"; sleep 2
    shot                                   # the running tasks
    typeline "clear"; sleep 1
    typeline "win /programs/c/hello.exe one \"two three\""; sleep 4
    shot                                   # a C program, running under Verdigris
    echo quit
) | timeout --foreground 200 qemu-system-x86_64 $QEMU_COMMON \
        -serial file:"$LOG" -monitor stdio > /dev/null 2>&1
ls "$OUT"/*.ppm | wc -l
