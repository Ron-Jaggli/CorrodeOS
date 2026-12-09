#!/usr/bin/env bash
#
# Boot with a network card and use it the way a person does: from the
# terminal, after saying yes to the prompt. Then boot with no card at all and
# see that the network cannot be had. Run by `make net-test`, inside the build
# container.
#
# What the guest reaches is all inside QEMU: the gateway answers a ping, a
# page comes from scripts/net-httpd.sh through `guestfwd` (so no server and no
# host network are needed), and https is refused by name. A name lookup needs
# a name server beyond QEMU, and is only reported on, not required: a build
# machine with no network is not a failing build.
#
# The only input is the QEMU monitor's: real PS/2 keys and a real mouse.

set -u
LOG=build/serial.log
OFFLOG=build/serial-nonet.log
rm -f "$LOG" "$OFFLOG" build/net.ppm build/net.png build/net-fetch.ppm build/net-fetch.png
PX=0; PY=0

key() { echo "sendkey $1"; sleep 0.15; }
typeline() {
    local text="$1" i c
    for ((i = 0; i < ${#text}; i++)); do
        c="${text:i:1}"
        case "$c" in
            " ") c=spc ;; ".") c=dot ;; "/") c=slash ;; ":") c=shift-semicolon ;;
            "-") c=minus ;; "|") c=shift-backslash ;;
        esac
        key "$c"
    done
    key ret
}
latest() { grep -a '^prompt-test:' "$LOG" | tail -1; }
field() { latest | sed -E "s/.*$1 at ([0-9-]+),([0-9-]+) ([0-9]+)x([0-9]+).*/\1 \2 \3 \4/"; }
move_by() {
    local dx=$1 dy=$2 sx sy
    while [ "$dx" -ne 0 ] || [ "$dy" -ne 0 ]; do
        sx=$dx; [ "$sx" -gt 100 ] && sx=100; [ "$sx" -lt -100 ] && sx=-100
        sy=$dy; [ "$sy" -gt 100 ] && sy=100; [ "$sy" -lt -100 ] && sy=-100
        echo "mouse_move $sx $sy"; sleep 0.08
        dx=$((dx - sx)); dy=$((dy - sy))
    done
}
click_on() {
    local x y w h
    read -r PX PY < <(latest | sed -E 's/.*pointer ([0-9-]+),([0-9-]+) .*/\1 \2/')
    read -r x y w h < <(field "$1")
    move_by $((x + w / 2 - PX)) $((y + h / 2 - PY))
    sleep 0.8
    echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 1.5
}
open_terminal() {
    sleep "${SHOT_DELAY:-8}"
    echo "mouse_move 120 -80"; sleep 0.2
    echo "mouse_move -250 -150"; sleep 0.2; echo "mouse_move -250 -150"; sleep 0.2
    echo "mouse_move -80 0"; sleep 0.5
    echo "mouse_button 1"; sleep 0.3; echo "mouse_button 0"; sleep 2.5
}

(
    open_terminal
    # Before any permission: nothing.
    typeline "ifconfig"; sleep 1.5
    typeline "grant net"; sleep 1.5
    click_on allow; sleep 1.5
    typeline "ifconfig"; sleep 6
    typeline "ping 10.0.2.2"; sleep 8
    typeline "fetch -i http://10.0.2.100/"; sleep 6
    echo "screendump build/net-fetch.ppm"; sleep 2
    typeline "fetch https://example.com/"; sleep 3
    typeline "fetch http://10.0.2.100:9/"; sleep 8
    typeline "nslookup example.com"; sleep 12
    typeline "nslookup nothing.invalid"; sleep 12
    # The internet itself, if the build machine has it: reported, not required.
    typeline "fetch -i http://example.com/ | head -12"; sleep 20
    echo "screendump build/net.ppm"; sleep 2
    typeline "revoke net"; sleep 1.5
    typeline "ping 10.0.2.2"; sleep 1.5
    echo quit
) | timeout --foreground 240 qemu-system-x86_64 $QEMU_COMMON \
        -serial file:"$LOG" -monitor stdio > /dev/null 2>&1

# No card: the prompt is never put up, because there is nothing to allow.
(
    open_terminal
    typeline "grant net"; sleep 2
    typeline "ifconfig"; sleep 1.5
    echo quit
) | timeout --foreground 120 qemu-system-x86_64 $QEMU_COMMON_NONET \
        -serial file:"$OFFLOG" -monitor stdio > /dev/null 2>&1

fail=0
count() { grep -a -c -- "$1" "$2"; }
expect() { # expect DESCRIPTION PATTERN COUNT [LOG]
    local got
    got=$(count "$2" "${4:-$LOG}")
    if [ "$got" -eq "$3" ]; then echo "net-test: $1  PASS"
    else echo "net-test: $1  FAIL (wanted $3 of '$2', saw $got)"; fail=1; fi
}
atleast() { # atleast DESCRIPTION PATTERN COUNT [LOG]
    local got
    got=$(count "$2" "${4:-$LOG}")
    if [ "$got" -ge "$3" ]; then echo "net-test: $1  PASS"
    else echo "net-test: $1  FAIL (wanted $3+ of '$2', saw $got)"; fail=1; fi
}
expect "the driver got an address from the network"       "virtio-net : address 10.0.2.15 gateway 10.0.2.2" 1
expect "the gateway answered the driver's ping"           "virtio-net : gateway answered a ping" 1
expect "the commands need permission before the grant"    "terminal   : ifconfig: needs permission" 1
expect "a click on Allow gave the terminal the network"   "grants     : allowed: terminal .* may use the network" 1
expect "and the terminal said so"                         "terminal   : grant: net allowed" 1
atleast "ifconfig asked the service"                      "terminal   : ifconfig: asking the network service" 1
expect "ping asked the service"                           "terminal   : ping: asking the network service" 1
atleast "a page came back from the guestfwd server"       "terminal   : fetch: HTTP 200, [0-9]* bytes" 1
expect "https was refused by name, not attempted"         "terminal   : fetch: https://example.com/: https needs TLS" 1
expect "a closed port was refused, not hung"              "terminal   : fetch: http://10.0.2.100:9/: " 1
expect "revoke gave the network back"                     "terminal   : revoke: gave back net" 1
expect "and ping needed permission again"                 "terminal   : ping: needs permission" 1
expect "no refusal ever left a grant behind"              "grants     : BUG" 0
expect "no card: the grant was refused with no prompt"    "grants     : terminal (task [0-9]*) asked for 5 0: refused, no prompt" 1 "$OFFLOG"
expect "no card: and the terminal said why"               "terminal   : grant: net refused: this machine has no network card" 1 "$OFFLOG"
expect "no card: the driver never started"                "^virtio-net *:" 0 "$OFFLOG"
echo "net-test: for the record, the internet said (not required):"
grep -a -E "terminal   : (nslookup|fetch: HTTP|fetch: http://example)" "$LOG" | tail -6 | sed 's/^/    /'
for shot in net net-fetch; do
    test -s build/$shot.ppm && pnmtopng build/$shot.ppm > build/$shot.png 2>/dev/null && rm -f build/$shot.ppm && echo "wrote build/$shot.png"
done
exit $fail
