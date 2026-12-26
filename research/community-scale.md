# How much of a busy discussion can readers see?

[Measured output](community-scale.results.txt) from the [local benchmark](community-scale.mjs).
This exercises the JavaScript community prototype and the website's reader.
[Before pagination, at fdf4b17](community-scale.fdf4b17.txt), the site requested a
complete thread but checked only its first 1,000 comments. The current benchmark
requests 100 at a time and follows each offset until the server says it is done.
It checks that every signed comment arrives exactly once in order. The two runs
shared a busy machine with other work. Response sizes and completeness can be
compared directly. Timing differences cannot be attributed to pagination alone.

At 10,000 readers, the first response fell from 76,850,000 bytes to 768,421.
The reader verified all 10,000 comments across 100 pages, including the newest.
The first page took 613 ms, the last 140 ms, and all 100 together 17.7 seconds.
Reading everything still costs about 77 MB. At 1,000 readers all 10 pages also
arrived in order. At both sizes, banning the first 20 writers hid their posts
and prevented the first writer from posting again.

The native engine's folder-based discussion feature is a separate implementation.

## Repeat locally

Using Node 26 from the repository root, run

```sh
node research/community-scale.mjs
```

To repeat one size, add `1000` or `10000` to the command.
Each size runs in its own process. To reproduce the older behaviour, run the
same script beside a local copy of the `prototype` directory at `fdf4b17`.
The script detects the missing cursor and measures the one available reply.
Only generated names and new temporary identities
are used. No accounts, real comments or external services are involved.

## What was timed

- Each fictional reader gets a fresh identity and a signed invitation from the owner.
  Each posts one short signed comment to the same release. The setup time includes
  key generation and signing. It is a serial workload.
- Comment acceptance starts after signing. It measures the prototype's
  `community.hear()`, including verification, storage and creating the signed
  event. There are no live event listeners in this measurement.
- The prototype serves a single thread on loopback. The site's actual `thread()`
  function fetches JSON, parses it and verifies signatures. Timings cover the
  first page, last page and all requests in sequence, without DOM rendering.
  A separate fetch measures first-page bytes without HTTP headers. For context,
  full-thread bytes come from serialising `site.about()` without a page limit.
  This extra serialisation also contributes to measured process memory.
- The owner bans the first 20 writers, one at a time. As with posting, timings start
  after signing. The test checks the remaining comment IDs and their order, and
  verifies that the first banned writer cannot post another comment.

Reported percentiles use the nearest rank. With just 20 bans, the p95 is the
second slowest. Process memory includes the fixture generator, server, local
reader and transient allocations from serialising and parsing the thread.
It cannot be used as the server's memory requirement.

## Limits

This is an in-memory workload on one machine. The number of distinct active
writers is real within the simulation, but they do not connect simultaneously.
One very busy thread stresses the read path more than many small ones. No database,
restart, real network, moderation queue, persistent log, member expiry, payment
or long-running connection was tested. These numbers cannot establish capacity
on a small server or phone. The same workload needs to be measured there.
