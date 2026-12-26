# ferry

The program. It opens, checks, mends, shares and copies a folder of comics on Mac and Linux. Looking and checking never change your files. Copying only adds new ones. Mending replaces a damaged file, once every page in the new one has been proved. It happens by itself while you’re sharing, and a file you changed yourself is never put back.

While you’re sharing, whatever you add to the folder, change or take out reaches people within about ten seconds.

**If your comics are on a drive or a network share that isn’t there, your shelf stays as it was.** `ferry look` and `ferry check` say so and change nothing. `ferry share` goes on showing the shelf, and the pages open again when the drive is back. Meanwhile your other devices don’t count on this one, so they keep their copies. There’s nothing to repair. If you really emptied the folder, tell Ferry with `ferry look --again`. If you deleted it, make an empty one there first. If you moved it, use the new place, such as `ferry look ~/New/Comics`. Connect the drive before you copy anything into its folder, or keep a comic from a server.

```sh
curl -fsSL https://lastferry.page/install.sh | sh
ferry
```

`ferry` on its own shows where to start, `ferry help` lists everything, and `ferry help share` explains one thing. To build it yourself, run `cargo build --release`.

```sh
ferry find "nihgt gardn" ~/Comics     # Night Garden (3 works)
```

`find` takes any part of a name, who made it or a tag, in any language.

```sh
ferry share --network ~/Comics        # your own devices can reach it now. Nobody else can
ferry invite Ben ~/Comics             # prints a link for one person
ferry guests ~/Comics                 # who you’ve invited
ferry uninvite Ben ~/Comics           # that link stops working at once
ferry shown ~/Comics                  # what they can see
ferry private SERIES ~/Comics         # keep one series to yourself and your own devices
ferry rss https://comics.example releases.xml ~/Comics  # save the public shelf’s newest releases locally
```

**Nobody sees your shelf until you invite them.** Anybody else who calls gets the same refusal, whatever they ask. `ferry public` lets everybody in, and then your address and every title are visible to whoever can reach your computer. Ending an invitation doesn’t take back what somebody has copied, and neither does keeping a series private.

```sh
ferry copy 'LINK' ~/Comics            # stop it whenever you like
ferry coming ~/Comics                 # Night Garden, Chapter 1: 12 of 40 pages
ferry hold ~/Comics                   # keeps everything that arrived
ferry resume ~/Comics                 # asks only for the rest
```

```sh
ferry pair ~/Comics                   # prints a link for your other device, once
ferry join 'LINK' ~/Comics            # on that one. Now both know what you've read
ferry sync --folder ~/Cloud ~/Comics  # for devices that are never on together
ferry sync --shelves ~/Comics         # lists the whole library here too, without its pages
```

**Listing a library is quick. The first time, it’s about 10 KB a chapter.** `ferry copy 'LINK' --opened ~/Comics` does the same with somebody else’s. Every chapter is on your shelf at once, and you can find it, open it or bookmark it. Its pages come when you ask: `ferry resume --id ID` fetches a chapter or a whole series. A long shelf is sent in parts, so later you only get what changed. Listing 2,000 chapters took 11 seconds and 21 MB between two folders on one Mac.

```sh
ferry pack shelf.ferry ~/Comics       # everything in one file, to move it somewhere else
ferry unpack shelf.ferry ~/Comics     # on the other computer. It only adds
```

**A pack is your comics, what you’ve read and marked, your theme and your daily limit.** It’s an ordinary ZIP, so any unzip tool gets the comics out, even with no Ferry. Every byte is read back before Ferry says it’s done. Your key, your devices and the websites you let in stay behind, and so does any file Ferry can’t read, such as a film or a GIF. It tells you which. `--small` makes JPEG pages about a fifth smaller, by themselves or in a CBZ, CBT or PDF. They come back exactly as they were, but only Ferry can unpack those. A CBZ that was zipped tightly stays the size it is. [Why it isn’t JPEG XL](../docs/decisions.md).

There’s no account. While `ferry share --network` runs, it keeps up by itself. `ferry pair --again` leaves a lost device out. A device that’s already paired tells you who it would leave before it joins anybody else.

Some Linux computers have a firewall that turns everybody away. If a copy says nothing answered, let Ferry in on the computer that’s sharing. With `ufw` that’s `sudo ufw allow from 192.168.0.0/16 to any port 7077 proto tcp`, with your own network and port.

```sh
ferry restyle --theme Kelp --covers large ~/Comics
```

`theme` shows what there is, and [anybody can make one](../docs/themes.md).

Add `--json` to any action for an answer a program can read.

## For AI agents

```sh
ferry mcp ~/Comics
```

It offers the same actions as the command line, because both come from one list. The seven that hand over what proves it’s you, or decide who gets in, are left out: `pair`, `join`, `spare`, `restore`, `invite`, `public` and `private`. Only you can run those. **You choose the folder. An agent can’t reach any other.** It speaks MCP 2026-07-28 and answers older apps. An agent can also follow along: new works, removed works and damaged pages arrive through [MCP Events](https://github.com/modelcontextprotocol/ext-events).

## How it’s put together

[`main.rs`](src/main.rs) turns words into an action, and [`mcp.rs`](src/mcp.rs) does the same for agents. Everything they can do is in [`engine/`](../engine), which the apps carry too.

`npm run ferry` runs the whole program: two homes, and one goes away. Then it breaks copies in every way we know, and each has to come back. Four suites run at a time, and `node ferry/suites.mjs` runs only those, on a program you’ve already built. `node ferry/bench.mjs` measures speed. The last result is in [bench.txt](bench.txt).

Ferries talk to each other over [private lines](../spec/README.md#private-lines) that a quantum computer can’t open later. `node ferry/line.test.mjs` checks that from outside, with OpenSSL. `node ferry/guests.test.mjs` asks a ferry for everything it has without an invitation, and has to get nothing. `node ferry/private.test.mjs` does the same for what you keep private, as a guest who knows its prints. `node ferry/kinds.test.mjs` passes a book and a film through three ferries that can’t open them. `node ferry/listed.test.mjs` checks that a chapter is only asked for where it was listed. `node ferry/devices.test.mjs` pairs real ferries and swaps what was read. `node ferry/shelves.test.mjs` puts one library on two of them, and opens parts of it. `node ferry/away.test.mjs` takes the drive away.

**Not yet:** HTTPS for browsers, Windows, RAR, 7z, PDF, files over 4 GB, and the lock around the opener. A browser on another computer reads a public shelf over plain HTTP, so anybody on that network can see what it reads. Reading your own shelf there needs the app, or a paired computer.
