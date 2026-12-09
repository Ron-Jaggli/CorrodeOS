#!/usr/bin/env bash
# Build testdata/tool/main.rs into tool.exe: a Windows program made by rustc
# for x86_64-pc-windows-msvc and linked by rust-lld, as verdigris/scripts/
# dir-exe.sh makes dir.exe. No Windows toolchain, no network, no mingw: `core`
# is compiled from the toolchain's own rust-src (RUSTC_BOOTSTRAP lets a stable
# rustc do it, for this script only). Needs `rustup component add rust-src`.
set -euo pipefail
out=${1:?usage: build-tool.sh OUT.exe}
here=$(cd "$(dirname "$0")" && pwd)
lib=$(rustc --print sysroot)/lib/rustlib/src/rust/library
[ -d "$lib" ] || { echo "build-tool: no rust-src (rustup component add rust-src)" >&2; exit 77; }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export RUSTC_BOOTSTRAP=1
flags=(--target x86_64-pc-windows-msvc -C opt-level=s -C panic=abort)
rustc --edition 2024 --crate-type rlib --crate-name core "${flags[@]}" \
    -o "$tmp/libcore.rlib" "$lib/core/src/lib.rs"
rustc --edition 2024 --crate-type rlib --crate-name compiler_builtins "${flags[@]}" -L "$tmp" \
    --cfg 'feature="compiler-builtins"' --cfg 'feature="unmangled-names"' \
    --cfg 'feature="mem"' --cfg 'feature="arch"' --cfg mem_unaligned --cfg f16_enabled \
    --cap-lints allow -o "$tmp/libcompiler_builtins.rlib" \
    "$lib/compiler-builtins/compiler-builtins/src/lib.rs"
rustc --edition 2021 --crate-type bin --crate-name tool "${flags[@]}" -L "$tmp" \
    -C linker=rust-lld -C link-arg=/ENTRY:start -C link-arg=/SUBSYSTEM:CONSOLE \
    -C link-arg=/NODEFAULTLIB -o "$tmp/tool.exe" "$here/tool/main.rs"
cp "$tmp/tool.exe" "$out"
