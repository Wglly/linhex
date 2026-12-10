# File-level recovery scan

The **Recover** page is a read-only signature carver, comparable to the “raw search” half of
R-Studio. It finds file headers on a disk/partition image, estimates extents and reports the
block and cluster coordinates. It does not yet reconstruct NTFS/FAT/ext directory trees, so
names are generated (`Recovered_0001.jpg`).

## Workflow

1. Open **Toolbox → File recovery scan** (`Ctrl+8` also works directly).
2. Choose a whole disk or a partition. The chips show the device and filesystem.
3. Choose a range:
   - `512M` (default quick scan), `2G`, `8G` or a custom decimal/`0x` offset + length;
   - **Whole source** scans to the end, capped at **16 GiB** per run.
4. Press **Start file scan**. The helper needs root; pkexec asks once.
5. Results show: index, type, start block (512-byte sector), start cluster, size, confidence.
6. Click a row for details:
   - byte offset (hex + decimal), block, cluster × cluster size, size, entropy, signature;
   - printable preview;
   - output path + **Export to file**.
7. **Adjust scan range** reopens the controls without discarding the current results.

## Block / cluster semantics

- **Block** is reported as a 512-byte sector number: `offset / 512`.
- **Cluster** is `(offset - scan_start) / cluster_size`, i.e. relative to the selected volume.
- Cluster size is detected from NTFS/FAT boot sectors or the ext superblock; otherwise 4096.
- Sizes are estimates: JPEG/PNG/PDF/ZIP extents use end markers/EOCD; formats without an end
  marker may be assigned the distance to the next candidate (confidence `low`).

## Supported signatures

JPEG, PNG, GIF, PDF, ZIP/Office, RAR, 7z, ELF, SQLite, MP3, MP4, BMP, TIFF, WebP, WAV, GZip,
XZ, OGG, FLAC.

## Export

`export` reads the selected range through the helper and writes a **new** file:

- output must be absolute, outside `/dev`, and must not already exist (`O_EXCL`);
- parent directories are created;
- mode 0644, chowned to `PKEXEC_UID`;
- the source device is never written.

## Limits compared with R-Studio

| Capability | LinHex 0.4 | R-Studio |
| --- | --- | --- |
| Signature carving | ✅ common formats | ✅ extensive |
| Original filenames / directory tree | ⛔ | ✅ NTFS/FAT/ext/HFS/APFS… |
| Deleted MFT/inode enumeration | ⛔ | ✅ |
| File preview rendering | raw text/hex preview only | images, documents, etc. |
| Full-disk scan | capped at 16 GiB/run | whole disk |
| Result cap | 2000/run | configurable |

This is intentionally a safe first stage: a read-only scan plus verified export. Original-name
recovery requires a filesystem-specific parser and is the next roadmap item.
