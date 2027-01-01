# Make it yours

There are three ways, from a minute’s work to as much as you like. They mix.

| You want | You change | You need |
|---|---|---|
| Other colours | A **theme** | One small file |
| Bigger covers, a list, or spines on a shelf | The **layout** | A choice in the app |
| Something we didn’t think of | Your **own front end** | Any language |

## A theme

```json
{ "name": "Sea", "paper": "#e6f0f5", "ink": "#0a2233" }
```

That’s a whole theme. By day it’s the ink on the paper, and at night it’s the paper on the ink. Ferry works out the other colours from those two, darkens the night page if it’s too bright for the dark, and keeps the lamp amber. If the two are too close to read, it says so and changes nothing. Chart is made this way.

It’s only data, so opening somebody else’s is harmless, and the same file works in the app and on the page you share.

In **Theme and layout**, choose a swatch or **Open a theme file**. You’re wearing it straight away, with your shelf beside it, and the next one is a press away. A file that fails the contrast checks stays out of your themes, and what you had on stays on.

From Terminal, preview the file before saving it.

```sh
ferry theme --preview "$(cat sea.json)" ~/Comics
ferry restyle --theme "$(cat sea.json)" ~/Comics
ferry restyle --theme Kelp ~/Comics          # one Ferry comes with
ferry theme ~/Comics                         # what you’re wearing, and the others
```

**Covers in two colours**, under the swatches, draws the covers in your theme’s darkest and palest colours. It’s off until you turn it on. Only the drawing changes: your files don’t, the pages you read never do, and turning it off brings every colour back. It’s in the app, and each device keeps its own choice.

An AI agent has the same two actions, so you can ask it for “something like an old atlas”.

**What else can go in it.** Everything but the name can be left out. To choose day and night apart, or change one colour, add a side:

```json
{
  "name": "Sea",
  "light": { "bg": "#e6f0f5", "ink": "#0a2233", "lamp": "#ffc845" },
  "dark": { "bg": "#04121c", "ink": "#dcecf5", "lamp": "#ffc845" }
}
```

| Name | Is |
|---|---|
| `paper`, `ink` | The two colours everything else is made from. They go together. Anything in `light` or `dark` goes first |
| `light`, `dark` | Any colour in [the list](../DESIGN.md#colour), written like `#0a2233`. The names there don’t change. An omitted side uses Ferry’s colours, except that light overlays inherit `night`, `pale` and `mist` from the dark side unless you set them explicitly |
| `corner` | How round things are: `cover` and `card` up to 28, `pill` up to 99 |
| `lettering` | `ferry`, `device` or `serif`. They’re already on the device, so a theme never fetches a font |

**What a theme can’t do.** Ferry refuses one that breaks these, and says which colour did it.

- Words have to be readable: 4.5 to 1, the same as ours.
- `dark` is light words on a dark page, and `light` is the other way round.
- The lamp has to look lit, and “something’s wrong” can’t look like ordinary words.
- The line, the lamp and the picture [always mean the same](../DESIGN.md#three-marks), and buttons stay big enough to press.

The ones Ferry comes with are ordinary theme files, in [`brand/themes/`](../brand/themes). To see them, run `npm run site` and open `site/dist/look.html`. What a theme means is decided once, in [`brand/src/`](../brand/src).

## The layout

It’s separate, so any theme goes with any layout.

| Choice | Can be |
|---|---|
| `--covers` | `small`, `medium` or `large` |
| `--under` | `everything`, `name` or `nothing`, under each cover |
| `--shelf` | `grid`, `list`, `flow` or `spines`. A browser shows a grid for the last two |

A layout never hides that something’s still arriving or paused.

## Your own front end

Our app has no private way in. Everything it does is one of the [actions](../engine/src/actions.rs), so yours can do it too. The door answers one more question, `looking`: whether it’s still going through your folder, and why it stopped if it couldn’t.

| From | Ask with |
|---|---|
| A script | `ferry ACTION FOLDER --json` |
| An agent, or an app that speaks MCP | `ferry mcp FOLDER`, or [one script for many things](../ferry/README.md#many-things-in-one-script) |
| A Rust program | [`engine/`](../engine): `actions::find("series")`, then `run` |
| A phone app | [`app/door/`](../app/door): the same, as three C functions |
| A website that only reads | [Three plain web requests](fitting-in.md#i-make-an-app-or-a-server), and no Ferry software. To read somebody’s ferry, [they have to let it](fitting-in.md#i-make-an-app-or-a-server) |

`ferry theme --json` gives you every colour already worked out, so yours can match.
