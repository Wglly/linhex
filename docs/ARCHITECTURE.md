# LinHex architecture

LinHex is a single Rust binary with three entry modes:

| Mode | Invocation | Runs as |
| --- | --- | --- |
| GUI | `linhex` | the desktop user |
| Privileged helper | `linhex --helper <command> <json>` | root (started by the GUI through `pkexec`) |
| Self test | `linhex --selftest` | the desktop user |

This keeps the attack surface small: the GUI never opens a block device for writing and the
helper never renders UI or accepts free-form input.

## Modules

| Module | Responsibility |
| --- | --- |
| `model` | Serializable-ish data types, byte/size formatting, display helpers |
| `disk` | `lsblk -J` and `df` discovery, mountpoints, usage map |
| `table` | GPT and MBR parser, CRC32, GUID formatting and type names |
| `smart` | `smartctl -j -a` parser for ATA and NVMe shapes |
| `scan` | Bounded read-only filesystem signature scanner |
| `ops` | Privileged operations, path/mount validation, command execution |
| `helper` | `--helper` entry point, panic containment, JSON replies |
| `privileged` | `pkexec` invocation and reply parsing |
| `ui::theme` | Material 3 palette, typography, style installation |
| `ui::icons` | Hand-drawn vector icons (no icon theme/font dependency) |
| `ui::widgets` | MD3 buttons, chips, switch, donut, fields, cards |
| `ui::app` | State, background jobs, rail/top bar, dialogs, toasts |
| `filescan` | Signature carving, extent estimation, block/cluster coordinates, file extraction |
| `hexedit` | Hex document, edits/undo, search, transforms, transcoding, checksums, paged `DeviceDoc` |
| `helper --helper-session` | Long-running root reader for raw disks (JSON lines, paged reads) |
| `filescan` / `extract` | One-shot privileged file scan and file export commands |
| `settings` | Theme/language/recent-file persistence in `~/.config/linhex/settings.json` |
| `ui::hex` | Hex/ASCII/UTF-16 editor page, inspector, transform dialogs |
| `ui::pages` | Overview, Partitions, Tools, Health, Hex, Recover, Theme, About (Hex/Recover are entered from Toolbox) |
| `ui::dialogs` | Create/delete/format/backup/restore/table/shortcuts |

## Reads (unprivileged)

```
UI ──► disk::discover ──► lsblk -J -b -o …  (JSON tree)
                      └─► df -B1 --output=source,size,used,avail,pcent,target
UI ──► table::read_table  (only when authorized, normally via helper)
UI ──► smart::read_smart  (only when authorized, normally via helper)
UI ──► scan::scan         (normally via helper)
```

`lsblk` is preferred over parsing `/sys` by hand because it gives a stable JSON schema across
util-linux versions and expands LVM/LUKS/RAID children, which matters for mount safety.

## Writes (privileged)

```
UI thread ──spawn──► privileged::call("format", {device, fstype, label})
                         │
                         ├─ current_exe is root? → run --helper directly
                         └─ else                  → pkexec <exe> --helper format '<json>'
                                                        │
                                                        ▼
                                                   ops::dispatch
                                                     ├─ validate_block_path
                                                     ├─ path_mounted (lsblk tree + /proc/mounts)
                                                     ├─ wipefs -a
                                                     └─ mkfs.<fs> …
```

The UI polls an `mpsc::Receiver` every frame; no global lock and no blocking of the render
thread. Only one helper job may run at a time (`job: Option<Job>`).

## Helper protocol

Every command receives a JSON object and replies with a single JSON object on stdout. Errors
look like `{"ok":false,"error":"…"}` and set a non-zero exit code.

| Command | Request |
| --- | --- |
| `table` | `{"device":"/dev/nvme0n1"}` |
| `smart` | `{"device":"/dev/sda"}` |
| `scan` | `{"device":"/dev/sdb","limit_mb":256}` |
| `create` | `{"device":"/dev/sdb","size_bytes":…,"fstype":"ext4","label":"DATA"}` |
| `delete` | `{"device":"/dev/sdb","number":2}` |
| `format` | `{"device":"/dev/sdb1","fstype":"btrfs","label":"DATA"}` |
| `backup` | `{"device":"/dev/sda","path":"/home/me/sda.img"}` |
| `restore` | `{"device":"/dev/sda","path":"/home/me/sda.img","confirm":"ERASE"}` |

`table` response (abridged):

```json
{
  "ok": true, "kind": "gpt", "sector_size": 512, "disk_size": 512110190592,
  "header_crc_ok": true, "entries_crc_ok": true, "warnings": [],
  "entries": [{
    "index": 1, "start_lba": 2048, "end_lba": 1050623, "sectors": 1048576,
    "type_guid": "C12A7328-F81F-11D2-BA4B-00A0C93EC93B",
    "type_name": "EFI system", "name": "EFI",
    "unique_guid": "…", "attributes": 0
  }]
}
```

Commands never interpolate user text into a shell string. `sfdisk` receives its script on
stdin; `mkfs` receives argv. Labels are passed as separate arguments.

## Validation rules

`ops::validate_block_path`:

1. must be an absolute path;
2. `canonicalize()` (resolves `..`, symlinks);
3. in test mode (`LINHEX_ALLOW_IMAGE=1`) a regular file is accepted; otherwise
4. must start with `/dev/` and report `FileType::is_block_device()`.

`ops::path_mounted` walks `lsblk -J -o NAME,MOUNTPOINTS <path>` and then falls back to
`/proc/mounts`. The `lsblk` tree catches LUKS/LVM children whose mount source is
`/dev/mapper/...` rather than the partition node.

`create` additionally checks the requested range against every existing GPT/MBR entry and
clamps to the last usable LBA.

## UI design

- **Tokens**: a `Palette` struct carries MD3 roles (primary/on-primary/containers, surface
  ladder, outline, error, success, warning). Dark and light variants are defined side by side.
- **Typography**: Inter (Latin) + Source Han Sans / Noto CJK (Chinese) found at runtime;
  `fc-match` is the fallback. Heading family is loaded separately for display sizes.
- **Shape**: cards 20 px, dialogs 28 px, chips/buttons 8–20 px. Elevation is a soft shadow,
  not a hard border.
- **Motion**: `Context::animate_bool_with_time` drives nav indicator, hover overlays, switch
  thumbs, dialog scrim and toast slide; page content fades/slides in over 280 ms.
- **Icons**: all icons are painted with lines/arcs/polygons on an `egui::Painter` — no icon
  font, no external SVG for the shell.
- **Theme editing**: five colour roles per mode are persisted; containers, text, outlines and
  state colours are derived from them (see `theme::palette`).
- **i18n**: call sites use `self.t("中文", "English")`; the top bar toggles the language.
- **Theming**: `theme::install` sets both egui styles and the active `Theme`, so the app
  follows its own toggle rather than the desktop theme.

## Test hooks

- `LINHEX_ALLOW_IMAGE=1` — allow regular files in the helper, used by image-based tests.
- `LINHEX_HELPER_DIRECT=1` — skip pkexec (for developer testing; helper still validates paths).
- `LINHEX_PAGE=1…5` — open a page at startup (screenshots / smoke tests).
- `LINHEX_DIALOG=new` — open the new-partition dialog once disks have loaded.
- `LINHEX_LIGHT=1` — start in the light theme.
- `LINHEX_FILE=/path/file` — open the hex editor on a file at startup.
- `LINHEX_RECOVERY=/path/file` — open a file in recovery/decrypt mode with the disk-style UI.
- `LINHEX_BROWSER=1` — open the built-in file browser (with `LINHEX_PAGE=5`).
- `LINHEX_RECOVER_DEMO=/path/report.json` — load a saved `filescan` JSON (UI test).
- `LINHEX_REDACT=1` — hide disk serial numbers in the UI (used for public screenshots).
- `LINHEX_DEVICE=/path/device` — open the raw-disk viewer (with `LINHEX_ALLOW_IMAGE=1`
  and `LINHEX_HELPER_DIRECT=1` this can be an image for testing).

These are inert in normal use.
