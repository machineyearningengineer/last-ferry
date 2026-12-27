# Start

## Overview

Last Ferry keeps a library readable after whoever published it is gone. This page shows how to read, publish and carry one from your own code.

The examples are comics. The format only sees files in an order.

You need two ideas. A **dock** is a set of plain files on any web host. A **signed list** says which pages belong to a release, in what order, and who published it. Because every page is named by its fingerprint, you can take it from anyone and still know it’s right.

> **It’s early.** The examples below are small test programs. They run on Node 24.8 or newer with no packages to install, and their names will change before the first release.

<ul class="where"><li><b>Dock</b>Where pages sit. A folder, a cloud bucket or a USB stick</li><li><b>Ferry</b>Carries copies, checks them and replaces lost ones</li><li><b>Beacon</b>Shows what exists. It holds no pages</li></ul>

## Get the program

`ferry` opens, checks, shares and copies a folder of comics on Mac and Linux. It never changes your files.

The installer and updater use GitHub CLI (`gh`) and `jq` to verify the build. You don’t need to sign in.

```sh
curl -fsSL https://lastferry.page/install.sh | sh
ferry share ~/Comics    # then open the address it prints
ferry help              # everything it can do
```

[Other ways to get it](https://github.com/machineyearningengineer/last-ferry/blob/main/docs/downloads.md), and [what every command does](https://github.com/machineyearningengineer/last-ferry/blob/main/ferry/README.md).

## Try it

This is the real web client, reading from two docks that live inside this page. Switch one off, or damage its pages, and keep reading.

{{live}}

One tag puts a comic on any website.

```html
<script type="module" src="ferry.js"></script>
<ferry-reader from="KEY" at="https://dock.example https://spare.example"></ferry-reader>
```

`from` is the publisher’s key. `at` lists the docks to try, in order. The client is {{size}} KB before compression.

## Publish a release

`pack` turns pictures into a dock: a folder you can upload anywhere that serves files. It writes the pages, the signed release and the notice that says this one is newest.

Keep the key safe. Whoever holds it can publish as you, and nobody can give you a new copy.

{{example publish}}

# Read

## Read a release

`open` asks every dock for the publisher’s notice and uses the one with the highest number. `page` gets one picture and checks it before you see it.

The reader can try another dock if one is down, slow or sends a bad copy. Conflicting signed notices can stop a read even when a dock is available.

{{example read}}

## Use plain HTTP

There’s nothing special on the other end. A dock is only files, so any language that can fetch a URL and check a signature can read one.

{{example http}}

## Weak connections

`pull` gets one page over a bad line. It gives up only when nothing has arrived for a while, so slow is fine. If the connection drops, it asks for the rest from the next dock instead of starting again.

{{results line}}

{{example weak}}

## Links

A Ferry link can name a publisher, so it keeps leading to the newest release, or one exact release for ever. In a web link everything sits after the `#`, which browsers never send to the server.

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

One tag puts a conversation on any page. Nobody needs an account. The first time someone comments, their browser makes a key for your site and signs with it.

{{talk}}

A comment belongs to the release, not to a web address. Two sites that use the same community show the same conversation, and it’s still there if one of them closes.

```html
<script type="module" src="comments.js"></script>
<ferry-comments about="RELEASE" in="COMMUNITY KEY" at="https://community.example" live></ferry-comments>
```

The reader checks up to 100 comments at a time. **Show more** loads the next page. For a custom reader, call `thread(at, about, story, start, limit)` with a starting offset of zero and a limit from 1 to 100. Pass the returned `next` as the next offset until it is null. Hidden messages can leave gaps in the offsets.

**Make it look like yours.** Style the parts, such as `ferry-comments::part(comment)`. Or skip the tag: `thread()` gives you checked data and `say()` sends, and you draw the rest.

**Choose who gets in.**

| Door | Who can comment |
|---|---|
| `open` | Anyone. A newcomer’s first comment waits for a moderator |
| `pass` | People signed in to your site. Your server vouches for them, and your user list never leaves it |
| `invite` | People a member has asked in |

**Stay in charge.** Your moderators can hide a comment or ban a key, and a ban hides everything that key wrote. Writers can take their own words back. Everything is plain text, so a comment can’t run code on your page.

**What it can’t do yet.** A key lives in one browser, so clearing it means starting again as someone new. It has never met a real crowd or a real spammer.

{{example comments}}

{{example vouch}}

## Requests and ratings

A community is one list of members with its own rules. Members sign requests, claims and ratings. A claimed request goes back to open if nothing arrives in 30 days.

{{states}}

**Ratings are three answers, not five stars.** For a story: loved it, liked it, or not for me. Your page can then say “92% liked it, 40% loved it”. Nothing shows until five members have answered.

**A copy gets a different question:** is anything wrong with it? Good, missing pages, wrong order, blurry, or bad words. Two people reporting the same fault is enough to show it, so the publisher can fix it.

{{example wish}}

{{architecture}}

### Bytes before sealing

{{sizes}}

Each column totals the same facts across all pieces. The binary formats use either hexadecimal text or raw bytes for the same fingerprints. The difference between those two columns comes entirely from how the identifiers are written. These figures measure size, not speed or the cost of one edit.

# Reference

## Signed lists

Each list is stored as `{ "body": "…", "key": "…", "sig": "…" }`. The signature covers the exact text of `body`, so check it before you read what’s inside.

`key` and `sig` are each two in one: ML-DSA-65, which a quantum computer can’t forge, then Ed25519. Both have to be right. They’re joined the way [RFC 10073](https://www.rfc-editor.org/rfc/rfc10073) says, as `MLDSA65-Ed25519-SHA512`. The publisher’s name is the root of the ordered key chain defined in the format specification.

These tables come from the same file our tests check the programs against. A field that isn’t here fails the build.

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

`ferry mcp ~/Comics` gives an assistant the same actions as the command line, except adding a device, inviting somebody and moving your spare code. Those need you. You choose the folder, and it can’t reach any other.

With `--short` it gets five tools, and one of them runs a script for bulk work. A script changes nothing until you’ve read its list and said yes, with `ferry approve`. [What a script can do](https://github.com/machineyearningengineer/last-ferry/blob/main/ferry/README.md#many-things-in-one-script).
