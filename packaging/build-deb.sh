#!/usr/bin/env bash
# Builds a simple .deb without debhelper; requires dpkg-deb.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
HAVE_DPKG_DEB=0
if command -v dpkg-deb >/dev/null; then HAVE_DPKG_DEB=1; fi
if [[ "$HAVE_DPKG_DEB" -eq 0 ]] && ! command -v ar >/dev/null; then
  echo "error: need dpkg-deb, or binutils (ar) to assemble the package" >&2
  exit 1
fi
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
VER="${VERSION%%-*}"
ARCH="$(dpkg --print-architecture 2>/dev/null || echo amd64)"
STAGE="$ROOT/packaging/deb-root"
rm -rf "$STAGE"
mkdir -p "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/scalable/apps" "$STAGE/usr/share/icons/hicolor/256x256/apps" "$STAGE/usr/share/metainfo" \
  "$STAGE/usr/share/doc/linhex"
install -Dm755 target/release/linhex "$STAGE/usr/bin/linhex"
install -Dm644 assets/linhex.desktop "$STAGE/usr/share/applications/linhex.desktop"
install -Dm644 assets/linhex.svg "$STAGE/usr/share/icons/hicolor/scalable/apps/linhex.svg"
install -Dm644 assets/linhex-256.png "$STAGE/usr/share/icons/hicolor/256x256/apps/linhex.png"
install -Dm644 assets/org.linhex.LinHex.metainfo.xml \
  "$STAGE/usr/share/metainfo/org.linhex.LinHex.metainfo.xml"
install -Dm644 LICENSE "$STAGE/usr/share/doc/linhex/copyright"
cat > "$STAGE/DEBIAN/control" <<CONTROL
Package: linhex
Version: $VER
Section: utils
Priority: optional
Architecture: $ARCH
Maintainer: LinHex contributors <linhex@example.invalid>
Depends: libc6, libxkbcommon0, libwayland-client0, libgl1, util-linux, pkexec | policykit-1
Recommends: smartmontools, e2fsprogs, btrfs-progs, xfsprogs, dosfstools, exfatprogs, ntfs-3g, parted
Description: Material Design 3 disk and partition manager
 Rust desktop utility for inspecting disks and partitions, creating,
 deleting and formatting partitions through pkexec, backing up raw disk
 images, reading SMART health and scanning for lost partition signatures.
CONTROL
DEB="packaging/linhex_${VER}_${ARCH}.deb"
if [[ "$HAVE_DPKG_DEB" -eq 1 ]]; then
  dpkg-deb --build --root-owner-group "$STAGE" "$DEB"
else
  # Minimal Debian package assembled with binutils when dpkg-deb is absent.
  TMP="$(mktemp -d)"
  echo "2.0" > "$TMP/debian-binary"
  tar -czf "$TMP/control.tar.gz" -C "$STAGE/DEBIAN" .
  tar -czf "$TMP/data.tar.gz" -C "$STAGE" --exclude=DEBIAN .
  ( cd "$TMP" && ar r "$ROOT/$DEB" debian-binary control.tar.gz data.tar.gz >/dev/null )
  rm -rf "$TMP"
fi
echo "built $DEB"
