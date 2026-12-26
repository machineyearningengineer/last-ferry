# Can an old backup bring back an erased comment?

A signature tells the recipient who issued a ledger. An older ledger can have
a valid signature too. A recipient needs the **current fingerprint from a
trusted source outside the backup**. If either file fails verification, the
ledger is missing, or the fingerprint is missing or different, keep the
destination closed.

## What was checked

[Erasure.tla](proofs/Erasure.tla) starts with three comments. A moderator's
permanent erasure and a writer's retraction both remove the words, leaving
the comment ID available for replies. Each deletion creates another ledger
revision. A restore can pick a backup and ledger from different revisions,
and another deletion can arrive while the restore is pending. A later
migration can try a different pair of files.

TLC explored 1,703 distinct states with [the fingerprint check](proofs/Erasure.cfg).
It checked that erased words never reappear, a closed destination serves no
words, and a successful migration retains all unerased words from the backup.
It also checked that a valid pair with the current ledger is accepted and
that all other combinations are refused. Rejecting every migration would
fail that last check.

[The negative control](proofs/Erasure2.cfg) disables only the current
fingerprint comparison. TLC violated `NeverReturns`. One counterexample
selects the original signed files, erases comment 1, then opens the old
backup using the original ledger. All three comments reappear.

## Repeat

From the repository root with Java 17 or newer, use the existing proof runner.

```sh
sh research/proofs/check.sh
```

It runs both configurations and requires the negative control to fail on
`NeverReturns`. For only this pair, use the same pinned TLC distribution.

```sh
cd research/proofs
set -e
. ./tlc.sh
tlc -metadir "$work/Erasure" -config Erasure.cfg Erasure.tla
if tlc -metadir "$work/Erasure2" -config Erasure2.cfg Erasure.tla >"$work/Erasure2.log" 2>&1
then exit 1
fi
grep 'Invariant NeverReturns is violated' "$work/Erasure2.log"
```

## Boundary

The model assumes one trusted deletion authority, cumulative revisions and
a current pin at publication. It treats signature and fingerprint checks
as exact predicates. The [prototype migration exercise](community-migration.mjs)
separately tests signed bytes. An operator who copies an old fingerprint
alongside an old ledger can still restore stale content. Freeze changes
during handover or refresh the trusted fingerprint before publishing the
restored community. The model cannot prove a source of freshness, atomic
disk writes, secure destruction of previous backups, or deletion from
copies people already hold.
