#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
if ! command -v rpmbuild >/dev/null; then
  echo "error: rpmbuild is required (install rpm-build)" >&2
  exit 1
fi
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
VER="${VERSION%%-*}"
TOP="$ROOT/packaging/rpmbuild"
rm -rf "$TOP"
mkdir -p "$TOP"/{SOURCES,SPECS,BUILD,RPMS,SRPMS}
tar --exclude=target --exclude=.git --exclude=packaging/rpmbuild \
    -czf "$TOP/SOURCES/linhex-$VER.tar.gz" \
    --transform "s,^\.,linhex-$VER," .
cp packaging/rpm/linhex.spec "$TOP/SPECS/"
rpmbuild --define "_topdir $TOP" -ba "$TOP/SPECS/linhex.spec"
echo "RPMs under $TOP/RPMS"
