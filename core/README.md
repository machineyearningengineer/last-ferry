# core

The rules of Ferry, and nothing else. A program or an app brings the bytes and draws the screen. What the bytes mean is decided here.

It has no files, network, clock or threads, and it can’t get them: it’s built without Rust’s standard library.

| Folder | What it holds |
|---|---|
| [`src/`](src) | The rules |
| [`laws/`](laws) | What has to be true, kept apart from the code. Thousands of random cases each run |

The proofs sit under the code they’re about, in `mod proofs`. A proof covers every possible input up to its size, not a sample.

```sh
cargo test -p ferry-core      # the laws
cargo kani -p ferry-core      # the proofs. Needs Kani
cargo mutants -p ferry-core   # plants bugs, and checks that something notices
```

**What we trust.** The Rust compiler, and the seven libraries in [`Cargo.toml`](Cargo.toml). The gate fails if that list grows.
