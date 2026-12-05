#!/usr/bin/env bash
#
# The test runner behind `./corrode test-quick` and `./corrode test-all`.
# Runs INSIDE the build container (make calls it); never on the host.
#
#   test-run.sh quick   the tests that exercise what changed, from scripts/tests.tbl
#   test-run.sh all     every test in the table
#
# Env: JOBS=N   boot tests run N at a time (default 1: one after another)
#      TESTS=".." all: only these tests from the table
#      SINCE=R  quick: what changed since git ref R (default: the working tree
#               against HEAD, or the last commit if the tree is clean)
#
# One line per test, PASS / FAIL / RAN, and a total; the exit status is
# non-zero if anything failed. RAN is a test with no check of its own that
# booted and finished (the Makefile only prints what it saw); it is never
# counted as a pass. A failure prints the last 30 lines of that test's serial
# log and its screenshot's path. A pass prints nothing else.
#
# Tests marked `par` in the table only read the shared build/corrode.iso, so
# they may run beside each other: each writes its serial log and its
# *-lines.log under build/par/NAME/ (the Makefile's OUT), its screenshots keep
# their own names, and every one gets the CPUS and MEM the README gives a
# guest. Tests marked `ser` build their own image, rebuild the kernel with a
# feature, or measure time, so they run alone afterwards.

set -u
cd "$(dirname "${BASH_SOURCE[0]}")/.."

MODE=${1:-}
JOBS=${JOBS:-1}
TBL=scripts/tests.tbl
case "$JOBS" in ''|*[!0-9]*|0) echo "test-run: JOBS must be a number of at least 1, not '$JOBS'" >&2; exit 2;; esac
[ "$MODE" = quick ] || [ "$MODE" = all ] || { echo "usage: test-run.sh quick|all" >&2; exit 2; }
# Under GPU=virtio a terminal takes long enough to open that guests run
# side by side fail on timing alone (churn, surfaces and frames tests all
# FAIL at -j 3 and PASS one at a time, PROGRESS 112): one at a time there.
if [ "${GPU:-std}" = virtio ] && [ "$JOBS" -gt 1 ]; then
    echo "test-run: GPU=virtio runs one boot test at a time (asked for $JOBS): side by side they fail on timing"
    JOBS=1
fi

# --- the table -----------------------------------------------------------
names=(); modes=(); paths=()
while read -r name mode rest; do
    case "$name" in ''|'#'*) continue;; esac
    names+=("$name"); modes+=("$mode"); paths+=("$rest")
done < "$TBL"

mode_of() { local i; for i in "${!names[@]}"; do [ "${names[$i]}" = "$1" ] && { echo "${modes[$i]}"; return; }; done; }

# --- which tests --------------------------------------------------------
# A change under any of these can alter every test: the whole list, said so.
FULL_PREFIXES=(abi/ kernel/src/ipc Cargo.toml Cargo.lock rust-toolchain.toml Makefile corrode scripts/test-run.sh scripts/tests.tbl .cargo/)
# A change here cannot alter a test: nothing runs for it.
INERT_PREFIXES=(docs/ README.md PROGRESS.md LICENSE .gitignore verdigris/README.md verdigris/DESIGN.md scripts/corrode-mcp.py)
selected=()
add_test() { local t; for t in "${selected[@]:-}"; do [ "$t" = "$1" ] && return; done; selected+=("$1"); }

if [ "$MODE" = all ] && [ -n "${TESTS:-}" ]; then
    # TESTS="a-test b-test": only those, each still run as the table says
    for n in ${TESTS//,/ }; do
        [ -n "$(mode_of "$n")" ] || { echo "test-run: '$n' is not in $TBL" >&2; exit 2; }
        add_test "$n"
    done
elif [ "$MODE" = all ]; then
    for n in "${names[@]}"; do add_test "$n"; done
else
    if [ -s build/test-changed.txt ] && [ -f build/test-changed.basis ]; then
        changed=$(cat build/test-changed.txt); basis=$(cat build/test-changed.basis)
    elif [ -n "${SINCE:-}" ]; then
        changed=$(git diff --name-only "$SINCE" 2>/dev/null)
        basis="since $SINCE"
    else
        changed=$( { git diff --name-only HEAD; git ls-files -o --exclude-standard; } 2>/dev/null | sort -u)
        basis="the working tree against HEAD"
        if [ -z "$changed" ]; then
            changed=$(git diff --name-only HEAD~1 HEAD 2>/dev/null)
            basis="the last commit (the tree is clean)"
        fi
    fi
    echo "test-quick: what changed: $basis"
    full=
    while IFS= read -r p; do
        [ -n "$p" ] || continue
        hit=
        for f in "${FULL_PREFIXES[@]}"; do
            case "$p" in "$f"*) echo "  $p -> the full list ($f is shared by every test)"; full=1; hit=1; break;; esac
        done
        [ -n "$hit" ] && continue
        for f in "${INERT_PREFIXES[@]}"; do
            case "$p" in "$f"*) echo "  $p -> nothing (documentation or tooling the tests do not read)"; hit=1; break;; esac
        done
        [ -n "$hit" ] && continue
        chosen=()
        for i in "${!names[@]}"; do
            for x in ${paths[$i]}; do
                case "$p" in "$x"*) chosen+=("${names[$i]}"); break;; esac
            done
        done
        if [ ${#chosen[@]} -eq 0 ]; then
            echo "  $p -> the full list (no row in scripts/tests.tbl names it)"
            full=1
        else
            echo "  $p -> ${chosen[*]}"
            for t in "${chosen[@]}"; do add_test "$t"; done
        fi
    done <<< "$changed"
    if [ -n "$full" ]; then
        echo "test-quick: falling back to the full list"
        selected=(); for n in "${names[@]}"; do add_test "$n"; done
    fi
    if [ ${#selected[@]} -eq 0 ]; then
        echo "test-quick: nothing changed that a test reads; nothing to run"
        exit 0
    fi
    echo "test-quick: running ${#selected[@]} test(s): ${selected[*]}"
fi

# --- running one --------------------------------------------------------
LOGS=build/test-runs
mkdir -p "$LOGS" build/par

# The Makefile prints "name: what it checked   PASS" or "... FAIL" and never
# fails its own exit status for a failed check, so read the verdicts.
verdict() { # verdict LOG STATUS
    if [ "$2" -ne 0 ] || grep -aqE '(^|[[:space:]])FAIL[[:space:]]*$' "$1"; then echo FAIL
    elif grep -aqE '(^|[[:space:]])PASS[[:space:]]*$' "$1"; then echo PASS
    else echo RAN; fi
}

report_failure() { # report_failure NAME OUT LOG
    local name=$1 out=$2 log=$3 shots
    echo "---- $name: last 30 lines of $out/serial.log"
    if [ -s "$out/serial.log" ]; then tail -n 30 "$out/serial.log" | tr -d '\r'
    else echo "(no serial log; the test's own output, last 30 lines:)"; tail -n 30 "$log"; fi
    # Its screenshots: the PNGs it says it wrote, or else the ones named after
    # it (vault-test's vault-locked.png) that appeared while it ran. Not every
    # new PNG: under -j another test is writing its own at the same time.
    shots=$(grep -ao 'wrote [^ ]*\.png' "$log" | cut -d' ' -f2)
    [ -n "$shots" ] || shots=$(find build -maxdepth 1 -name "${name%-test}*.png" -newer "$LOGS/$name.start" 2>/dev/null | sort)
    if [ -n "$shots" ]; then echo "---- $name: screenshot: $(echo $shots)"; else echo "---- $name: no screenshot"; fi
    echo "----"
}

run_test() { # run_test NAME -> writes $LOGS/NAME.{out,status,secs}
    local name=$1 out start m flags=()
    m=$(mode_of "$name")
    if [ "$m" = par ]; then out=build/par/$name; flags=(-o iso OUT="$out"); mkdir -p "$out"; rm -f "$out/serial.log"
    else out=build; fi
    start=$SECONDS
    touch "$LOGS/$name.start"
    if [ "$name" = unit ]; then make test > "$LOGS/$name.out" 2>&1
    else make "${flags[@]}" "$name" > "$LOGS/$name.out" 2>&1; fi
    echo $? > "$LOGS/$name.status"
    echo $((SECONDS - start)) > "$LOGS/$name.secs"
}

pass=0; fail=0; ran=0; failed=()
finish() { # finish NAME: print its one line (and the failure's evidence)
    local name=$1 st secs v m out
    st=$(cat "$LOGS/$name.status"); secs=$(cat "$LOGS/$name.secs")
    m=$(mode_of "$name")
    if [ "$name" = unit ]; then
        # `cargo test` reports "test result: ok" per crate, FAILED on a failure.
        if [ "$st" -eq 0 ] && ! grep -aq 'FAILED\|panicked' "$LOGS/$name.out"; then v=PASS; else v=FAIL; fi
    else v=$(verdict "$LOGS/$name.out" "$st"); fi
    printf '%-4s %-22s %4ss\n' "$v" "$name" "$secs"
    case $v in
        PASS) pass=$((pass + 1));;
        RAN)  ran=$((ran + 1));;
        FAIL) fail=$((fail + 1)); failed+=("$name")
              if [ "$name" = unit ]; then echo "---- unit: last 30 lines of its output"; tail -n 30 "$LOGS/$name.out"; echo "----"
              else out=build; [ "$m" = par ] && out=build/par/$name; report_failure "$name" "$out" "$LOGS/$name.out"; fi;;
    esac
}

# --- the image ---------------------------------------------------------
want_boot=
for n in "${selected[@]}"; do [ "$n" != unit ] && want_boot=1; done
if [ -n "$want_boot" ]; then
    echo "test-run: building the image once"
    if ! make iso > "$LOGS/iso.out" 2>&1; then
        echo "FAIL iso: the image did not build; last 30 lines:"; tail -n 30 "$LOGS/iso.out"; exit 1
    fi
fi

T0=$SECONDS
parlist=(); serlist=(); featlist=()
for n in "${selected[@]}"; do
    case "$(mode_of "$n")" in
        host) ;;
        par)  parlist+=("$n");;
        ser)  case "$n" in prompt-test|fault-test|wx-test|stack-test|user-test) featlist+=("$n");; *) serlist+=("$n");; esac;;
    esac
done
# the host tests share the cargo build directory with nothing a boot test
# touches except `make iso`'s cargo, which has finished by now
for n in "${selected[@]}"; do [ "$(mode_of "$n")" = host ] && { run_test "$n"; finish "$n"; }; done

# parallel group: at most JOBS at a time, one line as each finishes
running=0; pids=(); pnames=()
reap_one() {
    local i
    wait -n 2>/dev/null
    for i in "${!pids[@]}"; do
        if ! kill -0 "${pids[$i]}" 2>/dev/null; then
            finish "${pnames[$i]}"
            unset 'pids[i]' 'pnames[i]'; running=$((running - 1)); pids=("${pids[@]}"); pnames=("${pnames[@]}")
            return
        fi
    done
}
for n in "${parlist[@]}"; do
    while [ "$running" -ge "$JOBS" ]; do reap_one; done
    run_test "$n" & pids+=("$!"); pnames+=("$n"); running=$((running + 1))
done
while [ "$running" -gt 0 ]; do reap_one; done

for n in "${serlist[@]}" "${featlist[@]}"; do run_test "$n"; finish "$n"; done
# the feature tests leave a kernel built with a feature in the image
if [ ${#featlist[@]} -gt 0 ]; then make iso > "$LOGS/iso.out" 2>&1 || echo "test-run: warning: the plain image did not rebuild after the feature tests"; fi

total=$((pass + fail + ran))
echo "test-run: $total test(s) in $((SECONDS - T0))s: $pass PASS, $fail FAIL, $ran RAN (no check of their own)  [JOBS=$JOBS]"
[ "$fail" -eq 0 ] || { echo "test-run: failed: ${failed[*]}"; exit 1; }
exit 0
