# The paper

[Last Ferry: a library anybody can carry](last-ferry.pdf) is the whole idea in thirteen pages, in plain words.

| File | What it is |
|---|---|
| [`last-ferry.typ`](last-ferry.typ) | The words |
| [`claims.json`](claims.json) | Every claim, and the proofs behind it. `cargo gate` fails if one goes missing |
| [`results.json`](results.json), [`spread.json`](spread.json) | Numbers from the real core on a pretend network. A test fails if they change |
| [`sources.yml`](sources.yml) | Other people’s work |

To make it again, with Typst 0.15.1:

```sh
MAKE=1 cargo test -p ferry-core --test crowd --test spread
typst compile --root . --ignore-system-fonts --creation-timestamp 0 paper/last-ferry.typ paper/last-ferry.pdf
```
