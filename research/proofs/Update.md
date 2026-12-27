# Replacing the Ferry command

[Update.tla](Update.tla) starts with two copies of the updater that saw the same installed version. They have different verified replacements. The model follows the steps in [activate](../../site/online/install.sh). A process can fail or stop between steps. A hard stop can leave a lock until an operator confirms the writer is gone.

| Model step | Implementation | Corresponding [installer test](../../ferry/update.test.mjs) |
|---|---|---|
| Reserve | Create the staging directory exclusively | Concurrent recovery commands |
| Copy | Recheck the installed version and stage on the destination volume | Stale writer and failed copy |
| Start | Check the staged bytes and run the version command | Failed startup and hard stop |
| Save | Keep a hard link to the installed CLI | Last program remains beside the new one |
| Publish | Rename the staged file over the installed command | Final rename failure |
| Stop | Clean up the stage or move it aside after interruption | Recovery after a hard stop |

Run the [proof suite](check.sh) with Java 17. Update.cfg checks that only one process holds the lock, the installed version is complete and passed startup, and a stale writer cannot replace a newer build. After publication the saved version must be the previously installed one. Update1 through Update4 each remove one safeguard. Each must fail its named invariant.

The model assumes atomic rename on one filesystem. It does not cover power loss, metadata verification, reuse of the same version string, first installation, recovery across data migrations or a running server’s handover. The fault tests exercise the shared activation path during offline recovery, where the saved copy stays in place. They are not a proof of refinement.

## Edits across a rollback

[UpdateRecovery.tla](UpdateRecovery.tla) reuses one writer from Update for
one forward switch. The saved command can then replace the running version
once. The backup stays in place during restore. Both switches can overlap a
reading edit or migration. A pending write can complete after the switch.

The model tracks one shelf record, two edits and seven kinds of reader.
The test shelf starts on page two with page one bookmarked. The candidate
must read it, move back to page one, remove the old mark and add a mark on
page two. Both programs must reopen the result. The model assumes each
reader behaves consistently on the fixture and on the modeled record.

| Check | What could go wrong | Counterexample |
|---|---|---|
| RoundTrip | Only one program can reopen a later edit | UpdateRecovery1 and 2 skip one reader each |
| Durable | Acknowledged edits disappear | UpdateRecovery3 rewinds data on rollback. UpdateRecovery4 loses a committed edit on reboot |
| Usable | Neither remaining program can read the record | UpdateRecovery5 loses the new executable after the data changed |
| Intact | A candidate reads correctly but drops an edit | UpdateRecovery6 skips the write and reopen trial |

PowerLoss can occur between any two steps, including commit and
acknowledgement. It drops pending work. Recovery assumes an operator has
confirmed the writer stopped before clearing an abandoned lock. Completed
SQLite commits and file replacements are assumed atomic and durable.
UpdateRecovery5 shows why an atomic rename alone cannot guarantee recovery
if a power failure loses the rename after a data change.

[The installer tests](../../ferry/update.test.mjs) simulate skipped edits.
[The interruption tests](../../ferry/recovery.test.mjs) stop the process
before cleanup, reopen the shelf, retry and check later edits. They also
compare the key, comic and two stored draft generations.
[The storage tests](../../engine/src/shelf/checkpoint/tests/crash.rs)
interrupt SQLite writes. Process exit leaves the operating system running.
These tests cannot establish physical disk durability or compatibility of
every release pair. [Continuation.tla](Continuation.tla) separately covers
two windows, previous records and stale writers.
