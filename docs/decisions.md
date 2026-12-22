# Decisions

One line each. To change one, [open an issue](../CONTRIBUTING.md) saying which line and what you found.

## Yes

| Decision | Why |
|---|---|
| Storage and program are separate. A dock is only files | Any cheap storage works, and the files outlive our program |
| A page is named by its fingerprint, SHA-256 | Any copy can be checked, whoever sent it |
| The publisher signs a list, not each page | One check covers a whole chapter |
| Order comes from the list, never from chapter numbers | “10.5”, “Extra” and “Season 2, 1” just work |
| Newest means the publisher’s highest release number | Clocks are often wrong |
| Pass each page on as soon as it’s checked, rarest first | BitTorrent proved it in 2001 |
| Count companies, not copies | Ten copies at one company can vanish together |
| Pages stay WebP, AVIF, PNG or JPEG | Browsers already open them |
| A CBZ can carry the seal inside | It still opens in ordinary comic apps |
| Languages are a layer of words over one set of art | A few hundred bytes a page, not another picture |
| Two groups can release the same comic | Both stay, and you pick |
| Work out where pages came from, don’t record it | The fingerprints already say, so there’s nothing to keep in step |
| Withdrawn work stays withdrawn | Repair never brings it back |
| SQLite on each machine | One file, no server. It can be rebuilt from the pages |
| Rust for the server, TypeScript for the web, Swift and Kotlin for phones | Small, fast and safe with strangers’ files |
| Ordinary HTTPS first | Works in every browser and on every host |
| AI assistants can find, compare, copy and check | They can’t publish, share or delete |
| No comics included, and no scrapers | You choose who to follow |

## No

| Turned down | Why |
|---|---|
| Blockchain or coins | A signed list already shows who published what |
| Postgres or a data warehouse | Nothing here needs a shared database |
| Our own picture format | Nobody else could open it |
| Our own encryption | Mistakes don’t show up in tests |
| Picture matching or similarity search | Fingerprints find exact copies. A re-saved page is placed by its neighbours, and you confirm |
| IPFS, libp2p, WebRTC | More to run than this needs |
| React, Next.js, WebAssembly | The browser already does the work |
| Points or payment for keeping copies | Keeping a shelf should be reason enough |
| Splitting drawings into layers for you | That’s a drawing tool’s job. Ferry carries the finished layers |

## Still deciding

| Question | Leaning towards |
|---|---|
| How do requests travel? | A signed wish, passed between beacons. It expires, and each beacon counts only people it has reason to trust |
| How do people say a publisher’s name? | A web address that points at their key, remembered after the first visit |
| What if a dock hides a newer release? | Ask several places, and show when it was last checked |
| How do very large libraries fit? | A shelf that lists other shelves, one per series |
| `.ferry` or CBZ for one release in one file? | CBZ with the seal. Keep `.ferry` for moving a whole dock |
| Which logo? | The boat made of comic panels. The lantern is in [brand/astra](../brand/astra) |
| Which licence? | Apache 2.0, so anyone can build on it. Settle it before the repo is public |
