# Roadmap

LinHex 0.1 is deliberately a safe, useful core. The following are candidates, in rough order:

1. **Partition resize/move** — start with ext4 (`resize2fs`) and grow-only; never shrink
   without a filesystem check. Requires a new helper command and a plan/preview UI.
2. **Verified cloning** — copy disk→disk or partition→partition with SHA-256 comparison,
   progress reporting and cancellation.
3. **Recovery engine** — rebuild a deleted partition table from signatures, then read-only
   file listing for ext4/NTFS. Kept in a separate module with its own test corpus.
4. **LUKS/LVM aware topology** — read `cryptsetup`/`lvm` metadata, show stacks, refuse writes
   when any layer is active.
5. **Secure erase / TRIM** — ATA secure erase, NVMe format, `blkdiscard`, all with explicit
   hardware confirmation.
6. **CLI batch mode** — `linhex list --json`, `linhex backup ...` for scripts.
7. **Packaging** — AUR, Debian, Fedora, Flatpak; signed releases.
8. **i18n** — move the inline zh/en strings to Fluent/JSON catalogs.

Not planned: boot repair, virtual disk formats, proprietary filesystems, or any reuse of
DiskGenius code/assets.
