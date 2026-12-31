# engine

Everything Ferry does with files and other ferries, as a library. The command line, MCP and the apps carry the same one. What things mean is decided in [`core/`](../core).

| File | Job |
|---|---|
| [`actions.rs`](src/actions.rs) | Everything it can do, in one list. [`action.rs`](src/action.rs) says what an action is |
| [`answers.rs`](src/answers.rs) | What each action finds, once for programs and once for people |
| [`scan.rs`](src/scan.rs) | Reads a folder with several hands at once |
| [`shelf/`](src/shelf) | The index. Throw it away and it’s rebuilt from your files |
| [`find.rs`](src/find.rs), [`names.rs`](src/shelf/names.rs) | Finds a name in any language, even misspelt |
| [`about.rs`](src/about.rs) | Who made it, its language and which way it reads, from the `ComicInfo.xml` in a CBZ or beside loose pictures |
| [`chapter.rs`](src/chapter.rs), [`chapters.rs`](src/shelf/chapters.rs) | Which chapter a file is, and which edition of it to open |
| [`reading.rs`](src/reading.rs), [`yours.rs`](src/shelf/yours.rs) | Where you are, what you marked, and what’s next |
| [`share.rs`](src/share.rs), [`guests.rs`](src/guests.rs) | Answers requests, and knows who it’s sending to |
| [`sign.rs`](src/sign.rs), [`sites.rs`](src/sites.rs) | Signs the shelf, and remembers which websites may read it |
| [`spare.rs`](src/spare.rs) | Gets your name back when a key is lost or stolen |
| [`devices.rs`](src/devices.rs), [`ours.rs`](src/ours.rs) | Your own devices: pairing them, and the closed notes they swap |
| [`typed.rs`](src/typed.rs) | Pairing by a code you type. [The exchange](../core/typed/src/lib.rs) never sends it |
| [`door.rs`](src/door.rs), [`turns.rs`](src/turns.rs), [`limit.rs`](src/limit.rs) | Who may come in, whose turn it is, and how much is sent in a day |
| [`copy.rs`](src/copy.rs), [`page.rs`](src/page.rs), [`line.rs`](src/line.rs) | Fetch somebody’s shelf |
| [`tls.rs`](src/tls.rs), [`wire.rs`](src/wire.rs) | Private lines to other ferries, and the clock underneath them |
| [`crowd.rs`](src/crowd.rs) | Who has a chapter, and which page to ask each of them for |
| [`coming.rs`](src/coming.rs), [`arriving.rs`](src/arriving.rs) | What isn’t all here yet: counting it, pausing it and waking it up |
| [`follow.rs`](src/follow.rs), [`away.rs`](src/shelf/away.rs) | Somebody’s whole library on your shelf, without its pages |
| [`private.rs`](src/private.rs) | The engine inside an app: a private way to its pictures, and a worker that keeps copying. [`looks.rs`](src/looks.rs) goes through the folder while you read |
| [`repair.rs`](src/repair.rs), [`known.rs`](src/known.rs) | Mend damaged files, and remember who to ask |
| [`disk.rs`](src/disk.rs) | Asks the computer for bytes, a key and free space |

**Work matches the answer.** Every question to the index goes through [`db.rs`](src/shelf/db.rs). In tests, it stops any question that reads far more rows than it returns, or sorts by hand.

## Check ratings and tags

From the repository root, run the focused tests, then introduce small mistakes in an isolated build with cargo-mutants.

```sh
cargo test -p ferry-engine liking::
cargo mutants -p ferry-engine -f engine/src/liking.rs -E 'R::' -- liking::
```

The filter leaves out generated constructors for the engine’s result alias. This exercise checks rating text, empty tags, which series changed, single-series confirmations and choosing a pile or a series. Check both the printed answer and the JSON. The saved rating can be right even when the confirmation is blank.
