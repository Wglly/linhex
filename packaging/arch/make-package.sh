#!/usr/bin/env bash
# Builds a local Arch package from the current checkout.
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
VER="${VERSION%%-*}"
rm -f "$HERE/linhex-$VER.tar.gz"
tar --exclude=target --exclude=.git --exclude='packaging/arch/src' \
    --exclude='packaging/arch/pkg' --exclude='packaging/arch/*.pkg.tar.zst' \
    --exclude='packaging/arch/linhex-*.tar.gz' \
    -czf "$HERE/linhex-$VER.tar.gz" \
    --transform "s,^\.,linhex-$VER," -C "$ROOT" .
cd "$HERE"
makepkg --noconfirm --cleanbuild --force
echo
echo "Package(s):"
ls -1 ./*.pkg.tar.zst
