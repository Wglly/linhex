# DiskGenius workflows → LinHex

This is a workflow-level mapping, not a claim of binary or feature equivalence. DiskGenius is
closed-source; LinHex reuses none of its code, resources, strings or data formats.

| DiskGenius workflow | LinHex equivalent | Notes |
| --- | --- | --- |
| Disk list, model, capacity, partition table type | Overview page | `lsblk -J`; unprivileged |
| Partition list, filesystem, label, mount, usage | Partitions page | `df` usage for mounted filesystems |
| View GPT/MBR entries | “Table” dialog | Own parser; CRC32 verified; GUID type names |
| Create partition | New partition dialog | GPT/MBR via `sfdisk`; 1 MiB alignment; type from filesystem |
| Delete partition | Row action + confirmation | Refuses mounted targets |
| Format partition | Row action + dialog | ext4/Btrfs/XFS/FAT32/exFAT/NTFS/swap |
| Backup disk/partition to image | Toolbox → Backup | Raw `.img`; whole disk only in v0.2 |
| Restore image | Toolbox → Restore | Typed `ERASE` confirmation |
| SMART info | Health page | `smartctl --json`; ATA + NVMe |
| Search for lost partitions | Toolbox → Lost partition scan | Signature scan, read-only; no file listing |
| Resize/move partition | — | Planned; not implemented |
| File recovery / carving | Partial (0.4) | Signature carving with block/cluster details and export; no original names yet |
| Clone disk with verification | Partial (raw image) | Verified clone planned |
| Secure erase / TRIM | — | Planned |
| Boot repair, virtual disks | — | Out of scope |

## Why the gap is intentional

A real port would require:

1. Reimplementing NTFS/ext4/Btrfs/XFS metadata editors, including journal replay and
   case-insensitive name handling.
2. A filesystem-aware recovery engine for original filenames and directory trees
   (MFT/inode parsing); signature carving is already available in 0.4.
3. Firmware-specific secure erase, NVMe namespaces, RAID/LVM/LUKS topology editing.
4. Legal review: copying the original UI, strings, icons or algorithms is not permitted.

LinHex therefore focuses on the operations that can be made **safe and auditable** with
existing Linux tools, and clearly labels the rest as not implemented instead of shipping
half-working destructive code.

## WinHex workflows → LinHex hex editor

| WinHex capability | LinHex | Notes |
| --- | --- | --- |
| Hex / ASCII / Unicode view | ✅ | Hex + ASCII + UTF-16LE columns |
| Edit, insert, delete, undo | ✅ | 256-step undo, overwrite/insert |
| Goto, find (text/hex), selection, copy/paste | ✅ | `Ctrl+G/F/C/V` |
| XOR / ADD / SUB / rotate / shift / NOT / NEG | ✅ | Per-byte, repeating key or operand |
| Bit/nibble/byte-order transforms | ✅ | Reverse bits, nibble swap, 2/4/8-byte swap |
| Base64 / URL / UTF-16 / hex-text transcoding | ✅ | UTF-16LE→UTF-8 only for decode |
| Single-byte XOR analysis | ✅ | Top candidates with preview |
| CRC32 / MD5 / SHA-256 | ✅ | Plus Adler32, sum and entropy |
| Data inspector (ints/floats) | ✅ | u8…u64, i64, f32/f64 |
| View physical disks/sectors | ✅ | Read-only paged view via pkexec |
| Standalone file recovery/decrypt | ✅ | Disk-style UI, transforms/transcodes, source preserved |
| Edit physical disks/sectors directly | ⛔ | Image first; writes to devices not exposed |
| Templates, scripts, macros | ⛔ | Not implemented |
| Hundreds of hash/signature algorithms | ⛔ | MD5 + SHA-256 only |
| File carving / recovery | ✅ | Signature carve JPEG/PNG/PDF/ZIP/…, block/cluster details, export |
| Original filenames / directory tree | ⛔ | Requires NTFS/FAT/ext directory parsing |
