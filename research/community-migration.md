# Moving a community between folders

Run `node research/community-migration.mjs` from the repository root. The [trial](community-migration.mjs) uses the JavaScript [community prototype](../prototype/community.mjs). It creates temporary identities and two private folders, copies signed files to the second folder and removes the source before restoring. It uses no network or real library.

## What to keep

Keep the owner key private. Move the latest backup and the deletion ledger together. Record the fingerprint of that exact signed ledger somewhere you trust separately from the backup. Compare against that saved fingerprint on restore. Computing it only from the files you receive would allow a valid older pair to pass unnoticed.

The backup contains private membership and discussion records. A signature checks authorship and integrity. Anyone with access to an older backup can still read the words it originally held.

## What the trial checks

- Restore the current backup. Two surviving comments stay in order, the reply still points to its erased parent, the wish keeps its vote and a banned guest cannot post. Compare the audit records with the source.
- Restore an older backup with the current ledger. An owner’s erasure and a writer’s retraction leave their places in the thread. The current ban still blocks the guest and removes their old vote. Neither text appears in the restored discussion, moderation queue, audit records, ledger or next backup.
- Refuse a changed backup, a changed ledger even when its fingerprint is supplied, a wrong or missing fingerprint, a stale ledger against the current fingerprint, a ledger older than its paired content even with its own valid fingerprint and a different group’s key.

The ledger carries current membership and moderation decisions. It does not recover later posts or votes missing from an older snapshot. The trial does not erase independent copies, move a server between physical homes or migrate the separate command-line discussion folder.
