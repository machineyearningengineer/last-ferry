# ferry

The program. It opens, checks, mends, shares and copies a folder of comics on Mac and Linux. Looking and checking never change your files. Copying only adds new ones. Mending replaces a damaged file, once every page in the new one has been proved. It happens by itself while you’re sharing, and a file you changed yourself is never put back.

While you’re sharing, whatever you add to the folder, change or take out reaches people within about ten seconds.

**If your comics are on a drive or a network share that isn’t there, your shelf stays as it was.** `ferry look` and `ferry check` say so and change nothing. `ferry share` goes on showing the shelf, and the pages open again when the drive is back. Meanwhile your other devices don’t count on this one, so they keep their copies. There’s nothing to repair. If you really emptied the folder, tell Ferry with `ferry look --again`. If you deleted it, make an empty one there first. If you moved it, use the new place, such as `ferry look ~/New/Comics`. Connect the drive before you copy anything into its folder, or keep a comic from a server.

The installer and updater use GitHub CLI (`gh`) and `jq` to verify the build. You don’t need to sign in.

```sh
curl -fsSL https://lastferry.page/install.sh | sh
ferry
```

`ferry` on its own shows where to start, `ferry help` lists everything, and `ferry help share` explains one thing. To build it yourself, run `cargo build --release`.

```sh
ferry find "nihgt gardn" ~/Comics     # Night Garden (3 works)
```

`find` takes any part of a name, who made it or a tag, in any language.

`ferry marks --most 20 --json ~/Comics` returns the pages and chapters you starred, latest first. A whole chapter has `page: null`. Add `--series ID` for one series. `ferry note RELEASE --page 3 --note 'Look again' ~/Comics` keeps a note on a page, and `ferry notes` lists them. Add `--words 'at dawn'` for the ones that say it, or `--series ID` for one series. An agent isn’t offered either one. `ferry notebook --to ~/Notes ~/Comics` writes all of it as Markdown, one file for each series, and what you drew as SVG in `Drawings`. Run it again to bring the files up to date. It never changes a file you wrote or edited. Pass the exact `next` string to `--before` to continue. Stop when `next` is null. Scripts and MCP clients use the same string as `before`. Older numeric timestamps still work, but can skip bookmarks made in the same millisecond.

```sh
ferry share --network ~/Comics        # your own devices can reach it now. Nobody else can
ferry invite Ben ~/Comics             # prints a link for one person
ferry guests ~/Comics                 # who you’ve invited
ferry uninvite Ben ~/Comics           # that link stops working at once
ferry shown ~/Comics                  # what they can see
ferry password Kobo ~/Comics          # lets KOReader read your shelf. `passwords` lists them, `revoke Kobo` ends one
ferry private SERIES ~/Comics         # keep one series to yourself and your own devices
ferry rss https://comics.example releases.xml ~/Comics  # save the public shelf’s newest releases locally
```

**Nobody sees your shelf until you invite them.** Anybody else who calls gets the same refusal, whatever they ask. `ferry public` lets everybody in, and then your address and shared titles are visible to whoever can reach your computer. Private series stay hidden. Ending an invitation doesn’t take back what somebody has copied, and neither does keeping a series private.

```sh
ferry copy 'LINK' ~/Comics            # stop it whenever you like
ferry coming ~/Comics                 # Night Garden, Chapter 1: 12 of 40 pages
ferry hold ~/Comics                   # keeps everything that arrived
ferry resume ~/Comics                 # asks only for the rest
```

```sh
ferry share --network ~/Comics        # leave this running on your computer
ferry pair ~/Comics                   # second terminal, same folder. The link works once for 10 minutes
ferry join 'LINK' ~/Comics            # on that one, or the 8 digits it printed. Now both know what you've read
ferry sync --folder ~/Cloud ~/Comics  # for devices that are never on together
ferry sync --shelves ~/Comics         # lists the whole library here too, without its pages
ferry sync --bring all ~/Comics       # and fetches it. phones is the usual on a computer, and none on a phone
ferry where RELEASE ~/Comics          # which of your devices has a chapter, and when each last said so
ferry recovery --make ~/Comics        # a code to write down, for the day you lose them. Type it back with --code
ferry recovery --back --at ~/Cloud --code ~/Comics  # on a new computer, everything you've read and your name
```

**[A recovery code](../spec/README.md#a-recovery-code) needs the folder too**, so choose one that outlives your computer. If a device was stolen, `ferry recovery --make --stolen --code ~/Comics` shuts it out. `node ferry/lost.test.mjs` loses every device on purpose and gets it all back.

**Listing a library is quick. The first time, it’s about 10 KB a chapter.** `ferry copy 'LINK' --opened ~/Comics` does the same with somebody else’s. Every chapter is on your shelf at once, and you can find it, open it or bookmark it. Its pages come when you ask: `ferry resume --id ID` fetches a chapter or a whole series. A long shelf is sent in parts, so later you only get what changed. Listing 2,000 chapters took 11 seconds and 21 MB between two folders on one Mac.

```sh
ferry pack shelf.ferry ~/Comics       # everything in one file, to move it somewhere else
ferry unpack shelf.ferry ~/Comics     # on the other computer. It only adds
```

**A pack is your comics, what you’ve read and marked, your theme and your daily limit.** It’s an ordinary ZIP, so any unzip tool gets the comics out, even with no Ferry. Every byte is read back before Ferry says it’s done. Your key, your devices and the websites you let in stay behind, and so does any file Ferry can’t read, such as a film or a GIF. It tells you which. `--small` makes JPEG pages about a fifth smaller, by themselves or in a CBZ, CBT or PDF. They come back exactly as they were, but only Ferry can unpack those. A CBZ that was zipped tightly stays the size it is. [Why it isn’t JPEG XL](../docs/decisions.md).

There’s no account. While `ferry share --network ~/Comics` runs, it keeps up by itself. `ferry pair --again ~/Comics` leaves a lost device out. A device that’s already paired tells you who it would leave before it joins anybody else.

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

**You choose the library folder.** Both MCP interfaces use the same [reviewed shelf actions](../engine/src/action.rs). An agent can read private titles and pages, mark your place, change metadata, manage existing guest access and queued transfers, and remove or restore works on the chosen shelf. Resuming a queued transfer can contact its source. Reading choices for identical chapters can follow them across folders. Removing a work with `everywhere` also affects paired devices.

MCP does not accept paths for packing, unpacking, import, export, RSS, pile files or folder sync. Device-wide remembered entries, saved views, pile management, themes, server browsing, new connections and new copy sources stay with you. Use the regular CLI for those tasks. It speaks MCP 2026-07-28 and answers older apps. An agent can also follow along: new works, removed works and damaged pages arrive through [MCP Events](https://github.com/modelcontextprotocol/ext-events).

You get six tools by default. Existing setups with `--short` still work. `library` searches your shelf, `page` shows a picture and `actions` tells the agent which tool to use and what it needs. `script` lets you review a batch before anything changes.

**Choose what the agent can do without asking.** The old `do` tool is gone. Refresh the tools in your app and check its permissions.

- `record` changes your reading place, bookmarks, direction or preferred edition straight away. One call can mark several chapters read. For a chapter already downloading, the page you choose gets priority. This won’t start a download.
- `manage` runs other shelf actions, including scans, ratings, tags, downloads, removals and resuming access for existing guests. Leave this on “ask every time”. Allowing it to check your shelf also allows it to empty the bin.

If your app calls actions like `find` directly, start Ferry with `ferry mcp ~/Comics --full`. You get one tool per shelf action without scripts. That lets your app ask separately about each action. [How the two lists did on the same ten jobs](agents.txt).

### Many things in one script

“Mark the first 40 chapters of Low Tide as read” is one script, in [Luau](https://luau.org), not 40 calls:

```lua
local series, n = ferry.find{words = "low tide"}.series[1], 0
for _, chapter in ferry.shelf{series = series.id, most = 500}.works do
  local number = tonumber(chapter.number)
  if number and number <= 40 then
    ferry.read{release = chapter.release}
    n += 1
  end
end
return n
```

**That changes nothing yet.** The script ran on a copy of what Ferry remembers. You see every change it wants, and say yes to that exact list:

```sh
ferry approve ~/Comics                    # the whole list, and a code under it
ferry approve --code b7kx2m9q ~/Comics    # do it, once
ferry approve --undo ~/Comics             # put your records back as they were
```

If anything on this computer that the list depends on changed since, or while the script ran, nothing is done. A script can ask for only one kind of thing that can’t be undone, so pausing guest access and removing works require separate approvals. Each of them is looked at again just before it starts. If one goes wrong, needs a look, or isn’t what you said yes to any more, the ones after it aren’t started. A new script’s list replaces the old one, and the code with it. A script that fails, changes nothing or is cut off because Ferry stopped leaves the old one waiting. Names from your comics are in “quotes”, so a title can’t pass for the rest of a line.

| | In a script | Undo |
|---|---|---|
| Your place, bookmarks, which way it reads, whose edition you stay with | Tried on a copy, up to 2,000 | `ferry approve --undo`, except what changed again since |
| Removing works, resuming transfers, pausing, limits and other shelf changes | Only written down, up to 20 of one kind | **No.** The list says so first |
| `look`, `check` and other long scans | Refused. Run them on their own | |
| Every action outside the shelf allowlist, including `approve` | Refused. Only you can | |

Looking is cheap and changes nothing, so a script can do it 2,000 times. Your own records can be put back, so they get as many. Everything else is 20, because that’s about as many as anybody really reads before saying yes. A script gets 20 seconds, 64 MB, and 32 KB for its answer. It can’t reach files, the network, or other code, and it runs in a process of its own, so it can always be stopped.

**Some things to know.** Only an approved script gets `ferry approve --undo`. For changes made directly with `record` or the full list, you have to change the record back yourself. An agent that can type commands as you can run `ferry approve` itself, like anything else you can. What a link leads to is on somebody else’s computer, so it can change between the list and your yes. And a bookmark that `--undo` puts back is at the top of your bookmarks again. If a chapter was fixed, your place goes along to the fixed one, so the list names both, and undo puts both back. If you've read on in either since, undo leaves your place in that chapter alone. One chapter can be in several series, and then which way one reads, or whose edition it stays with, counts for all of them, so the list names each. If one of those was chosen again since, or a chapter with such a choice came or went, undo leaves it alone and says so. Another folder of yours with the same chapter gets that choice too, but isn’t on the list, and after undo it can be back on auto. Undo only knows the versions this shelf knows: another device with a version this one never had can end up on the page undo put back, even if you were on a different page there.

## How it’s put together

[`main.rs`](src/main.rs) turns words into an action, and [`mcp.rs`](src/mcp.rs) does the same for agents. Everything they can do is in [`engine/`](../engine), which the apps carry too.

`npm run ferry` runs the whole program: two homes, and one goes away. Then it breaks copies in every way we know, and each has to come back. Four suites run at a time, and `node ferry/suites.mjs` runs only those, on a program you’ve already built. `node ferry/bench.mjs` measures speed. The last result is in [bench.txt](bench.txt).

Ferries talk to each other over [private lines](../spec/README.md#private-lines) that a quantum computer can’t open later. `node ferry/line.test.mjs` checks that from outside, with OpenSSL. `node ferry/guests.test.mjs` asks a ferry for everything it has without an invitation, and has to get nothing. `node ferry/private.test.mjs` does the same for what you keep private, as a guest who knows its prints. `node ferry/kinds.test.mjs` passes a book and a film through three ferries that can’t open them. `node ferry/listed.test.mjs` checks that a chapter is only asked for where it was listed. `node ferry/devices.test.mjs` pairs real ferries and swaps what was read. `node ferry/shelves.test.mjs` puts one library on two of them, and opens parts of it. `node ferry/away.test.mjs` takes the drive away. `node ferry/everywhere.test.mjs` adds chapters on two devices, and kills each of them halfway through one. `node ferry/script.test.mjs` tries to get past the list a script leaves.

**Not yet:** HTTPS for browsers, Windows, RAR, 7z, PDF, files over 4 GB, and the lock around the opener. A browser on another computer reads a public shelf over plain HTTP, so anybody on that network can see what it reads. Reading your own shelf there needs the app, or a paired computer.
