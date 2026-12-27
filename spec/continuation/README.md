# Restore a comic without turning the page

The native bridge accepts `checkpoint` for a local window. It returns a view
and never runs the action a reader was considering. These calls are private
to the app. They are absent from the command line, shared shelves and agent
tools. This contract does not automatically reopen a window.

## What survives

| Concept | Meaning |
| --- | --- |
| Identity | The exact signed release. A different edition needs a new decision. |
| Place | The existing compact position inside that release. A comic uses a one-based file number, so two identical pictures can have different places. |
| Selection | An optional rectangle in the original picture. Left, top, right and bottom use integers from 0 through 10,000. Width and height must be positive. |
| Activity | Read, preview, compare two anchors or edit a private draft. Neither layout nor a gesture changes the activity. |
| Checkpoint | The local activity for a single shelf and window, guarded by a revision. |

A saved position and the device's current chapter still use ordinary facts.
Reopening a preview does not advance either fact. The local record contains
no grants, pending commands, layout dimensions or gesture history.

## Native bridge

Requests, records and anchors must be JSON objects with named fields.
A positional list cannot stand in for any of them.

Send an object with `window` from 1 through 32. Assign different slots to
concurrent windows on one shelf. A new slot starts at revision 0.

| op | Other fields | Result |
| --- | --- | --- |
| load | None | Current revision, record or null, and local availability |
| save | revision, record | Updated state. Repeating identical bytes leaves the revision alone. |
| discard | revision | Clear both generations and retain a revision to reject stale saves. |
| preview | revision, recipient | The fields that could be sent to this recipient. Nothing is transmitted. |

Reload on a stale revision. Never retry an old save against a newer revision
without checking what changed. A save keeps the preceding generation in the
same SQLite transaction. A private draft may remain there until another save
or discard. Discard is logical deletion and makes no secure erasure promise.

The local record is at most 16 KiB, including at most 8 KiB of UTF-8 draft
text. Only draft activities have text. Only comparison has a second anchor.
Opening version 1 yields a version 2 view without writing. An explicit save
upgrades the stored record. Version 1 has no selections. Unknown fields,
future versions and damaged records fail closed and stay untouched.

Missing, replaced or unavailable files leave the original activity intact.
Ferry checks the saved signed release and page number first. Two identical
pictures at different positions in that release stay distinct. If a scan
lacks a reliable timestamp, Ferry checks the page bytes.

If the original page is unavailable, a plain reading window can offer
**Preview page**. The original record stays unchanged and `available` stays
false. The local load result can include an `alternative` with a different
release and page number. No alternative travels in a handoff.

Ferry checks at most two other entries in that chapter and requires exactly
one. Both signed lists must still be indexed. The same publisher must have
signed a later revision of this chapter. The picture must occur exactly once
in each version and be available locally in the newer one. An altered page,
a missing list or a second candidate leaves the original unresolved.
Tapping the preview checks both positions again. A different result asks
the reader to choose again. No recovery step downloads a file.

For text readers, `ferry_continuation::passage` checks the original file, part, scalar
offset and quotation. Only an explicitly selected revision can move the
quotation, and only to one exact match in that file and part. Overlapping
matches count separately. Public links retain their nearest-match rule.
The comic window format still accepts only page anchors.

## Portable preview

[Examples](cases.json) show migration, selection, projection and receipt.
The [wire schema](handoff.schema.json) describes compact JSON up to 512 bytes.
Also check rectangle order, the expected recipient and canonical page numbers.
A recipient fingerprint scopes the preview. It does not authenticate a sender
or grant access. The receiving application must verify its own permissions.
The receiver always opens a preview. A shared anchor omits draft text,
comparison targets, window identity and reading intent.

The sender builds a separate public record from the release, page and
optional rectangle. Adding a private field to local storage cannot put it
on the wire. There is no free text to share in this format. A future format
that carries text must show the reader the exact words and destination
before sending anything.

## Evidence and limits

Run `cargo test -p ferry-continuation`, `cargo test -p ferry-door` and
`cargo test -p ferry-engine shelf::checkpoint -- --nocapture`. The crash test interrupts migration before and after commit for reading,
preview, comparison and a private draft. It reopens the shelf, checks the
original bytes and retries each upgrade without adding a write.
The last command measures warm loads on a synthetic shelf. It excludes drawing and startup.

Run `node ferry/window-privacy.test.mjs` after building the release CLI.
It compares the default and full agent interfaces on two temporary shelves.
Both have a current and previous draft. Different titles, paths, draft text
and reading positions leave the handshake and tool descriptions unchanged.
A deliberate shelf query does return titles and progress. Feedback contains
only the supplied answers, a build number and a fresh ID.

Run `EXACT=/path/to/exact sh app/tests/replay.sh` to check the app.
Returning to the app cancels a pending confirmation. A draft, link or
server address stays available for review. A response to an earlier
request cannot renew approval. A request already sent may still finish.

The [screen tests](../../app/tests/replay.sh) simulate a wake both before
and after a reply. They trace commands in a temporary copy of the app and
check the arguments for replacing a device group, fetching a chapter and
changing server access. They also check that a new confirmation sends one
command. The test host supplies the replies.

[The bridge test](../../app/door/src/tests/restore.rs) reloads a private
draft before and after changing progress and posting permission. A restore
cannot reuse a deletion confirmation or publish the draft. The test checks
the local state and loopback destinations used in the fixture. It does not
exercise system dialogs or purchases. There is no purchase operation.

[Lean](../../research/proofs/Continuation.lean) operates on decoded records.
[The recovery model](../../research/proofs/Continuation.tla) checks two windows,
atomic commits, activation and rollback. The model gives six deliberate fault
settings. The Rust tests exercise stale revisions, process exit before and
after a commit, changed files and repeated restores. They do not simulate a
physical disk losing acknowledged writes or an operating system upgrade.

[Sync](../../research/proofs/Sync.lean) covers merged facts. Convergence assumes
edits eventually stop and each surviving change, including removals, eventually
reaches every participating device. Window records are outside that merge.
