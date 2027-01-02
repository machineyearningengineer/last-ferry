# The format, first draft

This describes what works today. It will change until step 4. Anything marked **open** isn’t settled.

| File | What it is |
|---|---|
| [`format.json`](format.json) | Every list, field, limit and request. The Rust types and the docs page are made from it |
| [`cases.json`](cases.json) | Signed examples to accept and refuse for each kind of list |

## Checking a reader

Use the public key in `by` in [cases.json](cases.json). Each pair gives a description and the exact signed bytes as a JSON string. Decode that string once and pass its UTF-8 bytes to your reader without reformatting. The top-level `accept` and `refuse` arrays are for releases. The same two arrays under `lists[KIND]` cover each other signed kind. Test the kind you asked for, even if the message names another one.

Run `cargo gate make` to regenerate the examples. `node prototype/format.test.mjs` checks coverage against [format.json](format.json), verifies signatures and checks release files or the other lists’ fields. The Rust tests open notices, releases, private line proofs and shelves in `ferry-core`, and comments, decisions and responses in `ferry-discussion`. Words, claims and ratings have prototype checks only.

These are tests of one message at a time. A valid message can still be out of date or come from someone without permission. The media examples check file entries, without requiring a viewer or fetching the files.

## Two names

Everything in Ferry has one of two names.

| Name | Is | Changes? | Ask for it with |
|---|---|---|---|
| **Print** | The SHA-256 of some bytes. A page, a release and a whole shelf are all named this way | Never | `GET /f/PRINT` |
| **Key** | Somebody. It leads to the newest thing they’ve signed | When they sign something newer | `GET /by/KEY.json` |

That’s the whole protocol. A dock is a folder with those two kinds of file in it, so any place that serves files can be one. `KEY` is a SHA-256 in base64url, 43 characters. It stands for [every key somebody will ever have](#replacing-a-key). `PRINT` is lower-case hex, 64 characters.

A **notice** is the only file that ever changes. It’s under 8 KB and says “my newest list is this print, and it’s number 7”. So asking “anything new?” costs the same for a shelf of ten works or a million, and everything it leads to can be kept for ever.

A publisher sharing multiple folders gives each one a random, persistent `shelf` identifier in its signed notice. Compare sequence numbers within the same key and shelf. A replaced signing key stays replaced across every shelf. Older notices without an identifier share one history per key. A folder name, address or invitation does not identify a version history.

A **list** says which prints belong together. A **shelf** lists releases, and a **release** lists files. Ours are mostly pictures, so we call them pages everywhere else.

**A long shelf comes in parts,** so one new chapter doesn’t send the whole list again. `items` is the start of the shelf, and `parts` names the rest, in order. Each part is a file under its own print: a bare JSON list of entries, up to 1 MB. Nobody signs it, because the signed shelf already names its exact bytes. A shelf and its parts are never more than 64 MB together. Keep the parts you have, and you only ask for the ones you don’t.

Where to cut is the owner’s choice. Ours cuts a shelf of more than 256 entries after each one whose `release` starts with `00`, so adding a chapter in the middle leaves the other parts as they were.

There’s one shortcut. `GET /have/PRINT` says which pages of a release somebody has right now. It saves asking for each one, and nothing breaks without it: ask for a page, and either it comes or it doesn’t. That’s why it isn’t signed.

**Ask for a release only where it was listed.** Asking tells a ferry what you’re after, so ask only the ones whose newest shelf, as you last read it, has that release on it. That goes for `/have`, for its pages, and for mending a copy that went bad.

Naming bytes by their fingerprint and following a key to the newest version aren’t new ideas. Git does it with objects and refs, IPFS with IPNS, and BitTorrent with mutable items. What’s Ferry’s own is what goes in the lists, and that a plain folder is enough to take part.

Everything you see is a list compared with what’s here:

| You see | Because |
|---|---|
| Listed | Only the list is here. Its files come when you open it |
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

A release can hold any kind of file, so all four columns work today. What’s missing is safe viewers for the other three.

**A kind this version can’t open** is still kept, checked against its print, and passed on byte for byte with the publisher’s seal. The reader shows “This version can’t open this yet” in its place, and never guesses from the bytes. It’s only fetched if you say so: copying a whole shelf or pressing Keep is a yes, and opening a chapter to read isn’t. A picture is different, because we can look: one whose bytes aren’t the kind it says is refused. To a browser, anything else is sent as plain bytes, so nothing in a release can run.

**A long file comes in pieces.** One entry holds up to 64 MB. A longer file is cut every 16 MB into entries that follow each other, all with the same `type`, and only the last is shorter. The first also says `whole`: the print and the length of what they make together. So everybody who cuts the same film gets the same pieces, and a list whose pieces don’t add up is refused. That only proves the lengths. Whoever joins the pieces checks `whole.print` before using what they make. A picture is never cut. This version reads releases of up to 4 GB.

### A place inside a release

Bookmarks, links, comments and reading progress use the same place. The release is named separately. Count files in reading order from 1, counting a whole run of pieces once. A picture takes no further position. A viewer checks that the position exists before using it.

| Where | Place |
|---|---|
| Third picture | `{"file":3}` |
| Page 12 of a PDF | `{"file":1,"page":12}` |
| Half a minute into the second recording | `{"file":2,"seconds":30}` |
| In a book | `{"file":1,"part":"Text/one.xhtml","characters":3,"words":"the sea"}` |

Use only one row’s fields. Counts are whole numbers. Pages start at 1, seconds and characters at 0. The part is a relative name inside the book, with no backslash, colon, control character, empty segment, `.` or `..`. Look it up by name inside the book. Never open it as an address or a path on disk. Count Unicode scalar values in that part’s plain text. Save a few words starting there. If they moved, use the closest exact match, taking the earlier one in a tie. If none remain, the place is unresolved.

A place fits in 500 bytes of compact UTF-8 JSON. For a bookmark or progress value, keep writing a file alone as its decimal number. A link can carry the same value, percent-encoded in its fragment. A comment carries the object in `place`, or the older `page` number for a picture, never both. Neither means the whole release. A quotation in a shared link or comment is visible to whoever receives it.

## Signed lists

```json
{ "body": "{\"v\":1,\"kind\":\"release\", ...}", "key": "base64url", "sig": "base64url" }
```

The signature covers the exact bytes of `body`. Check it before reading what’s inside. `by` inside must match the key you asked for.

**Every key is two keys, so a quantum computer can’t forge a library.** They’re joined exactly as [RFC 10073](https://www.rfc-editor.org/rfc/rfc10073) says, as `MLDSA65-Ed25519-SHA512` with an empty context.

| | Is | Bytes |
|---|---|---|
| `key` | Fingerprints of the keys before this one, then this ML-DSA-65 public key, then its Ed25519 one, then one fingerprint for every key still to come | 0 to 15 × 32, 1952 + 32, 32 |
| `sig` | The ML-DSA-65 signature, then the Ed25519 one. **Both have to be right** | 3309 + 64 |

ML-DSA was made for the day quantum computers can break today’s signatures. Ed25519 has been attacked for longer, and catches a mistake in the newer one. Both libraries we looked at for ML-DSA had bugs this year that let bad signatures through. They’re fixed, and that’s why there are two.

There’s one spelling for each: base64url with no padding, and no spare bits set. Fingerprints stay SHA-256, which quantum computers don’t break.

The fields of each kind are in [`format.json`](format.json). A release can say what it is: who made it, its language, which way it reads. Nothing checks that, so only show it and search it. On a shelf, only `from` and `release` are proof. The rest is for display, and the release itself is the authority.

### Replacing a key

A name lasts longer than any one key. It stands for up to 16 of them, in order, all chosen when the name is made:

```
print(n) = SHA-256(public key n)                 both halves of it
rest(n)  = SHA-256(print(n) ‖ rest(n + 1))       after the last one, 32 zero bytes
KEY      = rest(0)
```

`key` in a list carries `print(0)` up to `print(n - 1)`, then public key `n`, then `rest(n + 1)`. Work it back to `KEY` and compare. So the first key costs 32 bytes more than a bare one, and each replacement costs another 32.

**Which key counts before which number.** Of two notices, the one signed with the later key is newer. A reader who has seen key 1 refuses a notice, or a [private line](#private-lines), signed with key 0. Without that, a thief could sign the highest number there is and nobody could ever publish after it.

| Somebody has | They can | They can’t |
|---|---|---|
| Your key | Sign as you, until people hear that you’ve replaced it | Replace it, or keep you from replacing it |
| Your spare code | Do anything you can, for ever | |

The idea of naming the next key in advance is from [KERI](https://arxiv.org/abs/1907.02143). There, each key names only the one after it, so an old stolen key can sign a second history, and witnesses are needed to notice. Here every key is fixed when the name is made, so there’s only one history and no witnesses. The price is that a name runs out after 16 keys, and they’re all as safe as the one spare code they come from.

**What this can’t do:** a release signed with a replaced key still opens, because the pages in your library didn’t change when the key did. So a thief can still make a release that looks like yours. It can’t get onto your shelf.

How a program makes its keys is its own business. Ours makes all of them from 32 random bytes, and gives those to you as a spare code to keep somewhere else. [A recovery code](#a-recovery-code) can keep it for you.

## Stopping and carrying on

You can stop at any byte and carry on from there: after a lost line, a crash or a pause, and from a different copy if you like. It’s an ordinary `Range` request, so the format needs nothing new. It works because a file’s name is its fingerprint, so everybody’s copy has the same bytes in the same places.

Bytes are kept as they arrive, and only count once the whole file’s fingerprint is right. If it’s wrong, that one file is fetched again. A page can be 64 MB at most, so that’s the most one bad byte can cost.

**It doesn’t matter who sends a page, in what order, or how often.** The list says which pieces there are and where each one goes, and a piece from anywhere either fits or it doesn’t. So a copy can come from everybody at once, and nothing has to remember how it was put together: compare what’s here with the list, and get the rest from whoever has it.

A chapter is always finite, because its list is signed and never changes. A series can go on for ever, because each new chapter is one more list.

**Settled, and not built, because nothing we open yet needs it:** checking a long file in smaller bites. [It already comes in pieces](#two-names) of 16 MB, each with its own print, so a wrong byte costs one piece and shows who sent it. To play a film before a whole piece is here, its entry can get one more field, `pieces`: the print of a small file holding one SHA-256 for every 256 KB, in order. It’s fetched like anything else, so a folder on a web host still works. BitTorrent v2 uses [a tree of 16 KB blocks](https://www.bittorrent.org/beps/bep_0052.html). It can check smaller pieces, but it needs a new kind of request, and we don’t need pieces that small. Older readers ignore the field, so adding it later breaks nothing.

## Rules

1. Check a page’s fingerprint before showing it, saving it or passing it on.
2. Never read more bytes than the list said, and refuse a list with no sizes.
3. The order of a list is the reading order. Never sort by `label`.
4. Within a shelf, `number` only goes up unless the key is newer. Refuse an older notice for that shelf and conflicting notices with the same key, shelf identifier and number. Dates are for people, and decide nothing.
5. An address suggested by a list must be HTTPS, and can’t point into somebody’s home network unless you started there.
6. Skip a dock that is silent, wrong or missing, and try the next. Slow isn’t silent. Ask the next one for the rest of the page with `Range`, and check the whole page at the end.
7. Words are plain text. Never treat them as HTML.

## Fixing something

A list never changes once it’s signed, so a fix is a new release. Two optional fields in it say what it’s a fix of:

| Field | Is |
|---|---|
| `replaces` | The print of **the first release** of the same thing, by the same key. Not the one just before, so somebody who missed a few still knows it’s the same thing |
| `note` | What was fixed, in a few words: “Fixed a typo on page 9” |

- **Only the same key counts.** Two releases are versions of each other if one key signed both, and they name the same first one, or one of them is it. Somebody else’s release that says `replaces` is one more edition, and never opens instead.
- **The highest `number` is the newest.** If two are the same, the one with the larger print is, so everybody picks the same one. Each fix gets a higher number than any version before it.
- **A reader that doesn’t know these fields ignores them,** and shows the fix beside the old one, as it always did.
- **Nothing is deleted.** The old release still opens, for whoever has it or asks for it.

What you did in the old one belongs in the new one too. A page that’s still there is found by its print. A page that was changed is found by what’s around it, and otherwise by its number. [Your own notes](#your-own-devices) are copied with the same `at`, only ever from an older version to a newer one. So it doesn’t matter which of your devices does it, or how often, and anything you do later still wins. [Carry.tla](../research/proofs/Carry.tla) checks that.

## Changing somebody else’s

A publisher’s seal counts only if the file holds **exactly the pages it lists, in that order**. A file with a page changed, added, moved or taken out isn’t theirs any more. Whoever has it signs it as their own, and one optional field says where it came from:

| Field | Is |
|---|---|
| `was` | Somebody else’s release that this was changed from: `from`, their key, and `release`, its print |

- **It’s only the word of whoever signed this.** They can leave it out, or name a release they never saw. So say “changed from”, and never that the first publisher agreed.
- **Don’t fetch anything because of it.** It’s there to be shown.
- **It isn’t a fix.** Only the same key can [fix something](#fixing-something), so this never opens instead of the first one. If both are here, open the one that wasn’t changed, unless somebody is already reading the other.
- **A lost seal can be put back,** if it was in this very file before and every page is still the same. A friend’s list with the same pages isn’t enough. If it were, whoever copies your comic and signs it again could take your name off it.
- **The same pages signed again are the same chapter.** Keep the list you had first, and don’t fetch it twice. If its pages haven’t come yet, whoever listed the same ones can send them. Nobody can prove who published it first, so whichever list you had first is the one that stays.

## Private lines

Two ferries talk over TLS 1.3, on the same port as everything else. Both ends allow one way to agree on a key: `X25519MLKEM768`, from [RFC 10024](https://www.rfc-editor.org/rfc/rfc10024). **There’s nothing weaker to fall back to.** No known attack, with a quantum computer or without, opens what’s recorded today. X25519 is still there if ML-KEM turns out to have a mistake in it.

Nobody hands out certificates for homes, so TLS doesn’t say who answered. The ferry says it:

1. Both ends work out 32 bytes that only they know. It’s the `tls-exporter` value from [RFC 9266](https://www.rfc-editor.org/rfc/rfc9266).
2. Ask for `GET /line/PROOF` first, and nothing else. `PROOF` shows you’re [allowed in](#who-may-come-in). With nothing to show, ask for `GET /line`.
3. The answer is a signed list of kind `line`, holding the SHA-256 of those bytes.
4. Check it with the key in the link. If it’s wrong, hang up.

Somebody in the middle has two lines with two different secrets, so neither the proof nor the signature they pass on fits. All they learn is which address you called, and that you asked who was there.

A public shelf’s link is `http://HOST/#KEY`, so a browser can open it too. **Another ferry always opens a private line, whatever the link starts with.** A plain file server can’t open one, so its link has to say so: `http://HOST/?plain#KEY`. Everything from it is still checked. Anybody on the way can see what was asked for, so a plain server is never asked about something that came over a private line.

A browser won’t open these lines, because it only accepts certificates from the companies it knows. Reading in a browser on another computer is still plain HTTP, and only works with a public shelf.

### Who may come in

**A shelf lets in nobody until somebody says so.** You come in with one of four secrets, 32 bytes each:

| You are | The secret | `WHO` | `K` |
|---|---|---|---|
| Invited | In your link, `ferry://HOST/?invite=SECRET#KEY`, in hex. Each person gets their own | `guest` | SHA-256 of the secret |
| Another device of the owner | [Shared by their devices](#your-own-devices) | `device` | The secret |
| A device that’s being paired | `ONCE`, in the pairing link | `pairing` | SHA-256 of the secret |
| In a community | In your link, `ferry://HOST/?member=SECRET#KEY`, in hex. It opens [the community’s talk](#a-community-somebody-keeps) and nothing on the shelf | `member` | SHA-256 of the secret |

`PROOF` is HMAC-SHA256 with the key `K`, in hex, over the text `ferry line 1 WHO KEY LINE`. `KEY` is the one in the link, and `LINE` is the SHA-256 from step 1, in hex. So a proof fits one line to one ferry. Played again, or passed on, it’s worth nothing. The secret itself is never sent, and the ferry only keeps `K`.

**The guest proves it first. Until then every question gets the same answer,** a `404`, and the ferry hangs up. There are two exceptions: [a typed code](#pairing-by-a-typed-code), while one is on the screen, and [another app’s password](../docs/other-apps.md), sent in the open with a request under `/opds`. An app that syncs your place sends the password’s MD5 there, in a header or a cookie, which only opens your place and the details of the series it’s in. The password opens nothing else, and a wrong one gets the same `404`. That goes for `/line` and `/who` as well, for things that don’t exist, for nonsense, and for anything asked in the open. So a stranger can learn that something answers there, and nothing about whose it is or what’s on it.

- **It’s checked again for each question.** When an invitation ends, a line that’s already open ends too.
- **A public shelf lets in anybody,** so its link needs no secret. The owner has to choose that.
- **A pairing link opens the pairing and nothing else.** A guest can’t read or write the owner’s notes between devices.
- **It never starts with `http`,** because a browser would send `SECRET` in the open.

### Pairing by a typed code

A device that can’t scan the link can type eight digits instead. As a number they’re `SECRET × 1024 + DOOR × 256 + LAST`, where `SECRET` is random and below 97,656, `LAST` is the last number of the ferry’s IPv4 address, and its port is 7077 + `DOOR`, from 0 to 3. The other device takes the rest of the address from its own, so **the first three numbers of both addresses have to match**. On a bigger network, or with a VPN on, they may not, and then only the link works. A ferry has no code if its address isn’t private (10, 172.16 to 172.31, or 192.168), or its port isn’t one of those four.

The digits are never sent. Both sides run [CPace](https://datatracker.ietf.org/doc/html/draft-irtf-cfrg-cpace-14) with ristretto255 and SHA-512 inside a private line. The password is the eight digits, `CI` is `ferry pair by code 1`, and `sid` is `LINE` as 32 bytes.

1. Whoever typed the code asks for `GET /meet/YA`, with their point in hex.
2. The answer is `YB`, 32 bytes, then the ferry’s key as text. That text is `ADb`, and `ADa` is empty.
3. They ask for `GET /met/PROOF`. A proof is SHA-256 over three parts: `ferry typed proof 1`, then `asks` or `answers`, then the key both worked out. Each part has its length before it, the way CPace writes one.
4. The answer is the ferry’s own proof, 32 bytes, then what the owner’s devices share.

**Each `meet` uses one of five tries, before it’s answered.** After that, or ten minutes, or once the code or its link has been used, everybody hears the same `404` as a stranger. So somebody guessing at the ferry is right about once in 20,000 codes. Somebody who pretends to be the ferry gets one guess each time a person types the code, right once in 97,656. Whoever only listens gets none. Anybody on the network can use up the tries, and then the link still works. While a code can still be tried, somebody on the same network can learn that this ferry is pairing, and its key.

**The owner’s own page is at `http://127.0.0.1:PORT/PASS/`,** and everything on it is under that path. The link never says `localhost`, because that can also mean `[::1]`, where another program could be waiting. `PASS` is 16 random bytes in hex, in a file only the owner can read. Calling from the same computer isn’t enough, because a tunnel or a web server there calls for other people. Without `PASS`, a caller from this computer is a stranger, or a guest if the shelf is public. `PASS` opens nothing from another computer. A website the owner lets in gets a path of its own, the first 16 bytes of HMAC-SHA256 with the key `PASS` over the text `ferry website 1 ADDRESS`, in hex. It only works when the browser says that website is asking, and it shows what guests see.

## Your own devices

What you’ve read isn’t published, so no other program has to understand this. It uses the same two names, and it’s written down so another program can.

**There’s no account, and no device is in charge.** Your devices share 32 secret bytes. From those, with HKDF-SHA512 (salt `ferry devices 1`), come a signing key (info `name`, 64 bytes: the ML-DSA-65 seed, then the Ed25519 one), an AES-256-GCM-SIV key (info `seal`) and what [lets them into each other](#who-may-come-in) (info `way in`, 32 bytes). The first one’s `KEY` is a name only your devices know.

**A fact** is one thing you did: `[about, what, spot, value, at]`.

| | Is |
|---|---|
| `about` | What it’s about, in hex. For a chapter, the SHA-256 of all its pages’ fingerprints in order, so a renamed file is still the same chapter. For a device, a number it picks for itself: 32 random hex digits, as text |
| `what` | `place`, `done`, `mark` or `star`, which is a mark on the whole chapter. `jot` and `jotted` are [what you wrote on a page](#what-you-write-on-a-page). `way` and `maker` are choices for the whole series a chapter is in. `private` is a series only your own devices see, and [how it’s written](#what-you-keep-private) is below. `ferry` and `name` say where a device is and what it’s called. `now` is the chapter it’s on and its page, like `PRINT 30`. `on` is the day it was last on, counted from 1970. `kind` is `phone` or `computer`, and `list` is 16 hex digits that change when its shelf does, both for [chapters that come by themselves](#chapters-that-come-by-themselves). `gone` is something you removed from all your devices, and its value is the series and the title, with a new line between. `fixed` is which pages were [fixed](#fixing-something) since you read them, like `9 12`. It only counts while its `at` is the same as the `place`’s, so it’s gone once you read on. `kept-in` is where a chapter was when you kept something in it: the series’ own id on that device, its title and the chapter’s, with a new line between. It’s said once, so [your files](../app/README.md) can still name a chapter that’s gone. The rest are about [what you remember](#what-you-remember) and [your piles](#piles). Keep one you don’t know, and pass it on |
| `spot` | The page, for a mark. A number of its own, for `jot` and `jotted`. The number of a choice, for `private`. Otherwise 0 |
| `value` | Up to 500 bytes. **Empty means you took it back**, and that’s kept like anything else, so it can’t come back from another device |
| `at` | Milliseconds since 1970. A local reading edit advances past the prior time for its key. For a place, include [related reading facts for the same chapter](../engine/src/shelf/yours/clock.rs), including other indexed editions. Ignore unrelated chapters’ future timestamps. What [a list](#a-list-from-anywhere) says is much earlier |

For each `about`, `what` and `spot`, the largest `(at, value)` wins. That’s the only rule. So it doesn’t matter which device tells which, in what order, or how often.

### What you keep private

Each series you keep private has a number, up to 2⁵³. Any will do, if the same series on the same device always gets the same one. These facts are all called `private`, and that number is their `spot`:

| `about` | `value` |
|---|---|
| The word `private`, as text | `1` while the series is private. Empty once it’s shared again |
| SHA-256 of `private name ` and then the series’ [plain title](#what-you-remember) | `name` |
| Each of its chapters | `chapter` |

A series is private if its name or any of its chapters points at a number that says `1`, unless you shared that very series later. A device may also keep, with `spot` 0, which number each of its folders goes by. Only that device can read it, and the others pass it on.

### What you write on a page

A note, a highlight or a line you drew is a `jot` about its chapter. Its `spot` is a random number from 1 to 2^53, so two devices never pick the same one. Its value is three whole numbers with a space between: **the page, where its words begin and how many parts they’re in.**

The words are in `jotted` facts about the same chapter. The first part’s `spot` is where the words begin, a random multiple of 256, and the next ones follow it. There are at most 256, each cut between two letters. Put together they’re one JSON object:

| | Is |
|---|---|
| `note` | What you wrote |
| `quote` | The words you highlighted, if the page has any |
| `boxes` | What’s highlighted: left, top, width and height for each line |
| `line`, `pen` | Each point of a line you drew, across and down, and how thick it is |

Everything on the page is a whole number out of 10000, from its top left, so it fits at any size. Leave out what’s empty.

**Changing one writes new parts and then a new `jot`. A part that’s been written never changes, except to be taken back.** So when two devices change the same note at once, one of them wins whole. Show nothing until every part is here. In a [fixed](#fixing-something) version, the page in the `jot` is where that page went, and highlighted words are looked for again.

**A guest is never told any of this.** A page made from a PDF keeps its own words in the comment part of its JPEG, starting `ferry words 1` and a new line. Each line is a box like the ones above, then a word. That’s part of the comic, so it goes wherever the page goes.

### What you remember

A comic, a book, a film or anything else you want to remember is an entry, and nothing has to be on any device for it. Its `about` is 16 random bytes. If you gave it a link when you made it, they’re the first 16 of the SHA-256 of `ferry entry ` and then the link, so two devices given the same link make the same entry.

| `what` | `spot` | `value` |
|---|---|---|
| `entry` | 0 | What kind of thing it is, in one word: `comic`, `book`, `audio`, `film`, `show` |
| `title` | 0 | What it’s called |
| `state` | 0 | Where you are with it, in one word: `want`, `reading`, `paused`, `dropped`, `finished` |
| `upto` | 0 | The last chapter you finished, like `43` or `10.5` |
| `began`, `ended` | 0 | A date, as `2019`, `2019-05` or `2019-05-03` |
| `off` | 0 | `1` once you removed it |
| `link` | The number of its place | Where it’s known and what it goes by there, as `PLACE:ID`: `anilist:30013`, `mal/manga:13`, `isbn:9781421536255` |
| `joined` | N, below | `1` if the series with that number is what it’s about, and empty if you said it isn’t |

**The number of some text** is the first 6 bytes of its SHA-256 after a byte that’s `01`, read as one big-endian number. A place’s number is that of `PLACE`.

**Entries that say the same link are one thing.** Nothing joins them. It’s worked out each time, and the latest of each fact counts. Entries that were removed only go with others that have the same `at` for `off`, so what was removed at once comes back at once. One that only a list ever told a device about goes with any that was removed.

**A series is found by its chapters,** because its folder can be called something else on every device. Take the number of `entry name `, the entry’s 16 bytes and the series’ plain title, and clear its last 4 bits. That’s N, and it leaves room for 16 series with one name: take the first that no other series here goes by. Then each chapter of the series gets a fact `is`, with `spot` N and `value` `1`. A plain title is Unicode NFC, without space at either end, in lower case, and then NFC again.

A series here is what the entry is about if one of its chapters points at a number of its own name, and the last thing said about any of those was `1`. Its new chapters then get the same facts. If no series here has the name, it’s one that has more than half of the chapters that point there, or is more than half made of them. That one doesn’t pass anything on, or a book of the best chapters would hand it to everything else in it. So saying “it isn’t this” counts on every device where the series has the same name, and where it has another, you say it there.

**Your place belongs to the entry, so every series it’s about has it.** The chapters up to `upto` get a `done` there, by their numbers. Its `at` is 1 more than the chapter’s number in thousandths, so it’s older than anything you did, and whatever you did yourself counts instead. It never says `place`, because you didn’t open a page. If two chapters of a series have one number, neither is told anything. Finish the next chapter in any of them and `upto` moves on, as far as nothing is missing in between, and the others follow. Saying “it isn’t this” takes back only those old marks.

**A file can say which entry it is.** If its `ComicInfo.xml` has a `Web` address on a site whose numbers we know, like `https://anilist.co/manga/30013`, and an entry has that `link`, the series is what that entry is about. You can still say it isn’t, and that counts. A name never does this by itself.

For `anilist:30013` the entry is `6de5adfb9f75b7d77ad0284dc8a4b146`. The number of `anilist` is `446345481778200`, and N for a series called `One Piece` is `471881286517392`.

### Piles

A pile is comics somebody put together, in their own order. Its `about` is 16 random bytes. Only your own devices are told.

| `what` | `spot` | `value` |
|---|---|---|
| `pile` | 0 | `1`, and empty once you removed it |
| `called`, `note` | 0 | Its name, and why they’re together. Either can be empty |
| `face` | 0 | The number of the comic whose cover it shows. If it’s empty, that’s the first one’s |
| `in` | A comic’s number | What the pages of its first chapter are known by, in hex, a space, and what the series is called. Empty if you took it off |
| `order` | A comic’s number | Its place |

**A comic’s number** is that of `pile ` and the 32 bytes its first chapter is known by. Another device finds the series by that chapter, or else as the only one with that plain title. If it has neither, the comic is still in the pile, and says its name.

**A place is text, and the pile is in the order of its places.** It’s at least 9 of `0123456789abcdefghijklmnopqrstuv` and never ends in `0`, so another always fits before it and after it. A new one is any text between its neighbours’, then 10 digits of the comic’s number, then `1`. So moving a comic changes nothing about the others, and two devices that use one gap at once still write two places. [Checked for every order that two devices could do it in](../research/proofs/Pile.tla).

**A pile with no name and no note is only its comics,** so with fewer than two it isn’t shown. Nothing writes that down. A device that added one in the meantime still has it.

### A list from anywhere

What somebody read in another app comes in as one JSON file, and [its schema](list.schema.json) says what can be in it. Every reader we have, for a backup or a site, makes these same lines first. After that nothing knows where they’re from.

- **A line needs a title and a kind.** Any other part that isn’t written right is left out.
- **A link ID takes at most 200 UTF-8 bytes.** Count everything after the first colon. JSON Schema counts characters, so also register the [`ferry-link` format](list-format.mjs) and enable format validation. For example, use `ajv.addFormat("ferry-link", ferryLink)` before compiling the schema. A validator that ignores formats can accept a link Ferry will leave out.
- **A shared tracker link or Ferry entry number identifies a match.** Earlier versions assigned numbers from just the kind and title. These numbers need review too. Replaying an identical unlinked row from the same source at the same position reuses its number. Different numbers at the same tracker indicate separate works.
- **A title and kind only suggest a match.** Use `import --try --json` to inspect `uncertain` and the first `review` rows. Pass `--resolve` a JSON object mapping each row ID to a suggested entry ID, `new` or `skip`. Review again to see the next choices. Removed entries never appear as merge targets. When `separate` is false, conflicting links or too many matches allow only skipping. Unresolved rows are left untouched.
- **The furthest one counts.** A later chapter does, and so does the `state` that comes with it. If it’s just as far, it’s the `state` that’s later in the table above, unless you said yours yourself. A date or a link only fills an empty place.
- **What you removed or took back stays that way.** Something that only a list ever told a device about is removed with whatever you removed that has the same link.
- **It’s old news, so its facts say so.** For a chapter `n`, thrown into whole thousandths, `at` is 1 + `n` for `upto`, and 1 + 8 × `n` + the state’s place in the table, from 1, for `state`. For the rest it’s 1. If there’s a fact already, it’s one more than that has, if that’s later. So what you did on any device wins, and of two lists the furthest does. Before 2⁴⁰, only a list ever said it.
- **What Ferry writes has `facts` too,** and if there are any, they count and `things` don’t. If you remember nothing yet, all of it goes in as it is. If you do, what it remembers is a list like any other, and which series that is gets asked again. Your place, your bookmarks and your choices count if they’re later, aren’t in the future and take nothing away.

### How your devices swap them

**A note** is every fact a device knows, as `[1, [fact, fact, …]]`, sorted by `about`, `what` and `spot`, closed with the AES key, a nonce of zeros and nothing extra signed. This cipher is safe to use like that: the most it gives away is that two notes are the same. And we want them to be the same, because then devices that agree have the same print.

**A long note is split,** so one page turned in a library of ten thousand chapters doesn’t send all of them. Up to 256 facts are one note. Up to 8,192, there’s a note for each first hex digit of `about` that’s in use. Above that, one for each first byte. Then one more note lists them in order, as `[1, [PRINT, PRINT, …]]`, and the notice leads to that. Two devices compare prints from the top, and only read the pieces that differ. The split has to be exactly this, or devices that agree would have different prints.

**A copied device is another device.** Moving to a new phone copies everything, the number too, and then two devices would speak as one. So a device that finds it’s a copy picks a new number.

To swap, read the notice at `GET /by/KEY.json`. If its print is yours, that’s all. If not, get the notes you don’t have, keep what’s newer, and give back what they lack in one or more notes with `PUT /by/KEY.json`. **A ferry takes a `PUT` only on a private line, and only for that one name.** A folder works too, laid out like any dock, with the pieces that changed and the notice written last. Whatever carries it sees how big the closed notes are, and when they changed.

#### Direct pushes

| Boundary | Input and result | Responsibility |
|---|---|---|
| Reader to shelf | Deliberate action → local transaction | A preview or window restore alone never advances progress |
| Shelf to sync | Durable facts → missing facts | Compare the peer’s snapshot. Keep drafts, window layout and pending commands local |
| Private connection to sender | Authenticated response → format for this swap | Default to JSON on a new connection |
| Codec to receiver | Sealed bytes → bounded rows | Check the whole batch before calling the shelf. No database writes or navigation |
| Receiver to shelf | Rows → committed changes | Validate each fact, resolve conflicts, then acknowledge. A lost reply can be retried |

A paired device can include `ferry-push: cbor-2` when answering a private request for the notice or one of its history pieces. Only that peer may then receive compact pushes for this swap. With no recognised offer the sender uses the original JSON facts note. Receivers keep accepting those notes. Public lists, signed notices, pulls and shared folders keep their existing bytes.

Each PUT carries one independently sealed batch of complete facts, at most 16 MiB including the authentication tag. Wait for its acknowledgement before sending another. After an interruption, compare the current notices again. An applied batch may already be visible even if the reply was lost.

The compact plaintext is a [CBOR sequence](https://www.rfc-editor.org/rfc/rfc8742) starting with the single byte `02`. Its [CDDL](https://www.rfc-editor.org/rfc/rfc8610) group describes successive items without an enclosing array.

```cddl
push = (2, 1*65536 fact)
fact = [about: bstr .size (0..64), what: kind, spot: -9223372036854775808..9223372036854775807,
        value: tstr .size (0..500), at: 0..9007199254740991]
kind = 0..4 / (tstr .size (0..16))
```

Use definite lengths, shortest integer encodings and UTF-8 byte counts. The five permanent codes are `0 place`, `1 done`, `2 mark`, `3 now` and `4 when`. Any name can instead be written in full, including a name the receiver doesn't know. Preserve unknown text names. A new row shape or numeric vocabulary needs a new offer.

For example, `02 85 41 aa 00 00 61 37 18 2a` is version 2 followed by a place for subject byte `aa`, spot zero, value “7” and time 42. Authenticate first. Reject an empty, truncated or structurally invalid batch in full. Only after decoding the entire batch does the shelf apply its usual per-fact checks and conflict rules in one transaction. A later batch cannot change the interpretation of an earlier one.

**Pairing** is a link that works once, for ten minutes: `ferry://HOST/?pair=ONCE#KEY`. It never starts with `http`, because a browser would send `ONCE` in the open. It can be shown as a QR code, and the phone’s own camera then opens the app. The new device opens a private line, [proves it has `ONCE`](#who-may-come-in), checks that the ferry has that `KEY`, and only then asks for `GET /pair/ONCE`. It gets the 32 bytes back. A device holds one secret at a time, so one that already has some asks before it takes others. To leave a device out, make new bytes and pair the others again.

### The same library

A shelf is a signed list of signed lists, so having somebody’s library doesn’t mean having their pages. A device fetches the newest `library`, then each `release` in it, and puts them on its own shelf with nothing behind them. It’s the same check as ever, because every page is named in a list that’s here. The pages come when you open a chapter.

- **It shares only what it has.** A chapter with no pages here isn’t in this device’s own `library`.
- **The same pages are the same chapter, whoever signed them.** If you already have them under another name, nothing is listed twice.
- **If something leaves their shelf, it leaves yours too, unless you have its pages.** Nothing on your disk is removed because of somebody else.
- **To make room, say you don’t have it, then ask.** A device stops answering `GET /have/RELEASE` for that chapter. Only then does it ask your other devices, and it deletes its pages if one of them has them all. Asking first isn’t safe: two devices would each let go because the other one had it. Whoever is asked looks at its disk first, and a file that’s gone or was changed doesn’t count. Neither does a chapter that isn’t finished there: if it has every page but the chapter is asleep or still arriving, it answers 404. A page map alone never authorizes removal. The paired device asks for `GET /verified/RELEASE` on its authenticated private line. The keeper reads the finished work’s own files, checks each page against the signed list in order and checks again that the work is present and staying. Success returns the 32 raw bytes of the release fingerprint. A missing route on an older device, a timeout, a mismatch or any other failure leaves the local copy in place unless another eligible keeper succeeds. This check establishes readability at the time of the request. It cannot prevent a later disk failure.
- **Two devices with one folder have one copy.** So each leaves its number in `.ferry-devices/` there, when it starts and again every day, always before it answers. If a device finds another number in the folder that’s newer than 30 days, it deletes nothing and answers 404. It does the same when it can’t look, can’t write there, or when the file is on another disk than the folder. **A device whose number is in the folder never counts as having a copy, however old the number is.** It may have been off all that time. Only delete `.ferry-devices/` if no other device uses the folder and no program copies it anywhere else. A program that keeps two folders the same deletes the numbers in both, and then each device could count on the other.
- **Every device that shares a folder needs a Ferry that does this.** One that does says so in a fact, `alone`, with the day, just before it says in `on` that it was on that day. One that doesn’t say it, or not for the day it was last on, isn’t counted. Nobody answers yes to your own devices while such a device was last heard to be on in the last 30 days, because whoever asks may be that one. If it never said a day, or one that hasn’t come yet, the 30 days start when that was first noticed. Three gaps are left. A device with an older Ferry that was off for more than 30 days can make room before anybody hears that it’s back, and so can one that just went back to an older Ferry. One whose clock is more than 30 days behind looks as if it’s been off that long. If any of them shares a folder, that can delete the only copy. So update every device first.
- **A program that copies the folder anywhere else has to copy the numbers too.** Until it has, two devices can’t see that they share it, and the only copy could be deleted. If it skips hidden files, that’s always so. Don’t make room on such a folder.
- **Only what can come back leaves.** A chapter stays if its file isn’t exactly what Ferry would make from its list: somebody may have added a page or a note.
- **Removing something everywhere is a fact, `gone`.** A device that hears it moves its files to `.ferry-removed/` beside your comics, and doesn’t list that chapter from anybody again. Taking the fact back moves them back. After 30 days they’re deleted. Each device counts only days it was on, so a wrong clock can’t hurry it.
- **The fact itself is never deleted.** Otherwise a device that was off for a year would bring everything back.

This works for anybody’s shelf. Your own devices do it for each other.

### Chapters that come by themselves

Nobody pushes. **The device that wants a chapter asks for it,** so a phone that’s short of room is never sent a shelf, and a device you removed has nothing to ask with.

- **Each device says what it is, in `kind`.** A computer fetches what’s on your phones. A phone lists everything and fetches what you open. Either can be told `all` or `none`. Turning it off stops what was still coming by itself, unless you opened it.
- **A device that hears a new `list` looks at that library again.** It looks again after being stopped halfway too, because it only writes down that it looked once it has.
- **What was here once doesn’t come back by itself,** however it got here. A device writes down the pages of every chapter it has, and keeps that when its index is made again. So what you deleted, stopped, changed or made room with stays away until you open it. So does a chapter with a file Ferry can’t open. This is only about one device, so the others aren’t told.
- **What you open comes first,** and the last thing you opened before the rest. That’s looked at again after every chapter.
- **It all has to fit.** What’s on its way counts too, and so does the space a device always leaves alone. If it doesn’t fit, nothing more comes by itself, and it’s looked at again on the next round.
- **What comes by itself waits while the network costs something,** if the system says so. What you open doesn’t wait. That holds at both ends. A device that asks one of its own for a page nobody opened says `ferry-idle: 1`. If sending costs something there, the answer is 503 with `ferry-later: 1`, and it asks again later. Without the header it’s sent, so an older Ferry still gets everything. Nobody gets more by saying it.
- **A computer whose address changed is looked for.** A phone isn’t. It calls the others when it’s opened. Only if both addresses are private and its port is one of the four usual ones: first at the other three, then at the same port on the last network number, 1 to 254. Nothing is announced. Whoever picks up has to prove the key that device always had before anything is said. After a miss it waits ten minutes, then twice as long each time, up to an hour.
- **Which devices have a chapter is asked with `GET /verified/RELEASE`,** the same as for making room. The last yes is kept with its time, to show while that device is away. Nothing is ever deleted because of it.

### A recovery code

It gets you back after losing every device you had. Nobody else has to understand it, so this says how ours does it.

**It takes two things: the code, and a folder your devices leave notes in.** The code is 16 random bytes, then the first 4 of the SHA-256 of `ferry recovery 1` and those bytes. All 20 are written as 32 letters, like a spare code, in fours. From the 16, with HKDF-SHA512 (salt `ferry recovery 1`), come the name of a file (info `id`, 16 bytes) and an AES-256-GCM-SIV key (info `seal`). The file is `recovery/` and that name in hex.

**The file holds what your devices share, your key, and your spare code if it was on that device.** Then the spare code is taken off the device. What you’ve read isn’t in it, because the notes beside it have that.

- **A code counts once it’s typed back.** Until then the one before it works. After that, the older file only says `replaced`, and that’s done before anything else. If its folder can’t be reached, Ferry says the older code may still work, and tries again on each sync.
- **A wrong code changes nothing.** Everything is opened and checked before anything is written. A file with an older key than this device has for the same name is refused.
- **If the notes haven’t arrived yet, wait, and write nothing in the folder.** A cloud drive could take an empty notice for a newer one. They’ve arrived once the notice opens and is signed by what your devices share. One that’s cut short, empty or somebody else’s hasn’t. If it never arrives, you can say so, and then what’s there is renamed, not deleted.
- **A device that’s already somebody asks first.** It is if it has a code of its own, has invited somebody, has a public shelf, or is paired with the devices the code is for. Two devices that use one key look like one to everybody else.
- **A stolen device is shut out with a new code.** There’s a new secret for your devices and the next key for your name. The notes under the old secret are taken out of the folder, and whatever was put in their place doesn’t stop the rest. A password you typed into another app on it works until you end that one. Every device you still have is paired again.
- **Each device has a name of its own, and only its own code can take that name back.** Shutting out a Mac from a phone replaces the phone’s key and what they share. The Mac can still share under the Mac’s name. So once it’s shut out, get that name back with the Mac’s code, on a device you have, and shut it out again.
- **The folder remembers that a secret was given up.** An empty copy is left under a name only that secret gives (the same HKDF with the secret, info `shut`). A code from before then brings back only its name, also on a new device that never heard of the theft.
- **Invitations still work, and so does a place in a community.** End an invitation that was on that device. Whoever keeps the community removes the device there, because it joined with a key of its own. A community the stolen device keeps stays with it.

**What this can’t do.** Whoever can still write in the folder can take that word away again, so change the cloud drive’s password too. Whoever kept an old copy of the folder, and has the old code, can still open that old copy. A device that had the spare code itself, before any code was made, may still have it, and then only a new name helps. Comics, invitations, passwords for other apps, your communities, the shelves you follow and your settings aren’t in it.

## Between ferries

| Message | Request |
|---|---|
| Newest | `GET /by/KEY.json` |
| Want | `GET /f/PRINT`. It’s a list or a page, and either way the print is checked |
| Compare | `GET /have/RELEASE`, one bit per page, lowest bit first. A half-finished copy answers too, and sends the pages it has. One with every page answers 404 until it’s finished |
| Claim | `POST /claim/RELEASE`, signed by the ferry. `POST /leave/RELEASE` ends it. The beacon calls `GET /who` and `GET /have/RELEASE` before it believes a new one. Only a public ferry answers those |
| Prove | `GET /f/PAGE`, a random one |
| Withdraw | **Not built yet.** A signed request. Your own copy always stays. For a few releases, your ferry stops passing them on and says so. If many go at once, or a shelf suddenly empties, it asks you first. Repair doesn’t bring back what was withdrawn |

## Growing without breaking

**Every list says `"v": 1`.** It’s checked straight after the signature. Readers ignore fields they don’t know, and refuse a kind or `v` they don’t know. So a new field is safe to add, and `v` only goes up when an old reader would get something wrong. A published release is never rewritten, so an old comic stays readable by an old app.

**Can an older reader ignore the change?** Remove the proposed field and check what the reader would display, fetch and pass on. If every existing instruction still means the same thing, the field can be optional. A suggested background colour on a page is one example. Keep the original signed bytes when copying a list, including fields the reader ignored.

**A required feature needs a new version.** If a page needs a different decoding step, or a new rule limits who may receive it, publish that change under a new `v`. A field named `requires` in version 1 cannot enforce anything because existing readers ignore it. Never retry an unknown version as version 1. When the feature is inside a shelf part, the signed shelf that names it must carry the new version too.

Before publishing a change, add [shared cases](cases.json) for the old reader and check both the core and the web reader. Keep a version 1 example readable. Include an otherwise valid list that needs the new version and must be refused by the old reader.

**A new kind of file isn’t a new version.** Its name only has to be well formed, so a reader made before it existed keeps it and passes it on.

**Also open:** several series per key, a shelf of shelves, several sizes of one page, the exact form of the withdrawal notice, and what to do when a dock hides a newer notice from somebody who has never seen it.

## Chapter discussion folders

The [local trial](../docs/communities.md) stores one signed envelope per
`RELEASE-ID.comment` file. RELEASE is the chapter fingerprint. ID is SHA-256
of the parsed message written as compact UTF-8 JSON by the generated Rust
type, with fields in schema order, absent optional fields omitted and no
`v` or `kind` prefix. The signed body still includes both. Readers check
the signature, the group key and the release before using any fields, then
compute the ID themselves. Changing envelope whitespace cannot give a
retracted message a second ID.

A reply names its parent ID and uses the same position. A response names a
comment ID. Each other writer counts once toward the vote total. Only the
writer's signed retraction hides a comment. Replaying either operation has
the same result as doing it once. Arrival order is immaterial when the folder
is complete. A partial folder can lack a retraction. These local IDs differ
from the web prototype's fingerprints of raw envelopes. The two transports
are not interchangeable.

## A community somebody keeps

Whoever starts a community keeps its messages, and members swap with that ferry on a private line. A member can ask for `/line` and the paths here. Nobody else can, and they get the usual `404`.

| | |
|---|---|
| `GET /talk` with a new link | `{"community", "name", "about", "proof"}`. `proof` is a signed `line` list for this line, by the community’s key. So nobody can say they keep a community they don’t |
| `PUT /talk` | A `line` list signed by the writer’s key. `{"in": true}`, or `{"in": false, "no": "used"}` or `"removed"`. The first writer to do this is the only one the link is for. Each new line needs it again |
| `GET /talk` after that | The same as before, with `members`, `decisions` in order, and `messages`. The last two are lists of ids, with comments before what answers them. Nothing from a banned writer is listed, except to that writer. They get the decisions and their own messages, and no `members` |
| `GET /talk/ID` | One message or decision |
| `PUT /talk/ID` | One comment or response. `{"kept": true, "no": null}`, or `{"kept": false, "no": WHY}`. A vote or a retraction is only kept once, and only if its comment is here |

`WHY` is one word. Each ferry has sentences of its own for these, and treats any other word as no reason, so a host can’t put words on your screen. These may pass: `off` is comments off, `paused` is no new people, `full` is the community, `chapter` is the chapter, also when it has 12,288 files with what was put aside, or 16,384 for a retraction, `share` is what one member gets in a chapter, `most` is what one gets in all, `removed` is a banned writer, and `aside` answers something a banned writer said. These don’t: `gone` answers something that isn’t here, `twice` is a second vote or retraction, and `wrong` is anything that isn’t their message for this community.

Somebody with a link that another writer used hears `{"used": true}` and nothing else. Once an invitation ends, `/talk` says `{"ended": true}`. A writer who’s banned and still has one can sit down, so they hear if they’re let back in. A banned writer with a new link hears `"removed"`. Showing another link on the same line starts again from nothing.

A message travels as one line of JSON, up to 1,024 bytes, and then the signed envelope. That line is `{"series", "label"}`, what the writer’s ferry calls the series and the chapter. **Nobody signs it,** so it’s only ever shown as a hint. Both ends treat what they get as hostile: they check the size before reading, then the signature, the community and the writer, and they work out the ID themselves. Decisions only ever come from whoever keeps the community.
