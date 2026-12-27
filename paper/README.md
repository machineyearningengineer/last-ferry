# The paper

[Last Ferry: a library anybody can carry](last-ferry.pdf) explains how Ferry works and what the checks cover.

| File | What it is |
|---|---|
| [`last-ferry.typ`](last-ferry.typ) | The words |
| [`claims.json`](claims.json) | Claims and their evidence. `cargo gate` checks that each named reference appears in the cited file |
| [`results.json`](results.json), [`spread.json`](spread.json) | Numbers from the real core on a pretend network. A test fails if they change |
| [`sources.yml`](sources.yml) | Other people’s work |

To make it again, with Typst 0.15.1:

```sh
MAKE=1 cargo test -p ferry-core --test crowd --test spread
cargo gate make
```
