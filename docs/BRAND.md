# LinHex brand mark

![LinHex logo](images/linhex-logo.png)

## Concept

The final mark is strictly monochrome and uses only three elements:

- **Rounded hexagon** — the “Hex” in LinHex and the geometry of disk sectors.
- **White L** — the “Lin” in LinHex, readable down to 24 px.
- **Single white dot** — a recovered data block.

There are no gradients, mint accents, platter rings or secondary brand colours. The app icon
uses a near-black squircle only so the white mark remains visible on light desktops.

## Files

| File | Purpose |
| --- | --- |
| `assets/linhex.svg` | app icon: white mark on a near-black squircle |
| `assets/linhex-256.png` | window icon / raster fallback |
| `assets/linhex-mono.svg` | canonical transparent white mark for trays, stamps and one-colour print |
| `docs/images/linhex-logo.png` | documentation raster (512 px) |

## Palette

| Role | Colour |
| --- | --- |
| Icon canvas | `#0B0D0B` |
| Mark | `#FFFFFF` |
| Hairline border | `#FFFFFF` at 16% |

The UI itself may use the user’s Material 3 theme; the **logo never uses those accent colours**.
When placed on a light surface, use the near-black squircle version; when a transparent mark is
required, use `linhex-mono.svg` with a single foreground colour.

## Clear space and sizes

- Minimum size: **24 px** for the monogram-only mark, **32 px** for the full squircle.
- Clear space: one eighth of the icon width on all sides.
- Do not stretch, rotate, add extra strokes, or place the white mark on a low-contrast light
  background.
- Use the monochrome mark when only one ink colour is available.

## Usage

```text
LinHex logo © LinHex contributors, MIT licensed.
```
