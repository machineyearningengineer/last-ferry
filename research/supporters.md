# Ten fictional supporters

Run `node research/supporters.mjs` from the repository root. [Recorded output](../prototype/results/supporters.txt) from Node 26 uses a fixed clock and fresh identities. The script runs offline and deletes its temporary folders.

## What worked

Each fictional supporter has one 30-day term and a signed pass from a test site. The [community prototype](../prototype/community.mjs) accepted all ten. It refused an outsider and a reader presenting somebody else’s pass. After each replacement phone signed its first message, the old key failed even with its original, unexpired pass. Ten wishes still counted as ten votes.

One millisecond before expiry a member could still post. At expiry all ten lost access. A fresh term restored one member’s access. Reusing an expired pass failed. The group refused a banned member even with a current pass.

Each reader saved a signed shelf, a release and the test picture. Both public and early shelves were local folders. The early release and picture stayed out of the public folder until the trial deliberately copied them there and signed a new public list. After removing both sources and advancing past every term, all ten saved copies still verified against the original picture.

## Refund and restart checks

- Stopping new passes alone left active access intact. Delivering a signed refund now ends existing access and rejects previously issued passes. A later purchase with a higher term survives a replay of the earlier refund.
- Starting the group again with the same identity but empty memory let an old phone back in with its original pass. A banned reader with an unexpired pass also got back in. Restoring the signed admission file instead preserved the ban, rejected the replaced key and kept the refund in force. A different group could not restore it. The test saves this file explicitly. A stale backup can still lose recent changes.

## Limits

The test site is an in-memory payment ledger. Each phone is a signer. Admission uses a signed wish as the membership check. The [trial](supporters.mjs) copies files itself after admission. The prototype has no protected early-download endpoint. A person who can read the early folder directly can read the chapter.

This leaves real payments, one-use links, payment service delivery of refund notices, grace periods, phone pairing, automatic publication and isolation from an older Ferry unverified. The [local discussion commands](../docs/communities.md) use a different implementation.
