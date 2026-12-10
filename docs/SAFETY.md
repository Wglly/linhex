# Safety, scope and known limitations

LinHex can destroy data by design: it writes partition tables and formats block devices. Read
this before using it on a disk you care about.

## What LinHex refuses to do

- Open a path outside `/dev/` as a device (except explicit image-test mode).
- Operate on a disk or partition that `lsblk` reports as mounted, including LUKS/LVM children.
- Delete/format a partition whose `MOUNTPOINTS` is non-empty.
- Format a whole disk: `format` requires an `lsblk` type of `part`.
- Create or restore onto a partition: both require an `lsblk` type of `disk`.
- Restore an image larger than the target, or without the literal confirmation `ERASE`.
- Execute through a shell; user input never becomes shell syntax.
- Run the helper as non-root for a write command (except image-test mode).

## What LinHex cannot protect you from

- **An active but unmounted stack.** A LUKS container or LVM LV that is not mounted may still
  hold dirty caches or be in use by a database/VM. LinHex checks mounts, not open file handles.
  Unmount and stop services first; for production data use a maintenance environment.
- **RAID / dm / proprietary storage.** `lsblk` usually reveals md/LVM children, but exotic
  stacks may not appear. Do not point LinHex at a member disk of an active array.
- **Power loss during writes.** Partition-table and `mkfs` writes are not transactional.
  A UPS and a backup are the only real mitigation.
- **Firmware, bad sectors and failing hardware.** SMART is advisory; a “passed” disk can still
  fail. Back up before operating.
- **Race conditions.** Paths are canonicalized and mounted status is checked immediately before
  the operation, but another process can still mount/unmount or write concurrently. Do not run
  LinHex alongside other partition tools.
- **Filesystem-specific resize.** Not implemented. Do not use LinHex as a substitute for
  `parted`/`resize2fs`/`btrfs filesystem resize` workflows yet.
- **Encrypted volumes.** LinHex can scan and see the LUKS header, but does not unlock containers.
  Restoring an image over a disk that contains a live LUKS mapping is refused only if it is
  mounted; close the mapping first.

## File recovery mode

Recovery mode is a file-only, non-destructive editing mode: the source is opened read/write
in memory, but saving is forced through Save-as and the source path is rejected. Use it to
produce a recovered copy; keep the original for comparison.

## Hex editor

The hex editor edits **regular files only** and caps files at 256 MiB. It may open local
disks/partitions **read-only** through a single pkexec-authenticated helper session; it never
writes to a block device. Image a disk first to edit it. Saving truncates the file in place, so
keep an external copy. Transform/convert operations are recorded in the undo stack, but undo history lives only
in memory and is lost when the page is closed.

## File recovery scan

`filescan` is read-only. `extract` creates a new output file with `O_EXCL` (it refuses to
overwrite an existing file), copies the carved range through the helper, sets mode 0644 and
chowns the output to `PKEXEC_UID`. A scan is capped at 16 GiB and 2000 candidates per run.

## Recommended workflow

1. Stop applications and unmount every partition of the target.
2. Make an image backup: **Toolbox → Backup to image**, store it on a different physical disk.
3. Perform the change (create/delete/format/restore).
4. Re-read the partition table; run `fsck`/`btrfs check` if appropriate.
5. Only then remount and resume services.

## Recovery after a mistake

- **Deleted partition, table not overwritten:** try **Toolbox → Lost partition scan** first;
  it can locate ext/NTFS/FAT/XFS/Btrfs superblocks. It does not write anything.
- **Formatted partition:** stop using the disk immediately. LinHex's signature scan is not a
  file carver; use a dedicated recovery tool on a cloned image.
- **Restored the wrong image:** the previous table is gone. Restore from your own backup; do not
  attempt random writes.

## Privilege model and auditing

The GUI process runs as your user. Each write re-executes the same binary via `pkexec`; polkit
shows the standard authentication dialog. The helper:

- accepts only one command and one JSON object;
- validates the device path and mount state;
- returns a structured JSON result or error;
- never reads credentials and never contacts the network.

There is no daemon, no socket and no setuid bit. If you do not trust the binary, do not run it
with `pkexec`.

## Reporting security issues

Open a private security advisory or contact the maintainers before publishing details. Include
the distribution, kernel, util-linux version and the exact helper JSON that triggered the issue.
