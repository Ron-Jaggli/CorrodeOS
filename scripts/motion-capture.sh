#!/usr/bin/env bash
# Real frames of one desktop motion, from QEMU's own screendump, for judging
# a motion by eye and by number rather than by feel.
#
#   motion-capture.sh SCENARIO OUTDIR FRAMES -- QEMU ARGS...
#
# Scenarios: open, close, minimize, restore, banner, banner-out, control. Each drives the
# desktop to just before the motion, then asks QEMU for FRAMES screendumps
# a few ms apart (back to back would hold QEMU's big lock and starve the guest). A screendump takes tens of milliseconds, so frames are not
# evenly spaced; OUTDIR/times.txt says when each was written, in ms after the
# first (the files' own modification times), which is what the motion's curve
# is plotted against. The first frame is a few tens of ms after the trigger.
# Frames are PPM; scripts/motion-gif.sh makes a GIF.
set -euo pipefail
scenario=$1 out=$2 frames=$3
shift 4
rm -rf "$out" && mkdir -p "$out"
delay=${SHOT_DELAY:-6}

dump() {
    for i in $(seq -w 1 "$frames"); do
        echo "screendump $out/f$i.ppm"; sleep "${INTERVAL:-0.03}"
    done
}
click() { echo "mouse_button 1"; sleep 0.1; echo "mouse_button 0"; }
terminal_from_dock() { echo "mouse_move -28 179"; sleep 0.2; echo "mouse_move 0 179"; sleep 0.5; }

drive() {
    sleep "$delay"
    case $scenario in
    open)     terminal_from_dock; echo "mouse_button 1"; sleep 0.05; echo "mouse_button 0"; dump ;;
    close)    terminal_from_dock; click; sleep 2.5; echo "sendkey alt-q"; dump ;;
    minimize) terminal_from_dock; click; sleep 2.5
              echo "mouse_move -452 -654"; sleep 0.5; echo "mouse_button 1"; sleep 0.05; echo "mouse_button 0"; dump ;;
    restore)  terminal_from_dock; click; sleep 2.5
              echo "mouse_move -452 -654"; sleep 0.5; click; sleep 1.5
              echo "mouse_move 452 654"; sleep 0.5; echo "mouse_button 1"; sleep 0.05; echo "mouse_button 0"; dump ;;
    banner)   terminal_from_dock; click; sleep 1.5
              for key in n o t i f y spc b u i l d spc d o n e ret; do echo "sendkey $key"; sleep 0.1; done
              sleep 0.12; dump ;;
    banner-out) terminal_from_dock; click; sleep 1.5
              for key in n o t i f y spc b u i l d spc d o n e ret; do echo "sendkey $key"; sleep 0.1; done
              sleep 1.2; echo "mouse_move 230 -350"; sleep 0.2; echo "mouse_move 200 -340"; sleep 0.3
              echo "mouse_button 1"; sleep 0.05; echo "mouse_button 0"; dump ;;
    interrupt) terminal_from_dock; click; sleep 2.5
              echo "mouse_move -452 -654"; sleep 0.5; echo "mouse_button 1"; sleep 0.05; echo "mouse_button 0"
              sleep 0.03; echo "mouse_move 452 654"; sleep 0.04; echo "mouse_button 1"; sleep 0.02; echo "mouse_button 0"; dump ;;
    about)    echo "mouse_move 60 358"; sleep 0.2; echo "mouse_move 24 0"; sleep 0.5; click; sleep 2.5; dump ;;
    lock)     sleep 0.5; echo "sendkey alt-l"; sleep 2; dump ;;
    zoom)     terminal_from_dock; click; sleep 2.5
              echo "mouse_move -432 -654"; sleep 0.5; echo "mouse_button 1"; sleep 0.05; echo "mouse_button 0"; dump ;;
    search)   sleep 0.3; echo "sendkey alt-spc"; dump ;;
    search-out) sleep 0.3; echo "sendkey alt-spc"; sleep 1; echo "sendkey esc"; dump ;;
    switcher) terminal_from_dock; click; sleep 2; echo "mouse_move 56 0"; sleep 0.3; click; sleep 2
              echo "sendkey alt-tab"; dump ;;
    *) echo "unknown scenario $scenario" >&2 ;;
    esac
    sleep 1; echo quit
}
drive | timeout --foreground 120 qemu-system-x86_64 "$@" -serial file:"$out/serial.log" -monitor stdio > /dev/null 2>&1 || true
first=""
for f in "$out"/f*.ppm; do
    t=$(stat -c %.3Y "$f")
    first=${first:-$t}
    awk -v t="$t" -v f="$first" 'BEGIN { printf "%d\n", (t - f) * 1000 }' >> "$out/times.txt"
done
ls "$out"/f*.ppm | wc -l | xargs echo "motion-capture: $scenario frames:"
