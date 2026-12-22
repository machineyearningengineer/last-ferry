# The look

**The mark** is a comic page that floats. Two panels sit on a hull, and one still has its light on.

| File | For |
|---|---|
| `lockup.svg`, `lockup-dark.svg` | Mark and name |
| `mark.svg`, `mark-dark.svg` | Mark alone |
| `mark-mono.svg` | One colour |
| `favicon.svg` | 16 to 48 pixels |
| `crossing.svg`, `crossing-dark.svg` | The moving picture in the README |

**The line.** A solid stop is done. A hollow stop is ahead. An amber stop is where you are. Use it for chapters, copies and progress.

**Colours.** Ink `#0e1b1e`, pale `#eef2f2`, amber `#ffc845`. Amber means “now” or “the main button”, never decoration.

**Font.** Atkinson Hyperlegible Next, from the Braille Institute.

**Leave out** gradients, glows and shadows.

To redraw the mark: `uv run --with fonttools --with brotli python brand/make.py site/font.woff2`. To redraw the moving picture: `npm run crossing`. The lantern in `astra/` is the other candidate, drawn by GPT‑6.3 Astra from the same brief.
