# Hex editor

LinHex's hex page is a WinHex-style low-level editor written in Rust. It is intentionally
file-based: it opens regular files (including disk images) and never writes directly to a
block device **for writing**. It can open local disks and partitions read-only through one
`pkexec`-authenticated helper (paged 64 KiB reads). Image the device first with
**Toolbox → Backup to image**, then edit the image.

## Opening the editor

Open **Toolbox → Hex editor**. The editor page has a **← Toolbox** breadcrumb; the left rail
keeps Tools highlighted. Direct page shortcuts still work while developing (`Ctrl+5`).

## Opening files

The open page has three ways to choose a file:

- type/paste a path (the **Paste** button reads the Wayland/X11 clipboard);
- **Browse…** opens the built-in file browser;
- pick a recent file.

The browser supports directory navigation (parent, Home, `/`, `/tmp`, `/mnt`, `/media`),
case-insensitive filename search, optional recursive search (capped at 4000 entries/8 levels),
hidden-file toggle, double-click to open, and buttons to open normally or in recovery mode.

## Layout

```
OFFSET   00 01 ... 0F   ASCII    UTF-16LE
00000000 4C 69 6E ...   LinHex…  整…
```

- **Offset** — hexadecimal byte offset of the row.
- **Hex** — 16 bytes per row, grouped after 8 bytes.
- **ASCII** — printable ASCII, non-printable as `.`.
- **UTF-16LE** — the same 16 bytes decoded as 8 UTF-16LE code units (read-only preview).
- **Inspector** (right) — numeric interpretations at the cursor, ASCII/UTF-16 previews,
  checksums and entropy.

## Limits

- Regular files only, maximum **256 MiB** (loaded into memory).
- Raw disks/partitions can be viewed read-only (whole disk or a single partition).
- Direct device **writing** is not implemented; image first to edit.
- On first open, pkexec asks for authorization. Unloaded pages show `??`; use Goto/scroll and
  the page loader fills them in.
- Saving truncates the file in place. Keep an external backup before large edits.

## Editing

| Action | How |
| --- | --- |
| Move cursor | Click a byte, or arrow keys; `Shift`+arrows extends selection |
| Select | Drag, `Shift`+click, or `Ctrl+A` |
| Hex typing | Click the Hex column and type two hex digits per byte |
| ASCII typing | Switch to ASCII (`Tab` or chip) and type; overwrite by default |
| Insert mode | Toggle the Insert chip; ASCII typing and paste insert instead of overwrite |
| Delete | `Backspace` deletes selection/previous byte; `Delete` deletes selection/current byte |
| Undo / redo | `Ctrl+Z` / `Ctrl+Y`, toolbar buttons |
| Save / save as | `Ctrl+S` / toolbar; Save as asks for a path |
| Raw disks | Open page → “Local disks” → “Open whole disk (RO)” or a partition |
| Copy / paste | `Ctrl+C` copies hex (Hex mode) or text (ASCII mode); `Ctrl+V` pastes hex/text |
| Find | `Ctrl+F`: text or hex pattern, case toggle, forward/backward |
| Goto | `Ctrl+G`: decimal offset or `0x…` |

Every edit is recorded as a byte-range change; undo history holds up to 256 operations.

## Recovery / decrypt mode (files)

The file card on the Hex open page has a **Recover / decrypt** button. It opens a regular
file in the same layout as the raw-disk viewer (header badges, source line, toolbar, hex body
and inspector) with these differences:

- The source file is **never overwritten**. “Save recovered file” writes to
  `<source>.recovered` by opening the Save-as dialog; the source path is rejected.
- All transform/transcode/XOR-analysis tools and byte editing remain available.
- The source path is shown under the title; closing with unsaved changes is refused.
- `Ctrl+S` opens Save-as instead of saving over the source.

Use this mode for a suspicious/encrypted file, a carved fragment or an extracted image:
select the range, run XOR/ADD/ROL/transcoding, inspect the result, then save a new file.

Open a file directly in this mode with the test hook `LINHEX_RECOVERY=/path/file`.

## Transform / decrypt

Choose a range (or the whole file) and apply:

| Operation | Semantics |
| --- | --- |
| XOR | XOR each byte with a single operand or a repeating hex key |
| ADD / SUB | Wrapping add/subtract with operand or repeating key |
| ROL / ROR | Per-byte bit rotation, `operand % 8` bits |
| SHL / SHR | Per-byte logical shift, `operand % 8` bits |
| NOT | Bitwise complement |
| NEG | Two's-complement negation per byte |
| Reverse bits | Reverse the 8 bits of each byte |
| Swap nibbles | Swap high/low nibble of each byte |
| Swap 16/32/64-bit | Reverse byte order inside 2/4/8-byte chunks |
| Reverse | Reverse the whole selected range |

Operands accept `0x…` or decimal. Keys are hexadecimal and repeat across the range.

## Convert / transcode

| Conversion | Direction |
| --- | --- |
| UTF-8 → UTF-16LE / BE | Encode text as UTF-16 |
| UTF-16LE → UTF-8 | Decode little-endian UTF-16 |
| Base64 encode / decode | Standard alphabet, whitespace ignored |
| URL encode / decode | Percent-encoding |
| Hex text → bytes | Ignores non-hex characters, requires even digit count |
| Bytes → hex text | Uppercase, no separators |
| ROT13 | Letters only |

## XOR analysis

Runs single-byte XOR keys `0x00…0xFF` over the selection (or file), scores candidates by
printable ratio, common letters and UTF-8 validity, and shows the best keys with an 80-byte
preview. **Apply** writes the decoded bytes with undo support.

## Checksums and inspector

- CRC32 (IEEE), Adler32, MD5, SHA-256, byte sum and Shannon entropy.
- Computed on demand for the selection, or the whole file when nothing is selected.
- Numeric inspector: u8/i8, u16/u32/u64 LE/BE, i64 LE, f32/f64 (scientific), plus ASCII and
  UTF-16LE previews.

## Keyboard summary

```
Ctrl+S  save            Ctrl+O  open            Ctrl+Z/Y undo/redo
Ctrl+F  find            Ctrl+G  goto            Ctrl+A select all
Ctrl+C/V copy/paste     Tab     hex/ASCII mode  Insert  insert mode
Arrows/Home/End/PgUp/PgDn       navigate; Shift extends
```

## Not implemented

WinHex templates, scripts/macros, direct physical disk editing, sector maps, case-specific
directory-tree recovery (original filenames), templates/scripts and hashing algorithms beyond
MD5/SHA-256. Signature carving lives on the separate File recovery page; these remaining items
are noted in the roadmap rather than silently omitted.
