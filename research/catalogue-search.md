# Search catalogues a reader trusts

Run `node research/catalogue-search.mjs` after building the release CLI. Set `FERRY` to use a different build. The [trial](catalogue-search.mjs) creates signed catalogues with the [JavaScript publisher](../prototype/pack.mjs), then searches them locally using separate CLI processes and a temporary private home.

```sh
ferry catalogue "$KEY" Town Books --also Club/sources.json --words night --json --data Home
```

Choose the main shelf key and the other owners’ public keys independently. The source file is an ordinary local JSON array. Keep it under your control. It can name 1 to 31 additional catalogues, with one entry per distinct shelf key. A relative `path` starts beside the source file. For this example, `East` means `Club/East`. Replace the placeholders with the public keys and optional list fingerprint you trust.

```json
[
  { "by": "EAST_PUBLIC_KEY", "path": "East", "expect": "EAST_LIST_FINGERPRINT" },
  { "by": "WEST_PUBLIC_KEY", "path": "West" }
]
```

The main shelf comes first, then the other shelves in file order. Each entry can match by title, series or chapter label. The first match for a release supplies its display text. Its `from` key identifies the original publisher and `shelves` lists each matching shelf once. Two releases with identical titles stay separate. Pagination counts distinct matching releases.

The trial swaps the source order, checks both pages, and searches with one shelf omitted. It verifies the 31-source limit and refuses repeated keys, changed parts, mismatched fingerprints, a notice signed by another owner and a return to an older catalogue. A bad final source stops the search even on page one. The earlier source’s saved version must remain unchanged.

Use `--also` only with local catalogue folders. Fetch or [compare snapshots](catalogue-parts.md#compare-two-snapshots) separately. The trial does not contact publishers, discover catalogues, download comics or verify the claims in display text.
