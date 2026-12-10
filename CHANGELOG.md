# Changelog

## 0.4.1 — 2026-12-10

- Final monochrome LinHex mark used in the top bar, About page, window icon, desktop icon and
  package hicolor assets; all green/mint logo variants removed.
- Toolbox is the single entry point for the hex editor and file recovery scan; main rail trimmed
  to six pages with “← Toolbox” breadcrumbs.
- Corrected the About/docs status for signature carving and added screenshot redaction
  (`LINHEX_REDACT=1`) so public documentation does not include hardware serial numbers.

## 0.4.0 — 2026-12-10

- New File recovery page: choose a disk/partition and range, signature-carve files, and get
  a result table with type, start block, start cluster, size and confidence.
- Click a result to inspect offset, block/cluster range, entropy, signature and printable
  preview; export a file through the privileged helper with `O_EXCL` output.
- Signatures: JPEG, PNG, GIF, PDF, ZIP/Office, RAR, 7z, ELF, SQLite, MP3, MP4, BMP, TIFF,
  WebP, WAV, GZip, XZ, OGG and FLAC, with extent estimation for common formats.
- Scan capped at 16 GiB / 2000 candidates per run; filesystem cluster size detected for
  NTFS/FAT/ext boot sectors when available.
- Final monochrome LinHex mark (white L + dot inside a hexagon); no mint/gradient branding.
  The app icon uses a near-black squircle solely for contrast on light desktops.
- Toolbox is now the single entry point for the hex editor and file recovery scan; the main
  rail is trimmed to Overview, Partitions, Tools, Health, Theme and About, with a
  “← Toolbox” breadcrumb on both tool pages.

## 0.3.0 — 2026-12-09

- Hex editor open page now lists local disks and partitions with model, path, size,
  partition table and mount state.
- New read-only raw-disk viewer backed by a long-running pkexec helper session: paged
  64 KiB reads, goto, selection, copy, inspector and UTF-16 preview. Unloaded sectors
  render as `??`.
- `--helper-session` JSON-lines protocol; one authorization prompt per disk instead of
  one per read.
- Standalone file recovery/decrypt mode with the disk-style layout; source files are never
  overwritten and output defaults to `<source>.recovered`.
- Built-in file browser with directory navigation, filename search, recursive/hidden filters,
  double-click open and a clipboard Paste button.
- Material 3 visual refresh: larger card/dialog radii, pill chips and fields, stronger surface
  containers, softer elevation shadows, brighter text/outline contrast and a primary-tinted
  active navigation indicator.
- Rounded, MD3-style drive/list/tune/monitor/code/backup/restore/lock icons plus animated
  hover/press scaling and state layers on navigation, icon buttons, chips and language switch.
- Extra inner padding for cards, fields, chips, badges and navigation labels so CJK glyph
  bounds never touch borders; rounded dividers and rounded selection cells.
- Documentation for the raw view, recovery mode, safety boundary and image-based editing workflow.

## 0.2.0 — 2026-12-09

- Appearance page: six presets plus per-role custom colours, separate light/dark palettes,
  derived containers/text/outline colours, instant apply and persistence.
- Hex editor: Hex/ASCII/UTF-16LE views, cursor/selection, overwrite/insert editing,
  undo/redo, find, goto, copy/paste, open/save/save-as.
- Transform/decrypt: XOR, ADD, SUB, ROL, ROR, SHL, SHR, NOT, NEG, reverse bits,
  nibble swap, 16/32/64-bit byte swap and range reverse, with repeating hex keys.
- Transcoding: UTF-8↔UTF-16LE/BE, Base64, URL, hex text, ROT13.
- Single-byte XOR analysis with scored candidates and preview.
- Inspector with integer/float interpretations, ASCII/UTF-16 previews, CRC32, Adler32,
  MD5, SHA-256, byte sum and entropy.
- Settings persisted to `~/.config/linhex/settings.json` (theme, language, recent files,
  editor preferences).

## 0.1.0 — 2026-12-09

Initial public release.

- Material Design 3 shell written in Rust/egui: dark/light palettes, Chinese/English UI,
  animated navigation rail, page transitions, dialogs, snackbar, hand-drawn icons.
- Disk and partition discovery from `lsblk` and `df`, including mount and usage data.
- GPT/MBR parser with CRC32 verification and GUID type names.
- Privileged helper executed through `pkexec`: create, delete, format, table,
  SMART, scan, raw image backup and restore.
- Filesystems: ext4, Btrfs, XFS, FAT32, exFAT, NTFS, swap.
- SMART health page for ATA and NVMe.
- Read-only lost-partition signature scan for ext, NTFS, FAT/exFAT, XFS, Btrfs and LUKS.
- Path validation, mounted-target refusal (including LUKS/LVM children), `ERASE` confirmation.
- Arch PKGBUILD, Debian packaging script, RPM spec, portable tarball, install/uninstall scripts.
- Unit tests for parsing, safety checks and discovery.
