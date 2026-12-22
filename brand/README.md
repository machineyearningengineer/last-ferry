# The look

**The mark** is a comic page that floats. Two panels sit on a hull, and one still has its light on.

| File | For |
|---|---|
| `lockup.svg`, `lockup-dark.svg` | Mark and name |
| `mark.svg`, `mark-dark.svg` | Mark alone |
| `mark-mono.svg` | One colour |
| `favicon.svg` | 16 to 48 pixels |
| `crossing.svg`, `crossing-dark.svg` | The moving picture in the README |

**The line.** A solid stop is done. A hollow stop is ahead. An amber stop is where you are. Use it for chapters, copies and progress. The line is solid where you’ve been and dashed where you’re going, the way maps draw ferry routes.

**Dashes** mean “not here yet”: the route ahead, or an empty place where a page will go. Nothing else is dashed. Boxes, tables and dividers stay solid, or the dashes stop meaning anything.

**Colours.** Ink `#0e1b1e`, pale `#eef2f2`, amber `#ffc845`. Amber means “now” or “the main button”, never decoration. Red, `#b3341f` on light and `#ff9b87` on dark, means something is wrong, and always comes with words. Links are underlined ink, not blue.

The pictures have their own colours: night `#1b2450`, coral `#f0604d`, sea green `#3d9c8f`, butter `#ffd666` and cream `#fbf6e6`. Don’t use them for buttons or messages.

**Fonts.** Atkinson Hyperlegible Next for words and Atkinson Hyperlegible Mono for code, both from the Braille Institute. They’re made so that letters like I, l and 1 are hard to mix up.

**The line people remember.** “Comics that outlive the website.”

**Leave out** gradients, glows and shadows.

To redraw the mark: `uv run --with fonttools --with brotli python brand/make.py site/font.woff2`. To redraw the moving picture: `npm run crossing`.

## Still choosing

**Front-runner:** `options/lantern-boat.svg`, Astra’s lantern with our boat lit inside it. The boat is the same shape as in `mark.svg`, so the two work as a pair: the lantern where there’s room, and the boat on its own where it’s small.

Nothing gets thrown away. `options/` keeps every idea, each with a `-dark` version:

| File | Idea |
|---|---|
| `lantern-boat` | The front-runner |
| `lantern-boat-wide` | The first sketch of it, with a wider, simpler boat |
| `boat` | The boat alone. In use now |
| `boat-says` | The lit panel is a speech balloon |
| `boat-lamp` | The lit panel is a lamp |

Astra’s own lantern, with a speech balloon, is in `astra/`. It was drawn by GPT‑6.3 Astra from the same brief.
