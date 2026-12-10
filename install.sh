#!/usr/bin/env bash
# Local installer. Defaults to /usr/local; override with PREFIX=/usr.
set -euo pipefail

PREFIX="${PREFIX:-/usr/local}"
DESTDIR="${DESTDIR:-}"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BINARY="$ROOT_DIR/target/release/linhex"

if [[ ! -x "$BINARY" ]]; then
    echo "error: $BINARY not found; run 'cargo build --release' first" >&2
    exit 1
fi
if [[ -z "$DESTDIR" && "$(id -u)" -ne 0 ]]; then
    echo "error: run with sudo, or set DESTDIR to a writable staging directory" >&2
    exit 1
fi

install -Dm755 "$BINARY" "$DESTDIR$PREFIX/bin/linhex"
install -Dm644 "$ROOT_DIR/assets/linhex.desktop" "$DESTDIR$PREFIX/share/applications/linhex.desktop"
install -Dm644 "$ROOT_DIR/assets/linhex.svg" "$DESTDIR$PREFIX/share/icons/hicolor/scalable/apps/linhex.svg"
install -Dm644 "$ROOT_DIR/assets/linhex-256.png" "$DESTDIR$PREFIX/share/icons/hicolor/256x256/apps/linhex.png"
install -Dm644 "$ROOT_DIR/assets/org.linhex.LinHex.metainfo.xml" \
    "$DESTDIR$PREFIX/share/metainfo/org.linhex.LinHex.metainfo.xml"
install -Dm644 "$ROOT_DIR/LICENSE" "$DESTDIR$PREFIX/share/licenses/linhex/LICENSE"

if [[ -z "$DESTDIR" ]]; then
    update-desktop-database "$PREFIX/share/applications" 2>/dev/null || true
    gtk-update-icon-cache -qtf "$PREFIX/share/icons/hicolor" 2>/dev/null || true
fi

echo "installed LinHex to $DESTDIR$PREFIX"
echo "run: $PREFIX/bin/linhex"
