# Privacy

Who learns what when you use Ferry, and what nobody can stop. **What works today** and **what’s only proposed** are kept apart, because only the first one protects you now.

The rule for anything new: say who learns what before it’s built.

## In short

- **You choose who can visit your shelf.** A saved catalogue or reading list can also reveal titles to anyone with the files.
- **Whoever you copy from sees your internet address, what you fetch and when.** Two computers that talk directly always see each other’s address.
- **What you’ve read stays on your own devices by default.** You can send your place in one comic to a server you connected. Your stars, notes, highlights and drawings go only to your own devices. [A test](../ferry/keep.test.mjs) follows everything a guest can reach and finds none of them. If you choose a folder for them under **Your notes**, Ferry also writes them there as plain text. Anybody who can open that folder can read them, and so can a service that carries it.
- **Ferry isn’t anonymous,** and we never say it is.

# What works today

## In the app

Open **More → Privacy** to check what guests can copy or to write feedback. Automatic reports are off, including on Edge. There is no reporting server or queue. Saving your reading position and checking for command-line updates work independently.

## Reading stats

Ferry doesn’t time your reading unless you open **More → Reading stats** and start it. Then it writes down, for each hour of each day, how many seconds each chapter was in front of you, which series it was in and whether you reached its end. For a chapter on a server it keeps a code made from its id instead, and shows all of those together as “Read from your servers”. Hours and days are the ones where you are, so they follow you to another time zone.

- **It stays on the device that counted it.** It isn’t sent to us, your guests, your servers or your other devices. It isn’t in an export, in the folder that carries your notes, or open to an agent. The only command that knows about it is [`forget-history`](#forget-reading-progress), which says whether there is any and clears it. Backups of Ferry’s data folder do contain it. **Save as text** makes a file with your series and times in it, only when you press it, and where that goes is up to you. A series you’ve made private has its title in that file and on the stats screen, like any other.
- **It counts a page you can see in an app you’re using.** A shelf, another window or a dark screen counts for nothing. Ten minutes without a turn counts for nothing either, because nobody can tell a slow page from an empty chair. Ferry never looks at which keys you press or where the pointer goes to work this out.
- **Anybody who can open your account on that device can see it.** Pause it before you read something you’d rather not have counted. You can forget one series, with its chapters that are gone since, or all of it. Neither comes back: Ferry writes over it in its own files. If another program is using those files just then, the old days stay in them a little longer. Ferry says so, and tries again until they’re gone. Backups, and what the disk itself still holds, are out of its reach.
- **Time for comics you deleted stays, without a name.** Once nothing of a series is on your shelf, its time is under “No longer on your shelf”. You can forget that too. If you delete a chapter and then rename its series’ folder, Ferry can’t tell they belong together. That chapter’s time goes there as well, so forgetting the series leaves it behind.
- **Moving your comics folder starts your stats again.** Ferry knows a shelf by where its folder is, so it can’t tell a moved one from a new one. The old time is still on the device, and you see it again if you move the folder back. **Forget all reading stats** clears it for every folder, wherever it was.

## Feedback drafts

Ferry never sends feedback automatically. The draft contains your answers, a new random number and the software version. It includes no logs or library details unless you type them. Ferry catches some addresses, paths and codes. Check the whole draft for private details before sharing it.

In the app, choose **More → Write feedback**, then **Continue**. **Save** writes the reviewed text as a JSON file wherever you choose. Pick a local folder to keep it off cloud services. Cancelling takes you back to the draft. **Copy** puts the same text on the clipboard. Closing keeps what you wrote until you save it, choose **Discard** or quit Ferry. It isn’t written to the disk before you save. Saved files stay either way. A copy can remain on your clipboard, in clipboard history or on devices that share your clipboard.

Run `ferry feedback .` to review a draft in the terminal. To save one privately, run the following in a folder you control. Choose a new filename. Type what happened first, then what you expected. Press Return after each answer.

```sh
(umask 077 && set -C && ferry feedback . --expected --json > feedback.json)
```

An agent can prepare the same draft. Its chat or tool history may retain the text. Ferry gives it no feedback delivery or approval action. Delete saved copies yourself when you finish.

## Mac data folders

The Mac app and command use one private data folder by default. A new installation uses `~/Library/Application Support/ferry`. If only the older app has saved data, both keep using `~/Library/Application Support/page.lastferry.app/ferry`. The app’s folder bookmarks can stay in the older location.

If both locations already hold separate data, each keeps its own identity and reading history. Ferry blocks sharing, new invitations and turning on public access in those homes. You can still read locally and turn public access off. Back up **both** folders before choosing which history to keep. With Ferry closed, set the other folder aside outside those locations and review the private series in `ferry shown ~/Comics` before sharing. No choices are merged automatically.

A custom `--data` path is an independent identity. Keep it on a separate shelf. Privacy choices in one data folder do not protect a shelf shared from a custom one.

## Portable comic links

A [portable link](fitting-in.md#portable-comic-links) identifies the signing key, and can identify one release and page. People who know those fingerprints can tell what you shared. A link cannot grant access. Send invitations separately and keep them out of public posts and shell history.

In the Apple reader, copying a link writes it to the system clipboard. The link contains no invitation. Other apps or devices with clipboard access could read it. **Open** checks this device first. **Copy and open** can contact a saved source or a shelf you choose.

`pages` resolves a link locally. With `copy`, a source sees your connection and what you request. An exact page link copies the entire chapter. The chosen page stays local. Without `--via`, a previously saved mirror may see the request when the publisher is unreachable. Ferry ignores addresses embedded in the portable link. Use `--via` to specify the shelf that supplies the signed listing. Existing page transfers can still use other known sources that hold the same pages.

## Chapter discussions

Everyone with the [discussion folder](communities.md) can read the original words, hidden posts, votes, blocked phrases, bans and moderator decisions. Even a retracted post can be copied. Anyone with write access could disrupt the discussion by removing or adding files. Use a separate folder and share it only with people you trust.

Ferry uses a different local identity per group. Reusing a name or personal details can still connect those identities. The owner’s posts identify the group key. Keep the private `groups` and `discussion` folders out of the exchange. They hold keys, read receipts and the last verified decision. Shell history may also contain your words.

## Whose copy is whose

Everybody has a library of their own.

| Who | Sees | Can change yours |
|---|---|---|
| You, and [devices you’ve paired](../spec/README.md#your-own-devices) | Everything, and what you’ve read. Together they’re one library | Yes. Removing something from all of them can be undone for 30 days |
| Somebody with a shelf invitation | Every series on that shelf except those you keep private. They can keep their own copies | No |
| Somebody with a pile invitation | Only the chapters on this device in the pile when you made the invitation | No |
| Anybody, if you made the shelf public | The same as somebody with a shelf invitation | No |
| A website you let in with `ferry allow` | What somebody with a shelf invitation sees, and only in a browser that can reach your ferry | No |
| Everybody else | That something answers there | No |

An invitation goes one way. They see yours, and you don’t see theirs until they invite you. Taking a chapter off your shelf doesn’t take it off theirs.

## Before you share

- **A whole-shelf invitation includes later additions.** A normal copy from another Ferry can be shared immediately with existing guests or anyone allowed by your public setting. Copy into a separate closed shelf if you need to review it first. Files kept from a connected server with `keep` start private.
- **Sharing** next to a connected server lets you review all series kept from it on this shelf. Preview the change and check who can see them before confirming. New series still start private. Later chapters in a shared series are shared too. Making a series private again cannot recall copies. If Ferry can’t trace every chapter to that server, review the series individually.
- **A [second address](fitting-in.md#i-want-to-send-someone-a-link)** is optional. If the first address is unreachable, the second can see your IP address and connection timing. Ferry remembers the route privately with that invitation for downloads and repairs.
- **Let in other homes** is off until you turn it on. It asks your router for a way in, or uses a helper you choose. Only people you’ve invited can come in that way, even if your shelf is public. Everyone you invite then sees your home’s address on the internet in their link. With a helper, they see the helper’s address instead. [Who sees what](#when-another-home-calls).
- **Keep private** turns **Include on shared shelf** off. On a public shelf, the switch says **Include on public shelf**. Your paired devices still see the series. Turning it back on lets people with shelf access see it again. It doesn't start sharing. Check `ferry shown` for other series affected by the change.
- **Pause guest sharing** blocks new guest requests, including public readers. Your own devices can still copy. An answer already in flight can finish. Resuming restores the same audience.
- **Pair** gives another device access to your private library and reading history. Use it only for your own devices. The app opens a door on your network when you show a code or invite somebody, and again each time it starts while that device is paired or that invitation is open. Only your devices and the people you invited can come in there, even if your shelf is public. A device that joined yours opens no door by itself. The same door opens for [another app’s password](other-apps.md). It closes within a minute once nobody needs it. **Choose a folder** lets them exchange encrypted notes through a service like iCloud Drive. The service can see file sizes and when they change. **Stop using this folder** stops syncing through it. It doesn't erase copies already there.
- **Save a reading list** and **Save as a web page** include the pile name, note and titles in order, **even private titles**. Anyone with the file can read them. Ratings stay out unless you select **Include my ratings**. The JSON list also includes fingerprints to match copies. Neither file grants access to the comics.
- **A [pile invitation](fitting-in.md#include-the-comics)** grants access separately. Adding titles later doesn't expand it. Deleting the pile doesn't cancel it. Use `ferry uninvite` to end the invitation. A public shelf still lets anyone in until you run `ferry public --off`.
- **A [saved catalogue](fitting-in.md#save-a-signed-catalogue)** contains the full shelf metadata visible through the link. Even a filtered search saves the whole catalogue when you use `--from`. A private shelf can expose names, titles and release fingerprints this way. Keep the directory and the JSON output private. Ending an invitation doesn’t recall copies. An invitation typed on the command line may also remain in shell history.
- **An [RSS file](fitting-in.md#follow-new-releases-with-rss)** lists up to 100 public releases. Ferry writes it locally. If you publish it, replace it when you hide a series and take it down when you close the shelf.

**If you connect an [AI agent](../ferry/README.md#for-ai-agents)** with `ferry mcp`, the connection and tool list reveal no reading history or private window drafts. If it asks about the selected shelf, it can read private titles, pages, reading progress and bookmarks. It can resume downloads already queued there. MCP excludes the device-wide remembered list, arbitrary file paths and browsing other servers. Choices for identical chapters may follow them across folders or paired devices. Check where the agent sends its results. Individual actions can change your library directly. A batch script needs your separate approval before its changes take effect.

## When another home calls

| Who | Sees |
|---|---|
| Your router | That this computer wants calls on one port. It already sees everything you connect to |
| Somebody you invited, through your router | Your home’s address on the internet |
| Somebody you invited, through a helper | The helper’s address, and not yours |
| You, when they come through a helper | Who was invited, and not their address |
| A helper | Your address and theirs, when each of you calls, and how many bytes go by. **Somebody who knows the size of a chapter might guess it** |
| Somebody who finds the port | That something answers there. Nothing is said to them in the open, and without an invitation a private line gets the usual refusal |

**A helper can’t read what it passes on, change it, or pretend to be you.** Your guest checks your key at the other end of the line, and the line is sealed between the two of you. It writes down a made-up name for each home, its port, and when it was last there. It writes down nothing about who called. **Tested** by [the real programs](../ferry/outside.test.mjs), and by [two homes behind routers](../research/homes/homes.sh) with everything the helper saw written down and searched.

Your router is asked for an hour at a time, so a way in closes by itself if Ferry is stopped suddenly. Turning it off closes it at once.

## Who can ask your ferry

Without `--network`, `ferry share` only answers your own computer. With it, or while the app has a paired device, an invitation or a password for another app, this is what each request says, and to whom. The addresses are in [the format](../spec/README.md).

| Request | Who gets an answer | What it tells them |
|---|---|---|
| A connection, before any question | Anybody who can reach your computer | That a ferry answers there. Its made-up certificate says “ferry”. If every place is taken, it says it’s busy |
| `/line` | People you invited, your devices, or anybody if the shelf is public | Your ferry’s permanent key |
| `/who`, `/by/KEY.json` | The same | Your key, the shelf’s name, and its newest list |
| `/f/PRINT` | The same | A list or a page. The lists cover the titles that person can see |
| `/have/PRINT` | The same | Which pages of one release you have |
| `/talk` and everything under it | People you invited to a community you started | That community’s comments and votes, its rules, and how many are in it. Nothing from your shelf |
| Your notes between devices | Your own devices | What you’ve read, closed so only they can open it |
| `/opds` and everything under it | An app with a password you made | Your series, covers, pages and place. Private ones only if you said so. An app that syncs your place also sends the page you’re on and the name of its device, which Ferry keeps with that chapter. Mihon sends only the last chapter you finished, and keeps a cookie that opens a series’ details and your place in it, and nothing else. **It isn’t a private line,** so anybody who can watch that network can read the password and all of this, and use the password until you end it |
| `/PASS/` and everything under it | Your own computer, with the secret in the link | Everything: your shelf, your place, your bookmarks |

**A stranger gets the same refusal whatever they ask,** nonsense included. So they can’t tell whose ferry it is, what’s on it, or whether you have a certain book. **Tested** with [the real program](../ferry/test.mjs), and by [the core’s own rules](../core/laws/asking.rs).

- **The guest proves it first.** Until they’ve shown their invitation on that one private line, your ferry doesn’t say who it is.
- **A private series looks like it isn’t there.** Somebody who already knows a page’s fingerprint gets “not here” for it.
- **`ferry uninvite` works at once,** even on a line that’s open. It doesn’t take back what they copied, or the address they saw.
- **A public shelf shows its address, its name and every title** that isn’t private, to whoever can reach that computer.

## What the one you ask learns

| When you | They learn |
|---|---|
| Copy a chapter | Your address, which chapter, when, and how far you’d got if you stopped and carried on |
| Copy a chapter several people have | Each of them learns that you’re after it, and that you’re still at it: while pages come, everybody is asked every couple of seconds what they have. **Only people whose own shelf listed that chapter are asked** |
| Save a catalogue with `--from` | The publisher sees your address, when you connected and which shelf lists you fetched. With `--wait`, the publisher can see repeated checks of the signed notice. Search words and the previous folder stay local. No comic pages are requested |
| Export with `--saved` or read an existing catalogue offline | Nothing. Export uses the latest signed listing cached by a recent `copy` or `copy --opened`. Reading a catalogue doesn’t add the publisher as a download source |
| List a whole library, and open chapters later | At first, only that you took every list and some covers. Then each chapter as you open it |
| Look for something new | Your address, and that you’re still interested. If nothing changed, it’s one small question |
| Have a damaged page mended | Which page of yours went bad. Only people whose shelf listed it are asked, and whoever you name yourself. While you’re sharing, this happens by itself |
| Copy from a plain file server, with `?plain` | The same as any website. **Anybody on the way can read it too,** because it isn’t a private line |
| Connect to a server, browse or save chapters | The server sees your address, any sign-in you supply and which lists and files you request. Ferry saves connection details on this device |
| Read one page from a server | The server can see each page you request and when. It may record those requests and move your bookmark, even when Ferry asks Kavita to leave it alone. Ferry does not send your local reading place when streaming. The Apple apps also ask for the next few pages before you reach them, so the server can see up to four pages you never open. Recent pages stay in memory until you quit. Each passes through a temporary file that is deleted as soon as it’s read |
| Compare places or use the server’s place | The Komga or Kavita server gets your usual sign-in, the catalogue request and the ID of the book or chapter you asked about. It doesn’t get your local page |
| Send my place | That same server also gets the page or that you’ve finished. Kavita gets the library, series and volume IDs too. [Only when you ask](fitting-in.md#compare-reading-progress) |
| Ask AniList for details | AniList sees your address and the title you send, even for a private series. You choose which details to keep on your own devices |
| Bring in your list from AniList, by name | AniList: your address, and the name you typed. A list from a file asks nobody |
| Read a dock in a browser | Your address, and each page as it’s fetched |
| Read a public shelf in a browser, from another computer | The same. **Anybody on the way can read it too,** because browsers can’t open a private line |

`ferry` doesn’t call us. It has no analytics and sends no reports. `ferry update` asks GitHub for the newest version, and only when you run it.

## What’s written down

| Where | What |
|---|---|
| On your computer | Your comics, what you’ve read, whose shelves you’ve copied from, the invitations they gave you, signed shelf listings cached by `copy` and `copy --opened`, and the names you gave your guests. Ferry’s own folder can only be opened by you. One you chose with `--data` is left as you had it |
| On your computer or phone, in `online.json` | For chapters you read from a server without keeping them: your page, bookmarks, the reading direction you chose, the titles of the series and the chapter, what comes after it and when you last read each. Only the Apple apps write it, and only you can open it. It isn’t shared, paired or exported. Forgetting the server leaves it there |
| On your computer or phone, if you started [reading stats](#reading-stats) | How long you read each chapter for in each hour, and the days it was counting. A chapter from a server is only counted as “Read from your servers” |
| In the directory you give `ferry catalogue` | The shelf owner’s signed notice in `by/KEY.json` and the root list and parts under `f/`. Anyone with these files can read the metadata. A signature authenticates the list to the key you checked separately. Only local history can flag a return to an older version automatically |
| In a [discussion folder](communities.md) | Anyone with the files can read the words, including spoilers and retracted comments, see who voted and identify a writer within that group. Your signing keys stay in private data |
| In a file you made with `ferry export` | Everything you’ve read, marked and remember, your private series too. Nothing in it lets anybody in, but **anyone you give it to can read it** |
| About people who copy from you | **No record of who read what.** While it runs, Ferry remembers the addresses it’s talking to: for a few seconds, which page each had last, and for a day, how much each was sent. It keeps those in memory. On disk it writes the day’s total and an upper bound on the most sent to any one guest. After a restart, Ferry counts that upper bound against each guest until the daily reset. This can leave a new guest less to download. Older versions saved only the total, so Ferry uses that if the bound is missing. The index also records how many people are being sent something now and which works, with no addresses |
| On somebody else’s ferry or dock | Whatever they choose. A changed ferry, or an ordinary web server, can keep a log |

## Who might attack a reader

| Who | How | Today |
|---|---|---|
| A scanner | Asks every home for every book | **Closed.** It finds that a ferry is there, and nothing else, unless the shelf is public |
| Somebody running many ferries, to watch | Waits for you to ask one of them | You only ask people who invited you, public shelves and docks you chose. Any of those could be watching |
| A publisher marking copies | Gives you a version nobody else has, and waits for it to appear | **Open.** `ferry` notices only if it’s shown both versions, and it asks one place. The [web reader](../prototype/ferry.js) compares every dock it was given |
| A publisher’s own server | Writes down your address, each chapter, and when you look for news | **Open.** The same as any website |
| Somebody on the way: your provider, school or work | Watches the line | A private line hides the contents. Addresses, timing and volume remain visible. Someone with a public chapter list could recognise a chapter by its page sizes |
| Somebody holding your phone or laptop | Opens the app | **Open.** There’s no lock in the app. The `forget-history` command can clear current reading progress after a preview. Bookmarks and previously saved backups remain |
| Another account on your computer | Reads Ferry’s files | **Closed,** for Ferry’s own folder. Your comics are as open as you left them |
| Another program on your computer | Opens your own page | **Closed** to a program that isn’t you, because the link has a secret in it. A program running as you can read the file it’s in, just as it can read your comics |
| Your own pictures | A photo or a scan can hold where and when it was taken | **Open.** Nothing takes it out, and nothing warns you yet |
| A hostile file | Attacks the program that opens it | Partly. There are limits for everything Ferry opens, and it’s Rust with no unsafe code. [The box around it on Linux](downloads.md) isn’t in the program yet |
| A thief with a publisher’s key | Signs a bad release | Partly. [A spare code](../spec/README.md#replacing-a-key) moves the name to a new key. Asking you when a lot disappears at once isn’t built |
| A changed copy of the app | Reports what you read | Can’t be stopped inside somebody else’s copy. Get yours from [our downloads](downloads.md) |
| Somebody you invited | Tells others | Can’t be stopped. End their invitation |

## What we can’t stop

- **Somebody you invited** sees what you shared and your address, and could pass both on.
- **Your internet provider** can see the addresses, times and amount of traffic. Public page sizes may give away the title.
- **A page’s name is its fingerprint,** so anybody with the same page can recognise it. Hiding the name wouldn’t help, because they can work it out too.
- **What’s been copied stays copied.**

# Proposed, not built

**None of this protects you today.** It’s a plan for letting strangers help each other without a list of who reads what. It waits for more testing, and for somebody outside to review it.

## What has been checked locally

The [relay rules](../core/integrations/src/relay.rs) and [tests](../core/laws/relay.rs) cover a proposed choice. In Fast mode an unanswered question means wait for permission. A refusal stops further prompts. Friends only rules out passing traffic for strangers even after an earlier yes. Helping a friend requires a current invitation and a separate agreement on both sides. Either side can end it. A replacement invitation needs a new agreement.

**Ferry runs no relay, and never uses one you didn’t choose.** [A helper](#when-another-home-calls) is a program somebody you know runs, for invitations only, and it isn’t part of this plan. These tests use invented invitation identities. They save no permissions, publish no addresses and carry no traffic. The rules leave [existing guest and public access](#who-can-ask-your-ferry) unchanged. Whole-shelf guests can still receive later shared additions.

## The idea

Two things in every home, kept apart:

- **Your shelf** is what you keep and read. Your devices and invited guests could ask about it. Public shelves would still be visible to anyone who can reach them.
- **Your cargo** would be a set amount of space, filled with sealed pieces of other people’s public comics. You don’t choose them. So what a stranger can learn from your home is what it was given to carry, and that says nothing about what you read.

The proposal routes cargo through helpers. The nearest helper sees your address, timing and traffic volume. A helper at the far end sees which carrier was asked. **Even one helper might recognise a chapter.** Public lists include page sizes, and a sequence of transfers could match one list. The model below doesn’t test that risk.

## Two settings

| | **Fast,** the default | **Friends only,** if you choose it |
|---|---|---|
| Your own devices and friends | Straight to them | The same |
| The publisher’s own dock | Straight to it. It sees your address and what you fetch, like any website | Through other ferries |
| Anybody else’s public shelf | Through other ferries | The same |
| The ferry next to you, for cargo | A friend’s first. If every friend’s is asleep, a stranger’s steps in | Only a friend’s. If they’re all asleep, it waits |
| When your home carries cargo | One ferry meets strangers for you | Two, so the one that meets strangers doesn’t know your address |
| Passing things on for strangers | You’re asked once | Off |

**What Fast gives up.** The one ferry that meets strangers for your home would know its address and its throwaway key, and so which pieces it holds. The design aims to keep the reader’s identity separate from that information. Traffic patterns could still link them.

**A ferry that passes things on for others has to be findable,** so its address would be on a list. That’s why carrying and passing on are two switches.

## Who counts as a friend

Three things that stay separate:

| | |
|---|---|
| **Your devices** | Paired. They share your secret, and they aren’t friends |
| **Somebody you invited** | Can see and copy your shelf. It goes one way |
| **A friend who helps** | You have an invitation between you, either way round, **and** they said yes to passing things on for you |

Opening somebody’s link, or following a public shelf, never makes them a friend. Either side can stop helping at any time, and ending the invitation ends the helping too.

They’d be told what it means. The friend: “Their downloads will look like they come from your home.” You: “Sam can see when you fetch, and how much.”

## What a pretend network says

These are from [a pretend network](../research/README.md#passing-things-on-for-strangers) of 4,000 made-up homes with made-up habits. **It isn’t the real core, and it isn’t a promise.** Somebody watching runs 30 ferries, about 1 in 20 of those that pass things on. Each run uses one setting. Homes have four friends on average unless marked otherwise, and try to fetch ten chapters a month for three years. [All the numbers](../research/near-ferry-pieces.results.txt).

| | Caught at least once | Neighbour linked at least once | Chapters that wait | Sent each month by a home that passes on |
|---|---|---|---|---|
| Fast | 10.6% | 15.7% | 8.2% | 2.0 GB |
| Fast, fetched up to a day ahead | 11.1% | 16.0% | 0.2% | 2.3 GB |
| Friends only | 0.0% | 10.5% | 48.9% | 1.6 GB |
| Friends only, with 8 friends | 0.0% | 13.8% | 28.5% | 2.2 GB |

**Caught** means the watcher could match a reader’s address to a chapter under the model’s assumptions. **Neighbour linked** means the watcher saw a chapter and the address of the helper next to the reader. That address belongs to the helper.

[Extra simulations](../research/near-ferry-limits.results.txt) test how much the assumptions matter.

- **How much was seen?** On Fast, 10.6% of readers were caught at least once. The watcher saw 5.5% of all planned chapters, or 52.0% of those planned by caught readers. Direct visits to a publisher’s dock are outside that count. The dock sees them.
- **Who else was there?** The original model counted homes using one neighbour over a whole round of about three days. Spread across those days, 90.6% of Fast requests linked to a neighbour had no other home using it in the same hour. This doesn’t identify the reader or measure simultaneous transfers.
- **Friends only assumes trusted friends.** Its zero follows from that assumption. When each friend’s ferry had a 5% chance of reporting its observations to the watcher, 4.5% of readers were caught.
- **The watcher’s share matters.** With six watching ferries, the share of readers caught fell from 46.5% at 100 homes to 2.4% at 4,000. The watcher’s share of public relays also fell from 28% to 1%. With the watcher’s share near 5%, 9.7% to 12.5% were caught across networks of 300 to 12,000 homes.
- **Speed and traffic patterns are unmeasured.** The model counts delays before a request can start, not transfer times. It offers no protection against someone watching both ends.

## Still open

- Somebody could make throwaway keys until they’re given the pieces they want. Nobody has fully solved that.
- Where a ferry gets its list of others, and whether a crowd of fake ones could bend it.
- Whether the timing of forty small questions gives a reader away.
- How a friend who helps isn’t blamed for what you fetch.

# Forget reading progress

Run `ferry forget-history Books --data HOME` to see how many chapters would be reset. Nothing is cleared until you repeat the command with `--confirm CODE` using the code from that preview. If your progress changes, preview again. With `--json`, `count` is the number of chapters, `confirm` is the code, `forgotten` is zero until you confirm, and `stats` is whether there are reading stats to clear. `owed` is whether something that was forgotten is still in Ferry’s files, because another program was using them. Ferry tries again each time it opens the shelf. This command is only available to a person.

Ferry clears the saved page and finished status for every edition of each started chapter in the current index. Identical pages share progress, even across folders in the same profile. Files missing from the index keep their progress unless their pages still appear in it. Books, bookmarks, tags, ratings and remembered entries stay.

Sync your paired devices before clearing, then sync them again afterwards. Ferry keeps a dated reset so an older copy cannot bring back the previous page. A newer reading change can win on sync. The reset does not erase backups or past sync files, and a device that stays offline keeps its copy.

It doesn’t cover chapters you read from a server without keeping them. Those places are in `online.json`, in Ferry’s data folder. Quit the app and delete that file to forget them all.

Clearing your progress clears your [reading stats](#reading-stats) for that shelf too, on that device. The preview says so if there are any, even when there’s no progress to clear.
