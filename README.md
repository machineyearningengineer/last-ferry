<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="brand/lockup-dark.svg"><img src="brand/lockup.svg" width="300" alt="Last Ferry"></picture></p>

<h3 align="center">Sites go dark. You stay lit.</h3>

**Keep your comics on your own device and read them offline.** Share a shelf by invitation and verify the pages you receive.

<img src="brand/crossing.svg" width="100%" alt="A website sends pages to eight ferries. It goes dark, and the ferries finish by sharing with each other.">

This replays a local run of the [JavaScript prototype](prototype/fleet.mjs). The website sends each of its 12 pages once and goes dark. The eight ferries finish by sharing with each other. In the program today, copies come from people who invited you, public shelves and public docks. Strangers can’t find each other yet.

> **We’re building this in the open, and it’s early.** The program works on Mac and Linux. The phone and Mac apps work too, but you have to [build them yourself](app/README.md#build-it) for now.

**[Try the browser demo](https://lastferry.page/play).** Publish a comic inside the demo, keep a copy, switch the source off and carry on reading. Nothing leaves your browser.

To share real files, [invite someone to your shelf or a pile](docs/fitting-in.md#i-want-to-send-someone-a-link) from a Mac or Linux computer. The source build also supports [signed chapter discussions and moderation](docs/communities.md) in a separate folder. The Apple reader and CLI can [share an exact chapter or page](docs/fitting-in.md#portable-comic-links) independently of its server. Browser publishing to other readers is still in development.

## What we stand for

- **Ownership.** Your library is yours without us.
- **Resilience.** A series outlives whoever first shared it.
- **Distribution.** Any home can pass it on.
- **Community.** People keep a series going together.
- **Cool to use.** All of it, without learning how it works.

Each has [a test it hasn’t passed yet](docs/plan.md#what-we-stand-for), and [the bets behind them](docs/plan.md#what-we-have-to-prove) say what would change our minds.

## Three words

| | |
|---|---|
| **Dock** | Where pages sit. A folder, a cloud bucket or a USB stick |
| **Ferry** | Checks copies and fetches missing pages when another source has them |
| **Beacon** | A prototype directory that shows what exists. It holds no pages |

## Where to go next

| I want to | Read |
|---|---|
| See how every part works, with things to press | [How it works](https://lastferry.page/how) |
| Know what’s being built, and when | [The plan](docs/plan.md) |
| Install it, update it or remove it | [Downloads](docs/downloads.md) |
| Know how a build is made and checked | [Edge and releases](docs/releases.md) |
| Know what was chosen, and what was turned down | [Decisions](docs/decisions.md) |
| Use it with my site, app or community | [Fitting in](docs/fitting-in.md) |
| See the layers and what’s underneath, and follow a page turn | [Inside Ferry](docs/architecture.md) |
| Write code with it | [The docs](https://lastferry.page/docs) |
| Write my own version | [The format](spec/README.md) |
| Know about phones and desktops | [Clients](docs/clients.md) |
| Read your shelf in KOReader or Mihon | [Other apps](docs/other-apps.md) |
| Know who can see what you read | [Privacy](docs/privacy.md) |
| Know how it copes with a crowd or an attack | [Overload and spam](docs/overload.md) |
| Know how it copes with bad signal | [One bar of signal](docs/weak-lines.md) |
| See what comic readers ask for | [What readers ask for](docs/readers.md) |
| Help | [Contributing](CONTRIBUTING.md) |

## Get it

For Mac and Linux. It’s one file of about 5 MB. The [installer and updater](docs/downloads.md) need GitHub CLI (`gh`) and `jq`. No GitHub sign-in is required.

```sh
curl -fsSL https://lastferry.page/install.sh | sh
```

```sh
ferry share ~/Comics    # then open the address it prints
ferry help              # everything it can do
ferry mcp ~/Comics      # let an AI agent work on this shelf
```

Your files stay as they are. [Read the installer](site/online/install.sh) first if you like, or [do it by hand](docs/downloads.md). To build it yourself, get [Rust](https://rustup.rs) and run `cargo build --release`.

## The map

| Folder | What it’s for |
|---|---|
| [`core/`](core) | The rules, without files, network or a clock. [Selected rules have bounded proofs](core/README.md) |
| [`engine/`](engine) | Files, disk and network around the core. Every program and app carries it |
| [`ferry/`](ferry) | The command line, and MCP and scripts for agents |
| [`app/`](app) | The phone app. Thin screens over the engine |
| [`spec/`](spec) | The format. One file that the code and the docs are made from |
| [`gate/`](gate) | The checks that keep all of this true |
| [`prototype/`](prototype) | Small programs that try an idea before it’s built properly. Also the web client |
| [`paper/`](paper) | [How Ferry works](paper/last-ferry.pdf), with the proofs, models and tests behind its claims |
| [`research/`](research) | Measurements, and models of the network |
| [`maker/`](maker) | Optional tools to make and test reading presets for the temporary browser shelf |
| [`site/`](site) | The website and its docs |
| [`brand/`](brand) | The logo, and how to use it |
| [`docs/`](docs) | What was decided, and what’s next |

[Which test fits?](docs/performance.md#which-test-fits) Pick a check for what could break, from a core rule to a slow page turn.

```sh
cargo gate      # does the repository keep its own rules?
npm run performance -- --watch  # check the cost of reading as you edit
npm run ferry   # test the real program
npm test        # test the small programs. Node 24.8 or newer, no packages
npm run site    # build the website into site/dist
```

It’s free for anyone to use, change and build on. Code is [Apache 2.0](LICENSE). The fonts are Commissioner, and Atkinson Hyperlegible Mono for code, under their own open licences ([one](app/assets/words-LICENSE.txt), [two](site/font-LICENSE.txt)). The letters in “lit” come from [twelve more](site/launch/lit/README.md).
