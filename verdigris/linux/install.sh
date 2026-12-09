#!/usr/bin/env bash
# Install Verdigris for Linux from this checkout.
#
#   ./install.sh                  into ~/.local (no root needed)
#   sudo ./install.sh --system    into /usr/local
#   ./install.sh --prefix DIR     into DIR
#   ./install.sh --associate      also make it what opens .exe files in your
#                                 file manager (a Terminal=true launcher)
#   sudo ./install.sh --system --binfmt
#                                 also let the kernel run ./prog.exe directly
#   ./install.sh --uninstall      take it all back out (same prefix flags)
#
# It builds with cargo (Rust 1.88 or newer; rustup.rs, or your distro's), and
# needs no network when cargo has nothing to fetch, which it does not.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
prefix=
associate=0
binfmt=0
uninstall=0
system=0

usage() { sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'; }

while [ $# -gt 0 ]; do
    case $1 in
        --prefix) prefix=${2:?--prefix needs a directory}; shift ;;
        --system) system=1 ;;
        --associate) associate=1 ;;
        --binfmt) binfmt=1 ;;
        --uninstall) uninstall=1 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "install.sh: unknown option $1" >&2; usage >&2; exit 2 ;;
    esac
    shift
done

if [ -z "$prefix" ]; then
    if [ "$system" = 1 ] || [ "$(id -u)" = 0 ]; then prefix=/usr/local; else prefix=$HOME/.local; fi
fi

if [ "$(uname -s)" != Linux ] || [ "$(uname -m)" != x86_64 ]; then
    echo "install.sh: Verdigris runs 64-bit Windows programs natively, so it needs x86-64 Linux." >&2
    exit 1
fi

bin=$prefix/bin
share=$prefix/share

if [ "$uninstall" = 1 ]; then
    rm -fv "$bin/verdigris" "$bin/verdigris-open" "$share/man/man1/verdigris.1" "$share/applications/verdigris.desktop" \
        "$share/verdigris/verdigris.binfmt"
    rmdir "$share/verdigris" 2>/dev/null || true
    rm -fv /etc/binfmt.d/verdigris.conf 2>/dev/null || true
    command -v update-desktop-database >/dev/null && update-desktop-database "$share/applications" 2>/dev/null || true
    echo "Verdigris is removed from $prefix."
    exit 0
fi

command -v cargo >/dev/null || {
    echo "install.sh: no cargo. Install Rust: https://rustup.rs (or your distro's 'rust' package)." >&2
    exit 1
}

echo ":: building (release)"
(cd "$here" && cargo build --release --locked)

echo ":: installing into $prefix"
exe=$here/target/x86_64-unknown-linux-gnu/release/verdigris
install -Dm755 "$exe" "$bin/verdigris"
install -Dm755 "$here/packaging/verdigris-open" "$bin/verdigris-open"
install -Dm644 "$here/packaging/verdigris.1" "$share/man/man1/verdigris.1"
install -Dm644 "$here/packaging/verdigris.desktop" "$share/applications/verdigris.desktop"
install -Dm644 "$here/packaging/verdigris.binfmt" "$share/verdigris/verdigris.binfmt"
sed -i "s|@BINDIR@|$bin|" "$share/verdigris/verdigris.binfmt"
command -v update-desktop-database >/dev/null && update-desktop-database "$share/applications" 2>/dev/null || true

if [ "$associate" = 1 ]; then
    for type in application/vnd.microsoft.portable-executable application/x-msdownload \
                application/x-ms-dos-executable application/x-dosexec; do
        xdg-mime default verdigris.desktop "$type" 2>/dev/null || true
    done
    echo ":: .exe files now open with Verdigris (xdg-mime default verdigris.desktop ...)"
fi

if [ "$binfmt" = 1 ]; then
    if [ "$(id -u)" != 0 ]; then
        echo "install.sh: --binfmt writes /etc/binfmt.d, which needs root (sudo ./install.sh --system --binfmt)." >&2
        exit 1
    fi
    if [ -e /proc/sys/fs/binfmt_misc/DOSWin ] || [ -e /proc/sys/fs/binfmt_misc/wine ]; then
        echo "install.sh: Wine owns the MZ signature (binfmt_misc). Remove it first:" >&2
        echo "    echo -1 | sudo tee /proc/sys/fs/binfmt_misc/{DOSWin,wine}" >&2
        exit 1
    fi
    install -Dm644 "$share/verdigris/verdigris.binfmt" /etc/binfmt.d/verdigris.conf
    systemctl restart systemd-binfmt 2>/dev/null || echo "$(grep -v '^#' /etc/binfmt.d/verdigris.conf)" > /proc/sys/fs/binfmt_misc/register
    echo ":: the kernel now runs ./prog.exe through Verdigris"
fi

echo
"$bin/verdigris" --version
case ":$PATH:" in
    *":$bin:"*) ;;
    *) echo "Note: $bin is not on your PATH. Add it:  export PATH=\"$bin:\$PATH\"" ;;
esac
case ":${MANPATH:-}:" in *":$share/man:"*|"::") ;; *) [ "$prefix" = "$HOME/.local" ] && echo "Note: for 'man verdigris', add $share/man to MANPATH." ;; esac
echo "Try:  verdigris --help     (and  verdigris --check prog.exe  to see if a program will run)"
