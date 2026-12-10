# Security policy

LinHex performs privileged disk operations through `pkexec`; treat it like any other
partitioning tool.

## Reporting

Please open a private GitHub security advisory for vulnerabilities instead of a public issue.

## Scope

- The UI runs unprivileged. Writes are executed by `linhex --helper` after polkit authorization.
- Device paths are canonicalized and restricted to block devices (or image files only under
  `LINHEX_ALLOW_IMAGE=1`).
- Mounted targets and LUKS/LVM children are refused for destructive operations.
- Hex-editor and file-scan sessions are read-only for physical disks; extracted files are created
  with `O_EXCL` and chowned to `PKEXEC_UID`.
- No telemetry or network access is performed by the application.

Always keep an independent backup before writing to a disk.
