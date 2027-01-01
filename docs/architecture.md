# Inside Ferry

## The layers

**An app is one way to use Ferry. It’s never where the truth is.** Delete every screen, and the library, the rules and the answers are all still there.

| Layer | What it decides | What it can’t do |
|---|---|---|
| [**Core**](../core/README.md) | What’s true. Whether a page is real, which notice is newest, what to fetch next | See a file, the network or a clock. The compiler refuses |
| [**Engine**](../engine/README.md) | What to keep, and when to ask. Files, disk, network and search | Bend a rule from the core |
| **Door** ([`app/door`](../app/door)) | Nothing. It carries a question in and an answer out | Know what either of them means |
| [**App**](../app/README.md), command line and agents | How it looks and feels, and what you meant by a tap | Be the only place that knows something |

[`spec/`](../spec/README.md) says what every layer agrees on, and [`gate/`](../gate) refuses a change that breaks it.

**The apps still decide some things they shouldn’t.** These belong in the engine, and haven’t moved yet:

- Which server chapter you go on from, and which comes before and after it.
- Whether a server chapter reads as a strip or as pages.
- How series from a server and from your shelf are merged and counted.
- Which maker and language a series is listed under, when its chapters disagree.
- Who the sharing screen says can see your shelf.

## The foundations

The layers say who decides. The foundations are the seven things underneath that we have to get exactly right. In each, we write the rule and borrow the machinery.

| Foundation | What we decide | What we borrow | How we know |
|---|---|---|---|
| **Names and format** | Two names: a fingerprint that never changes, and a key that leads to the newest thing | SHA-256, JSON, CBZ | [Cases](../spec/cases.json) two programs both pass |
| **Keys and secrecy** | Whose word counts, who may come in, and who proves it first | Ed25519 with ML-DSA, TLS 1.3 with ML-KEM, AES-GCM-SIV. [Never our own encryption](decisions.md#no) | [A stranger learns nothing](../ferry/guests.test.mjs). Nobody outside has reviewed it |
| **Storage** | What has to be on the disk before we say it’s saved, and when a copy may go | Ordinary files, SQLite | [Stopped at any moment](../ferry/interrupt.test.mjs). Not power loss |
| **Network** | Who to ask, for which page, and how much at once | TCP, HTTP, TLS | [Pretend crowds](../core/laws/crowd.rs) and [a hundred pretend homes](../research/town/README.md). Not real ones |
| **Compute** | What may take longer as a library grows, and what may not | Threads, and the chip’s own instructions | [Work is counted](performance.md), and fails when it grows too fast |
| **Time and sync** | Which change wins when two clocks disagree | Nothing. It’s [one short rule](#what-sync-decides) | [A proof](../research/proofs/Sync.lean) and [a model](../research/proofs/Sync.tla) |
| **Drawing** | How a page opens, turns and keeps up with your finger | [Exact](clients.md#what-we-saw), Metal and the device’s own picture decoders | The app’s checks on a Mac and a simulator. Few real phones |

We don’t go lower than this. Our own compiler, operating system, encryption or coin would be more to trust, and none would save a page. The bold part is [what we have to prove](plan.md#what-we-have-to-prove).

## Follow a page turn

You follow a friend's link to page seven while you're on page thirty. Where should your phone open tomorrow? **Page thirty.** The Apple reader treats the link as a preview. Turn a page and it starts saving your place again.

1. **The reader knows your intent.** Following a link, turning a page and adding a bookmark can all show the same picture. Each asks for a different action.
2. **The core knows the format.** It checks the signed list and interprets a place in that release. It has no clock, files or network.
3. **The engine remembers.** A reading action records your place in a local SQLite transaction. Finishing a chapter is a separate fact, so you can go back without losing that history.
4. **Sync carries the change.** When you sync paired devices, they exchange sealed facts directly or through a folder. The other reader can open the same page in a different layout.

The native app, command line and agent tools draw on the same [actions](https://github.com/machineyearningengineer/last-ferry/blob/main/engine/src/actions.rs). Each exposes its own subset. The browser has a [separate client](https://github.com/machineyearningengineer/last-ferry/blob/main/docs/clients.md).

### What sync decides

Sync is part of the engine. Imagine a saved place and a bookmark on the same page. One can move while the other stays put. Each fact has a key, made from the subject, kind and slot. Only facts with the same key compete.

For a matching key, devices keep the larger pair of time and value, comparing time first. A reading edit advances past the previous time for its key. Saving a place also accounts for related facts for that chapter. A clock set years ahead on another chapter cannot push this one into the future. An empty value records a withdrawal. Replaying an older bookmark cannot bring it back. A deliberate return to an earlier page can win.

The result is deterministic. Two offline devices can still disagree about what you meant. Ferry keeps a separate recent place per device so it can offer the alternative. See the [merge rule](https://github.com/machineyearningengineer/last-ferry/blob/main/spec/README.md#your-own-devices).

**When devices agree.** Once edits stop, each device must eventually receive the winning change for every key, including withdrawals. A later snapshot can carry those changes. A permanently missing piece can leave a device behind. Two windows can still show different pages or drafts because their local checkpoints never enter the exchange.

The [Lean proof](https://github.com/machineyearningengineer/last-ferry/blob/main/research/proofs/Sync.lean) covers arbitrary finite lists of accepted changes and equivalent snapshots. The [clock model](https://github.com/machineyearningengineer/last-ferry/blob/main/research/proofs/Sync.tla) checks three devices, one key and up to three edits. It assumes devices keep exchanging current snapshots when a transfer would change a device. The [storage test](https://github.com/machineyearningengineer/last-ferry/blob/main/engine/src/shelf/checkpoint/tests/sync.rs) delays one batch across a restart and repeats older changes. A separate [folder test](https://github.com/machineyearningengineer/last-ferry/blob/main/engine/src/ours.rs) restores a missing piece while each device keeps its own draft.

## Resuming a task

**Design proposal.** Ferry already has release identities and a shared [reading place](https://github.com/machineyearningengineer/last-ferry/blob/main/spec/README.md#a-place-inside-a-release). These five concepts describe a proposed way to resume work across updates. The generated [format](https://github.com/machineyearningengineer/last-ferry/blob/main/spec/format.json) remains authoritative.

| Concept | Question | Example |
| --- | --- | --- |
| Identity | Which copy? | A particular signed release of Northbound |
| Place | Where in it? | The seventh picture, `{"file":7}` |
| Selection | Which part? | A rectangle around a panel |
| Activity | What are you doing? | Comparing this panel across two editions |
| Checkpoint | What should reopen here? | Both places, active side, zoom and a local draft reference |

A release identifies an exact publication. Reading history for a chapter follows the ordered page fingerprints, so renaming a file doesn't lose your place. The same picture can occur twice. Keep the release and position together, and preserve the original when a new edition has no clear match.

For a tall page, save a point relative to the original image. A position 61% down the image still makes sense after unfolding a phone. A selection needs an extent as well. The receiving screen decides how to lay it out.

### What survives and who receives it

| State | How long? | Where? |
| --- | --- | --- |
| Saved facts | Until changed or withdrawn | Paired devices for reading progress. A pause on sharing stays on this device |
| Activity | Until replaced or dismissed | Local by default. Paired devices already exchange a recent chapter and page |
| Window | Until closed or discarded | Local zoom, focus and open pile. Save drafts separately |
| Checkpoint | Until replaced or discarded | Local to this window. Send only a previewed continuation to a chosen recipient |
| Gesture | Until the interaction ends | In memory on this screen |

Keep a checkpoint in its own size-limited record. A paired fact can carry only 500 bytes of value and goes to every paired device. Two text places alone could exceed that limit.

Before sending a continuation, preview the destination and any quoted words. Leave out local draft references, invitations and credentials. Recheck permissions on the receiving device. Restoring a comment draft must never post it.

## How much does JSON cost?

A page stays in its original image format. SQLite answers local queries. JSON carries small descriptions and lists. For a picture, an existing bookmark can store just the decimal file number. Changing the bytes of a signed list changes its fingerprint and breaks verification.

Large histories split by the first part of the subject fingerprint. Above 256 facts, there are up to 16 groups. Above 8,192, there are up to 256. On a paired device, a page turn updates the chapter’s `place` and the device’s `now`. Those usually land in two different groups. The list that names the groups changes too. Crossing a boundary can regroup many facts at once.

**Comparing histories also costs work on the device.** The [sync code](https://github.com/machineyearningengineer/last-ferry/blob/main/engine/src/ours.rs) still reads and seals the history to compare notices. After a merge it can do that again. The [shared-folder test](https://github.com/machineyearningengineer/last-ferry/blob/main/docs/performance.md#one-reading-change-in-a-shared-folder) changes only one `place` fact and measures file contents read and written. Cloud traffic, database reads and processor time are separate measurements.

**A first sync can take several requests.** The sender packs whole facts into sealed batches of at most 16 MiB each, including the authentication tag. It waits for the receiver to acknowledge each batch before sending the next. If a reply is lost, the next sync compares the two histories again and skips facts the receiver already kept. The [one-way transfer test](https://github.com/machineyearningengineer/last-ferry/blob/main/ferry/bigpush.test.mjs) checks both the titles and a removed bookmark.

The size of a stored history and the cost of sending changes are different measurements. The [folder comparison](https://github.com/machineyearningengineer/last-ferry/tree/main/research/encodings) counts unsealed rows. The [direct upload experiment](https://github.com/machineyearningengineer/last-ferry/blob/d570e3c6bfcda8103689a154854a21b7d1ed1172/docs/performance.md#direct-push-measurements) also measures sealed batches and bytes sent between two running programs. A pair can agree on a more compact upload without changing the signed lists or the files in a shared folder.

### When a different format earns its keep

| Candidate | Where to try it | What to check |
| --- | --- | --- |
| JSON and JSON Schema | Public examples and client interchange | Bound input and validate meaning. Preserve signed bytes |
| CBOR | Compact batches with raw fingerprints | Define deterministic encoding and test old readers |
| Protocol Buffers | Frequent typed exchanges between versioned clients | Measure the whole action and preserve unknown fields. Serialisation is [not canonical](https://protobuf.dev/programming-guides/serialization-not-canonical/) |
| FlatBuffers | Repeatedly reading a few fields from a large local cache | Compare verified access with indexed SQLite reads, including memory use |
| Cap’n Proto | High-volume communication between processes | First show that copying across that boundary costs enough to matter |

An event log would keep each page turn. Ferry generally needs the latest place. A collaborative editor might need to merge simultaneous changes to a passage. That is a different decision from how to encode the bytes.

A useful compatibility check is to pair a new reader with an older one in both directions. Both should agree on the saved page, bookmarks and withdrawals, whichever encoding they use.
