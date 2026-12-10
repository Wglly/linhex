<p align="center"><img src="docs/images/linhex-logo.png" width="104" alt="LinHex logo"></p>

<h1 align="center">LinHex</h1>

<p align="center">
  <b>English</b> · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="https://github.com/Wglly/linhex/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Wglly/linhex/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/Wglly/linhex/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Wglly/linhex?label=release&amp;color=2ea44f"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/github/license/Wglly/linhex?label=license&amp;color=2ea44f"></a>
  <img alt="Rust 1.85+" src="https://img.shields.io/badge/rust-1.85%2B-orange?logo=rust&amp;logoColor=white">
  <img alt="Linux" src="https://img.shields.io/badge/platform-Linux-2f6f3e?logo=linux&amp;logoColor=white">
  <img alt="Material Design 3" src="https://img.shields.io/badge/UI-Material%20Design%203-6750A4">
</p>

<p align="center"><strong>A Material Design 3 disk and partition manager for Linux</strong><br>Rust + egui · Arch / Debian / Fedora</p>

LinHex is an independent, MIT-licensed take on the everyday DiskGenius workflows: disk and
partition overview, GPT/MBR inspection, create/delete/format, raw image backup and restore,
SMART health and a read-only lost-partition signature scan. The entire UI — colours, shapes,
motion — is drawn by Rust; there is no web view and no GTK/Qt runtime dependency.

> **On "porting DiskGenius to Linux"**
>
> DiskGenius is proprietary and contains large filesystem/recovery engines plus licensing
> components. A byte-for-byte port is neither practical nor permitted. LinHex is a clean-room
> reimplementation of the core workflows; it contains no DiskGenius code, icons, strings or
> decompiled output, and does not claim feature parity.

## Screenshots

| Overview | Partitions |
| :--: | :--: |
| ![Overview](docs/images/linhex-overview.png) | ![Partitions](docs/images/linhex-partitions.png) |

| Toolbox | Health |
| :--: | :--: |
| ![Tools](docs/images/linhex-tools.png) | ![Health](docs/images/linhex-health.png) |

| New partition | About |
| :--: | :--: |
| ![Dialog](docs/images/linhex-new-partition.png) | ![About](docs/images/linhex-about.png) |

| Hex editor | Appearance |
| :--: | :--: |
| ![Hex](docs/images/linhex-hex.png) | ![Theme](docs/images/linhex-theme.png) |

| File recovery scan | Recovery file details |
| :--: | :--: |
| ![Recovery scan](docs/images/linhex-recover.png) | ![Recovery details](docs/images/linhex-recover-details.png) |

| Local disks / partitions | Raw-disk read-only view |
| :--: | :--: |
| ![Disks](docs/images/linhex-disks.png) | ![Raw disk](docs/images/linhex-rawdisk.png) |

| File recovery / decrypt mode |
| :--: |
| ![Recovery](docs/images/linhex-recovery.png) |

| Built-in file browser / search |
| :--: |
| ![Browser](docs/images/linhex-browser.png) |

## Features

| Capability | Status |
| --- | :--: |
| Disk / partition / mount / usage overview (`lsblk`, `df`, no root) | ✅ |
| GPT / MBR parser with CRC32 and GUID type names | ✅ |
| Create partition (`sfdisk`, 1 MiB aligned, GPT/MBR types) | ✅ |
| Delete partition (refuses mounted targets) | ✅ |
| Format ext4 / Btrfs / XFS / FAT32 / exFAT / NTFS / swap | ✅ |
| Raw whole-disk image backup | ✅ |
| Restore image (requires typing `ERASE`) | ✅ |
| SMART health and attributes (`smartctl --json`) | ✅ |
| Lost-partition signature scan (read-only) | ✅ |
| Theme presets + per-role custom colours, light/dark, persisted | ✅ |
| Hex editor: Hex/ASCII/UTF-16 views, edit, insert, undo/redo, find/goto | ✅ |
| XOR/ADD/SUB/ROL/ROR/SHL/SHR/NOT/NEG, bit/nibble/byte swaps, reverse | ✅ |
| UTF-8↔UTF-16, Base64, URL, hex-text, ROT13 transcoding | ✅ |
| Single-byte XOR analysis, CRC32/Adler32/MD5/SHA-256, inspector | ✅ |
| Local raw disk list + paged read-only view via pkexec | ✅ | Whole disks and partitions; unloaded sectors show `??`; no physical writes |
| Standalone file recovery/decrypt mode | ✅ | Disk-style UI; transforms/transcodes; output defaults to `<source>.recovered`, source never overwritten |
| Built-in file browser | ✅ | Directory navigation, filename search, recursive/hidden filters, double-click open, recovery open, paste button |
| File-level disk recovery scan | ✅ | Signature carving (JPEG/PNG/PDF/ZIP/RAR/7z/ELF/SQLite/MP3/MP4, …), start block/cluster, size, confidence, details and export |
| Unified toolbox | ✅ | Hex editor and recovery scan are launched from the Toolbox; `← Toolbox` returns from both |
| Move / resize partitions | ⛔ planned |
| File recovery / carving | ⛔ planned |
| Secure erase, verified clone, boot repair | ⛔ planned |

## Prebuilt artifacts on this machine

`dist/` contains a portable tarball, a Debian package, an Arch package, the release binary
and `SHA256SUMS` (see `dist/INSTALL.txt`).

## Install (from source)

Arch:

```bash
sudo pacman -S --needed base-devel rust util-linux polkit smartmontools \
  e2fsprogs btrfs-progs xfsprogs dosfstools exfatprogs ntfs-3g parted
cargo build --release && sudo ./install.sh
```

Debian / Ubuntu:

```bash
sudo apt install build-essential cargo pkg-config libxkbcommon-dev libwayland-dev \
  libgl1-mesa-dev util-linux policykit-1 smartmontools \
  e2fsprogs btrfs-progs xfsprogs dosfstools exfatprogs ntfs-3g parted
cargo build --release && sudo ./install.sh
```

Fedora:

```bash
sudo dnf install gcc gcc-c++ cargo pkg-config libxkbcommon-devel wayland-devel \
  mesa-libGL-devel util-linux polkit smartmontools \
  e2fsprogs btrfs-progs xfsprogs dosfstools exfatprogs ntfs-3g parted
cargo build --release && sudo ./install.sh
```

Arch users can also use `packaging/arch/PKGBUILD`. Packaging notes for all three families are
in [docs/PACKAGING.md](docs/PACKAGING.md).

## Run

```bash
linhex                 # GUI
linhex --selftest      # JSON disk/environment report for troubleshooting
```

Reads are unprivileged. Every write re-executes the binary as a pkexec helper, so polkit asks
for authorization once per operation. Back up a disk to an image before changing its table.

## Security model

- UI runs as the user; only the small helper runs as root, through `pkexec`.
- Commands use argument arrays, never a shell string.
- Paths must resolve to block devices under `/dev`; mounted disks/partitions (including
  LUKS/LVM children reported by `lsblk`) are refused.
- Restore requires the literal confirmation `ERASE` and an image no larger than the target.

See [docs/SAFETY.md](docs/SAFETY.md).

## Build and test

```bash
cargo test
./target/release/linhex --selftest
```

Destructive logic can be exercised on image files without root:

```bash
truncate -s 64M /tmp/disk.img
printf 'label: gpt\nstart=2048,size=8192,type=L\n' | sfdisk /tmp/disk.img
LINHEX_ALLOW_IMAGE=1 ./target/release/linhex --helper table '{"device":"/tmp/disk.img"}'
```

## Architecture

`disk` · `table` · `smart` · `scan` · `ops` (privileged helper) · `hexedit` (editor model,
transforms, checksums) · `settings` · `ui` (MD3 shell, pages, dialogs, hex UI, hand-drawn icons,
theme). Details and the helper JSON contract are in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md);
the workflow mapping is in [docs/COMPARISON.md](docs/COMPARISON.md). File carving is covered in
[docs/RECOVERY.md](docs/RECOVERY.md); the mark is documented in [docs/BRAND.md](docs/BRAND.md).

## License

MIT. “DiskGenius” is a trademark of its owner; this project is unaffiliated and independent.
