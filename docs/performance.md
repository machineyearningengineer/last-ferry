# How fast should Ferry feel?

## Which test fits?

Choose by what could go wrong. A proof that each request is correct still allows a thousand unnecessary requests.

| If you need to know… | Use | Where |
|---|---|---|
| Can a rule fail within the chosen input bounds or model states? | Bounded verification or model checking | [Kani](../core/src/verdict.rs) or [protocol models](../research/proofs) |
| Does the rule hold across different inputs and orders of events? | Property tests | [Generated cases](../core/laws/crowd.rs) |
| Does the same action do more work as the shelf grows? | Performance laws | [Count queries, writes](../engine/src/shelf/db/performance.rs) and [requests](../prototype/budget.test.mjs) |
| Do the scanner, database and reader work together? | Integration tests | [Save a page during a scan](../engine/src/scan/batch.rs) |
| Can a reader finish a copy after a dropped connection? | End-to-end tests | [Run the real program](../ferry/arrive.test.mjs) with `npm run ferry` |
| How long does a page take to appear on an older phone? | Hardware benchmarks | [Measure the whole action](#targets-to-aim-for), including memory and battery use |

### One reading change in a shared folder

Run `cargo test -p ferry-engine one_change_among -- --nocapture` for the 8,500-entry regression. It crosses the 8,192-entry threshold for 256 pieces. After reopening the second shelf, one position change read 28,358 bytes from the shared folder and wrote the same amount on the Mac fixture. The test allows under 50,000 bytes in each direction.

Run `FERRY_LARGE_SYNC=1 cargo test -p ferry-engine one_change_among -- --nocapture` for the 20,000-entry comparison. It repeats the edit on a second copy without cached file metadata and checks that both produce the same signed notice. Reusing verified metadata reduced folder reads from 2,009,951 to 32,912 bytes. Both runs wrote 32,912 bytes. These counts cover file contents only. Filesystem metadata, local database work and cloud transfer costs are separate.

For direct pairing, run `node ferry/devices.test.mjs` after a release build. One page turn changes both the chapter position (`place`) and the device’s current location (`now`). This test checks both values, reopening and a repeat sync. The folder measurements above change one fact.

Run `node ferry/bigpush.test.mjs` for a first sync with only the receiving device listening. Set `OLD_FERRY` to an earlier executable to check compatibility. The fixture transfers 32,000 titles and a removed bookmark. The sender fits whole rows into notes of at most 16 MiB, including punctuation, escaping and the authentication tag. It waits for each reply. If a reply is lost, the next sync compares the receiving shelf again. Run `cargo test -p ferry-engine interrupted_direct_push` for that case.

Each device keeps the last complete history fingerprint and a local cache of file identity, size and timestamps. A changed stamp triggers a byte comparison. Losing the cache costs extra reads on the next edit. A newly paired device that sees a notice before all its pieces arrive waits for the missing files. A device that already held that exact history can repair it when publishing a change.

For a regression, reproduce it first. Keep a test that fails on the old code. If the fix crosses a boundary, test both sides together.

## Direct push measurements

Run `cargo test --release --locked -p ferry-engine compare_push_formats -- --ignored --nocapture`. The [benchmark](../engine/src/ours/measure.rs) starts from synthetic facts, encodes one batch, seals and fingerprints it, copies it, opens it and rebuilds owned facts. Every round trip checks equality. The Protobuf variants start with prebuilt messages. Both tagged formats replace common names with small integers. The mixed sample includes bookmarks, completion, multiline notes and positions.

These are median times over 21 runs on an arm64 Mac with Rust 1.100.1. The sizes include sealing. This measures neither SQLite nor network latency.

| 20,000 facts | Positions, bytes | Time | Mixed, bytes | Time |
|---|---:|---:|---:|---:|
| JSON | 1,972,785 | 34.23 ms | 3,173,207 | 33.09 ms |
| CBOR with text names | 1,092,781 | 3.87 ms | 2,285,203 | 5.20 ms |
| CBOR with short codes | 992,781 | 3.47 ms | 2,213,203 | 4.95 ms |
| Protobuf with text names | 1,072,781 | 4.49 ms | 2,265,203 | 5.54 ms |
| Protobuf with short codes | 972,781 | 3.48 ms | 2,193,203 | 5.21 ms |

For one position the sealed sizes were 118 bytes for JSON, 65 for compact CBOR and 64 for compact Protobuf. Treat small timing differences as a tie. The CBOR reader bounds each field before copying and can read the existing five fields directly. Protobuf saved one more byte per row on both large samples. Its generated message type stays in the benchmark.

The separate [one-way test](../ferry/bigpush.test.mjs) measures all sender bytes through a loopback proxy, including pairing and transport overhead. In one run with long titles, two updated programs sent 17,200,025 bytes. With either or both programs at `1b9b542`, each pairing sent 18,610,106. All four verified both shelves and a bookmark removal. These titles leave less room for savings than short page positions. This test does not estimate download traffic, real-world latency or battery life.

## While editing

Run `npm run performance -- --watch` from the root while editing. Save a Rust, SQL, web client or format file and it reruns the focused checks. Stop with Ctrl-C. Omit `-- --watch` for one pass. The first Rust build takes longer. Nothing runs in a reader's copy.

## What fails a build

On every pull request and push to main, the `rules` job runs `npm run performance`. The [runner](../ferry/performance.mjs) fails if a required test is missing, skipped or over budget. Register new limits in its required lists when you add them. `cargo gate` checks the workflow command and npm script. Choosing the right test for a new feature still takes review.

The ordinary `cargo test --workspace` and `npm test` suites run these checks on pull requests and on main. A plain `cargo build` only compiles. The tests count work so a busy computer can give the same verdict.

- [Reading](../engine/src/shelf/db/performance.rs). Ask for the same screen, open a chapter, save a page and mark it. Grow from 40 to 1,280 chapters by adding other series. For each action, at most twice the statements, SQLite instructions and changed rows. Each action also has a fixed ceiling. In one series growing from 40 to 1,280 chapters, open the first chapter with no direction hint, then with only the last chapter marked right to left or in Japanese. The [per-query check](../engine/src/shelf/db.rs) also catches scans and sorts. Together these catch repeated cheap calls and a single expensive call.
- [Remembered entries](../engine/src/shelf/db/performance.rs). Add 1,280 files to a series without adding any links to the entry. Listing it must take at most twice the SQLite instructions, even after a rename leaves just one chapter in common. Check the match in both cases.
- [Looking again](../engine/src/shelf/db/performance.rs). An ordinary scan reads no unchanged chapter contents. Add one file and it reads one. Deleting an old page row fails the test. This still allows walking directories and checking file stamps. An explicit damage check must read the bytes.
- [First page](../prototype/budget.test.mjs). At most three browser requests, no repeats. [One bar of signal](weak-lines.md) lists the byte limits. The [sharing laws](../core/laws/spread.rs) exercise the scheduler. Real sockets, files, restarts and interruptions still need `npm run ferry`.

| Operation | Statements | SQLite instructions | Rows changed |
|---|---:|---:|---:|
| First five series and first 20 chapters | 10 | 2,500 | 0 |
| Pages of one two-page chapter | 2 | 100 | 0 |
| Open the first two-page chapter, including direction and next chapter | 20 | 1,200 | 0 |
| Save the first page | 14 | 1,200 | 8 |
| Add and check a bookmark | 12 | 600 | 3 |

The counters cover statements through the database wrapper on the calling thread, including calls made in loops. They don't measure rendering, bytes read from disk or work on another thread.

When changing a limit, show the old and new counts and explain the trade in the PR. Check the answer too. Returning an empty shelf or acknowledging an unsaved page is a failure at any speed.

## Targets to aim for

These are proposed targets, not benchmark results or promises. Start at 100,000 chapters. Repeat at one million chapters, 40 million pages and ten million reading events. Also test one series with 100,000 chapters. A reader looking at one screen should feel no difference.

| What a person does | Target |
|---|---|
| Open the app on an indexed shelf | First usable local screen within 250 ms warm or 1 s cold |
| Open a saved chapter, then turn a page | First visible page within 200 ms, next prepared page within one 60 Hz frame |
| Ask for a screen or search by an exact name | Within 20 ms for 20 results, including late pages of results |
| Save a page or bookmark during an import | Within 50 ms, 99 in 100 within 200 ms, zero lost or failed saves on healthy storage |
| Add a chapter while sharing | A guest sees it within 15 s after the last write, without publishing an unfinished file |
| Queue 1,000 chapters on an established Ferry connection | At most 32 network turns, excluding retries. A repeat with no changes takes at most three |
| Read over a slow line | First verified page within five round trips plus transfer time and 250 ms of local work, with the chapter link in hand |
| Leave a shelf open | At most 1% of one core averaged over an hour. Idle memory settles after repeated changes |
| Stream a 1 GB archive | Under 64 MiB of extra resident memory, independent of archive size |

Use the 95th percentile for latency unless specified. Measure at least 100 actions per case in release builds. Report cold and warm separately, the worst wait, failed operations, peak memory and bytes transferred. Say exactly which caches were cold. Compare the same inputs and hardware in alternating order. Record first usable output and total time separately.

Try a real older phone as well as a desktop, fast storage and a network drive. Repeat at 50 and 200 ms round trips, 1 and 10 Mbit/s, then interrupt transfers, disconnect storage and restart during writes. Verify the saved page after reopening, compare ordered results and check that guests cannot fetch removed or private pages. A simulated delay cannot tell us how a phone draws or how a drive recovers.

## Check save latency during import

Run `npm run save-latency` on a quiet machine with 4 GB free. The [standalone check](../ferry/save-latency.mjs) uses the release engine and a fresh temporary shelf. To run it directly, build with `cargo build --release -p ferry-engine --example large_shelf`, then run `node ferry/save-latency.mjs`. This hardware check stays separate from the repeatable work limits in CI.

The check requires at least 100 successful saves while 100,000 chapters are being imported. The 95th percentile must be at most 50 ms, the 99th at most 200 ms, and the worst below the one-second limit from the [slow-disk test](../engine/src/scan/batch.rs). Any engine error, incorrect chapter count or missing final position after reopening fails the run. After the run, only the last saved position is checked for durability.

The scanner hands off after at most 128 files per batch. The [database](../engine/src/shelf/db.rs) retries a busy write every 2 ms and the importer yields for 6 ms between batches. A busy statement can still wait five seconds. Slow storage or scheduling can extend a save further. These thresholds detect regressions on the measured hardware. They do not guarantee a deadline on another device.

On 26 December 2026 the release build on an Apple M5 Max (macOS 27.2.1, Rust 1.100.1, Node 26.12.1, checkout `6cb00ff` with local changes) passed with 730 saves and no failed actions. Median 10.10 ms, 95th 36.60 ms, 99th 73.79 ms, worst 324.35 ms. The first readable chapter arrived in 326 ms. Indexing and signing finished in 51.08 s. Peak resident memory was 183 MiB. The index started empty, source files were freshly written and the filesystem cache could be warm. Other work ran on the machine. No network requests were made.

## Reopen one private window

Use a fresh directory for each size. The [generator](../research/large-shelf.mjs) writes 100 chapters per series. Try one series and then 100. The [benchmark](../engine/examples/window_restore.rs) indexes the files, signs them and saves page two of a chapter in the last series. Run the measurement in a new process so its peak memory excludes the import.

```sh
where=$(mktemp -d)
node research/large-shelf.mjs "$where/books" 100
cargo build --locked -p ferry-engine --example window_restore
target/debug/examples/window_restore "$where" --prepare
/usr/bin/time -l target/debug/examples/window_restore "$where"
```

On Linux use `/usr/bin/time -v`. Record the machine, build profile and peak resident memory. The first load includes opening the shelf. Each of the next 200 calls also goes through the app engine and checks the entire returned view. The benchmark leaves the temporary shelf available for another run. It skips rendering and app startup.

Run `cargo test -p ferry-engine repeated_restoration -- --nocapture` to isolate the storage work. It checks statement count, result rows, full scan steps and SQLite instructions before and after adding unrelated chapters. Repeating an identical save must leave the row change count at zero.

## A local shelf with 100,000 chapters

Run the [generator](../research/large-shelf.mjs) with Node 26 and the [app engine benchmark](../engine/examples/large_shelf.rs) in a fresh directory. Allow 4 GB of storage. The benchmark refuses to reuse a home.

```sh
where=$(mktemp -d)
node research/large-shelf.mjs "$where/books" 1000
cargo build --release -p ferry-engine --example large_shelf
/usr/bin/time -l target/release/examples/large_shelf "$where"
```

On Linux use `time -v` in place of the Mac’s `time -l`. Remove the generated directory when finished.

On 26 December 2026, an Apple M5 Max running macOS 27.2.1, Rust 1.100.1, engine revision `8f2013f`. Each of 1,000 series had 100 different CBZs with two one-pixel PNGs each. The index started empty. The same files had been scanned once before, so the filesystem cache could be warm. No remote traffic. The engine returned from open in 15 ms, listed the first chapter with a release in 292 ms and finished scanning and signing in 49.64 s. Peak resident memory was 171 MiB.

| Local action | Samples | Median | 95th | 99th | Worst |
|---|---:|---:|---:|---:|---:|
| Ask for the first 20 series during import | 738 | 1.73 ms | 3.25 ms | 5.83 ms | 10.60 ms |
| Save a page during import | 733 | 6.74 ms | 37.11 ms | 55.30 ms | 289.37 ms |
| Last screen after import | 100 | 0.70 ms | 0.95 ms | 1.22 ms | 1.29 ms |
| Exact title after import | 100 | 0.59 ms | 0.90 ms | 1.02 ms | 1.07 ms |

Requests ran in sequence with a 50 ms pause between pairs during import. No request failed. Reopening in the same process returned the first screen in 2.66 ms. The benchmark checked all titles in order, each chapter count and the last saved page. The two open timings are single observations. This measures the engine. Drawing covers, decoding full pages, phone storage and cold boot still need separate measurements.

The index contained 100,000 signed records and one 2,690-byte publisher token. Their compressed payloads plus that token occupied 371,652,770 bytes. Inflating each payload and counting its token again gave 764,092,000 bytes. The complete SQLite database occupied 655,699,968 bytes including other tables and indexes. These payload counts exclude SQLite overhead. Run `cargo test -p ferry-engine shelf::lists::tests` to check exact reconstruction and damaged records.

## Interrupt a write and start again

Build with `cargo build --release -p ferry`. Both checks create disposable shelves and stop only the child processes they start. The seed selects the target, while the actual stopping point depends on scheduling.

- `FERRY_SEED=42 node ferry/interrupt.test.mjs` stops indexing and then publication between committed batches. It checks SQLite integrity and the last published list after both stops, verifies the original files and saved page after restart, and reads the new shelf with a second implementation. The default seed runs in the integration suite.
- `node ferry/interrupt-repair.mjs 42` stops repair four times as the replacement archive grows. It checks the original before retrying and compares every recovered entry, the spare and a second repair. Run this separately on a local filesystem where the temporary writes can be observed.

These checks model process death. Power loss, controller failures and a disk filling during the write need separate tests.
