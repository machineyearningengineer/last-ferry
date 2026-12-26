# How fast should Ferry feel?

## Which test fits?

Choose by what could go wrong. A proof that each request is correct still allows a thousand unnecessary requests.

| If you need to know… | Use | Where |
|---|---|---|
| Can a rule ever fail under its stated assumptions? | Formal proof or model checking | [Kani](../core/src/verdict.rs) or [protocol models](../research/proofs) |
| Does the rule hold across different inputs and orders of events? | Property tests | [Generated cases](../core/laws/crowd.rs) |
| Does the same action do more work as the shelf grows? | Performance laws | [Count queries, writes](../engine/src/shelf/db/performance.rs) and [requests](../prototype/budget.test.mjs) |
| Do the scanner, database and reader work together? | Integration tests | [Save a page during a scan](../engine/src/scan/batch.rs) |
| Can a reader finish a copy after a dropped connection? | End-to-end tests | [Run the real program](../ferry/arrive.test.mjs) with `npm run ferry` |
| How long does a page take to appear on an older phone? | Hardware benchmarks | [Measure the whole action](#targets-to-aim-for), including memory and battery use |

For a regression, reproduce it first. Keep a test that fails on the old code. If the fix crosses a boundary, test both sides together.

## While editing

Run `npm run performance -- --watch` from the root while editing. Save a Rust, SQL, web client or format file and it reruns the focused checks. Stop with Ctrl-C. Omit `-- --watch` for one pass. The first Rust build takes longer. Nothing runs in a reader's copy.

## What fails a build

On every pull request and push to main, the `rules` job runs `npm run performance`. The [runner](../ferry/performance.mjs) fails if a required test is missing, skipped or over budget. Register new limits in its required lists when you add them. `cargo gate` checks the workflow command and npm script. Choosing the right test for a new feature still takes review.

The ordinary `cargo test --workspace` and `npm test` suites run these checks on pull requests and on main. A plain `cargo build` only compiles. The tests count work so a busy computer can give the same verdict.

- [Reading](../engine/src/shelf/db/performance.rs). Ask for the same screen, open a chapter, save a page and mark it. Grow from 40 to 1,280 chapters by adding other series. For each action, at most twice the statements, SQLite instructions and changed rows. Each action also has a fixed ceiling. The [per-query check](../engine/src/shelf/db.rs) also catches scans and sorts. Together these catch repeated cheap calls and a single expensive call.
- [Looking again](../engine/src/shelf/db/performance.rs). An ordinary scan reads no unchanged chapter contents. Add one file and it reads one. Deleting an old page row fails the test. This still allows walking directories and checking file stamps. An explicit damage check must read the bytes.
- [First page](../prototype/budget.test.mjs). At most three browser requests, no repeats. [One bar of signal](weak-lines.md) lists the byte limits. The [sharing laws](../core/laws/spread.rs) exercise the scheduler. Real sockets, files, restarts and interruptions still need `npm run ferry`.

| Operation | Statements | SQLite instructions | Rows changed |
|---|---:|---:|---:|
| First five series and first 20 chapters | 10 | 2,500 | 0 |
| Pages of one two-page chapter | 2 | 100 | 0 |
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
