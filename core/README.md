# core

The rules of Ferry, and nothing else. A program or an app brings the bytes and draws the screen. What the bytes mean is decided here.

It has no files, network, clock or threads, and it can’t get them: it’s built without Rust’s standard library.

| Folder | What it holds |
|---|---|
| [`src/`](src) | The rules |
| [`laws/`](laws) | What has to be true, kept apart from the code. Thousands of random cases each run |
| [`panels/`](panels/src/lib.rs) | Finds the panels on a page, and which to read next. It’s apart because it looks at the dots of a picture, and the rules never do |

Kani checks selected Rust functions under the conditions in each `mod proofs`. For example, the [byte reader](src/bytes.rs) checks all offsets and lengths against an eight-byte array. The [picture checks](src/picture.rs) use ten bytes for JPEG and thirty for PNG and WebP. They leave AVIF and image decoding outside their scope.

The [ZIP overlap check](src/archive/read.rs) uses two spans. A separate [Lean proof](../research/proofs/Overlap.lean) shows why checking neighbours suffices for a list of any length under the model’s offset bound.

```sh
cargo test -p ferry-core      # the laws
cargo kani -p ferry-core      # the proofs. Needs Kani
cargo mutants -p ferry-core   # plants bugs, and checks that something notices
```

**What we trust.** The Rust compiler, and the seven libraries in [`Cargo.toml`](Cargo.toml). The gate fails if that list grows.
