# Notes for agents

## Map

[Which test fits?](../performance.md#which-test-fits) See the checks to run while editing and the targets to measure on a device.

| Path | Holds |
|---|---|
| `prototype/ferry.js` | The whole web client |
| `prototype/pack.mjs`, `library.mjs`, `news.mjs`, `swarm.mjs`, `fleet.mjs` | Publishing, shelves, beacon feed, real sharing, the turn model |
| `prototype/cbz.mjs`, `mine.mjs`, `feeds.mjs`, `link.mjs` | CBZ with seal, tracing a mixed copy, RSS and OPDS, Ferry links |
| `prototype/words.mjs`, `private.mjs`, `onefile.mjs`, `agent.mjs` | Languages, asking through a helper, `.ferry` files, the first MCP server |
| `prototype/community.mjs`, `tree.mjs` | Members, requests, ratings, bans. Flat shelf against nested, as arithmetic |
| `prototype/comments.js` | The comments tag, `thread()` and `say()` |
| `site/launch/night.js` | The shader on the home page |
| `prototype/format.mjs` | Reads `spec/format.json` and checks lists against it |
| `prototype/line.test.mjs`, `shelf.test.mjs`, `budget.test.mjs` | Bad signal, a long shelf in parts, and limits on size and requests |
| `site/docs`, `site/play`, `site/pretend.js` | Docs page, browser demo, and the pretend network both use |
| `prototype/check.mjs` | Runs checks concurrently, then two swarm runs one at a time. Writes `prototype/results/` |
| `research/metal` | Linux tests in a container: sending, SQLite, attacks. `run.sh`, about 1.5 GB download |
| `research/proofs` | `check.sh` checks TLA+ configurations, including expected violations. Set `LEAN` to run Lean proofs. `trace/check.sh` checks recorded copies and repairs against `Copy.tla` and `Mend.tla` |
| `research/shards.mjs`, `carry.mjs` | Any 4 of 12 pieces. Company-aware repair simulation |
| `research/pictures` | Picture format comparison. The art isn’t in the repo |
| `site/how` | The long explanation. Sections in `body.html` must match `names` in `build.mjs` |

## Traps

- Run the sharing speed test alone. Anything else running changes the times, so `check.mjs` runs it by itself, after the others.
- The prototype’s `number` is per publisher key, so one key means one series. Several series per key is an open question in the spec.
- The first fleet test asked for page lists constantly and took 12.7 s. Lists now ride along with each page, giving about 3 s.
- `unzip` in `cbz.mjs` checks sizes and counts only. The hardened opener is `core/src/archive/read.rs`.
- `feeds.mjs` groups a series by publisher key and series name.
- SQLite in WAL mode needs 3.51.3 or newer, and a local disk.
- `html` ids on the long page are global. `id="words"` once clashed with a section.

## Not built or tested

Real S3 or R2, phones, Safari, Firefox, a live network, KOReader on an e-reader, Mihon on a phone, working out a company from a network address, Withdraw in the fleet code, picture patches, books, shelves of shelves, several sizes of a page. Communities run in one process and have never met a real crowd.
