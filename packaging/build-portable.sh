#!/usr/bin/env bash
# Creates a dist/ tarball that can be unpacked and installed on any glibc distro.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
VER="${VERSION%%-*}"
DIST="$ROOT/dist"
STAGE="$DIST/linhex-$VER-linux-x86_64"
if [[ ! -x target/release/linhex ]]; then
  echo "error: build first with: cargo build --release --locked" >&2
  exit 1
fi
rm -rf "$STAGE" "$DIST/linhex-$VER-linux-x86_64.tar.gz"
mkdir -p "$STAGE"/{bin,share/applications,share/icons/hicolor/scalable/apps,share/icons/hicolor/256x256/apps,share/metainfo,share/licenses/linhex}
install -m755 target/release/linhex "$STAGE/bin/linhex"
install -m644 assets/linhex.desktop "$STAGE/share/applications/linhex.desktop"
install -m644 assets/linhex.svg "$STAGE/share/icons/hicolor/scalable/apps/linhex.svg"
install -m644 assets/linhex-256.png "$STAGE/share/icons/hicolor/256x256/apps/linhex.png"
install -m644 assets/org.linhex.LinHex.metainfo.xml "$STAGE/share/metainfo/org.linhex.LinHex.metainfo.xml"
install -m644 LICENSE "$STAGE/share/licenses/linhex/LICENSE"
install -m644 README.zh-CN.md "$STAGE/README.zh-CN.md"
install -m644 README.md "$STAGE/README.md"
cat > "$STAGE/install.sh" <<'INNER'
#!/usr/bin/env bash
set -euo pipefail
PREFIX="${PREFIX:-/usr/local}"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [[ "$(id -u)" -ne 0 ]]; then echo "run with sudo" >&2; exit 1; fi
install -Dm755 "$HERE/bin/linhex" "$PREFIX/bin/linhex"
install -Dm644 "$HERE/share/applications/linhex.desktop" "$PREFIX/share/applications/linhex.desktop"
install -Dm644 "$HERE/share/icons/hicolor/scalable/apps/linhex.svg" "$PREFIX/share/icons/hicolor/scalable/apps/linhex.svg"
install -Dm644 "$HERE/share/icons/hicolor/256x256/apps/linhex.png" "$PREFIX/share/icons/hicolor/256x256/apps/linhex.png"
install -Dm644 "$HERE/share/metainfo/org.linhex.LinHex.metainfo.xml" "$PREFIX/share/metainfo/org.linhex.LinHex.metainfo.xml"
install -Dm644 "$HERE/share/licenses/linhex/LICENSE" "$PREFIX/share/licenses/linhex/LICENSE"
update-desktop-database "$PREFIX/share/applications" 2>/dev/null || true
gtk-update-icon-cache -qtf "$PREFIX/share/icons/hicolor" 2>/dev/null || true
echo "installed to $PREFIX"
INNER
chmod +x "$STAGE/install.sh"
tar -C "$DIST" -czf "$DIST/linhex-$VER-linux-x86_64.tar.gz" "linhex-$VER-linux-x86_64"
echo "built $DIST/linhex-$VER-linux-x86_64.tar.gz"
