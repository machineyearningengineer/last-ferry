# Decisions

These choices cover both working features and plans. See [Fitting in](fitting-in.md) for what you can use today. To change one, [open an issue](../CONTRIBUTING.md) saying which line and what you found.

## Yes

| Decision | Why |
|---|---|
| Storage and program are separate. A dock is only files | Any cheap storage works, and the files outlive our program |
| [Compact history uploads](../spec/README.md#direct-pushes) are opt-in between paired devices | [CBOR and Protobuf measured closely](performance.md#direct-push-measurements). CBOR lets us check lengths before allocating and keep one fact type. Existing signatures and folder comparisons stay valid |
| A page is named by its fingerprint, SHA-256 | Any copy can be checked, whoever sent it |
| The publisher signs a list, not each page | One check covers a whole chapter |
| Order comes from the list, never from chapter numbers | “10.5”, “Extra” and “Season 2, 1” just work |
| Newest means the publisher’s highest release number | Clocks are often wrong |
| Pass each page on as soon as it’s checked, rarest first | BitTorrent proved it in 2001 |
| Count companies, not copies | Ten copies at one company can vanish together |
| Carrying and opening are separate | Ferry can carry any kind of file, because it only needs the fingerprint. It opens only kinds it has a safe viewer for, and it never runs one. Pictures today. The rest say “This version can’t open this yet”, and are fetched only if you say so |
| A file that says it’s a picture has to be one | A program named `page-7.png` is refused. A kind we don’t know can’t be looked at, so it’s only ever handed on as bytes |
| A file over 64 MB is cut every 16 MB, and the list says what the pieces make | Everybody who cuts the same film gets the same pieces, so any of them can send any piece |
| Pages stay WebP, AVIF, PNG or JPEG | Browsers already open them |
| A CBZ can carry the seal inside | It still opens in ordinary comic apps |
| A translation is a file of words | A few hundred bytes a page, not another picture |
| Two groups can release the same comic | Both stay, and you pick |
| Work out where pages came from, don’t record it | The fingerprints already say, so there’s nothing to keep in step |
| A publisher can ask for work back, and your copy always stays | **Not built yet.** The request is signed. For a few releases, your ferry stops passing them on and says so. If many go at once, or a shelf suddenly empties, it asks you first, because that’s what a stolen key looks like. Repair doesn’t bring back what was withdrawn |
| A damaged file mends itself | Waiting to be asked means finding out years later, when nobody has the page any more. It only happens when nobody edited the file, every page is proved and nothing is left out |
| A cover on the shelf isn’t a copy, and the app says so | You’d find out when the network’s gone. It says how many chapters are really here, who has the rest, and when they last told us |
| A device has a number of its own, apart from its key | Moving to a new phone copies the key, and then two devices would speak as one |
| SQLite on each machine | One file, no server. It can be rebuilt from the pages. Ferry looks up a few rows at a time, which is what it’s made for |
| Rust for the core and the server, TypeScript for the web | Small, fast and safe with strangers’ files |
| The core can’t reach files, the network or a clock | The compiler refuses, so nobody has to remember. The same input always gives the same answer |
| [Exact for the phone and desktop apps](clients.md#what-we-saw) | One set of screens for phones and computers, on our Rust core. It beat NitroUI on size, memory and screen readers |
| RustCrypto for signatures and fingerprints | They work in a core with no operating system, and we don’t write our own |
| The command line, `--json` and MCP share action definitions | MCP offers a reviewed subset. New actions stay off that list until their scope has been checked |
| An agent over MCP can’t `pair`, `join`, `spare`, `restore`, `invite`, `public`, `private` or `approve`, or use a community | Those hand over what proves it’s you, or decide who may look. A comic’s name or a comment is written by a stranger, and it could talk an agent into one. Every action says which kind it is, or it doesn’t compile. An agent that can type commands as you can still run them |
| Reading records get a separate tool | Allowing `record` to mark a chapter read must never let an agent remove a file. The [short list](../ferry/agents.txt) is the default and uses `manage` for other actions. An app can still ask about each action separately with `--full` |
| An agent can do many things with one script | Marking 300 chapters took 300 calls, and the agent read every answer. A script is one call, and only what it returns comes back. It’s [Luau](https://luau.org), because it was made to run code from strangers and stops when it’s told to |
| A script only makes a list, and you say yes to it in a terminal | Not every app that speaks MCP can ask you something, and an app may answer for you. A command works with all of them. `approve` is one an agent isn’t offered, so it can’t say yes to itself |
| An agent gets one shelf, chosen by you | Both tool sets and scripts use the [same shelf allowlist](../engine/src/action.rs). File transfers by path and the device-wide remembered list stay outside MCP. Reading choices still follow the same chapter across devices |
| MCP Events, by asking | The program that’s started for one agent has nowhere to push to. Pushing can come with an always-on ferry |
| One small home screen for whoever shares | It says if anything needs you. Only that computer can see it. There’s no dashboard |
| [Maps of every screen](../site/map/map.mjs) are checked against the program | A new action with no place on a map stops the build |
| Ordinary HTTPS first | Works in every browser and on every host |
| AI assistants can find, compare, copy and check | They work in the one folder you gave them. Anything that shares or removes says so, and a program can ask you first |
| Every claim is signed by the ferry that makes it | Without that, a stranger could take a live copy off the list. Only the prototype’s beacon keeps such a list. The program has none |
| Shelves point at other shelves | One new chapter among 200,000 costs 83 KB, not 7.8 MB. Not in the program yet. [A long shelf already splits into parts](../spec/README.md#two-names) |
| `number` is the version. `label` is the chapter | One word was doing two jobs |
| A fix names the first release of its chapter, and only the same key’s counts | A stranger can’t replace your chapter. Places and bookmarks are copied with their old time, from older to newer only, and [`Carry.tla`](../research/proofs/Carry.tla) checks it |
| A comic you changed is yours, and [says whose it was](../spec/README.md#changing-somebody-elses) | A publisher’s name only stays on exactly their pages. It’s the word of whoever changed it, because nobody can prove where a picture came from |
| Community requests, votes and bans belong to a community | [Prototype](communities.md). Each group would have its own rules. The ratings you give in the app are personal |
| Three answers, not five stars: loved, liked, not for me | YouTube found almost every rating was five stars. Netflix got about three times as many ratings with thumbs |
| A copy is checked for faults, not rated for taste | “Two people say page 9 is missing” can be fixed. “3.5 stars” can’t |
| Comments belong to the release, not a web address | In the [community plan](communities.md), one conversation follows the release across sites |
| A site can vouch for its own signed-in people | They keep their normal login, and we never see the user list |
| The word is “library” or “work”. Comics are the example | Nothing we build should only fit comics |
| “Sites go dark. You stay lit.” | It’s about the reader, and it doesn’t tie us to comics |
| Only the visitor can find a lost ferry on the home page | If the light finds them by itself, there’s nothing to do. They stay lit for a week, then a new night starts |
| The home page opens in the dark, and the last ferry sails in | It starts the way the app does. The words are readable from the first moment, so it’s never a loading screen. The whole thing plays once a week, and other visits only light up |
| The streams of light come when you’ve found all five ferries | They used to open the page, and a burst of light nobody asked for is a flash in the face. As a reward they mean something |
| Ferry reads other servers over OPDS | Komga, Kavita, Suwayomi and many more speak it, so one connector does for all of them. It carries no proof, so a comic is only checked and mended once you keep it. A new kind of server is a new connector in our own code. We take none from strangers, and we don’t copy from websites |
| What you keep from a server is private until you share it | Your folder is shared with the people you invited, and somebody else’s server wasn’t meant for them. The choice is written down before the file has its name, so there’s no moment when a guest could see it |
| Only you can connect a server, and its address is asked for like a password | Kavita’s address has your key in it. An agent can look around and keep things, but it gets short names for places, never a link |
| What you ask to keep from a server is written down, then comes by itself | A series can take an hour, so nobody waits at a screen for it. Only what you asked for is written down. What’s here is always looked up in the folder, so a pulled plug costs the comic it was on. A server that shuts you out is left alone until you connect it again or press Resume |
| `ureq` asks those servers | It’s small and waits for its answer, like the rest of the program. It uses the `rustls` we have. `base64` writes a login the way those servers want it, and `rustix`, which was here already, hides what you type at the password prompt. Ferry itself refuses plain `http` outside your home network, and any link to another website |
| There’s one importer, and one list that anything can write | Mihon, MyAnimeList and AniList are readers that fill in [the same lines](../spec/README.md#a-list-from-anywhere) as anybody’s script can. No site is special, and nobody has to wait for us to support theirs |
| A list from elsewhere only ever moves you forward | An old backup can’t undo what you’ve read since, here or on a device that’s off, and what you removed stays removed. Bringing the same list in twice changes nothing |
| A list never decides what’s on your shelf | Two comics can have one name. Ferry asks “Is it this one?”, and only you can say |
| Imported scores stay separate from your own ratings | Lists use points out of 100. Mihon backups can omit the scale, so keep the original number. Notes stay at the source |
| `miniz_oxide` unpacks those lists | It’s Rust all the way down, `flate2` is built on it, and it stops at a size we choose, so a small file can’t fill the memory |
| Every ferry can serve [OPDS](other-apps.md) | Almost every comic app reads it, so nobody needs a plugin from us. It’s a way in and out, not what we’re built on, because it carries no proof. It’s off until you make a password for an app |
| Another app gets a password of its own, and never an invitation | It can’t prove anything over a private line, so what it sends can be read on the way. A password that only opens the catalogue limits what a listener gets, and ending one leaves the rest alone. It can’t copy by fingerprint, see your notes or open your page. Ferry makes it, 16 letters that can’t be guessed, and keeps only a fingerprint of it |
| A wrong password gets the same refusal as a stranger, not a request for one | Asking for a password says that a ferry is here. So an app that waits to be asked before it sends one won’t work. KOReader sends it every time |
| Another app doesn’t see private series unless you say so when you make its password | The network may not be private even if the app is yours |
| `md-5` is used in two places | KOReader can only send the MD5 of a password when it syncs, and Ferry keeps the SHA-256 of that. It also names a book by an MD5 of parts of its file. Neither one protects anything by itself |
| Your place follows you in KOReader through its own sync, KOSync | It’s built in, so there’s no plugin to keep up. It names a file and not a comic, so Ferry writes down which chapter a download was when it hands it over |
| KOReader’s page numbers are worked out again in its own order | It sorts the pages of a CBZ a little differently, so page 5 there can be page 4 here. Going by the number alone would lose your place by a page or more |
| A place for a book that isn’t from here is accepted and dropped | KOReader keeps what was refused, tries it again first, and sends nothing after it until it works. So it’s only refused while a series waits to be looked at again. That ends by itself, and then the same place is taken |
| An app can finish a chapter, and can’t make it unread | Going back a few pages isn’t a wish to undo that |
| A chapter is offered for download only if it’s one CBZ | That file is already what the app wants. Anything else is shown a page at a time, and packing it each time would make a file nobody has checked |
| Docs are printed from the code’s own description, and every example runs in the build | Docs that can’t go out of date |
| Apache 2.0 | Free for anyone to use, change and build on |
| Read comics inside their CBZ | Unpacking 300 GB would need another 300 GB. Sharing and checking never change your files |
| Leave 2 GB free, and refuse before starting | A full disk halfway through is the worst time to find out |
| Sharing is on by default, for things you’ve kept | It’s what keeps everything alive. Explain it at first run with a switch. Private items stay private. Habit and shutdown trials do not delay this default. Strangers must never see a home address. No new stranger access until Owen reviews the measurements. It goes to people you invited, or to anybody if you make the shelf public. **Not built yet:** today nothing is shared until you run `ferry share` |
| Whoever starts a community keeps it on their own computer | Nobody has to run a service or trust one, and ferries already have a [private line](../spec/README.md) to talk on. When that computer is off, comments wait. See [communities](communities.md#start-a-community) |
| Communities start invite-only | One person lets in people they know, so there’s no spam, no strangers’ words to check and no list of communities to run. Opening one up needs reports and a queue first |
| A link to a community is for one writer, the first to use it | A link that leaks later is no use to anybody, and removing somebody ends exactly one way in |
| Talk came before payment | People need a reason to gather before they’d pay, and a mistake with a comment costs nobody money |
| Communities start with Lively and choose their own moderation filters | First comments appear immediately unless the community changes its rules. Planned controls let communities choose, order, remove and replace filters, including their own text scanner. See [community rules](communities.md). |
| `ferry update` only runs when you ask, and a running ferry takes over from itself | A program that changes by itself has to be trusted twice. Nothing needs starting again, so asking costs one line |
| Computers serve, phones post | Phones aren’t allowed to wait in the background for strangers. They can send pages to something that’s always on |
| A website is one client of many | Say “source” for where something comes from. Anything can be one |
| Two channels, edge and release, both from `main` | [A release is an edge build people have already used](releases.md) |
| [One row for each chapter, with editions inside it](readers.md#when-several-people-make-the-same-chapter) | Two groups making the same chapter is normal. Listing both as chapters makes a series look twice as long and loses your place |
| [Files, signed lists and what’s here make everything](../spec/README.md#two-names). Series and chapters are only names | Nobody owns “Chapter 5”, so nobody signs it. New kinds of work need new file types, not new lists |
| [Stop at any byte, and carry on from any copy](../spec/README.md#stopping-and-carrying-on) | Ordinary `Range` requests do it, so the format needs nothing new. Pausing is a choice on your own device, and nobody else is told |
| Copy from everybody who listed it, at once | Each is asked for different pages, and whoever is quickest sends the most. They can see which chapters you’re copying. Nobody else is asked, even if they might have it by now, because that would tell them what you read. If you follow them, you hear when they do |
| [Our look, your device’s habits](../DESIGN.md) | Colours, lettering and marks are the same everywhere. Going back, scrolling and sharing work the way your device does |
| [The line is you. The lamp is other people. The picture is your copy](../DESIGN.md#three-marks) | Each mark has one job, so they can sit on the same cover and never be confused |
| [A cover always opens. Pause is its own button](../DESIGN.md#what-a-tap-does) | You can read what’s already here while the rest arrives. If a tap could mean two things, people would be afraid to press |
| Commissioner for all our lettering | Atkinson Hyperlegible has no Cyrillic or Greek and 12 of the 64 Vietnamese letters we checked. Ferry carries translations, so names have to look right in them |
| Nothing moves unless something happened | A page left, a page arrived, or you finished. Movement that means nothing gets ignored, and then so does the rest |
| The app opens with a lamp, a boat and your own covers sailing in. Once | [It’s a welcome, so it’s for the first time](../site/first/first.js). After that the lamp takes its place in under a second |
| Your own folder is private. Only things that were already shared get passed on | A folder can hold anything, so sharing it is always your choice |
| Search looks in your own library, then the people you follow, then communities you joined | Their signed lists are already on your device, so nobody learns what you typed. Asking a community to look further is a button |
| Search uses letters, not a model | Any part of a name, in any language, and slips of the finger. On 20,000 comics it takes [a few thousandths of a second](../research/search.txt), about the same as on 2,000. The same words always find the same things, with nothing to download |
| Every key is two: ML-DSA-65 and Ed25519, and both have to agree | A library should outlive the maths it was signed with. [RFC 10073 joins them](../spec/README.md#signed-lists), so we didn’t invent that. It adds 7 KB to each list. It also makes `ml-dsa` the seventh library the core trusts |
| [A name stands for sixteen keys, all chosen when it’s made](../spec/README.md#replacing-a-key) | A stolen or lost key can be replaced and nobody has to follow you to a new name. Someone with an old key can’t tell a second history, so nobody has to watch for one. It made the core about 70 lines longer, so its limit went from 1,500 to 1,600 |
| Your spare code goes to a file, and never to the screen, a log or an agent | Whoever sees it can be you for ever. It’s made without asking, so it doesn’t get in a new person’s way, and it waits on this computer until you move it |
| `ferry pack` makes a `.ferry` file for a whole shelf, and one chapter stays a CBZ with the seal | A CBZ opens in every reader. A `.ferry` is an ordinary ZIP too, so the comics come out with any unzip tool |
| Before publishing a backup, Ferry syncs it and reads every file back to check its SHA-256 digest | For plain packs of at least 8 MiB with multiple files, up to four readers can share the work if writing through sync reached 400 MiB/s. This speed estimate also requires a local nonremovable volume on macOS or a physical nonrotating device on Linux. Compressed packs, single files and unknown or slower storage use one reader. A failed check discards the temporary pack. |
| A pack never holds your key, your devices or what you removed, and unpacking keeps existing files and imports reading progress, bookmarks, piles, preferences and shelf settings | Then a pack from a stranger can’t be you, listen in, delete anything or bring a program along |
| [Lepton](https://github.com/microsoft/lepton_jpeg_rust) makes the pages in a pack smaller, and not JPEG XL | On 24 real pages Lepton saved 19.4% and JPEG XL 19.0%, and both gave back every byte. Lepton forbids `unsafe` and adds about 0.6 MB to a program. The JPEG XL library has 2,000 uses of it and adds 4 MB. We’d look again to *show* JPEG XL pages |
| A pack leaves tightly zipped CBZs, PNG, WebP and AVIF the size they are | [preflate](https://github.com/microsoft/preflate-rs) can undo a zip exactly. It took 18% off ten zipped JPEG pages, but it brings five more libraries and adds about 0.2 MB. Seven of eight PNGs came out bigger. WebP and AVIF are already small. A pack names how each file is stored, so we can add this later and old packs still open |
| The phone app has no spare code and no daily limit | It only talks to your own devices, so nobody follows its name and nothing it sends needs limiting. A lost phone gets everything back from your other devices. Both arrive with whatever first lets it publish or share |
| A paired device asks before it joins somebody else’s | It can only share one secret, so joining used to drop the others without a word. Now it names them first, and the link still works after |
| [Your devices are the account](../spec/README.md#your-own-devices). They share one secret, and nobody signs in | There’s no server to trust or keep alive, and nothing to be locked out of while you have one of them. A device joins with a link that works once, or its QR code. The link starts with `ferry://`, because a browser would send `http://` in the open. A phone fills it in and waits for you to press Pair, because a stranger could have made it |
| What you did is a flat set of facts, and for each one the latest wins | Every device can tell every other in any order and they agree. Taking something back is a fact too, so it sticks. [TLA+](../research/proofs/Sync.tla) checks three devices, one fact and up to three edits. [Lean](../research/proofs/Sync.lean) proves that merging the same records in any order gives the same result when ties are ordered alike |
| [A chapter is its signed list. Its pages are here, on their way, or waiting to be opened](../spec/README.md#the-same-library) | One shelf holds all three, so a phone can show a library that wouldn’t fit on it. Finding, ordering, bookmarks and your place never needed the pages. It also removed a second way of reading that only half-arrived chapters used |
| Reading in a browser on your own computer counts as reading in Ferry | It used to stay in that browser, so your phone never heard. Only our own page may say where you are, and only from that computer. A website that’s open there can’t. Anybody else’s place stays in their own browser |
| The link to your own page has a secret in it, and calling from the same computer proves nothing | A tunnel, a web server or another account on the computer calls from there too, and used to be shown everything. A cookie wouldn’t do, because every program on `localhost` is sent it. The link stays the same, so you can bookmark it. An agent that shares for you sees it, and it already has everything that page shows. The link says `127.0.0.1`, because another account could wait at the other `localhost` and be handed the secret. A program running as you can still read the file, just as it can read your comics. And while Ferry isn’t running, another account could wait at its port for your bookmark |
| If another of your devices was somewhere else in a chapter, you’re told once: “Tablet was on page 30” | Your place is always the latest one, and nobody has to choose. But the latest isn’t always the one you meant. Each device keeps one small fact about where it is, however much you read |
| Any folder can carry notes between your devices, and iCloud is only one of them | It works on every kind of device and needs no account with us. It also needs no paid Apple account, because iOS lets an app keep a folder you chose |
| To make room, a device says it doesn’t have a chapter before it asks who does | If several let go of the same chapter at once, [one of them still has it](../research/proofs/Room.tla), as long as each has its own folder. Two that use one folder leave their numbers in it, and then neither lets go. An old number still counts against its own device, because that one may only have been off. A device with an older Ferry can’t tell, so nobody says yes until it hasn’t been heard of for 30 days. That one can still let go by mistake if it was off for longer, or only just went back to an older Ferry, and nobody has heard yet. All this keeps some chapters that could have gone, and we’d rather have that. The one that’s asked looks at its disk first, because the drive may be away. It only counts a finished chapter, because the pages it keeps for a cover, or while one arrives, can be thrown away. Only your own devices count, because anybody else can go dark. A file you added yourself is never deleted, because it may be the only one. Neither is one you added something to |
| What you chose is kept beside the index: pause, the daily limit, which websites may read it, the shelf’s name | The index is thrown away whenever a new version wants another shape. They used to go with it, so an update could have started sharing again after you paused it. Old indexes are deleted once nothing has used them for a month |
| Removing something from all your devices can be undone for 30 days, on any of them | A slip shouldn’t cost you a series. Each device keeps its own files until it has been on for 30 days, so [a clock that jumps, or a device that was off for a year, can’t hurry it or bring something back](../research/proofs/Gone.tla). An undo that reaches a device after its 30 days is too late there |
| What you put in a folder you’re sharing goes out by itself | Sharing means the folder, not what was in it when you started. `ferry share` says so. It goes to people you invited, or to anybody if the shelf is public. A comic you’d rather keep to yourself belongs in another folder, or `ferry private` keeps its series back |
| A file you put back yourself counts as an undo | You clearly want it, and the other choice is a file that keeps vanishing |
| Notes between your devices are closed with AES-256-GCM-SIV | It’s a standard, and `aws-lc-rs` was already here for private lines. The same facts always make the same note, so “is anything new?” is one small question. Quantum computers don’t break it |
| [You can remember something that isn’t here](../spec/README.md#what-you-remember), and a name alone never decides that a series is it | A list of what you’ve read is worth having without the files, and it’s what other apps can hand over. The same name can be another comic, so it says “maybe” and you decide. A file that carries the same AniList or MyAnimeList number as your list is linked by that number, as [other trackers do](https://github.com/mihonapp/mihon). Once you have, [your other devices find it by its chapters](../research/proofs/Entry.tla), whatever the folder is called there |
| [Your place belongs to the title](../spec/README.md#what-you-remember), and not to a file or a server | So you can start on a server, go on in your own files and change either one. Both records stay and only the link between them is written down, so a wrong link comes off without losing anything. Merging them into one couldn’t be [taken back](https://arxiv.org/abs/2612.15556) |
| [A pile](../spec/README.md#piles) says where each comic is, not what order they’re all in | Two devices can both move things while apart and neither loses anything. Whether a comic is in the pile is a fact of its own, or [moving one would put back what you took off](../research/proofs/Pile.tla) on another device |
| [What you’ve read is split into pieces](../spec/README.md#your-own-devices), each with its own print | Devices that differ only read the pieces that differ. After one change among 20,000, two devices read 66 KB between them, not 2 MB, and gave 120 bytes. [Rateless set reconciliation](https://arxiv.org/abs/2402.02668) would send even less, but both sides have to be there to answer, and a folder can’t |
| [A long shelf is cut into parts](../spec/README.md#two-names), and the cuts depend on what’s in it | One new chapter on a shelf of 10,000 sends 74 KB, not 1.75 MB. Cutting after every so many entries would move every later cut. Everybody keeps the parts they have, so asking about a shelf that didn’t change is one notice |
| Every list says which version of the format it’s in | A reader refuses one it doesn’t know, before looking at anything else. New fields don’t need a new version, because readers ignore what they don’t know |
| [Ferries talk over TLS 1.3 with one way to agree on a key](../spec/README.md#private-lines): X25519 and ML-KEM-768 together | It’s a standard, and so is the way we tie it to the ferry’s own key. With nothing weaker allowed, nobody can talk two ferries down to it. It costs about a fifth of the speed when both are on one Mac, which no home connection would notice |
| `rustls` with `aws-lc-rs` for those lines | Both are used everywhere, and parts of the second are proved. `graviola` is smaller and proved further, but it needs newer processors than a Raspberry Pi 4 or a cheap NAS has. The core doesn’t carry either |
| [Nobody gets in without an invitation](../spec/README.md#who-may-come-in), and each person has their own | Anybody who could reach a ferry used to be able to list it. One link for everybody can’t be ended for one of them. A stranger gets the same refusal whatever they ask, so they don’t even learn whose ferry it is. A shelf can still be public, once its owner has read what that shows |
| Typing eight digits pairs a device, as well as scanning the link | A laptop may have no camera, and a link is long. [CPace](../spec/README.md#pairing-by-a-typed-code) lets both check a short code without sending it, so whoever listens learns nothing, and whoever pretends gets one guess at a time. The digits also say where to look, so nothing is announced on the network. It’s a draft standard, checked against its own examples. It brings `curve25519-dalek`, which our signatures already used |
| The guest proves it before the ferry says who it is | Whoever speaks first gives something away. The proof only fits one line to one ferry, so a stranger who picks up instead learns nothing they can use |
| A plain file server’s link says `?plain` | A folder on a web host is still enough to take part. A ferry never falls back to it or suggests it, because then somebody in the way could make that happen |
| Browsers check ML-DSA with [15 KB of our own Rust](../prototype/mldsa/src/lib.rs) | Chrome 153 and Safari on macOS 27 don’t have it. Node does, from OpenSSL, so our tests sign with one and check with the other |
| Two names make the whole protocol: a print for bytes that never change, and a key for the newest thing somebody signed | [It was four kinds of address and three kinds of thing](../spec/README.md#two-names). A shelf had its own address and could be any size, so asking “anything new?” meant fetching all of it. Now that’s one small notice |
| [A release lists `files`](../spec/README.md#two-names), each with a type, not `pages` | A novel, a recording and a film have none. “Page” is a word for the reader. It was free to change before anybody published, and never would be again |
| A release says who made it, its language, volume and which way it reads | Copies used to lose all of that. Only [these few things](../spec/format.json) are passed on, never the rest of your `ComicInfo.xml`, because your own notes may be in there. A copy gets one too, so other comic apps know as well |
| Who to ask for what is decided in the core, with no clock and no network in it | So the exact code that runs on a phone also runs against thousands of made-up networks. The first run found a dock being given up on that had pages nobody else had |
| [Each ferry fetches pages in an order of its own](../core/laws/spread.rs), and sends two at a time while others wait their turn. [More go once that shows it isn’t its own line that’s slow](../core/laws/turns.rs) | With 31 people starting at once, sharing used to take as long as if nobody shared: 28 times the shortest time possible. Now it’s about twice. But two friends on slow lines leave most of a quick one empty, and only letting more in for a moment tells the two apart. It made the core about 250 lines longer, so its limit went from 1,700 to 1,950 |
| The program is checked against its model on every change | [It copies chapters while everything goes wrong](../research/proofs/trace/check.sh), and the model has to be able to do the same. A model nobody compares with the program can be right about something else |
| Each owner says which websites may read their ferry, and it starts with none | [It’s their computer](fitting-in.md#i-make-an-app-or-a-server). A site you let in still can’t see what you’ve read, even when it’s open on the same computer |
| On a Mac, [the window is the shape of the page](../DESIGN.md#just-the-page) until you say otherwise | A comic is taller than a window, so most of a window was empty. It asks for the first three books, and one press gives you the whole window |
| No comics included, and no scrapers | You choose who to follow |
| [Reading stats](privacy.md#reading-stats) are off until you start them, and stay on the device unless you save them as text | They’re for you. We turned down [analytics](#no), which are for somebody else. When somebody reads says more about them than what they read, so these aren’t synced, put in an export or open to an agent. The only copy is a file you ask for. Two devices each have their own |
| Ten minutes on one page is the most that counts | A page with a lot of words takes a few minutes. Past ten, nobody can tell a slow reader from an empty chair, so none of that stretch counts, rather than a guess at part of it |
| Days that weren’t counted are said, not filled in | There’s no average, streak or goal. They’d be wrong after a pause, and they turn reading into a score |
| Forgetting reading stats asks first, and has no Undo | Everything else you take away can come back. Here, keeping a copy for Undo would mean it wasn’t forgotten |
| Forgetting all reading stats covers every folder on the device | A folder that was moved is a new shelf to Ferry, so nothing else could reach what was counted before |
| A chapter finished on both sides of midnight is finished once | Going back to the last page after twelve isn’t reading it again. So a chapter you do read again the very next day isn’t counted twice either |

## No

| Turned down | Why |
|---|---|
| ML-DSA alone | It’s new, and both libraries we looked at had bugs in it this year. Ed25519 costs 96 more bytes |
| Passkeys as the root of who you are | They belong to a web address, so we’d have to keep one alive for ever |
| [A tree of fingerprints inside big files](../spec/README.md#stopping-and-carrying-on), as BitTorrent v2 has | A plain list of them does the same job with a request we already have. Nothing Ferry opens yet is big enough to need either |
| Blockchain or coins | A signed list already shows who published what |
| Postgres or a data warehouse | Nothing here needs a shared database |
| DuckDB, ClickHouse or Parquet in place of SQLite | They’re for reading a few columns of very many rows, and Ferry looks up a few rows at a time. DuckDB is fine for reading a simulator’s results on our own computers. It doesn’t ship |
| Asking a server for just the part of a list you need | It’s quick, and it shows the server what you searched for. A list is fetched whole and searched on your own device |
| Analytics | [Nobody else needs to know what you read](privacy.md), and that includes us |
| Our own picture format | Nobody else could open it |
| Hiding a feature a shop refused behind a switch we can turn on later | Apple doesn’t allow it, and people couldn’t trust what they installed. That shop’s copy is [built without it](communities.md#the-order) |
| Encrypting early chapters | Whoever paid can open one, so whoever paid can leak one. It would only add a way to lose a book you bought. [They sit on a shelf of their own](communities.md#paying-and-early-chapters) |
| A limit on devices | We’d have to track them, and a changed app could lie |
| Our own encryption | Mistakes don’t show up in tests |
| Picture matching or similarity search | Fingerprints find exact copies. A re-saved page is placed by its neighbours, and you confirm |
| A trained model for finding panels | The good ones are big, or come from pages we can’t check the rights to. [Looking for the gaps](../research/panels/README.md) is small, and when it isn’t sure it shows the whole page |
| IPFS, libp2p, WebRTC | More to run than this needs |
| React, Next.js | The browser already does the work |
| WebAssembly for checking pages | The browser’s own SHA-256 took 0.33 ms for a 500 KB page. A WebAssembly one took 2.17 ms, measured in Node on one Mac. We’d use it only for something browsers can’t do |
| Points or payment for keeping copies | Keeping a shelf should be reason enough |
| One score for a person or a comic across every community | Fake accounts are free, so the number would mean nothing |
| Scripts in a theme, a comic, a list, or from anybody else | A theme is only data, so opening a stranger’s is harmless. A script wouldn’t be. [An agent you started can run one](../ferry/README.md#many-things-in-one-script), because it already acts for you, and even that one can’t change anything until you say yes |
| ACP, the protocol between editors and agents | It’s for programs that are agents. Ferry is something agents use, and that’s MCP |
| A general backup tool | Copying to another dock already is a backup. Other tools do the rest well |
| Splitting drawings into layers for you | That’s a drawing tool’s job. Ferry carries the finished layers |

## Still deciding

| Question | Leaning towards |
|---|---|
| How do we point inside a release? | [One “place”](../spec/README.md#two-names) for bookmarks, comments, links and where you were: which file, then how far into it |
| How do we know two releases are the same work? | A community signs “these are the same”, and you choose whose word to take. Names and spellings won’t do it |
| How do requests travel between communities? | Each shares signed totals, shown side by side. They’re never added up, because one person can be in many |
| How do people say a publisher’s name? | A web address that points at their key, remembered after the first visit |
| What if a dock hides a newer release? | Ask several places, and show when it was last checked |
| Which logo? | The lantern with the boat inside where there’s room, and the boat alone where it’s small. The boat is in use for now. [Every option is kept](../brand/README.md#still-choosing) |
| Should a source announce what it ships? | Yes, on its signed shelf, like an app asking for permissions. Ferry turns down anything else before fetching it, and asks you if the list grows. A comic source that suddenly ships programs has probably been taken over |
| Can a source ask you to share first? | Yes, as a choice for each source, proved by receipts. [Never part of the format](clients.md#can-a-source-ask-you-to-share) |
| Which web address? | `lastferry.page`. It fits every kind of work, where `.dev` says it’s only for developers |
