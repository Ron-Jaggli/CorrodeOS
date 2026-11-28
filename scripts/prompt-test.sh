#!/usr/bin/env bash
#
# Boot with the trusted prompt's buttons named on the log, and answer it
# the ways a person can: a click on Deny, no answer, keys (which do
# nothing), Escape, a click on Allow. Then check what the kernel and the
# terminal said. Run by `make prompt-test`, inside the build container.
#
# The only input is the QEMU monitor's: real PS/2 keys and a real mouse,
# through the same driver and desk a person's would pass through.

set -u
LOG=build/serial.log
rm -f "$LOG"
PX=0; PY=0

key() { echo "sendkey $1"; sleep 0.15; }
typeline() {
    local text="$1" i c
    for ((i = 0; i < ${#text}; i++)); do
        c="${text:i:1}"
        [ "$c" = " " ] && c=spc
        key "$c"
    done
    key ret
}
# The latest prompt: its pointer, its buttons.
latest() { grep -a '^prompt-test:' "$LOG" | tail -1; }
field() { # field allow|deny -> "x y w h"
    latest | sed -E "s/.*$1 at ([0-9-]+),([0-9-]+) ([0-9]+)x([0-9]+).*/\1 \2 \3 \4/"
}
move_by() { # in steps a PS/2 packet carries
    local dx=$1 dy=$2 sx sy
    while [ "$dx" -ne 0 ] || [ "$dy" -ne 0 ]; do
        sx=$dx; [ "$sx" -gt 100 ] && sx=100; [ "$sx" -lt -100 ] && sx=-100
        sy=$dy; [ "$sy" -gt 100 ] && sy=100; [ "$sy" -lt -100 ] && sy=-100
        echo "mouse_move $sx $sy"; sleep 0.08
        dx=$((dx - sx)); dy=$((dy - sy))
    done
}
click_on() { # click_on allow|deny
    local x y w h
    read -r PX PY < <(latest | sed -E 's/.*pointer ([0-9-]+),([0-9-]+) .*/\1 \2/')
    read -r x y w h < <(field "$1")
    move_by $((x + w / 2 - PX)) $((y + h / 2 - PY))
    sleep 0.8
    echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 1.5
}
ask() { typeline "$1"; sleep 1.5; }

(
    sleep "${SHOT_DELAY:-8}"
    # The terminal, from the dock, as terminal-test does.
    echo "mouse_move 120 -80"; sleep 0.2
    echo "mouse_move -250 -150"; sleep 0.2; echo "mouse_move -250 -150"; sleep 0.2
    echo "mouse_move -80 0"; sleep 0.5
    echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2.5

    # A. Deny.
    ask "grant ps";    click_on deny;  sleep 1
    # B. Nobody answers: the prompt gives up by itself.
    ask "grant dmesg"; sleep 7
    # C. Keys do not answer. Enter, Space and letters are swallowed;
    #    Escape is Deny.
    ask "grant lspci"; key ret; key spc; key y; key a; sleep 0.5
    echo "screendump build/prompt.ppm"; sleep 2
    key esc; sleep 1
    # D. Allow: ps runs, revoke gives it back, ps needs permission again.
    ask "grant ps";    click_on allow; sleep 1
    typeline "revoke"; sleep 1
    typeline "ps";     sleep 1
    # E. Allow the kernel's log.
    ask "grant dmesg"; click_on allow; sleep 1
    # F. A task that may not be stopped: no prompt at all.
    typeline "grant kill 0"; sleep 1.5
    # G. Stop this terminal, by the capability for it alone.
    ID=$(grep -a 'grants     : terminal (task [0-9]*) asks to list the running' "$LOG" | head -1 | sed -E 's/.*task ([0-9]+).*/\1/')
    ask "grant kill $ID"; click_on allow; sleep 3
    echo quit
) | timeout --foreground 200 qemu-system-x86_64 $QEMU_COMMON \
        -serial file:"$LOG" -monitor stdio > /dev/null 2>&1

fail=0
count() { grep -a -c -- "$1" "$LOG"; }
expect() { # expect DESCRIPTION PATTERN COUNT
    local got
    got=$(count "$2")
    if [ "$got" -eq "$3" ]; then echo "prompt-test: $1  PASS"
    else echo "prompt-test: $1  FAIL (wanted $3 of '$2', saw $got)"; fail=1; fi
}
expect "a click on Deny hands nothing over"      "grant: ps refused: you said no" 1
expect "nobody answering hands nothing over"     "grant: dmesg refused: nobody answered in time" 1
expect "Enter, Space, letters and Escape: Deny"  "grant: lspci refused: you said no" 1
expect "refused for the person's no, twice"      "grants     : refused (status 1): terminal .* was handed nothing" 2
expect "refused for no answer, once"             "grants     : refused (status 2): terminal .* was handed nothing" 1
expect "no refusal ever left a grant behind"     "grants     : BUG" 0
expect "only clicks on Allow allowed anything"   "grants     : allowed:" 3
expect "ps ran on a click on Allow"              "terminal   : ps: [0-9]* lines" 1
expect "revoke gave it back"                     "terminal   : revoke: gave back ps" 1
expect "and ps asked for permission again"       "terminal   : ps: needs permission" 1
expect "dmesg showed the kernel's log"           "terminal   : dmesg: [0-9][0-9][0-9]* lines" 1
expect "kill 0 was refused with no prompt"       "grants     : terminal (task [0-9]*) asked for 2 0: refused, no prompt" 1
expect "kill of the terminal itself was allowed" "grants     : allowed: terminal .* may stop task" 1
expect "and then stopped it, by its capability"  "grants     : task [0-9]* stopped through its capability" 1
test -s build/prompt.ppm && pnmtopng build/prompt.ppm > build/prompt.png 2>/dev/null && rm -f build/prompt.ppm && echo "wrote build/prompt.png"
exit $fail
