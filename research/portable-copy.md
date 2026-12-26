# Copy one release through a chosen shelf

Build the release CLI and run `node research/portable-copy.mjs` from the repository root. Set `FERRY` to select another build. The [trial](portable-copy.mjs) uses the [JavaScript publisher](../prototype/pack.mjs) and [link formatter](../prototype/link.mjs). All servers listen on loopback. Every reader gets a new temporary folder and private home.

```sh
ferry copy "ferry:$AUTHOR/$RELEASE?page=$PRINT" Books --via "$SHELF" --json --data Home
```

The link identifies a publisher, a fixed release and a page fingerprint. Choose a shelf that carries the release for `--via`. The shelf owner can be different from the publisher. The trial uses plain HTTP on this computer only. Plain HTTP discloses what is requested to anyone on the network path.

## What the trial checks

- Two publishers use the same title. The selected shelf lists the other release first. The reader requests only the chosen release and its pages. The result reports the exact release fingerprint and page 2, counting from 1.
- A returning reader first copies three other releases using explicit shelf links. The publisher and mirror list the target. A third known shelf does not. With the publisher stopped, the reader uses the same portable link without `--via`. The CLI must report `fallback_used`, obtain the missing release and pages from the saved mirror and make no connection to the third shelf.
- The first server stops. A fresh reader uses the unchanged link and a different shelf owner. The mirror has the signed release and pages without the original publisher’s notice. An independent CBZ reader verifies the publisher, release fingerprint and all three page fingerprints in order.
- The same link works inside an HTTPS fragment. A local listener counts connection attempts to the web wrapper and the location hint in the link. Neither should receive a request.
- A mismatched publisher, an absent listing, a substituted manifest, a misattributed signed release and a page outside the release must all fail. The trial checks that no pages were fetched for those failures and that the queue, shelf and comic files remain empty.

Automatic recovery here uses a mirror the reader already chose. The trial covers a connection failure. It does not test discovering new mirrors, remote availability or network confidentiality.
