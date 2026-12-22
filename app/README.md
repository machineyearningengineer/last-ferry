# The phone app

**The whole engine runs inside the app.** So your shelf opens with no internet, no account and no server.

```
app.contract          the screens, in Exact
app.ts                gives the engine’s answers their shapes
modules/ferry/        Swift that passes a question through
door/                 the engine as three C functions
../engine             everything else
```

The screens ask the same actions as the [command line and MCP](../ferry/README.md). Answers come back by a direct call. Pictures load from a private address inside the phone, which changes and takes a new password each time.

| Screen | Closed | Open |
|---|---|---|
| Shelf | Three covers across | Six, three each side of the crease |
| Series | Cover above the chapters | Cover on the left, chapters on the right |
| Reader | One page | Two pages that meet at the crease, like a book |

Folding or unfolding keeps your page.

## Build it

You need Xcode, Rust, Node 22 and a checkout of [Exact](https://github.com/expo/exact).

```sh
rustup target add aarch64-apple-ios-sim
EXACT=~/dev/exact node app/build.mjs simulator
cd app && exact test      # every screen, without a phone, in under a second
```

## Not done yet

Tried on an iPhone Duo simulator only. Not on a real phone, an iPad or Android. It can’t show when it’s sharing yet, or read right to left.
