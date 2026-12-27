# Local reporting exercise

Run `node --test prototype/diagnostics/*.test.mjs` with synthetic inputs.
No app imports these modules. There is no listener, configured recipient,
provider account or automatic collection. The exercise runs in memory.

## What a reader could send

The client starts off. Opting in begins a new queue. Opting out clears it
and cancels pending work. A receiver may already have accepted an in-flight
request. With no transport, `flush()` returns `local` when data is waiting.
Inspect `preview()` before exporting its JSON. An explicit export survives
clearing the queue. The timed reading report is independent.

Each completed operation can contribute one count. For example, nine successful
updates and one rollback make ten attempts. Each batch has a fresh random
receipt ID for retries. It contains no installation ID. The schema rejects
unrecognised fields. A text report goes to a separate inbox. Its author must
check for personal details before sharing. It never contributes to a counter.

## How to read a comparison

Only the submitting closure accepts input. Give the analyst the summary
function alone. Give the feedback reviewer the inbox function alone.
The owner holds the deletion and shutdown controls. These boundaries are
local object references. Network authentication is outside this exercise.

A row covers one platform, action and build. Every outcome present must occur
in at least five reports, or the whole row stays hidden. A report can include
several attempts. Five reports can come from one person. Suppression does
not guarantee anonymity. Compare the fraction of non-OK outcomes with the
previous visible numeric build. An increase is a reason to investigate.
Opt-in, offline use, expiry and failed delivery can all skew the sample.
Download totals measure distribution separately.

The two stores each hold at most 256 reports. The local test limits are
seven days for counters and fourteen for feedback. Expiry runs each minute
and before access. Closing discards both stores. A retry after deletion,
expiry or restart can count again. Nothing records the bodies in files or
logs. The local test checks its temporary directory and console. It cannot
verify an external provider's backups.

## Before a hosted trial

1. Obtain Owen's decision on operator, endpoint, retention, removal and cost.
   Keep the receiver separate from release downloads and update metadata.
2. Start in an isolated first-party staging environment with synthetic data.
   Use separate stores and restrict each role independently. Enforce the body
   cap before buffering, reject unrecognised fields and limit submission volume.
   The local caps are 4 KiB for counts and 16 KiB for feedback.
3. Disable invocation logs, request tracing and body capture. Verify what
   addresses the host sees and keeps, including access logs and error reports.
   Record provider retention for replicas, backups and crash reports.
4. Make receipt deduplication and insertion atomic. Schedule expiry and
   rehearse deletion. Restore an isolated backup and verify deleted entries
   cannot reappear. Check the inbox is inaccessible to the analyst.
5. Review the exact destination and body in the trusted UI. Verify refusal,
   cancellation, receipt loss and retries. Keep real traffic off until this
   passes review. Never publish feedback to an issue tracker automatically.
