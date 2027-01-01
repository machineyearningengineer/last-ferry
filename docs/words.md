# How we talk about it

**In one breath:** Sites go dark. You stay lit.
**In one sentence:** Keep your comics on your own device and read them offline.

| Part | Say this | Not this |
|---|---|---|
| Dock | Where the pages sit | Object store |
| Ferry | Checks copies and fetches missing pages from available sources | Node, peer |
| Beacon | Shows what exists | Indexer, relay |
| Seal | Ferry can tell if a page differs from the signed list | Signature |
| Fingerprint | Change one dot and it’s different | Hash |
| Shelf | Your library, as a list you can share | Collection manifest |
| Fleet | Everyone carrying the same release | Swarm |
| Release | One chapter, exactly as published | Immutable artifact |

## Talking about the project

| Word | It means | Where |
|---|---|---|
| Pillars | What we stand for. Ownership, resilience, distribution, community, cool to use | [The plan](plan.md#what-we-stand-for) |
| Layers | Who decides. Core, engine, door, app | [Inside Ferry](architecture.md#the-layers) |
| Foundations | What’s underneath and has to be exactly right | [Inside Ferry](architecture.md#the-foundations) |
| Bets | What we have to prove | [The plan](plan.md#what-we-have-to-prove) |

Say “core”, not “kernel”. Say what a pillar does today and what its test is. Never say one is finished because the code is.

## Privacy choices

Name who can see or do something. For example, “Only people you invite can copy this shelf” tells a reader who has access. Avoid “private mode” or “anonymous”. Explain what a source still sees before asking somebody to share or download.

## Comparisons that help

- **Podcasts.** Anyone can host, any app can play. Here, the show survives its host.
- **Radio.** That’s the beacon. It announces, and anyone can tune in.
- **A library book with a wax seal.** It doesn’t matter whose shelf it came from.
- **Git,** for programmers. Copy a whole library and make it yours.

## Leave out what people expect

If nobody would think otherwise, don’t say it. “Many languages” is enough. “The art is stored once” is our business, not theirs. Say what they can do, or what surprises them. A line under a button or a switch has to say something its name doesn’t. Most don’t need one.

## Say what’s true

Never say comics “can’t be lost”. If every copy of a page is gone, it’s gone. Never say it’s “uncensorable”. A publisher will be able to ask for work back. Ferries that follow the rules will stop passing it on, and your own copy stays. Say “tested” only about something in `npm test`, and say where it was tested.

## Say “source”, not “website”

A website is one client of many. What can go away is a **source**: a site, a bucket, a home computer or a phone. Say “website” only when you mean a page somebody opens in a browser.
