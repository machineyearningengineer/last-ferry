# The plan

## What we optimise

In this order:

1. Pages are always real.
2. Copies outlive their source.
3. Chapters open fast.
4. As few people as possible learn what you read.

## The promise

**Keep a complete copy and you can read it after the source goes away.** Saving only the chapter list still leaves the pages to fetch. Publisher withdrawals are planned. A withdrawal would stop onward sharing while leaving your own copy in place.

## The problems

| Problem | What Last Ferry does |
|---|---|
| A site shuts down and its comics vanish | Anyone who kept a copy can hand it on |
| You can’t tell if a copy was changed | Every page is checked against the publisher’s signed list |
| Popular comics are expensive to host | People who keep a copy help send it to anybody they’ve invited. Helping strangers comes later |
| Your collection is stuck in one app | Pages stay ordinary pictures, in ordinary folders |
| Half your chapter is missing | Ferry sees which pages are missing and fetches those |
| Each language needs a full copy | A translation is a small file of words |

## The steps

Each step ends with something you can see working. We don’t start the next one until it does.

| Step | What you get | Finished when |
|---|---|---|
| **1. Two homes, one shelf** | A `ferry` command that opens, checks and shares a folder of comics. A page for reading them in a browser | Two people in two homes share a shelf. One switches off, and the other still opens everything |
| **2. For everyone** | Publish from a browser. iPhone and Android apps. Languages, comments, requests, sync, Komga and KOReader | Someone who has never seen a command line publishes a chapter, and a stranger reads it on a phone |
| **3. Hard to kill** | Phones that hand chapters over with no internet. Pages split so any 4 of 12 pieces rebuild them | We switch off four of six companies during a live test, and every page still opens |
| **4. Not ours any more** | A final format, with tests anyone can run | Somebody else’s ferry joins using only our documents |

## Step 1, in order

| | Part | State |
|---|---|---|
| 1 | **[The ferry program](../ferry/README.md).** Opens, checks, shares and copies a folder | Works, between computers too. [One line installs it](downloads.md), and [`ferry update`](releases.md#updating) never stops what you’re sharing |
| 2 | **[Split out the core](../core/README.md) and the engine.** One library that the program and every app use | Done. [The phone app](../app/README.md) carries it, and builds for a real iPhone |
| 3 | **A pretend network.** Sixty ferries running the real core, with lost messages, full disks and dead companies. Every failure can be replayed | [Done](../core/laws/crowd.rs) for copying. Full disks and whole companies going dark are next |
| 4 | **Repair.** `ferry repair` mends a damaged file from this disk, or from people whose shelf listed it | Done. While you’re sharing, it reads the whole shelf about once a month and mends what went bad |
| 5 | **Many sources at once.** Different pages from everybody who listed them | Done |
| 6 | **[Private lines between ferries](../spec/README.md#private-lines).** Post-quantum, with nothing weaker to fall back to | Done. A browser can’t open one, so from another computer it can only read a public shelf, over plain HTTP |
| 7 | **A daily limit on sharing** | Done in the program. The phone app sends nothing to other people, so it has nothing to limit |
| 8 | **[Replacing a lost or stolen key](../spec/README.md#replacing-a-key).** `ferry spare` and `ferry restore` | Done in the program. The phone app doesn’t need it until it can publish. [A recovery code](../spec/README.md#a-recovery-code) brings back the key, your devices and what you’ve read, in the program and the apps |
| 9 | **[What you’ve read, on all your devices](../spec/README.md#your-own-devices).** `ferry pair`, `ferry join` and `ferry sync` | Done in the program and the phone app, with [the same library on each](../spec/README.md#the-same-library). A phone joins by scanning a code, and `ferry remove` makes room, or takes something off all of them with 30 days to undo it. Devices that are never on together can share a folder. [A phone’s own files come to your computer by themselves](../spec/README.md#chapters-that-come-by-themselves). If you lose all of them, [a code you wrote down](../spec/README.md#a-recovery-code) and that folder get it back |
| 10 | **Two real homes.** One switches off, and the other still opens everything | Two computers in one home do this, once one has [invited the other](../spec/README.md#who-may-come-in). A home behind a router can’t be reached yet, and that finishes step 1 |

[Signed chapter discussions and moderation](communities.md) work in a separate folder through the CLI. Membership, early access and hosted discussions remain planned.

How it treats files is in [Handling files](files.md). Phones and desktops are in [Clients](clients.md). Attacks are in [Overload and spam](overload.md).

## How we’ll know it’s right

| Kind of evidence | Have | Missing |
|---|---|---|
| Formal models, in TLA+ | Copying from several ferries, repair, new versions, [resetting progress and keeping bookmarks across three devices](../research/proofs/Records.tla), making room, and stolen keys. The program’s [copies](../ferry/trace.mjs) and [repairs](../ferry/trace-mend.mjs) are checked against the models | Trace a repair that can reuse a local copy, and one with damaged notes |
| Proofs about the idea, for any size, in Lean | Copies and [device records](../research/proofs/Sync.lean) agree regardless of order. Sending the winning record for every key, including dated resets, gives the same merged state as sending the full history. This assumes both devices accept the same records and order ties alike. [Adjacent checks catch overlapping files](../research/proofs/Overlap.lean). [Enough witnesses agree on one version](../research/proofs/Witness.lean). [Repair preserves surviving copies and respects withdrawals](../research/proofs/Repair.lean) | Eventual recovery and retirement under fair scheduling are still checked only in the [finite model](../research/proofs/Repair.tla) |
| Bounded checks of Rust code | [Kani harnesses](../core/README.md) cover selected inputs, including an eight-byte array for byte reads, two ZIP spans and fixed-size JPEG, PNG and WebP headers | Whole files of arbitrary length, AVIF parsing and image decoding |
| Rules the compiler keeps | Everything on a shelf you copy ends one of five ways, and each is counted. Leaving one out doesn’t compile | Most of the engine’s other rules are only tested |
| Planted bugs | The core and [rating and tag commands](../engine/README.md#check-ratings-and-tags) | Other engine and app paths |
| Random tests | Core rules, the index and thousands of simulated networks | The finished program on a bad line, for days |
| Killed at any moment | Copying, [indexing and publishing between batches](../ferry/interrupt.test.mjs), and [repair during replacement writes](../ferry/interrupt-repair.mjs) | Power loss and the final file swap |
| Speed | One Mac, where [almost every everyday question takes under a millisecond](../ferry/speed.txt) with 10,000 chapters. A misspelt search takes about three, and a check that every question to the index does work in proportion to its answer | A cheap server, a Raspberry Pi, a spinning disk, and a fixed set of tests run on every change |
| Is sharing close to the best possible? | [Within twice the shortest time arithmetic allows](../core/laws/spread.rs), for up to 31 people starting at once, in a pretend network | The same on real lines |
| A standard | [A paper](../paper/last-ferry.pdf) that links claims to proofs and tests, a first draft, two programs that understand each other, and [test cases](../spec/cases.json) both must pass | Cases for every kind of list |
| Someone else’s eyes | Nothing | An outside security review before any public server |

## Smaller things we want

| | Why |
|---|---|
| Search beyond your own shelf | `ferry copy LINK Books --opened` lists a shelf from an invitation. Then `ferry find tide Books` searches those titles offline, even before the chapters arrive. Refresh with the same copy command. [Carry a signed catalogue](fitting-in.md#save-a-signed-catalogue) and use `--since` to find new releases offline. Search trusted community catalogues locally with `--also`. Live community queries remain open |
| Search between scripts | Try `ferry find sakura Books` for さくら or `seoul` for 서울. Type at least two Latin letters. Literal matches come first. The index also covers Cyrillic, Greek and Mandarin readings of Han characters. A Japanese reading like “ryu” for 龍 still needs an alternate title. |
| Small covers | The apps draw a shelf from full-size first pages |
| Carry on in a terminal after a dropped line | [Rex’s draft for resuming](https://rex.dev) does this. Copying already carries on by itself |
| The web reader remembers the newest number it saw | The program does. A web page forgets, so it could be shown an old shelf |
| ML-DSA from the browser itself | Then web pages can drop the 15 KB they carry for it |

What people will download is in [Downloads](downloads.md).
