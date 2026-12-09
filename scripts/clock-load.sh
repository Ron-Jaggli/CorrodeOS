#!/usr/bin/env bash
#
# Boot RUNS times with every host CPU kept busy, and count how often the
# boot self-check "the monotonic clock agrees with the PIT" passes. Run by
# `make clock-load-test`, inside the build container.
#
# There is no `stress` in the container, so the load is plain shell loops,
# one per CPU the container sees, for as long as the boots take.

set -u
RUNS=${RUNS:-20}
OUT=${OUT:-build/clock-load}
mkdir -p "$OUT"
burners=()
for _ in $(seq "$(nproc)"); do
    ( while :; do :; done ) &
    burners+=("$!")
done
trap 'kill "${burners[@]}" 2>/dev/null' EXIT
echo "clock-load: $(nproc) CPUs busy, $RUNS boots"

pass=0; fail=0
for run in $(seq "$RUNS"); do
    log="$OUT/serial-$run.log"
    timeout --foreground "${BOOT_TIMEOUT:-12}" qemu-system-x86_64 $QEMU_FLAGS < /dev/null > "$log" 2>&1
    line=$(tr -d '\r' < "$log" | grep -a "^clock check: the monotonic clock" | tail -1)
    measured=$(tr -d '\r' < "$log" | grep -a "^clock check: 20 ms of PIT" | tail -1)
    case "$line" in
        *PASS) pass=$((pass + 1)); verdict=PASS ;;
        *FAIL) fail=$((fail + 1)); verdict=FAIL ;;
        *) fail=$((fail + 1)); verdict="none (boot too slow?)" ;;
    esac
    echo "clock-load: boot $run: $verdict  ${measured#clock check: }"
done
echo "clock-load: $pass of $RUNS passed under load ($fail did not)"
