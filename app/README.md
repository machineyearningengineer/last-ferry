# The phone app

**The whole engine runs inside the app.** So your shelf opens with no internet, no account and no server.

```
app.contract          what the app is holding, and which screen you’re on
screens/              the shelf, a series, the reader and its settings, in Exact
app.ts                gives the engine’s answers their shapes
modules/ferry/        Swift that passes a question through, and turns the pages
door/                 the engine as three C functions
../engine             everything else
```

The screens ask the same actions as the [command line and MCP](../ferry/README.md). Answers come back by a direct call. Pictures load from a private address inside the phone, which changes and takes a new password each time.

| Screen | Closed | Open |
|---|---|---|
| Shelf | Three covers across | Six, three each side of the crease |
| Series | Cover above the chapters | Cover on the left, chapters on the right |
| Reader | One page | Two pages that meet at the crease, like a book |

Folding or unfolding keeps your page, and what you were searching for.

## Reading

| You want to | You do |
|---|---|
| Carry on | Tap the first row of the shelf, or the one big button on a series |
| Turn the page | Swipe, or tap a side. The arrow keys and Space work too |
| See the controls | Tap the middle. Turning a page hides them |
| Go to a page | Drag the slider. It shows the page before you let go, and offers the way back |
| Go to a chapter | The arrows beside the slider, or **Chapters**, which opens at the one you’re on |
| Look closer | Tap the middle twice, or pinch |
| Change direction | Left to right, right to left or one long strip. It’s kept for that series |
| Change how a page turns | Curl, slide, fade or none. If your phone is set to reduce motion, it fades |
| Pick whose version you read | “+2” beside a chapter means two more people made it. You can always open one maker’s |

**How far you are** is a thin line, and it’s the same line everywhere: under a cover for the series, under a chapter for its pages, and along the bottom of the page while you read. Nothing shows one until you’ve started.

## Build it

You need Xcode, Rust, Node 22 and a checkout of [Exact](https://github.com/expo/exact).

```sh
rustup target add aarch64-apple-ios-sim
EXACT=~/dev/exact node app/build.mjs simulator
cd app && exact test      # every screen, without a phone, in under a second
```

## Not done yet

Tried on an iPhone Duo simulator only. Not on a real phone, an iPad or Android. Comics only: no EPUB or PDF yet. It can’t share its own shelf yet. iOS will ask to use your local network in its own words, because Exact can’t carry ours.
