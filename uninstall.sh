#!/usr/bin/env bash
set -euo pipefail
PREFIX="${PREFIX:-/usr/local}"
DESTDIR="${DESTDIR:-}"
if [[ -z "$DESTDIR" && "$(id -u)" -ne 0 ]]; then
    echo "error: run with sudo, or set DESTDIR" >&2
    exit 1
fi
rm -f "$DESTDIR$PREFIX/bin/linhex" \
      "$DESTDIR$PREFIX/share/applications/linhex.desktop" \
      "$DESTDIR$PREFIX/share/icons/hicolor/scalable/apps/linhex.svg" \
      "$DESTDIR$PREFIX/share/icons/hicolor/256x256/apps/linhex.png" \
      "$DESTDIR$PREFIX/share/metainfo/org.linhex.LinHex.metainfo.xml" \
      "$DESTDIR$PREFIX/share/licenses/linhex/LICENSE"
rmdir "$DESTDIR$PREFIX/share/licenses/linhex" 2>/dev/null || true
update-desktop-database "$DESTDIR$PREFIX/share/applications" 2>/dev/null || true
echo "LinHex removed"
