#!/usr/bin/env bash
# Cached builder for Windows x86_64-pc-windows-msvc test EXEs/DLLs (pure rustc +
# rust-lld using rust-src, zero external SDK/mingw) and native Linux .so plugins.
set -euo pipefail

cache=${1:?usage: build-win.sh CACHE_DIR exe|dll|so SRC OUT}
mode=${2:?usage: build-win.sh CACHE_DIR exe|dll|so SRC OUT}
src=${3:?usage: build-win.sh CACHE_DIR exe|dll|so SRC OUT}
out=${4:?usage: build-win.sh CACHE_DIR exe|dll|so SRC OUT}

mkdir -p "$cache" "$(dirname "$out")"

if [ "$mode" = "so" ]; then
    exec rustc --edition 2021 --crate-type cdylib -O -o "$out" "$src"
fi

lib=$(rustc --print sysroot)/lib/rustlib/src/rust/library
[ -d "$lib" ] || { echo "build-win: no rust-src (rustup component add rust-src)" >&2; exit 77; }

export RUSTC_BOOTSTRAP=1
flags=(--target x86_64-pc-windows-msvc -C opt-level=s -C panic=abort)

{
    flock 9
    if [ ! -f "$cache/libcore.rlib" ] || [ ! -f "$cache/libcompiler_builtins.rlib" ]; then
        tmp=$(mktemp -d)
        rustc --edition 2024 --crate-type rlib --crate-name core "${flags[@]}" \
            -o "$tmp/libcore.rlib" "$lib/core/src/lib.rs"
        rustc --edition 2024 --crate-type rlib --crate-name compiler_builtins "${flags[@]}" -L "$tmp" \
            --cfg 'feature="compiler-builtins"' --cfg 'feature="unmangled-names"' \
            --cfg 'feature="mem"' --cfg 'feature="arch"' --cfg mem_unaligned --cfg f16_enabled \
            --cap-lints allow -o "$tmp/libcompiler_builtins.rlib" \
            "$lib/compiler-builtins/compiler-builtins/src/lib.rs"
        mv -f "$tmp/libcore.rlib" "$cache/libcore.rlib"
        mv -f "$tmp/libcompiler_builtins.rlib" "$cache/libcompiler_builtins.rlib"
        rm -rf "$tmp"
    fi
} 9>"$cache/.build.lock"

stem=$(basename "$src" .rs | tr '-' '_')
if [ "$mode" = "dll" ]; then
    rustc --edition 2021 --crate-type cdylib --crate-name "$stem" "${flags[@]}" -L "$cache" \
        -C linker=rust-lld -C link-arg=/DLL -C link-arg=/ENTRY:DllMain \
        -C link-arg=/NODEFAULTLIB -o "$out" "$src"
elif [ "$mode" = "exe" ]; then
    rustc --edition 2021 --crate-type bin --crate-name "$stem" "${flags[@]}" -L "$cache" \
        -C linker=rust-lld -C link-arg=/ENTRY:start -C link-arg=/SUBSYSTEM:CONSOLE \
        -C link-arg=/NODEFAULTLIB -o "$out" "$src"
else
    echo "build-win: unknown mode $mode (expected exe|dll|so)" >&2
    exit 2
fi
