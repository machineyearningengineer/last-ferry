# The format, first draft

This describes what works today. It will change until step 4. Anything marked **open** isn’t settled.

| File | What it is |
|---|---|
| [`format.json`](format.json) | Every list, field, limit and request. The Rust types and the docs page are made from it |
| [`cases.json`](cases.json) | Lists to accept and lists to refuse. Every program has to agree on all of them |

A dock is a set of files you can fetch by path:

| Path | What it is |
|---|---|
| `by/KEY.json` | Notice: this publisher’s newest release |
| `r/PRINT` | Release: a signed list of pages |
| `f/PRINT` | Page: an ordinary picture |
| `library.json` | Shelf: a signed list of releases |

`KEY` is an Ed25519 public key in base64url, 43 characters. `PRINT` is a SHA-256 in lower-case hex, 64 characters.

## Three things make everything

| | Says | Who says it | Changes? |
|---|---|---|---|
| **File** | These bytes. Its name is its fingerprint | Nobody has to. The bytes prove it | Never |
| **List** | Which files belong together, in what order | Whoever signed it | Never. A newer one replaces it |
| **Have** | Which of a list’s files are here right now | Each ferry, about itself | All the time |

Everything you see is a list compared with what’s here:

| You see | Because |
|---|---|
| Arriving | Some files are here, and more are coming |
| Whole | Every file is here |
| Damaged | A file was here, and its fingerprint is wrong now |
| Shared | Somebody else has it too |

**Pausing isn’t in the format.** It’s your choice on your own device, so no other ferry is told. They only see that you stopped asking.

Every other thing here is a list with a different job.

| | Comics | Novels | Audiobooks | Films | Is it signed? |
|---|---|---|---|---|---|
| Series | Blue Hour | A trilogy | A trilogy | A series | No. It’s a name on a shelf |
| Chapter | Chapter 5 | A volume | Book one | Episode 5 | No. It’s a label on a shelf |
| **Edition** | A group’s translation | A translation | A narrator’s reading | A dub | **Yes. One release** |
| **Files** | Pages | Text | Sound | Video | **Yes. By fingerprint** |

Series and chapters stay as names on purpose. Nobody owns “Chapter 5”, so nobody should be able to sign it. Your reader groups editions by their names, and you can correct it. When names aren’t enough, a community can sign “these are the same work”.

Today a release can hold pictures only. The other columns need new file types and safe viewers, not new kinds of list.

**One thing is missing: a place.** A bookmark, a comment, a link and “where I was” all point inside a release, and only comments can today, by page number. A place should be the file’s number, then how far into it: nothing for a picture, a position in text, or seconds. We’ll settle it once and use it for all four.

## Signed lists

```json
{ "body": "{\"kind\":\"release\", ...}", "sig": "base64url" }
```

The signature covers the exact bytes of `body`. Check it before reading what’s inside. `by` inside must match the key you asked for.

The fields of each kind are in [`format.json`](format.json). On a shelf, only `from` and `release` are proof. The rest is for display, and the release itself is the authority.

## Stopping and carrying on

You can stop at any byte and carry on from there: after a lost line, a crash or a pause, and from a different copy if you like. It’s an ordinary `Range` request, so the format needs nothing new. It works because a file’s name is its fingerprint, so everybody’s copy has the same bytes in the same places.

Bytes are kept as they arrive, and only count once the whole file’s fingerprint is right. If it’s wrong, that one file is fetched again. A page can be 64 MB at most, so that’s the most one bad byte can cost.

**It doesn’t matter who sends a page, in what order, or how often.** The list says which pieces there are and where each one goes, and a piece from anywhere either fits or it doesn’t. So a copy can come from everybody at once, and nothing has to remember how it was put together: compare what’s here with the list, and get the rest from whoever has it.

A chapter is always finite, because its list is signed and never changes. A series can go on for ever, because each new chapter is one more list.

**Open:** a film is one very big file. A wrong byte would only show at the end, and nobody could watch the start safely before then. Those files need fingerprints for pieces inside them, written in the signed list. Pictures don’t.

## Rules

1. Check a page’s fingerprint before showing it, saving it or passing it on.
2. Never read more bytes than the list said, and refuse a list with no sizes.
3. The order of a list is the reading order. Never sort by `label`.
4. `number` only goes up. Refuse a notice older than the newest one you’ve seen, and refuse two different notices with the same number. Dates are for people, and decide nothing.
5. An address suggested by a list must be HTTPS, and can’t point into somebody’s home network unless you started there.
6. Skip a dock that is silent, wrong or missing, and try the next. Slow isn’t silent. Ask the next one for the rest of the page with `Range`, and check the whole page at the end.
7. Words are plain text. Never treat them as HTML.

## Between ferries

| Message | Request |
|---|---|
| Latest | `GET /by/KEY.json` |
| Compare | `GET /have/RELEASE`, one bit per page, lowest bit first. A half-finished copy answers too, and sends the pages it has |
| Want | `GET /f/PAGE` |
| Claim | `POST /claim/RELEASE`, signed by the ferry. `POST /leave/RELEASE` ends it. The beacon calls `GET /who` and `GET /have/RELEASE` before it believes a new one |
| Prove | `GET /f/PAGE`, a random one |
| Withdraw | **Open** |

## Growing without breaking

**Open, and proposed:** every list gets a `v`. Readers ignore fields they don’t know and refuse a kind or `v` they don’t know. A published release is never rewritten, so an old comic stays readable by an old app.

**Also proposed:** a shelf has `kinds`, such as `["image/webp", "text/plain"]`. It’s a promise, not proof. A release with a file outside its shelf’s `kinds` is refused, and a new kind needs the reader’s yes. The type of each file is already in the signed release, and its bytes have to match.

**Also open:** several series per key, a shelf of shelves, several sizes of one page, the withdrawal notice, and what to do when a dock hides a newer notice.
