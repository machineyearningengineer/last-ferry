// The paper reads its tables, measurements and evidence references from the repository.
// typst compile --root . --ignore-system-fonts --creation-timestamp 0 paper/last-ferry.typ paper/last-ferry.pdf
#let claims = json("claims.json")
#let results = json("results.json")
#let spread = json("spread.json")
#let format = json("../spec/format.json")
#let ink = rgb("#141b3c")
#let lamp = rgb("#c98a1b")
#let soft = rgb("#eef0f6")
#let line-colour = rgb("#b9bfd2")

#set document(title: "Last Ferry: a library anybody can carry", author: "The Last Ferry project")
#set page(paper: "a4", margin: (x: 32mm, y: 30mm), numbering: "1")
#set text(font: "Libertinus Serif", size: 10.5pt, fill: ink, lang: "en", region: "gb")
#set par(justify: true, leading: 0.68em, spacing: 1.05em)
#set heading(numbering: "1.1")
#show heading.where(level: 1): it => block(above: 2em, below: 0.9em, text(15pt, it))
#show heading.where(level: 2): it => block(above: 1.5em, below: 0.7em, text(11.5pt, it))
#show raw: set text(font: "DejaVu Sans Mono", size: 0.82em)
#show link: set text(fill: rgb("#2b4a9b"))
#set table(stroke: (x, y) => (bottom: 0.5pt + line-colour), inset: (x: 5pt, y: 5pt), align: left)
#show table: set par(justify: false)
#show table: set text(9.2pt)
#set figure(gap: 1em)
#show figure.caption: it => block(width: 88%, text(9pt, it))

// A claim points at its line in the last table. A claim that isn't there stops the paper being made.
#let sure(id) = {
  let n = claims.position(c => c.id == id)
  assert(n != none, message: "no proof for " + id)
  link(label("claim-" + id), text(8.5pt, fill: lamp.darken(20%))[~⟨#(n + 1)⟩])
}
#let seconds(ms) = str(calc.round(ms / 1000, digits: 1)) + " s"

#align(center)[
  #v(8mm)
  #text(23pt, weight: "bold")[Last Ferry]
  #v(-2mm)
  #text(13pt, style: "italic")[A library anybody can carry]
  #v(2mm)
  #text(9.5pt)[The Last Ferry project · A proposal, first draft · Apache 2.0]
  #v(6mm)
]

#pad(x: 9mm)[
  #set text(9.8pt)
  *What we optimise, in this order*
  + Pages are always real.
  + Copies outlive their source.
  + Chapters open fast.
  + As few people as possible learn what you read.
  #v(2mm)
  *In short.* When a site closes, what it held goes with it, even if thousands of people had read it that week. We propose a small way of publishing where any reader’s copy is as good as the original, and can prove it. Everything has one of two names: the fingerprint of some bytes, which never change, or a key, which leads to the newest thing somebody signed. That’s enough to publish, follow, copy and repair from anybody who’ll answer you, including people you’ve no reason to trust. A plain folder on any web host can take part. We say what we’ve proved, what we’ve only tested, and what we haven’t done.
]
#v(3mm)

= The problem

A quarter of the web pages that existed at some point between 2013 and 2023 had gone by October 2023, and so had 38% of the ones from 2013 #cite(<pew>). Comics, novels and recordings made by small groups are lost the same way. One person pays for a server, and one day they stop.

The copies are usually still out there. Readers have them on phones and disks. They’re no use to anybody else, for three reasons:

+ *Nobody can tell if a copy is real.* A file from a stranger might be changed, cut short or harmful.
+ *Nobody can find them.* The address people know is the one that’s gone.
+ *Handing them on is work.* Somebody has to collect everything, host it and tell people.

We want five things for the people who keep those copies. A library should be theirs without us. A series should outlive whoever first shared it. Any home should be able to pass it on. People should be able to keep a series going together. And none of it should need explaining. @next says how far we are from each.

Last Ferry is about the first two reasons, so that the third can happen by itself. The publisher signs a list of what they made. After that it doesn’t matter where the pages come from, because each one can be checked against the list.

= Two names <names>

#figure(
  table(
    columns: (auto, 1fr, auto, auto),
    table.header[*Name*][*What it is*][*Changes?*][*Ask for it with*],
    [*Print*], [The SHA-256 of some bytes], [Never], [`GET /f/PRINT`],
    [*Key*], [The SHA-256 of somebody’s public key. It leads to the newest thing they’ve signed], [When they sign something newer], [`GET /by/KEY.json`],
  ),
  caption: [The whole protocol.],
) <two>

A _print_ names bytes. If you know the print, you can take the bytes from anyone, because you can check them yourself. If they’re wrong, throw them away.

A _key_ names somebody. What it leads to is called a _notice_: a signed line of under #(format.lists.latest.most / 1024) KB that says “the newest list I’ve signed is this print, and it’s number 7”. It’s the only file that ever changes.

Everything else is a _list_ of prints. A _release_ lists files, in order. For a comic they’re its pages. A _shelf_ lists releases. Both are signed, and both are named by their own print, so they can be kept for ever and passed on by anybody.

#let step(title, name, body, colour: soft) = box(width: 100%, height: 17mm, inset: 7pt, radius: 3pt, fill: colour, stroke: 0.5pt + line-colour)[
  #set par(justify: false, leading: 0.5em)
  #set align(left)
  #set text(8.6pt)
  *#title* #h(1fr) #text(7pt)[#raw(name)] \ #body]
#figure(
  grid(
    columns: (1fr, 5mm, 1fr, 5mm, 1fr, 5mm, 1fr), align: horizon,
    step("Notice", "by/Ab3x…", [Newest is `3b7e…`\ Number 7], colour: rgb("#fbf0d9")), align(center)[→],
    step("Shelf", "f/3b7e…", [Low Tide `9c1f…`\ Blue Hour `d20a…`]), align(center)[→],
    step("Release", "f/9c1f…", [Page 1 `a604…`\ Page 2 `77b0…`]), align(center)[→],
    step("Page", "f/a604…", [An ordinary picture]),
  ),
  kind: image,
  caption: [From a key to a picture. Only the first box ever changes. Each arrow is a print, so each step proves the next.],
) <chain>

== Keys that have to last <last>

A library should outlive the maths it was signed with. A big enough quantum computer could forge most signatures in use today, and a forged signature on an old book is as bad as one on a new book. So every key is two keys, and every signature is two signatures: ML-DSA-65, which was designed for that day #cite(<fips204>), and Ed25519, which people have been attacking for longer. Both have to agree, so a forger has to break both. #sure("quantum") We join them exactly as a published standard says #cite(<composite>).

Keys get lost and stolen too, and a library should outlive those as well. So your name isn’t one key. It’s a print that stands for sixteen of them, in order, all chosen when the name is made. A signed list shows which one it used and enough prints to work back to the name. To replace a key you start using the next one, and it costs 32 bytes. A notice signed with a later key always beats one signed with an earlier key, whatever its number. So whoever stole the old key can’t undo the change, or stand in its way by signing the highest number there is. #sure("replaced")

Naming the next key in advance is KERI’s idea #cite(<keri>). There, each key names only the one after it. An old key, stolen later, can then sign a second history, and witnesses have to notice. We fix all sixteen at the start, so there’s only one history to tell and nobody has to watch. The price is that a name runs out, and that one spare code makes all of its keys. Whoever has the code is you. It should be somewhere your computer isn’t.

Prints don’t change. No known quantum attack gets close to making a second file with the same SHA-256.

It costs about 7 KB on every signed list, because the full key and both signatures travel with it. No browser we tried has ML-DSA yet, so a web page also carries 15 KB of code for it, once.

== A line nobody else can hear

Two ferries talk over TLS 1.3 and allow one way to agree on a key, X25519 and ML-KEM-768 together #cite(<hybridtls>). There’s nothing weaker to be talked down to, so no known attack, today’s or a quantum computer’s, opens what somebody records now. #sure("private")

TLS usually trusts a certificate to say who answered, and nobody gives those to homes. So the ferry signs something only the two ends of this line know #cite(<binding>), with the same key that’s in the link. Somebody in the middle would have two lines, and the signature fits neither. #sure("middle")

The ferry doesn’t speak first, though, because even its name would tell a stranger whose it is. A shelf lets in nobody until its owner invites them, and each person gets a link with a secret of their own. The guest shows it first, mixed with what only the two ends of this line know, so the secret is never sent and what’s sent fits no other line. Everybody else hears the same refusal to everything. An invitation can be ended, and that works on lines that are already open. #sure("invited") An owner can also make a shelf public, and then it answers anybody.

A folder on a plain web host can’t do this. Its link says so, and then anybody on the way can see what you ask for. They still can’t change it. A ferry never asks one about something that came over a private line.

== Why not fewer?

With prints alone, you could prove a page but never hear about a new one. With keys alone, every page would need its own signature, and only the publisher could make a copy that counts. You need something fixed to check against, and something that moves to follow.

We began with four kinds of address. A shelf had its own, and could be any size, so asking “is there anything new?” meant fetching all of it. Pointing at it with a notice means that question costs the same for ten works or a million. When the answer is yes, a long shelf comes in parts with a print each, and you only fetch the parts you don’t have. With 10,000 chapters on it, one more sends 74 KB instead of 1.75 MB. #sure("parts")

== One shortcut

A ferry can also answer `GET /have/PRINT`: which pages of a release it has, one bit for each. It saves asking for pages one at a time. It isn’t signed and nothing depends on it, because asking for a page settles the matter. A ferry only answers people it lets in, like every other question about what it has. A plain web host can’t answer it, and works anyway.

== What isn’t in the format

“Chapter 5” isn’t signed by anyone, because nobody owns the name. It’s a label on a shelf, and different shelves can disagree. Pausing isn’t in it either. It’s a choice on your own device, and other ferries only see that you stopped asking.

= Getting a copy

A copy is a jigsaw. The signed list is the picture on the box. It says how many pieces there are, and where each one goes. A piece from anybody either fits or it doesn’t.

#let ann = rgb("#2c3a78")
#let ben = rgb("#7f8fc4")
#let cat = lamp
#let piece(n, ..who) = box(width: 9mm, height: 13mm, radius: 1.5pt, clip: true, stroke: 0.5pt + line-colour, {
  let all = who.pos()
  for (i, c) in all.enumerate() { place(top, dy: i * 13mm / all.len(), rect(width: 100%, height: 13mm / all.len(), fill: c)) }
  place(center + horizon, text(8pt, fill: if all.at(0) == white { ink } else { white }, str(n)))
})
#let who(c, name) = box(baseline: 1pt, square(size: 7pt, fill: c, radius: 1pt, stroke: 0.5pt + line-colour)) + [ #name]
#figure(
  stack(spacing: 3mm,
    grid(columns: 12, gutter: 1.6mm, ..(
      (ann,), (cat,), (ann,), (ben,), (cat,), (ann, ben), (ben,), (ben,), (cat,), (ann,), (white,), (white,),
    ).enumerate(start: 1).map(((n, c)) => piece(n, ..c))),
    text(9pt)[#who(ann, "from Ann") #h(5mm) #who(ben, "from Ben") #h(5mm) #who(cat, "from Cat") #h(5mm) #who(white, "still to come")],
  ),
  kind: image,
  caption: [A chapter arriving from three people. Ann left halfway through page 6, and Ben sent the rest. Once a page has been checked, who sent it is forgotten.],
)

So nothing has to remember how the copy was put together. The state of a copy is just the list, compared with what’s on the disk:

#figure(
  table(
    columns: (auto, 1fr),
    table.header[*State*][*How we know*],
    [Arriving], [Some pages are here, and it’s in the queue],
    [Paused], [The same, and you said stop],
    [Whole], [Every page is here, in one file, and each was read back and checked],
    [Damaged], [A page was here, and its fingerprint is wrong now],
  ),
  caption: [The states of a copy. None is stored as a word that could be wrong. Each is counted from the files.],
)

That gives us three things without any more machinery:

- *The order doesn’t matter,* or who sent what, or how often. #sure("any-order")
- *What’s kept is what was published.* #sure("only-real")
- *You can stop at any byte.* Bytes are written down as they arrive. Every copy has the same bytes in the same places, so the next ferry can carry on from where the last one stopped. #sure("any-byte")

A chapter always ends, because its list is fixed. A series can go on for ever, because each chapter is one more list.

== Who to ask for what

When several ferries list the same release, we ask all of them at once, for different pages. These are the rules, and the whole of them fits in about 200 lines with no clock and no network inside:

+ Ask only ferries whose shelf listed the release. Asking tells them what you’re after, and whoever listed it could already guess. #sure("asked-listed")
+ Ask each of those what it has, and again every few seconds. Somebody whose copy is damaged or half gone says so.
+ Give each page to one ferry: whoever should get it here soonest, counting what they’re already sending. #sure("asked-once")
+ Start with the page being read and the one after it, or just the cover when nobody’s reading. Then fetch the pages with the fewest copies, as BitTorrent does #cite(<rarest>). #sure("rarest") Everybody breaks ties in an order of their own, or they’d all ask for the same page and have nothing to swap.
+ If somebody free would be much quicker, let them send the rest of the page. #sure("handover")
+ If nothing came, leave that ferry alone for a quarter of a second, then twice as long each time. After four in a row, stop asking it for this release.
+ If a whole page came from one ferry and it’s wrong, stop asking it at once. #sure("liars")

The last rule has a trap in it. Suppose a liar sends the first half of a page and hangs up, and an honest ferry sends the rest. The page is wrong, and the honest one sent the last byte. So a page made of two people’s halves is thrown away and fetched again from one of them before anybody is blamed. #sure("fair-blame")

== Hearing what’s new

A notice has a number that only goes up. Once you’ve seen number 7, a notice with number 6 is refused, because somebody is showing you an old shelf. Two different notices numbered 7 and signed with one key mean it was stolen, and neither is believed. #sure("never-back")

== Your own devices <devices>

You read on a phone, a tablet and a computer. None of them should be in charge, and none of them should need an account.

So the devices share a secret, and it makes one more name that only they know. Under it is a note that holds everything you did, closed with a key made from the same secret. #sure("notes") It’s a shelf and a notice again, with one difference: any of your devices can sign it. A device joins with a link that works once, over a private line.

What you did is a flat set of small facts: this page of this chapter, at this time. For each one the latest wins, and taking something back is a fact like any other. Merging is then so simple that the order, the repeats and the route can’t matter. #sure("devices") Clocks are often wrong, so a new fact is always given a later time than anything the device has seen. That’s the simplest form of a hybrid clock #cite(<hlc>). Its authors show that this form can run ahead of real time in a busy database. A person turning pages isn’t one.

The cipher always turns the same facts into the same bytes, which is safe with the one we use #cite(<siv>). So devices that agree have notes with the same print, and “is there anything new?” costs one notice. A long note is split into as many as 256 pieces with a print each, so devices that differ only read the pieces that differ. After one change among 20,000 facts, two of them read 66 KB between them instead of 2 MB. If two devices are never on together, any folder that something else carries will do.

== The same library on all of them

A shelf is a signed list of signed lists, so a small device can hold a big library without its pages. It fetches the lists and puts every chapter in its place. The pages come when you open one. #sure("listed")

Making room is the dangerous part. A phone wants to delete a chapter because the computer still has it. If the computer is deciding the same thing at the same moment, both hear yes and the chapter is gone. git-annex checks other copies before it drops one too, and has them lock theirs #cite(<annex>). We don’t need a lock. *A device first says it doesn’t have the chapter, and only then asks who does.* Suppose every device in a circle let go because the next one still had it. Each must have asked before the next one spoke up, and spoken up before it asked. Follow that round the circle and somebody asked before they asked. So it can’t happen, for any number of devices. #sure("one-left") Two that ask at the same moment may both be told no, and then both keep it. All of this is about devices that each have their own folder. Two that use one folder have one copy between them, so each leaves its number there, and one that finds another’s keeps the chapter.

Removing something everywhere is the opposite wish, and it’s one more fact. Every device that hears it hides its files, and deletes them once it has been on for thirty days. *The files go in the end. The fact never does.* A device that was off for a year still has the chapter and still offers it to the others, and only that fact stops them from taking it back. #sure("gone") Until the days are over, taking the fact back brings the files back.

= When things go wrong

#show figure.where(kind: table): set block(breakable: true)
#figure(
  table(
    columns: (1fr, 1.7fr),
    table.header[*What happens*][*What Ferry does*],
    [The line drops], [Carries on from the same byte, from anybody],
    [The program is killed, or the power goes], [Counts what’s on the disk and carries on],
    [The site closes], [Anybody with a copy who’ll answer you can send it. Today that’s people who invited you, public shelves and public docks. If nobody has all of it, but together they do, that’s enough #sure("one-enough")],
    [A page rots on your disk], [Its fingerprint is wrong, so it’s fetched again],
    [Somebody sends the wrong bytes], [Throws them away and stops asking them],
    [Somebody says they have it and doesn’t], [Asks somebody else],
    [Somebody hides the new release], [You never go back to an older one. Asking a second place shows what’s being hidden. The web reader does that, and the program doesn’t yet],
    [The disk is nearly full], [Checks that the copy and your reserve fit in the free space reported before it starts #sure("space")],
    [The page has an invalid header], [Rejects unknown formats and invalid dimensions. The byte-read proof uses eight bytes #sure("hostile"). Image decoding is outside that proof],
  ),
  caption: [Trouble, and the answer to it.],
)

What you keep is an ordinary CBZ that other readers open, with the publisher’s signed list inside. #sure("ordinary") If this project disappears, your library doesn’t need it.

= Why we think it’s right

Each mark like ⟨1⟩ points to one of #claims.len() claims in the last table. It lists the proofs, models or tests behind each claim.

#figure(
  table(
    columns: (auto, 1.25fr, 1fr),
    table.header[*Kind*][*What it shows*][*What it can’t see*],
    [Lean], [The copy rule holds for any number of pages under its stated assumptions], [Whether the program implements the rule],
    [Model, in TLA+], [The copy model checks two pages, three ferries and up to three disruptions under its scheduling assumptions], [Other sizes and the program itself],
    [Kani], [Selected Rust functions meet the checks for the inputs each harness defines], [Other inputs and code outside the harness],
    [Core], [The real decisions hold in thousands of made-up networks, of up to sixty ferries], [Networks we didn’t think of],
    [Program], [The finished program does it over real connections, and when it’s killed], [Everything we didn’t try],
  ),
  caption: [Five kinds of evidence and their limits.],
)

The simulation and the phone use the same Rust core. The engine supplies files, network access and the clock. Kani checks the JPEG header reader on ten-byte arrays and the PNG and WebP readers on thirty-byte arrays. These checks exclude AVIF and platform image decoders.

Some model configurations are _meant to fail_. Each names the rule that should break. The check passes only when the model checker reports that specific violation.

We record what the other end sees during 24 copies and 12 repairs, including bad replies, crashes and files edited during repair. Each model must explain every real recording and reject the altered ones. #sure("allowed") Microsoft used this approach for a ledger #cite(<traces>). The first run showed that a second round forgets who lied. The copy model now allows that.

Kani checks two file ranges for overlap. Lean proves that checking neighbours rules out any shared byte below the offset bound for lists of any length. #sure("ranges") In the forwarding model, a repair in flight cannot undo a known withdrawal. Before withdrawal each lost original requires a failed ferry. #sure("retire") For a fixed roster where honest witnesses sign once, two versions cannot both reach a threshold greater than half the sum of the roster size and the number of dishonest witnesses. #sure("witnesses")

== What we take on trust

- Nobody can make other bytes with the same SHA-256, or sign with a key they don’t have.
- The disk keeps what it says it has kept.
- Seven small libraries for hashing, signing, unzipping and reading JSON, two for private lines, and the Rust compiler.
- The proofs in Lean and TLA+ are about the idea. Recordings and tests tie the program to them, and those can miss things.

No one outside the project has reviewed it yet.

= What it costs

#let alone = results.one_two_four_eight_ferries_ms
#let bar(ms, colour) = box(width: ms / alone.at(0) * 62mm, height: 3.2mm, fill: colour, radius: 1pt)
#figure(
  table(
    columns: (auto, auto, 70mm), stroke: none, inset: (y: 3pt), align: left + horizon,
    ..("1 ferry", "2 ferries", "4 ferries", "8 ferries").zip(alone).map(((name, ms)) => (name, seconds(ms), bar(ms, ink))).flatten(),
    [2 ferries and 2 liars], seconds(results.two_and_two_liars_ms), bar(results.two_and_two_liars_ms, lamp),
  ),
  kind: image,
  caption: [Time for a chapter of #results.pages pages in the pretend network, where each page takes #results.page_ms ms. Past four ferries nothing gets quicker, because we stop at sixteen pages at once.],
)

Fetching the rarest page first matters when ferries leave. We made up #results.leaving.tried small networks where four ferries each had about half of a chapter, and one left for good partway through. Starting with two pages for a reader saved the whole chapter in #results.leaving.reading_window of them. Starting with the cover alone saved it in #results.leaving.rarest_first. These numbers come from the real decisions on a pretend network, not from people’s homes. We haven’t measured those yet.

== When everybody wants it at once

A new chapter starts in one home, and that home’s line is the slowest part. If one page takes one round to send, nobody can get #spread.pages pages to #spread.people.last() people in fewer than #(spread.pages + 4) rounds, whatever they do #cite(<makespan>). Sent by that home alone, it takes #spread.one_source_alone times as long.

#figure(
  table(
    columns: spread.people.len() + 1,
    table.header([*People*], ..spread.people.map(n => [*#n*])),
    [Times the best there is], ..spread.times_the_best.map(n => [#n]),
  ),
  caption: [The real decisions, in a pretend network where every home can send one page of 500 KB in 0.4 seconds.],
)

This is for a crowd that can ask each other: people who’ve been invited, or whose shelves are public and known. Strangers can’t do that yet. If they all read from one public dock, it serves them alone.

We only learned to do this by measuring it. Our first version took #spread.one_source_alone times the best, exactly as if nobody shared, because everybody asked for the same page in the same order. Two changes fixed it: an order of your own, and sending two pages at a time while the rest wait their turn. Sending thirty pages at once takes as long as sending them one after another, but until the end nobody has a whole one to pass on. When it’s the others’ lines that are slow, more go at once.

= Who learns what <learns>

Two computers that talk directly see each other’s address, and whoever hands you a page knows which page it was. Nothing here changes that. What a design can choose is who gets asked, and what a stranger can find out.

#figure(
  table(
    columns: (auto, 1fr),
    table.header[*Who*][*What they learn*],
    [A stranger who calls], [That a ferry answers there. Not whose it is, or whether it has a certain book #sure("invited")],
    [Somebody you invited], [Your address, and every title on that shelf except the series you keep private],
    [Whoever you copy from], [Your address, which chapter, and when. Only those whose shelf listed the chapter are asked #sure("asked-listed")],
    [A public dock], [The same. It’s an ordinary web server, and it can keep a log],
    [Somebody on the way], [On a private line, who you talk to, when, and how much. #sure("private") On plain HTTP, all of it],
    [Your other devices], [Everything you’ve read. Whoever carries their notes can’t open them #sure("notes")],
    [Us], [Nothing. The program sends no reports],
  ),
  caption: [Who learns what today. An invitation goes one way: they see your shelf, and you don’t see theirs.],
)

Anybody can make their shelf public. Then every stranger learns what somebody you invited would.

#figure(
  table(
    columns: (1fr, 1.7fr),
    table.header[*Who might attack a reader*][*What stops them, and what doesn’t*],
    [A scanner that asks every home for every book], [The same refusal to everything. It still finds that a ferry is there],
    [Somebody running many ferries, to watch], [You only ask people who invited you, and shelves and docks you chose. Any of those could be watching],
    [A publisher who marks copies], [*Open.* They could give you a version nobody else has, and wait for it to appear. The program asks one place, so it wouldn’t notice],
    [A publisher’s own dock], [*Open.* It sees your address and each chapter, like any website],
    [Somebody holding your phone], [*Open.* There’s no lock in the app],
    [Another account on your computer], [Can’t open Ferry’s own folder. The link to your own page has a secret in it],
    [A thief with a publisher’s key], [The key can be replaced. #sure("replaced") Nothing asks you yet when a lot disappears at once],
    [Somebody you invited], [Can’t be stopped from telling others. Ending the invitation doesn’t take back what they saw],
  ),
  caption: [Who might attack a reader, and where they stand today.],
)

So Ferry isn’t anonymous. It keeps what you read among the people you asked, and it can’t choose what they do with it.

= What it can’t do

- *Bring back what nobody kept.* If the last copy goes, it’s gone.
- *Hide who you are.* A ferry sees the address of whoever asks, and what they ask for. Other people can’t hear what two ferries say, but they can see that they’re talking, and how much. A private shelf doesn’t open in a web browser on another computer. A public one does, over plain HTTP. @learns has the rest.
- *Tell you a publisher is honest.* A signature says who, not whether they should have.
- *Save a name whose spare code is gone.* With it, a lost key comes back and a stolen one is replaced. Without it, neither does. And until people hear about the new key, a thief can still sign with the old one. A release they sign with it will always open, though it can’t get onto your shelf.
- *Choose what should be published.* It has no comics in it and no list of places to find them. We want a publisher to be able to ask for something back. Ferries that follow the rules would stop passing it on, and your copy would stay. That isn’t built yet.
- *Make people share.* It makes sharing cheap. We’ve decided it should be on by default for what you’ve kept, with a switch the first time. That isn’t built yet, so today nothing is shared until you start it.

= What came before

None of the parts are new, and we’d be worried if they were.

*Git* names everything by its hash and moves small references along #cite(<git>). Our two names are its objects and refs, with a signature on each ref. *IPFS* does the same across a network, with IPNS records that carry a number and a signature #cite(<ipns>). *BitTorrent* fetches pieces from everybody at once, and can follow a key to its newest torrent #cite(<bep46>). *LOCKSS* showed that libraries can keep journals safe by checking their copies against each other #cite(<lockss>).

What we’ve chosen differently:

- *A folder is enough.* Any web host, NAS or USB stick can be a source, with no program running. IPFS and BitTorrent need a node.
- *The files stay ordinary.* You keep pictures in a CBZ. There’s no store that only our program can open.
- *Nothing runs out.* An IPNS record expires, usually within two days, so somebody has to keep renewing it. A notice is good for ever, so a library can outlive whoever signed it. The price is that you can’t tell from its age that something newer is being hidden.
- *It’s one small thing.* There’s no table of addresses shared by strangers, no coin and no vote. Finding people is a separate service that can be replaced, and that can’t lie about what it finds.
- *The proof travels with the copy,* inside the file, so a copy from a drawer is worth as much as one from the publisher.

The price is that we can’t find strangers without a beacon that somebody runs, where BitTorrent’s table can.

= What’s next <next>

#figure(
  table(
    columns: (auto, 1fr),
    table.header[*Step*][*Finished when*],
    [Two homes, one shelf], [Two people share a shelf. One switches off, and the other still opens everything],
    [For everyone], [Somebody who’s never seen a command line publishes a chapter, and a stranger reads it on a phone],
    [Hard to kill], [We switch off four of six companies in a live test, and every page still opens],
    [Not ours any more], [Somebody else’s ferry joins, using only our documents],
  ),
  caption: [The plan. Copying, checking and mending work today between computers that can reach each other, and in the Apple apps.],
)

#figure(
  table(
    columns: (auto, 1fr, 1fr),
    table.header([*We want*], [*It works when*], [*Today*]),
    [Ownership], [You delete the program and its data, and get your books, places and notes back from ordinary files], [Books are ordinary files. Places in chapters read from a server can’t be written out yet],
    [Resilience], [One of three homes goes for good. The others are told what has too few copies left, and everything still opens], [Repair works. Ferry says what has no second copy, and who else listed it],
    [Distribution], [Two homes behind ordinary routers share with no settings changed], [One of them has to open a port],
    [Community], [Two homes keep a series and its discussion going for a month, and no other computer holds either], [Discussions are signed, in a folder people pass around],
    [Cool to use], [Somebody who’s never opened a terminal does all of that alone], [Reading does, and so does inviting somebody on the same network. Sharing further starts in a terminal],
  ),
  caption: [What we stand for, and the test for each. None has been passed on real devices by people who aren’t us.],
)

== What we still have to prove

*These are bets, not results,* so none has a claim number.

- A home can share a library with no company in the middle that can read it.
- Friends who promise to keep a series for each other keep it longer than a site does.
- Somebody else’s program, written from this paper, takes our pages and refuses changed ones.
- One small set of rules can run on a phone, a computer and in a browser, and give the same answer.
- A library can move to a new fingerprint before SHA-256 gets weak, and every old link still opens.
- Two phones can hand over a chapter with no internet.
- Strangers can help without learning what anybody reads.

Before the first step is finished we still need a way to reach a home behind a router with no settings changed, and the test with two real homes. Before any of it is final, we need pieces inside very big files so a film can start before it’s all here, a way to take things back, and somebody outside the project to try to break it.

If you can write a program that opens a release from @two and the lists below, you’ve built a reader. That’s the test of whether this paper is any good.

== A proposal: cargo

*Nothing in this part is built, and none of it has a proof,* so it has no claim number. It’s how strangers might help each other without a list of who reads what.

Each home would keep two things apart. Its shelf is what its owner reads, and answers as it does now. Its cargo would be a set amount of space, filled with sealed pieces of other people’s public work that the owner didn’t choose. So what a stranger learns from a home is what it was given to carry. Pieces would reach a reader through other ferries, so that no single stranger’s computer is told both the reader’s address and the work.

What we don’t know yet:

- How to stop somebody making throwaway keys until they’re given the pieces they want.
- Where a ferry gets its list of others, and whether a crowd of fake ones could bend it. That list would be a table of addresses, which we’ve done without so far.
- Whether the timing and size of many small questions give a reader away.
- How a friend who passes things on isn’t blamed for what somebody else fetched.
- How big a network has to be before this helps. In a small one, a few watchers see a lot.

#show bibliography: set text(9pt)
#bibliography("sources.yml", title: "Sources", style: "ieee")

#counter(heading).update(0)
#set heading(numbering: "A.1")
#pagebreak(weak: true)
= Every list

Read from `spec/format.json`, which the code is made from. A `?` means it can be left out.
#for list in format.lists.values() {
  [== #list.name]
  [#list.what.#if "most" in list [ At most #if list.most < 1048576 [#(list.most / 1024) KB] else [#(list.most / 1048576) MB].]]
  table(
    columns: (22mm, 24mm, 1fr),
    ..list.fields.pairs().map(((name, f)) => (
      raw(name + if f.at("optional", default: false) { "?" } else { "" }),
      if "list" in f [list of #f.list] else [#f.type],
      [#f.what],
    )).flatten(),
  )
}
Each signed list is sent as `{ "body": "…", "key": "…", "sig": "…" }`. The signature covers the exact bytes of `body`, so check it before you read what’s inside.

= Claims and evidence

The build checks that each reference appears in its cited file. The limits of each method are described above.
#table(
  columns: (6mm, 1fr, 1.5fr),
  table.header[][*Claim*][*Evidence*],
  ..claims.enumerate().map(((n, c)) => (
    [#(n + 1)#label("claim-" + c.id)],
    [#c.claim],
    for p in c.proofs [#text(8.2pt)[*#p.kind.* #p.name.replace("_", " ") \ #raw(p.file)]\ ],
  )).flatten(),
)
