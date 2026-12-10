# Testing and verification

## Automated

```bash
cargo test
```

Covered by unit tests:

| Module | Test |
| --- | --- |
| `model` | size parser and binary formatting |
| `table` | GUID decode, CRC32 known vector, empty image |
| `smart` | NVMe and ATA JSON shapes |
| `scan` | NTFS boot-sector signature in a synthetic image |
| `ops` | path validation and partition-name derivation |
| `disk` | real `lsblk` discovery on the host |
| `hexedit` | XOR/rotate round-trip, undo/redo, find, Base64/UTF-16/hex transcoding, CRC32/MD5/SHA-256 vectors, XOR key recovery |

All tests are read-only; no test touches a block device.

## Self test

```bash
./target/release/linhex --selftest | python3 -m json.tool
```

Prints version, root/pkexec availability and every discovered disk/partition. Useful for bug
reports; contains model/serial only, not file contents.

## Testing writes without a real disk

`LINHEX_ALLOW_IMAGE=1` relaxes the block-device requirement so the helper can operate on image
files. It is intentionally gated behind an environment variable and cannot be enabled from the
UI.

```bash
# GPT fixture
truncate -s 64M /tmp/disk.img
printf 'label: gpt\nstart=2048,size=8192,type=L,name="test"\n' | sfdisk /tmp/disk.img

# Parse
LINHEX_ALLOW_IMAGE=1 ./target/release/linhex --helper table '{"device":"/tmp/disk.img"}'

# Create / delete
LINHEX_ALLOW_IMAGE=1 ./target/release/linhex --helper create \
  '{"device":"/tmp/disk.img","size_bytes":8388608,"fstype":"ext4","label":"new"}'
LINHEX_ALLOW_IMAGE=1 ./target/release/linhex --helper delete \
  '{"device":"/tmp/disk.img","number":2}'

# Format
truncate -s 32M /tmp/fs.img
LINHEX_ALLOW_IMAGE=1 ./target/release/linhex --helper format \
  '{"device":"/tmp/fs.img","fstype":"vfat","label":"LHTEST"}'
blkid /tmp/fs.img

# Backup / restore
LINHEX_ALLOW_IMAGE=1 ./target/release/linhex --helper backup \
  '{"device":"/tmp/disk.img","path":"/tmp/backup.img"}'
truncate -s 64M /tmp/restore.img
LINHEX_ALLOW_IMAGE=1 ./target/release/linhex --helper restore \
  '{"device":"/tmp/restore.img","path":"/tmp/backup.img","confirm":"ERASE"}'
cmp /tmp/disk.img /tmp/restore.img
```

## Hex editor fixtures

```bash
printf 'LinHex sample\n' > /tmp/sample.bin
LINHEX_PAGE=5 LINHEX_FILE=/tmp/sample.bin ./target/release/linhex
# Exercise: click a byte, type hex, Ctrl+Z, Ctrl+F, Transform → XOR 0xFF,
# Convert → Base64 encode, Inspector → Compute checksums, Save.
```

Browser smoke test: `LINHEX_PAGE=5 LINHEX_BROWSER=1 ./target/release/linhex`.

File carving without polkit (image stand-in):

```bash
LINHEX_ALLOW_IMAGE=1 ./target/release/linhex --helper filescan \
  '{"device":"/tmp/image.img","start":0,"length":1048576}'
LINHEX_ALLOW_IMAGE=1 ./target/release/linhex --helper extract \
  '{"device":"/tmp/image.img","offset":65536,"length":4468,"output":"/tmp/out.jpg"}'
```

Raw-disk view without polkit (image stand-in):

```bash
LINHEX_ALLOW_IMAGE=1 LINHEX_HELPER_DIRECT=1 \
LINHEX_PAGE=5 LINHEX_DEVICE=/tmp/sample.bin ./target/release/linhex
```

The image is opened through the same paged helper protocol; real disks use pkexec and require
authorization.

## UI smoke tests and screenshots

```bash
LINHEX_PAGE=2 ./target/release/linhex     # partitions
LINHEX_PAGE=3 ./target/release/linhex     # tools
LINHEX_PAGE=4 ./target/release/linhex     # health
LINHEX_PAGE=5 ./target/release/linhex     # about
LINHEX_LIGHT=1 ./target/release/linhex    # light theme
LINHEX_DIALOG=new LINHEX_PAGE=2 ./target/release/linhex
```

On KDE, a screenshot of the focused window can be produced with:

```bash
spectacle -a -b -n -o docs/images/linhex-overview.png
```

## Manual acceptance checklist

Run destructive steps only on a disposable VM or USB stick.

- [ ] Overview lists every disk, correct size/model/table type.
- [ ] Partition table dialog shows correct GUIDs, start LBAs and CRC status.
- [ ] Create with default alignment; verify with `lsblk` and `parted print`.
- [ ] Format each installed filesystem; verify with `blkid`.
- [ ] Delete a partition; verify the table and that mounted partitions are refused.
- [ ] Backup to an image; `sha256sum` the source disk and image (they must match).
- [ ] Restore to a same-size disposable device; verify the checksum again.
- [ ] SMART page shows temperature/hours and attributes.
- [ ] Lost-partition scan finds a deleted ext4/NTFS partition on a test image.
- [ ] Dark/light toggle, Chinese/English toggle, keyboard shortcuts.
- [ ] pkexec prompt appears exactly once per write; cancel leaves the disk untouched.
