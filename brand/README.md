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

## The look, once

Colours, sizes, corners and icons are in [`look.json`](look.json). Change one there and run `cargo gate make`. The site and the app both follow. The gate refuses words that are too faint to read, buttons too small to press, and an app screen that picks its own colour.

The app’s parts are in [`parts.contract`](../app/look/parts.contract). `npm run site` draws every mark on one page, `site/dist/look.html`.

**Our look, your device’s habits.** Colours, lettering, covers and marks are ours on every device. Going back, scrolling, menus and settings lists belong to the device, because your thumbs already know them.

## Three marks

| Mark | Says | Moves when |
|---|---|---|
| The line, under a cover | How far **you** are | You read |
| The lamp, on its corner | **Other people.** An outline is shared, lit is being sent. No lamp is private | A page leaves. One ring for each |
| The picture itself | **Your copy.** It fills from the bottom as pages arrive, and a damaged piece is an empty place | A page arrives or is mended |

Each mark has one job, so all three fit on one cover. Every one has a different shape and comes with words, so it works in black and white and with movement turned off.

**Nothing moves unless something happened.** No spinners and no shimmer.

**The other line.** “Libraries burn. Make copies.” It closes the launch page. It answers the Alexandria quote above it, over a library on fire and ferries sailing out. Keep the quote word for word, and keep its link to the post. The [2022 post](https://x.com/yurirando/status/1514682739475169285) is the earliest we found. Use both once, at the end of things.

**Dashes** have four jobs. Everything else is solid, or they stop meaning anything.

| Dashes | Where |
|---|---|
| The route ahead | The line after the amber stop |
| Water | Two staggered rows between the big parts of a page. Class `water` |
| Not built yet | The ring beside “Planned”. Tested is filled, part tested is half filled |
| An empty place | A box waiting for something: a missing page, a drop area, a moderator’s empty list. Class `place` |

**The night.** The home page is one scene made of dashes, in `site/launch/night.js`. The fog is adapted from a field made on [OpenShaders](https://openshaders.com). It’s the only place with soft light. The page opens with streams of light, the same dashes stretched by speed, and they come back when all five ferries are found. Each ferry has its own name and cargo: comics, books, a record, a film and a letter. They drift, rock when a ripple reaches them, and slide when you push them. Rings on the water show where a lost ferry is.

**Colours.** Ink `#0e1b1e`, pale `#eef2f2`, amber `#ffc845`. Amber means “now” or “the main button”, never decoration. Red, `#b3341f` on light and `#ff9b87` on dark, means something is wrong, and always comes with words. Links are underlined ink, not blue.

The pictures have their own colours: night `#1b2450`, coral `#f0604d`, sea green `#3d9c8f`, butter `#ffd666` and cream `#fbf6e6`. Don’t use them for buttons or messages.

**Fonts.** Atkinson Hyperlegible Next for words and Atkinson Hyperlegible Mono for code, both from the Braille Institute. They’re made so that letters like I, l and 1 are hard to mix up.

**The line people remember.** “Sites go dark. You stay lit.” Under it: “Your library is yours. Nobody can take it from you.” Say what it’s for in plain words nearby, and name comics as the start, not the limit.

**The hop.** Every half a minute or so the logo jumps, lands before its cargo does, and only just catches the yellow piece. It lives in `site/hop.js`. Keep it rare: it’s a surprise, not decoration. It never plays for people who turn motion off, or while the sea is paused.

**One loud thing a screen.** One yellow button. Everything else in the corners is quiet words or an icon, on the same left and right edges as the page.

**Leave out** gradients, glows and shadows everywhere else.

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

**The headline acts itself out.** “dark” flickers and goes out, then comes back dim. “lit” slips through twelve other kinds of lettering and lands in lamp yellow. It plays as the page opens and when you point at it. After that one letter slips now and then. With less motion asked for, both words just sit there, dim and lit.
