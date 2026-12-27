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
