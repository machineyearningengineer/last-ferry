# ferry

The first piece of the real program. It opens, checks, shares and copies a folder of comics. Mac and Linux.

```
cargo build --release
./target/release/ferry look  ~/Comics      # what's in it, without unpacking anything
./target/release/ferry check ~/Comics      # read every page again, and say if any changed
./target/release/ferry share ~/Comics      # read it in your browser. --home shares with your network
./target/release/ferry copy  LINK ~/Comics # copy a shelf somebody is sharing
```

Looking, checking and sharing never change your files. Copying only adds new ones.

| File | Job |
|---|---|
| `cbz.rs` | Find and read pages inside a CBZ. Write one |
| `seal.rs` | Fingerprints, keys and signed lists |
| `shelf.rs` | The index. It can be thrown away and rebuilt |
| `scan.rs` | Read a folder with several hands at once |
| `share.rs` | Answer requests |
| `copy.rs` | Fetch somebody’s shelf |

`cargo test --release` tests the pieces. `node test.mjs` runs the whole program: two homes, one goes away. `node bench.mjs` measures speed, and the last result is in [bench.txt](bench.txt).

**Not yet:** HTTPS, Windows, RAR, 7z, PDF, files over 4 GB, and the lock around the opener. Use `--home` only on a network you trust.
