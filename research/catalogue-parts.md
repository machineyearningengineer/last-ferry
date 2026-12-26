# Reading a signed catalogue from a folder

Build the release CLI and run `node research/catalogue-parts.mjs` from the repository root. Set `FERRY` to use a different build. The [trial](catalogue-parts.mjs) creates temporary folders for the publisher, the reader’s books and the reader’s private data. It uses the [JavaScript publisher](../prototype/pack.mjs) and starts a fresh CLI process for every read. Nothing is served over the network.

A publisher’s notice at `by/KEY.json` names a signed release or shelf in `f/PRINT`. For a [shelf in parts](../spec/README.md#two-names), the signed root gives the order and fingerprints of the remaining files. Each of those files is a plain JSON array. Its bytes must match the named fingerprint.

The trial reads one release on its own, then a shelf with one entry in the root and two in each of two parts. Pages of two cross both boundaries. The entries retain the original publishers and order. Title and series searches check case folding, substring matching and how filtered results are counted.

Pass the first response’s `list` as `--expect` on subsequent pages, with `--skip` set to the previous `next`. Stop when `next` is null. If the publisher replaces the list between pages, start again from the first page.

The last part is deliberately removed, changed or given the wrong shape. Even the first page must fail. After each refusal a different complete list at that same sequence number must succeed. The trial repeats this check for an unexpected list during pagination. Once a read succeeds, a conflicting list at that number and an older list must both fail across restarts. The accepted list remains readable and the books folder stays empty.

## Compare two snapshots

Keep an earlier copy of the catalogue in a separate directory. To see what has arrived since then, use the same trusted key for both folders.

```sh
ferry catalogue "$KEY" Current Books --since Previous --json --data Home
ferry catalogue "$KEY" Current Books --since Previous --wait 30 --json --data Home
```

The comparison counts unique release prints. The trial starts with three distinct releases and ends with four. Two were added, one disappeared and two stayed. Repeated rows, changed titles and a different order do not create new releases. Only added releases appear in `items`. Search changes `total` and the pages of results. The full `added`, `removed` and `unchanged` counts stay the same.

Both catalogues must verify under the same owner. The trial checks refusal of a previous snapshot from another owner, a changed part in the previous snapshot and a target older than its baseline.

Waiting requires `--since` and lasts up to 300 seconds. A one-second wait with no change returns an empty difference. The trial then stages the new files and atomically replaces the current notice while the reader waits. The reader must return the new additions before its eight-second deadline. Keep the baseline separate and unchanged while waiting.

This checks local catalogue browsing and saved version choices. It does not test network discovery, page downloads or whether a publisher has the right to distribute the works.
