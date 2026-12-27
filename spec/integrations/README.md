# OPDS interoperability profiles

## Neutral Atom page streaming

`opds:atom-pse:0` is a proposed offline conformance profile for independent implementations of the [OPDS Page Streaming Extension](https://vaemendis.net/opds-pse/). It has no vendor marker, API key, progress operation or account requirement. Ferry’s built-in host still only grants the operations in its reviewed policy. This fixture adds no live server connections.

Run `node spec/integrations/check.mjs neutral-directory` from the repository root with your own copies of [catalogue.xml](neutral/catalogue.xml), [series.xml](neutral/series.xml) and [journey.json](neutral/journey.json). Use the reserved origin `https://shelf.invalid` and a directory path ending in a slash. The checker runs both profiles and their refusal cases when given no argument.

1. Record a GET of the catalogue and a GET of the single entry’s Atom `subsection`. Use one named entry per feed in the fixture. Treat the author as display text.
2. Offer exactly one `http://vaemendis.net/opds-pse/stream` link on the book. Use JPEG or PNG and a count of 1–5,000 in the PSE namespace. The selected page in the trace starts at 1. The template ends in `/{pageNumber}` or `?page={pageNumber}`. Substitute the selected page minus one.
3. Browsing stops at two GETs. Only after the reader chooses to stream, record a third GET for the image. All three paths stay below the selected directory and use simple ASCII path segments. No redirects, credentials, extra parameters or archive requests are part of this example. The checker compares recorded requests, not server behaviour. A server might record a page view even on a GET.

## Kavita Atom profile 0

**Experimental.** An independent server can implement this small subset of OPDS 1.2 Atom, the OPDS Page Streaming Extension (PSE) and Kavita 0.9.2.0 conventions. The pinned identifier is `opds:kavita-atom:0`. Select it explicitly on the connection. There is no negotiation request. Refuse an unknown revision or required effect, skip optional capabilities you do not understand and never fall back silently. These examples and the runner use the repository’s [Apache 2.0 licence](../../LICENSE).

The server needs no Ferry account or registration. A feed supplies data only. The [host policy](../../core/integrations/src/lib.rs) separately limits what reviewed code can do. Installing an adapter, granting access, authenticating the endpoint and choosing an action are separate decisions.

## Try a synthetic library offline

From the repository root with Node 24.8+ and Python 3.9+ on PATH, run the following.

```sh
node spec/integrations/check.mjs
node spec/integrations/check.mjs spec/integrations
```

The first command checks the example and [positive and negative cases](cases.json). Each case changes a literal XML fragment, a top-level setting, a zero-based request row or the number of rows. A refusal passes only for its named reason. The second command checks one directory you supply. Both exit nonzero on failure. The [reader](check.mjs) uses Python’s [standard XML parser](atom.py) and no Ferry code, packages or network.

For your own implementation, export a **synthetic** catalogue containing one folder and one next link, and a series containing one chapter. Save [catalogue.xml](catalogue.xml), [series.xml](series.xml) and [journey.json](journey.json) with your own example IDs and paths. Use the reserved origin `https://shelf.invalid` and substitute `EXAMPLE_KEY` everywhere. Keep real account links and request logs out of these files.

Record the first distinct request of each kind in the example order. Include the method, exact path with query, effect, status and response media type without parameters. Record only the illustrated application headers in lowercase, JSON request body and JSON result where present. Exclude routine transport headers and binary data. The second catalogue page repeats the first without its next link. The checked levels are the first three rows for browsing, four through reading a page, five through keeping, six through comparing and seven through sending. All levels use the same complete pair of feeds. A shorter trace limits which actions are checked. Real readers may skip earlier actions, revalidate feeds or read progress again before sending.

## Feed and request rules

Use verified HTTPS at one approved scheme, host and port. The only HTTP exception in Ferry’s profile is disposable literal loopback testing. No redirects, cross-origin links, Basic credentials or automatic downgrade. Let `P` be empty or a path of nonempty ASCII letter, digit, hyphen and underscore segments. Let `K` be a private nonempty token using those characters. The base `B` is `P/api/opds/K`. Use origin-relative paths. Never copy the token to titles, filenames, logs, exports or another connection.

Return HTTP 200 with UTF-8 `application/atom+xml` feeds in `http://www.w3.org/2005/Atom`. Include nonempty titles, IDs, update times and the compatibility marker `author/name` equal to `Kavita` on both feeds. This marker carries no authority. Use the Atom namespace for entries, titles, authors, names and links. Omit declarations beginning with `<!`, including comments, DTDs and CDATA. Escape query separators as `&amp;` in XML. Link media types may carry parameters. This version does not include search, external covers, executable extensions or OPDS 2 JSON.

| Effect | Request and response |
|---|---|
| `catalogue.read` | GET `B`, follow `subsection` to `B/series/S` and `next` to the indicated feed page. Both relations require `application/atom+xml`. End pagination by omitting `next`. Only this effect may run during approved preview. |
| `page.read` | GET one PSE image. Return a PNG or JPEG matching its link. The server sees the page number. A conforming server must leave saved progress unchanged. A matching catalogue cannot prove this behavior. |
| `library.keep` | GET the chosen CBZ and keep it privately. Return `application/x-cbz` or `application/zip`. No progress write or sharing follows from this choice. |
| `progress.read` | Compare explicitly via GET `P/api/Reader/get-progress?chapterId=C`. Send `x-api-key: K`. Return JSON with the four matching IDs and `pageNum`. |
| `progress.write` | Only on separate confirmation, POST `P/api/Reader/progress` with `x-api-key: K`, `Content-Type: application/json` and those five integer fields. The pinned success response is JSON `true`. |

For navigation, append at most one `page=N` or `pageNumber=N` query. Ferry also accepts `B/on-deck`, `B/recently-updated`, `B/recently-added`, `B/want-to-read` and `B/{libraries,collections,reading-list}` with an optional numeric ID on the last three. IDs and page query values are unsigned decimal 32-bit integers.

Each book has a link with relation `http://opds-spec.org/acquisition` or `http://opds-spec.org/acquisition/open-access`. Use `B/series/S/volume/V/chapter/C/download/NAME.cbz`. The decoded filename must be a single segment without slash, backslash, percent, question mark or fragment sign. Omit all options except optional `markAsRead`. The reader replaces the entire query with `markAsRead=false`.

For streaming, include relation `http://vaemendis.net/opds-pse/stream`, type `image/png` or `image/jpeg` and a `count` attribute in namespace `http://vaemendis.net/opds-pse/ns` from 1 to 5000 inclusive. Use `B/image` with exactly one each of `seriesId=S`, `volumeId=V`, `chapterId=C`, `libraryId=L` and literal `pageNumber={pageNumber}`. Keep query order. Match the archive IDs. Replace the placeholder with the one-based requested page minus one. Remove every supplied `saveProgress` including mixed case and percent-encoded names, then append one `saveProgress=false`. The archive flag receives the same name normalization.

Ferry [tested this opt-out with Kavita 0.9.2.0](../../research/server-pages.md). Older or modified deployments may change the bookmark while serving an image. Treat the installed version as unknown unless independently verified. Before requesting the first image, warn that streaming may move the saved place. This applies even when the server advertises no progress API.

For progress, zero means no progress or the first page. Do not send an unfinished first page. Otherwise send the zero-based page or the full page count for a completed chapter (`"finished": true` in the trace). For example, page 3 of 4 sends 2 and completion sends 4. A real server can return zero IDs for no progress. The example uses matching IDs throughout.

## Failures and evidence

A 401 requires reauthorization. Reject a redirect, a feed lacking the required marker, or a recognized relation with the wrong media type. Omit unsupported navigation and invalid acquisitions. Missing or mismatched streaming data disables streaming and progress for that book while a valid archive remains usable. An incomplete journey fails the corresponding trace check. Never treat a timeout, a mismatched identity or a negative response as proof a write succeeded. Reconcile an uncertain send before retrying. Keep completed local work after disconnect.

The offline check validates fixture structure and normalized requests. It cannot observe consent, transport, response bytes, server side effects or persistence. With a matching release build, `node ferry/kavita.test.mjs` runs the [production CLI on loopback](../../ferry/kavita.test.mjs) against these same feeds and checks the paths, private keep, progress and disconnect. See [server trials](../../research/server-pages.md) for earlier real-server observations. An independent author trial and verification of a live server implementing this exact revision remain open.
