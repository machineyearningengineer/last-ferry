# ferry

The program. It opens, checks, shares and copies a folder of comics on Mac and Linux. Looking, checking and sharing never change your files. Copying only adds new ones.

```sh
cargo build --release
./target/release/ferry help
```

Add `--json` to any action for an answer a program can read.

## For AI agents

```sh
ferry mcp ~/Comics
```

It offers the same actions as the command line, because both come from one list. **You choose the folder. An agent can’t reach any other.** It speaks MCP 2026-07-28 and answers older apps. An agent can also follow along: new works, removed works and damaged pages arrive through [MCP Events](https://github.com/modelcontextprotocol/ext-events).

## How it’s put together

| File | Job |
|---|---|
| [`actions.rs`](src/actions.rs) | Everything it can do, in one list |
| [`answers.rs`](src/answers.rs) | What each action finds, once for programs and once for people |
| [`main.rs`](src/main.rs), [`mcp.rs`](src/mcp.rs) | The two ways to ask |
| [`scan.rs`](src/scan.rs) | Reads a folder with several hands at once |
| [`shelf/`](src/shelf) | The index. Throw it away and it’s rebuilt from your files |
| [`share.rs`](src/share.rs) | Answers requests |
| [`copy.rs`](src/copy.rs), [`line.rs`](src/line.rs) | Fetch somebody’s shelf |
| [`disk.rs`](src/disk.rs) | Asks the computer for bytes, a key and free space |

**Work matches the answer.** Every question to the index goes through [`db.rs`](src/shelf/db.rs). In tests, it stops any question that reads far more rows than it returns, or sorts by hand.

`npm run ferry` runs the whole program: two homes, and one goes away. `node ferry/bench.mjs` measures speed. The last result is in [bench.txt](bench.txt).

**Not yet:** HTTPS, Windows, RAR, 7z, PDF, files over 4 GB, and the lock around the opener. Use `--network` only on a network you trust.
