# The look

**The mark** is a comic page that floats. Two panels sit on a hull, and one still has its light on.

| File | For |
|---|---|
| `lockup.svg`, `lockup-dark.svg` | Mark and name |
| `mark.svg`, `mark-dark.svg` | Mark alone |
| `mark-mono.svg` | One colour |
| `favicon.svg` | 16 to 48 pixels |
| `crossing.svg` | The moving picture in the README |

**The line.** A solid stop is done. A hollow stop is ahead. An amber stop is where you are. Use it for chapters, copies and progress. The line is solid where you’ve been and dashed where you’re going, the way maps draw ferry routes.

How everything else looks, moves and talks is in [`DESIGN.md`](../DESIGN.md). The themes are in [`themes/`](themes), and [`src/`](src) decides what a theme may change.

**The other line.** “Libraries burn. Make copies.” It closes the launch page. It answers the Alexandria quote above it, over a library on fire and ferries sailing out. Keep the quote word for word, and keep its link to the post. The [2022 post](https://x.com/yurirando/status/1514682739475169285) is the earliest we found. Use both once, at the end of things.

**Dashes** have four jobs. Everything else is solid, or they stop meaning anything.

| Dashes | Where |
|---|---|
| The route ahead | The line after the amber stop |
| Water | Two staggered rows between the big parts of a page. Class `water` |
| Not built yet | The ring beside “Planned”. Tested is filled, part tested is half filled |
| An empty place | A box waiting for something: a missing page, a drop area, a moderator’s empty list. Class `place` |

**The night.** The home page is one scene made of dashes, in `site/launch/night.js`. The fog is adapted from a field made on [OpenShaders](https://openshaders.com). It’s the only place with soft light. It opens in the dark: the lamp warms, the beam grows and the last ferry sails in. Streams of light, the same dashes stretched by speed, come only when all five ferries are found. Each ferry has its own name and cargo: comics, books, a record, a film and a letter. They drift, rock when a ripple reaches them, and slide when you push them. Rings on the water show where a lost ferry is.

**Colours.** Ink `#0e1b1e`, pale `#eef2f2`, amber `#ffc845`. Amber means “now” or “the main button”, never decoration. Red, `#b3341f` on light and `#ff9b87` on dark, means something is wrong, and always comes with words. Links are underlined ink, not blue.

The pictures have their own colours: night `#1b2450`, coral `#f0604d`, sea green `#3d9c8f`, butter `#ffd666` and cream `#fbf6e6`. Don’t use them for buttons or messages.

**Fonts.** Commissioner, in the app, on the website and in the logo. [`DESIGN.md`](../DESIGN.md#lettering) says why. Its space is a little wider than it came, because in bold two words read as one. `words.py` does that to `words.ttf`, and cuts the app’s three weights and the website’s smaller copy. Code is in Atkinson Hyperlegible Mono, from the Braille Institute, where I, l and 1 are hard to mix up.

**The line people remember.** “Sites go dark. You stay lit.” Under it: “Keep your comics on your own device and read them offline.” Say what it’s for in plain words nearby, and name comics as the start, not the limit.

**The hop.** Every half a minute or so the logo jumps, lands before its cargo does, and only just catches the yellow piece. It lives in `site/hop.js`. Keep it rare: it’s a surprise, not decoration. It never plays for people who turn motion off, or while the sea is paused.

**One loud thing a screen.** One yellow button. Everything else in the corners is quiet words or an icon, on the same left and right edges as the page.

**Leave out** gradients, glows and shadows everywhere else.

To add an icon, draw it with a pen 24 wide in `icons/`, name it in `look.json`, then run `uv run --with picosvg python brand/icons.py`.

To redraw the mark: `uv run --with fonttools --with brotli python brand/make.py site/words.woff2`. To redraw the moving picture: `npm run crossing`.

## Still choosing

**Front-runner:** `options/lantern-boat.svg`, Astra’s lantern with our boat lit inside it. The boat is the same shape as in `mark.svg`, so the two work as a pair: the lantern where there’s room, and the boat on its own where it’s small.

Nothing gets thrown away. `options/` keeps every idea, each with a `-dark` version:

| File | Idea |
|---|---|
| `lantern-boat` | The front-runner |
| `lantern-boat-wide` | The first sketch of it, with a wider, simpler boat |
| `boat` | The boat alone. In use now |
| `lockup-first` | The name in its first lettering, Atkinson Hyperlegible |
| `boat-says` | The lit panel is a speech balloon |
| `boat-lamp` | The lit panel is a lamp |

Astra’s own lantern, with a speech balloon, is in `astra/`. It was drawn by GPT‑6.3 Astra from the same brief.

**The headline acts itself out.** “dark” flickers and goes out, then comes back dim. “lit” slips through twelve other kinds of lettering and lands in lamp yellow. It plays as the page opens and when you point at it. After that one letter slips now and then. With less motion asked for, both words just sit there, dim and lit.
