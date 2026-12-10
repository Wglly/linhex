#!/usr/bin/env bash
# Collects the binary and packages into dist/ with a checksum file.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
VER="${VERSION%%-*}"
mkdir -p dist
install -m755 target/release/linhex dist/linhex
[[ -f packaging/linhex_${VER}_amd64.deb ]] && cp -f packaging/linhex_${VER}_amd64.deb dist/
[[ -f packaging/arch/linhex-$VER-1-x86_64.pkg.tar.zst ]] && \
  cp -f packaging/arch/linhex-$VER-1-x86_64.pkg.tar.zst dist/
(cd dist && sha256sum \
  linhex \
  linhex-$VER-linux-x86_64.tar.gz \
  linhex_${VER}_amd64.deb \
  linhex-$VER-1-x86_64.pkg.tar.zst 2>/dev/null > SHA256SUMS || true)
cat > dist/INSTALL.txt <<TXT
LinHex $VER — installation

Portable:  tar xzf linhex-$VER-linux-x86_64.tar.gz
           cd linhex-$VER-linux-x86_64 && sudo ./install.sh
Debian:    sudo apt install ./linhex_${VER}_amd64.deb
Arch:      sudo pacman -U linhex-$VER-1-x86_64.pkg.tar.zst

Writes go through pkexec; reads need no root.
TXT
echo "dist contents:"
ls -la dist
