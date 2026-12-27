# Start

## Overview

Last Ferry lets you read a folder of comics, share selected titles and keep a copy on another device. If the original goes offline, you can still read the pages you saved.

[Try the reader](play.html) with a sample comic, [open your own folder](#get-the-program) or [add the reader to a website](#try-it).

## Get the program

The **Edge** download installs the `ferry` command on Mac or Linux. It’s a preview. Keep your originals backed up. For the native Apple app, follow the [source build instructions](https://github.com/machineyearningengineer/last-ferry/blob/main/app/README.md).

Install [GitHub CLI](https://cli.github.com/) and [jq](https://jqlang.org/download/) first. Ferry uses them to verify downloads. You can leave GitHub signed out.

```sh
curl -fsSL https://lastferry.page/install.sh | sh
```

If your terminal can’t find `ferry`, try `~/.local/bin/ferry help`. See [manual installation, updates and removal](https://github.com/machineyearningengineer/last-ferry/blob/main/docs/downloads.md).

## Open your folder

Replace `~/Comics` with your folder. Open the address Ferry prints in a browser on the same computer. Leave the terminal running while you read. Press **Control-C** to stop.

```sh
ferry share ~/Comics
```

Despite its name, `share` only answers this computer unless you add `--network`.

## Share or copy a shelf

**For a friend**, [send a private invitation](https://github.com/machineyearningengineer/last-ferry/blob/main/docs/fitting-in.md#i-want-to-send-someone-a-link). Check which titles are visible first. Anyone with the invitation can copy them. Closing it stops future access but leaves existing copies intact.

**For your own devices**, [pair them and sync your place](https://github.com/machineyearningengineer/last-ferry/blob/main/ferry/README.md). Keep pairing links to yourself. A [chapter or page link](https://github.com/machineyearningengineer/last-ferry/blob/main/docs/fitting-in.md#portable-comic-links) points to a reading location without giving anyone access.

# Build a website

## Try it

A **dock** is a folder of files on a web host. The publisher signs a list of pages in reading order. The reader checks each page against that list, so another dock can supply the same page.

Switch off the first dock or damage a page. The sample reader will try the second copy. Both docks run inside this page.

{{live}}

To embed the reader, serve `ferry.js`, `keys.js` and `mldsa.js` together over HTTPS from the [prototype folder](https://github.com/machineyearningengineer/last-ferry/tree/main/prototype). Replace `KEY` with the publisher’s identifier and the example addresses with your docks.

```html
<script type="module" src="ferry.js"></script>
<ferry-reader from="KEY" at="https://dock.example https://spare.example"></ferry-reader>
```

The reader is {{size}} KB before compression.

## Publish a release

These are **developer prototypes**. Run the JavaScript examples from the [repository root](https://github.com/machineyearningengineer/last-ferry) with Node 24.8 or newer. The examples use sample keys and addresses. The browser demo doesn’t publish your files.

`pack` writes the pages, a signed list and a notice naming the newest release. Upload the resulting folder to a web host.

> This example generates a fresh key each time. For a real publication, save the private key securely and reuse it for updates. Anyone who has it can publish under that identity.

{{example publish}}

# Read

## Read a release

`open` asks every dock for the publisher’s notice and uses the one with the highest number. `page` gets one picture and checks it before you see it.

The reader can try another dock if one is down, slow or sends a bad copy. Conflicting signed notices can stop a read even when a dock is available.

{{example read}}

## Use plain HTTP

Use `curl` to inspect the files on a dock over HTTPS. A download alone doesn’t verify the publisher or the page. A reader must also [check the signed list](#signed-lists) and the page fingerprint.

{{example http}}

## Weak connections

`pull` gets one page over a bad line. If a transfer stalls, it asks the next dock for the missing bytes. A dock that doesn’t support partial downloads may send the whole page again. Retries and transfer time are limited.

{{results line}}

{{example weak}}

## Links

Link to a publisher for the latest release or to a specific release for a fixed edition. The browser leaves the part after `#` out of the initial request. The reader still contacts docks to fetch the files.

{{example link}}

# Keep

## Follow a shelf

A shelf is one signed list of releases. Follow one and you can show a whole library. Compare it with the list you saved last time to find what’s new.

Chapters stay in the owner’s order. Never sort by `label`, because “10.5” and “Extra” don’t sort.

{{example follow}}

## Keep a copy

`compare` says what a copy would cost before you download anything. `copy` gets only the missing pages, and you can stop it and run it again. It’s also how a backup works: point it at a second disk or bucket.

{{example keep}}

## Find gaps and changes

Give `trace` the fingerprints you have. It says which releases they came from and what’s missing. `diff` compares two releases, so a corrected chapter costs one page and not forty.

Neither reads a picture or keeps a history. Fingerprints are enough.

{{example trace}}

## CBZ files

A CBZ made by Ferry opens in any comic app. The publisher’s signed list travels inside, so the proof comes back when you open it here.

{{example cbz}}

# Take part

## Translate

A translation is plain text with positions, signed by the translator. It can’t carry HTML or links.

{{example words}}

## Hear about new releases

A beacon passes on each publisher’s signed notice as it arrives. Listeners check the seal themselves, so a beacon can’t invent a release.

{{example news}}

## Comments on your site

Try posting in the sample community and approving the comment as a moderator. Both sites display the same thread because they use the same community and release.

{{talk}}

Serve `comments.js` alongside the [three reader files](#try-it). Supply the release fingerprint, community key and server address. The browser creates a signing key for the site when someone first comments.

```html
<script type="module" src="comments.js"></script>
<ferry-comments about="RELEASE" in="COMMUNITY KEY" at="https://community.example" live></ferry-comments>
```

The reader checks up to 100 comments at a time. **Show more** loads the next page. For a custom reader, call `thread(at, about, story, start, limit)` with a starting offset of zero and a limit from 1 to 100. Pass the returned `next` as the next offset until it is null. Hidden messages can leave gaps in the offsets.

Style comments with `ferry-comments::part(comment)`. For a custom interface, use `thread()` to read and `say()` to post.

| Door | Who can comment |
|---|---|
| `open` | Anyone. A newcomer’s first comment waits for a moderator |
| `pass` | People signed in to your site. Your server vouches for them, and your user list never leaves it |
| `invite` | People a member has asked in |

Moderators can hide a comment or ban a key, and a ban hides everything that key wrote. Writers can take their own words back. Everything is plain text, so a comment can’t run code on your page.

Clearing browser storage loses the local identity. The prototype hasn’t been tested at public scale.

{{example comments}}

{{example vouch}}

## Requests and ratings

A community is one list of members with its own rules. Members sign requests, claims and ratings. A claimed request goes back to open if nothing arrives in 30 days.

{{states}}

Five members must rate a story before the results appear. Each chooses **Loved it**, **Liked it** or **Not for me**.

Members can also report missing, misordered or blurry pages and translation problems. A fault appears after two people report it.

{{example wish}}

{{architecture}}

### Bytes before sealing

{{sizes}}

Each column totals the same facts across all pieces. The binary formats use either hexadecimal text or raw bytes for the same fingerprints. The difference between those two columns comes entirely from how the identifiers are written. These figures measure size, not speed or the cost of one edit.

# Reference

## Signed lists

Each list is stored as `{ "body": "…", "key": "…", "sig": "…" }`. The signature covers the exact text of `body`, so check it before you read what’s inside.

Verify both signatures, ML-DSA-65 and Ed25519. See the [format specification](https://github.com/machineyearningengineer/last-ferry/blob/main/spec/README.md) for the exact encoding and how to identify a publisher across key changes.

{{lists}}

## Requests

{{requests}}

## Errors

{{errors}}

## Rules for your own client

1. Check a page’s fingerprint before you show it, save it or pass it on.
2. Never read more bytes than the list said.
3. Refuse a notice older than the newest one you’ve seen. Dates decide nothing.
4. Refuse two different notices with the same number.
5. Follow only HTTPS addresses found in a list, and never one that points into somebody’s home network.
6. Treat words as plain text, never as HTML.

## For AI agents

This page also exists as [plain Markdown](docs.md), with the same examples and outputs. [llms.txt](https://lastferry.page/llms.txt) lists the rest.

`ferry mcp ~/Comics` lets an assistant read private titles and pages, edit records and remove works. Some changes reach paired devices. Check the [allowed actions and limits](https://github.com/machineyearningengineer/last-ferry/blob/main/ferry/README.md#for-ai-agents) before connecting it.

You get six tools by default. The `--short` flag still works. You can allow `record` to change your reading place, bookmarks, direction and edition. Keep `manage` set to ask each time. It can remove files and change guest access. Both act straight away. For separate permission on each shelf action, use `--full`.

Review a [batch script’s](https://github.com/machineyearningengineer/last-ferry/blob/main/ferry/README.md#many-things-in-one-script) proposed changes with `ferry approve ~/Comics`. Nothing on that list happens until you approve it.
