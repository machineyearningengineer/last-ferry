# Members, early chapters and comments

**Invite-only communities work in the Apple apps and from the command line.** You can also keep a discussion in a folder of your own. Group owners can delegate moderation. Public hosting and payment are still planned. The [prototype](../prototype/community.mjs) tries some of those ideas with fictional supporters.

## Use a community in the app

Choose **Discuss this chapter** from the reader’s **•••** menu or at the end of a chapter. The first time, start a community or join one with a link. **⋯ → Your communities** has the ones you’re in.

- **Start one.** Give it a name, and the name others will see for you. Then invite each person by name and send them their link or let them scan the code.
- **Join one.** Paste the link. Ferry says what it’s for before you join, and never joins by itself.
- **Talk.** Say something about the page you’re on or the whole chapter. A comment about a page stays covered until somebody has read that far.
- **While the host’s Ferry is closed,** you can read and write. What you write is sent when it’s open again.
- **Everybody needs the same copy of the chapter.** That means one of you copied it from the other, or you both got it from the same publisher. Two people who each added the files themselves don’t see each other’s comments. A chapter you only read online can’t be discussed.
- **Report a comment.** Press **Report** under it and say what’s wrong. Only the host is told. What came of it shows under the comment, and under **What was decided and reported**.
- **Look after one you started.** When there’s something to look at, the discussion and **Your communities** say how many. You read the comment there, then hide it or leave it up. What you decide shows where the buttons were, and nothing moves until you leave the page. Hiding and removing both ask for a reason, and you can leave it empty. A comment about a page you haven’t reached stays covered until you press **Show it**, and so does what was written about it.
- **Ask the host to think again.** If your comment is hidden or you’re removed, you see that, and why if they said. You can ask once for each decision, as long as there’s still a host and a community to ask. The host sees what you wrote beside what they decided, and can take it back.
- **Slow things down.** Under **Who can comment**, choose everybody, everybody slowly or people you trust. Press **Trust** beside somebody to let them past it.
- **See what was decided.** Everybody can read it. The host can take most things back there, and it says so if something’s still hidden, or if somebody needs a new link.
- **Leave.** It goes off your list, what you said stays there, and the same link lets you back in. The host isn’t told.
- **Your Mac and your iPhone count as two people.** Each needs its own link.

After building for Mac, run `python3 app/tests/talk-mac.py` to try it with two people, two libraries and the real app.

## Open a discussion kept in a folder

In the discussion, choose **Use a folder instead**. Enter the community public key and choose the existing local discussion folder with its signed rules. Ferry checks the folder each time. Cloud placeholders and folders inside the library are refused. This never selects or changes the folder for device sync.

Switch communities to see their separate threads. **All my communities** combines the selected local folders for this release. Each post shows its source, and you must choose one community before composing. Open **Discussions** from a series to choose the chapter. The reader shows top comments and can narrow them to the current page. Check the destination before signing. Only that community receives the post. Existing copies can survive retraction. Folder access and the list of identities you can retract from this screen last for this session. Reopen the folder next time.

After building for Mac, run `sh app/tests/discussion-native.sh` to check the signed folder, posting, reading, retraction and refusal of a replacement directory with temporary data.

## Start a community from the command line

Whoever starts a community keeps it on their own computer. Everybody else needs a link from them. There’s no list to search, so nobody finds it without one.

```sh
ferry community "Night Garden" --about "Night Garden" --as "Dawn" Books
ferry share Books --network
ferry community-invite "Night Garden" Ben Books
```

`--as` is the name others see beside what you say. Leave it out and they see the community’s name, until you comment with a name of your own. That one is kept.

Keep sharing while people use it. Send each person their own link, and send it somewhere private. The first person to use a link joins with it, and after that it’s no use to anybody else. If Ferry can’t work out an address they’d reach, give one with `--at`, like `--at 100.64.0.7:7077`. A member can’t see your shelf, and somebody you invited to your shelf can’t see the community.

Here’s what Ben does with it:

```sh
ferry community-look LINK Books
ferry community-join LINK "Ben" Books
ferry comments "Night Garden" RELEASE Books
ferry comment "Night Garden" RELEASE Ben "Look at the clouds" Books --page 4
ferry community-sync Books
```

`community-look` says what the link is for without using it. `comment`, `comments`, `respond`, `replies`, `rules` and `moderate` leave out the folder, because Ferry looks after the files. Use `all` instead of a release to read every chapter’s comments. Each one comes with the series and chapter its writer’s Ferry called it, because you may have another copy. Nobody signs those words, so treat them as a hint.

**When the host is away.** Write as usual. Your comment is kept and sent once their Ferry is back, and `ferry communities Books` says how many are waiting. While your shelf is open, Ferry tries about once a minute. `community-sync` tries now. One host that’s away never holds up another community. If a lot is waiting, or a line breaks, `community-sync` says the community is `partly` done, and the next sync carries on from there. If what’s kept on your disk for one community can’t be read, it says `unreadable` and the others carry on. If the host’s address changes, ask for a new link. The host runs `community-invite` again with the same name, and you stay the same member. An earlier link for that name stops working if nobody has used it. If somebody hasn’t joined yet and lost their link, add `--again` to end it and make another. That never removes anybody, even if they joined a moment ago.

**When the host doesn’t keep it.** Comments may be off, or a chapter may be full. `comments` then says why beside your comment, and `communities` counts it as `refused` instead of `waiting`. If that could change, Ferry tries again after the host decides something new, or after an hour, and never ahead of your other comments. You can take it back like any other. If you take back a comment before it’s sent, the host never gets it.

**Sent twice by mistake.** Give `comment` a `--once` with any text of your own, up to 4,096 characters. The same text for the same chapter answers with the first comment and writes nothing new. If you’ve taken that comment back, it’s said again.

**Nothing hidden.** Names and comments can’t have characters nobody can see, ones that turn the words round, or a pile of marks on one letter. Ferry says so when you write one, and takes them out of older comments when it shows them. Names that look the same because of one come out the same. Letters from two alphabets can still look alike, so compare the keys if it matters. The flags of England, Scotland and Wales are made of hidden characters, and those three are the only ones that go in.

**What the host sees.** Everything. They see every comment, who wrote it, who voted, your address, and the series and chapter you named. It’s private from people outside, and it isn’t secret from the host. Other members’ Ferries get every comment too, including hidden ones and ones waiting for review. Ferry doesn’t show those, but somebody could open the files.

**Somebody has to go.** `ferry community-remove "Night Garden" Ben Books` ends their link at once, even while they’re connected, and hides what they said. A new link doesn’t let the same writer back in. They could still ask for a new link as somebody else, so only send links to people you know. What they already fetched stays on their device.

**Somebody else used the link.** The first person to use a link joins under the name you gave it, and Ferry can’t tell who that really was. So the person you meant hears that it’s used. Send them another link with the same name, and once they’ve joined, `community-members` shows two people with that name, each with an `id` and when they joined. The one you meant can tell you which they are, or look at who wrote what. Then `ferry community-remove "Night Garden" ID Books` removes only the other one and hides only what they said. While two people have a name, the name alone asks you which one. `ferry community-invite "Night Garden" ID Books` makes another link that only that member can use.

**Something’s wrong with a comment.** A member runs `ferry community-report "Night Garden" COMMENT "Why" Books`. It goes to the host at the next sync, and to nobody else. Nothing other members can read shows that you sent one. The host runs `ferry community-reports "Night Garden" Books` to see each reported comment, who reported it, what they said and how many of their earlier reports were dismissed. A comment about a page the host hasn’t reached stays covered there, and in `community-log` too, until they read that far or add `--reveal`. If their comics are on a drive that isn’t connected, everything about a page is covered. What the members wrote about it isn’t covered. Reports never hide anything by themselves. The host then picks one:

```sh
ferry moderate "Night Garden" hide COMMENT Books --release RELEASE --why "No insults"
ferry community-remove "Night Garden" Ben Books --why "Spam"
ferry community-dismiss "Night Garden" COMMENT Books
```

Once a comment’s reports are dismissed, new ones about it are closed as they arrive. Give `community-dismiss` a member’s id to close everything they reported. If a comment was hidden just before your report arrived, and it’s shown again later, you can report it again.

**You were hidden or removed.** `communities` and `community-log` tell you, with the host’s reason. `ferry community-appeal "Night Garden" DECISION "Your side" Books` asks them to think again. You get one for each decision, while it still stands. The host sees it in `community-reports`, and either dismisses it or takes the decision back.

**The host got it wrong.** `ferry moderate "Night Garden" undo DECISION Books` takes back any decision. The old one stays in the record, marked as taken back. Everybody has the comments back at their next sync, and somebody who was removed gets back in with the link they had. If another decision still applies, the answer says so, and that one needs its own `undo`. Find it in `community-log`. Somebody you banned and then removed has two. Taking back an `unban` can ban somebody again, and the answer says that too. If their old link can’t be opened again, it tells you to send a new one.

**A raid.** Somebody who joined in the last 7 days can have 20 comments an hour accepted, and all the new people together can have 100. The rest wait on their own computer and go later. `ferry moderate "Night Garden" trust WRITER Books` lifts that for one person. When that isn’t enough, `ferry community-pace "Night Garden" slow Books` makes everybody wait 5 minutes between comments, and `trusted` only takes comments from people the host has let speak. `open` goes back. None of them removes anybody. Votes aren’t slowed down, but under `trusted` they wait like comments do. Taking back your own words never waits.

**What was decided.** Any member can read `ferry community-log "Night Garden" Books`: what, when, why, and whether it was taken back. It never shows hidden words, except to the host and whoever wrote them. Everybody can read a reason, so don’t quote the comment in it. The reason and the time are the host’s word. The decision itself can’t be changed afterwards, but those two could be. Each Ferry keeps the first ones it hears, so if the host changes them later, two members can have different reasons for the same decision. When something is hidden, the log doesn’t say whose it was. That’s only what Ferry shows. The comment and its writer are still in the files every member’s Ferry has.

**Leaving and ending.** `community-leave` takes a community off your list. What you sent stays there, and anything still waiting is only sent if you come back. The same link lets you back in until the host ends it. `community-end` ends every invitation and deletes nothing. If somebody stole your key and you restore it with `--stolen`, every community invitation ends along with the others.

**Limits.** Each member can send 256 comments and votes in one chapter and 4,096 in all. A chapter takes 4,096 and a community holds 12,288. The host’s own only count towards those last two, and Ferry says so when there’s no room left. You can vote for a comment once. What somebody said stops counting once they’re removed or banned, and comes back if you `unban` them. It stays on your disk until then, and with those, one community never keeps more than 32,768 messages, or 16,384 in one chapter. The last 4,096 of those in a chapter are only for taking something back, and the whole community shares them. Once they’re used up too, nobody can take anything back in that chapter until the host makes room. Somebody you banned with `moderate` keeps their link. They only hear what you decide, so once you `unban` them everything goes on by itself. After `community-remove`, `undo` lets them back in with the link they had, and `unban` alone doesn’t. An open Ferry asks each hour whether an invitation that ended works again, or about every minute if somebody was removed. You can invite 500 people, and another link for somebody who has joined doesn’t count. Members don’t use up your daily sharing limit or wait for a pause, because those are about copying comics. Everybody in a community needs a Ferry with these controls. An older one still swaps messages, and still hides, bans and changes the rules when the host does. But once the host lets somebody speak, slows things down or takes a decision back, it takes no more decisions. From then on it keeps showing whatever gets hidden next, and `community-sync` says `partly`. Decisions it took before you update it have no reason or time afterwards. If you go back to an older one after updating, its `comments` can’t be read until you update again. Only the host decides the rules for now. Somebody they made a moderator can’t moderate from their own Ferry yet. Comments aren’t shared between your paired devices.

## Try a discussion in a folder of your own

This way there’s no host. You share the folder yourself, however you like.

Choose an existing folder outside both the library and Ferry’s private data. Use one folder per group. Exchange that folder with readers you trust. Nobody needs an account. Each writer keeps a separate signing key for each group.

Use the group’s public key from `ferry group Dawn Books --json` or ask its owner for the key and an exact release from `ferry shelf Books --json`. Replace the capitalised values below. Use an empty Books folder to follow a discussion without keeping the book.

```sh
mkdir Talk
ferry comment GROUP Talk RELEASE Robin "Look at the clouds" Books --page 4
ferry comments GROUP Talk RELEASE Books --json
ferry replies GROUP Talk Books --wait 60
ferry replies GROUP Talk Books --seen ID
ferry comment GROUP Talk RELEASE Ash "I missed that" Books --reply ID
ferry respond GROUP Talk RELEASE ID vote Books
ferry comments GROUP Talk RELEASE Books --top
ferry respond GROUP Talk RELEASE ID retract Books
```

Use the ID printed when posting. Only another reader can vote. Only the writer can retract. Replies keep their parent’s page or place. The saved reading position determines which comments are shown. Use `--reveal` to read ahead. A name can be reused by anyone, so compare the public keys too.

**One series.** Use `ferry comments GROUP Talk RELEASE Books --series` with a release on your shelf. Ferry shows discussions for the releases grouped with it on this device. Every comment keeps its original release ID. Use that ID when replying. Each chapter’s saved page protects its own spoilers. Comments without a position are visible even on chapters you haven’t started. Readers who group their books differently may see a different set of chapters.

**One moment.** For a recording, use `ferry comment GROUP Talk RELEASE Robin "Here comes the boat" Books --place '{"file":1,"seconds":45}'`. Files count from one and seconds from zero. Use either `--page` or `--place`. Without a local copy Ferry can check the location format but cannot check the recording or its duration. A saved comic page never uncovers a timestamp. Use `--reveal` in `comments` or `replies` to see it along with other spoilers.

**Replies.** Run `replies` to see unread replies across chapters, or use `--wait` to wait up to 300 seconds. Ferry checks every two seconds while waiting. It needs an existing local identity and scans the folder each time. A reply to yourself never alerts you. Replies to withdrawn messages are omitted. Use `--seen` with a reply ID to acknowledge it privately. Spoiler protection applies unless you use `--reveal`. No background service, device notification or shared read receipt is involved.

**What travels with the folder.** Anyone who can open it can read the plain text, including covered spoilers, see who voted and copy the signed messages. Retraction hides the text in Ferry. The original file remains readable. A folder owner could omit a retraction or remove messages. Keep the files together when moving the discussion. A folder you share yourself has no server or automatic sync. Comments entered on a command line may also remain in shell history.

**What stays private.** Back up the `groups` and `discussion` directories inside Ferry’s private data separately. They contain signing keys. Never put them in Talk. Paired devices do not yet share these identities. The discussion commands are unavailable to agents over MCP. This local trial allows 4,096 distinct verified comments and votes per release. Retractions don’t use those slots. Each group can have 4,096 valid decisions. The rules show how many decisions Ferry ignored. With more than 16,384 candidates for a release or group, Ferry stops instead of showing a partial history that could bring back withdrawn comments.

## Moderate a discussion

Run `ferry group Dawn Books` to create a group or look up its key again. The name stays local. The owner posts under the group key. A reader who chooses the same name on another computer gets a different key.

```sh
ferry rules GROUP Talk Books --preset normal --blocked "plot twist"
ferry comments GROUP Talk RELEASE Books --review --json
ferry moderate GROUP Talk approve ID Books --release RELEASE
ferry moderate GROUP Talk hide ID Books --release RELEASE
ferry moderate GROUP Talk grant WRITER Books
ferry moderate GROUP Talk revoke WRITER Books
ferry moderate GROUP Talk ban WRITER Books
ferry moderate GROUP Talk unban WRITER Books
ferry rules GROUP Talk Books --json
```

Use the writer’s public key from a comment. Only the owner can appoint moderators or replace the rules. A moderator can review posts and ban ordinary writers. Review still covers spoilers unless you add `--reveal`. Bans hide existing posts and votes. Unbanning leaves individual decisions and retractions in place.

Only a [community Ferry looks after](#use-a-community-in-the-app) has `undo`, `trust`, `--slow` and `--why`. In a folder you share yourself, Ferry refuses them. An older Ferry can’t read those decisions, and it would lose the whole discussion at the next one.

- **Quiet** holds ordinary readers’ posts for individual approval.
- **Normal** holds a writer’s posts until one is approved. Approval can make their other posts visible too.
- **Lively** lets everyone post immediately. Groups without rules start here.

The default is immediate publication, including a writer’s first comment. Communities may change that. The approved direction is to let each community choose, order, replace and remove individual filters, including its own text scanner. This is planned work.

One proposed design uses editable starter sets. Each filter returns allow, label, collapse, hold or hide with a reason. Filters cannot delete messages, ban people or act outside their group. Explicit moderator decisions take precedence. A scanner failure leaves the comment visible and alerts moderators. Retraction remains available. Tell people where their text will go before using any external scanner. Reader filters affect only that reader’s view.

Each preset replaces the previous settings. Include `--blocked` with up to 100 phrases separated by newlines to hold matches in names or text, even from moderators. Ferry compares lowercase words with spaces collapsed. Explicit reviews take priority. Changing the preset also changes how earlier unreviewed posts appear. Add `--pause` to stop newcomers posting or `--off` to stop everyone posting through this command. Writers can still retract. Other software can write directly to the folder.

**Check the history before joining.** Get the owner’s group key and latest decision ID separately from someone you trust. Run `ferry rules GROUP Talk Books --expect ID` before opening the discussion. It accepts that decision or a history that extends it. Without this check a first-time reader can accept an intact older copy. Ferry remembers the latest verified decision privately and refuses missing links, conflicting branches and rollbacks on later visits. Exchange decisions in order. If two moderators sign concurrently on separate machines, stop and restore the agreed history. Readers who already accepted a different branch will refuse it. See the [history trial](../research/moderation-history.md).

## Move or recover a local group

1. Pause writes by agreement with everyone who can change the folder. Finish exchanging outstanding files. Run `ferry rules GROUP Talk Books --json` and save the group key and `latest` value separately. A group without decisions has no checkpoint.
2. Copy the entire shared folder. Compare its files byte for byte with the source while both are available. The decision ID alone cannot detect missing posts, votes or retractions.
3. To move ownership, privately back up both `groups` and `discussion` from the owner’s data directory. Restore them into a fresh private data directory. Keep the old copy offline. Two active copies of one key can sign conflicting changes.
4. On the destination, run `ferry group Dawn Books` with the original local name and compare the public key. Stop if it differs. Run `ferry rules GROUP Talk Books --expect ID` with the saved decision ID. Compare the latest ID, roles and review queue with the source before resuming. Readers can use the same check without receiving any private files.
5. If verification fails, preserve both folders and recover the missing files from a trusted copy. Avoid deleting local checkpoints. There is no automatic branch merge or owner key recovery. Losing every private backup means the group must agree on a new owner key and start a separate discussion.

This procedure preserves raw files, including hidden and retracted words. The [prototype migration](../research/community-migration.md) uses a different format and a deletion ledger. It cannot restore a CLI discussion.

## Community plan

It’s for a group with paying supporters that already runs a site or a server. Somebody reading alone never sees any of it.

## Three pieces

| Piece | What it is |
|---|---|
| **Key** | Proves you’re the same person as before |
| **Signed message** | A comment, a vote, a report, a request, a ban, or taking one back |
| **Group** | A key with a list of members. Each has a level and an end date. A source and a community are both groups |

**Your books never depend on any of it.** Lose every key, and every book you have still opens.

- **You get a key for each group you join,** so two sources can’t compare readers.
- **Your paired devices share those keys,** closed in the same notes as your reading places. No action ever gives a key back in its answer.
- **In a browser, you sign in on the source’s own site.** A browser can’t open a private line.

## Paying, and early chapters

1. You pay wherever the source takes payment.
2. A small page checks your email and gives you a link. It works once, for ten minutes, and only after you press a button, so a program that checks your mail can’t use it up.
3. Opening it ties your key to that payment. **One payment has one current key.** A new link ends the old one.
4. When you renew or cancel, the end date moves.

- **Your level and any ban belong to the payment,** so a new link doesn’t get round them.
- **You have access for what you paid for, and a few days more.** A source’s broken server doesn’t lock you out. A refund ends it at once.
- **Early chapters sit on a second shelf, in a folder of their own.** Older Ferry programs refuse that shelf. Your early copy stays out of every folder you share until the chapter is public, because an older Ferry would share it.
- **They aren’t encrypted.** What you downloaded always opens. A changed app can leak one, and we don’t fight that.

| You have | To read on a new device |
|---|---|
| A computer running Ferry | Scan its code. Your devices pass the membership between them |
| Only your old phone | Not possible yet. Pairing one phone with another is part of the first step |
| Nothing left | Prove your email where you pay, and open a new link |

There’s no limit on devices, because we’d have to track them and a changed app could lie. A group can set a daily download limit for each membership. That slows sharing and doesn’t stop it.

## Who owns what

| Thing | Signed by | Removed by |
|---|---|---|
| A release | Its publisher | The publisher [can ask](decisions.md#yes). Your own copy stays |
| A comment or picture | Whoever wrote it | Its writer, or a moderator there |
| Members, levels, bans and what’s hidden | The group | The group |
| Payment details | Nobody in Ferry | The payment service |

A group can hide your words. It can’t change them, or write any for you. Copying a book gets you the book. Keeping its comments is a separate choice.

## Running one

- **Every feature has a switch, and off never deletes.** While comments are off, you can still take yours back and leave.
- **Three places to start:** quiet, normal and lively. One `rules` action holds every switch.
- **Reports make one queue:** keep, hide or ban, many at once, with an undo. A report never deletes anything. Erasing is separate and permanent.
- **Votes only go up** to start with, and only totals show.
- **Comments about pages you haven’t reached stay covered.**
- **Rules do the dull work with no AI.** Newcomers wait, blocked words wait, and one switch pauses newcomers during a raid.
- **A ban covers all of somebody’s devices there.** In an open group a new key is free, so it only slows them down. With payment or an invitation it holds better.
- **No switch turns off** checking signatures, the moderators’ log, leaving, or a private way to report something illegal.

## Agents

| Level | It can |
|---|---|
| Suggest, where it starts | Read the queue and propose |
| Moderate | Hide things, and undo it |
| Manage | Propose bans, levels and switches. A person says yes somewhere the agent can’t reach |
| Never | Keys, pairing, owners, payments, erasing |

An agent has its own key and its own Ferry folder, and the group refuses whatever its level doesn’t allow. A comment is written by a stranger, and one could be written to trick it. **An agent that can type commands as you can’t be held back,** so we say so.

## Pictures

Off until the owner turns them on. Your device shrinks them and removes where they were taken, so our program carries no video code.

| Limit | Starts at |
|---|---|
| Each comment | One |
| A picture | 1,280 pixels and 300 KB |
| A moving one | Silent, 6 seconds and 1 MB |
| Each person | 3 a day, and 50 MB a month |
| The whole group | 5 GB. After that, words only |

You paste them, drag them in or choose them. There’s no search built in. A picture you paste as a link is fetched once and kept with the group, or the other site would learn who’s reading. Anybody hosting strangers’ pictures should get legal advice first.

## The order

| Step | What | Finished when |
|---|---|---|
| **1. Charge** | One level, a key for each group, the second shelf, links that work once, one payment service | Ten made-up supporters pay, read early and move to a new phone. It survives a stolen key, a dead server, and an old Ferry pointed at the same folder |
| **2. Talk** (invite-only works now, and came first) | A code that brings your name back, comments kept on disk, replies, taking back, hiding, bans, erasing, backups | A community moves to another server with nothing missing, and nothing erased comes back |
| **3. Run it** | Reports, the queue, `rules`, managing from another computer, agents that suggest | One person clears 200 reports in a few minutes, and a hostile comment can’t make an agent do anything |
| **4. Settle in** | Votes, sorting, covered spoilers, a group’s own links, agents that moderate | |
| **5. Pictures** | Still ones, then moving ones | They convert on a cheap phone |

**Every feature is in every copy, unless a shop refuses one.** Then that shop’s copy is built without it, and the others keep it. It’s left out when the app is made, never hidden behind a switch, because Apple doesn’t allow hidden features. If early chapters are refused on an iPhone, people read those on the source’s own site.

## Prototype trials

The [community benchmark](../research/community-scale.md) measures 1,000 and 10,000 fictional readers on one machine. The web reader now asks for at most 100 signed comments at once. These trials do not measure the capacity of a home server on a residential connection.

The [supporter trial](../research/supporters.md) exercises expiry, renewal, replacement keys, refunds and membership recovery with ten fictional supporters. The prototype checks timed passes on each action and counts active members only. The signed web request limit accommodates a 2,000-character comment and a site pass. A writer’s or issuing site’s previous key stops working once its replacement is observed.

A site sends a signed refund for a reader and a numbered term. That term and earlier terms cannot restore access. A later purchase needs a higher term. The private signed admission file includes member identities, expiry dates, bans, refunds and the last accepted message and key numbers. Restore it before accepting new messages. It excludes comments, votes, wishes and the event log.

### Moderation and recovery trial

The JavaScript prototype accepts a signed `rules` message from the owner. Quiet holds reader comments for review. Normal holds newcomers in an open group until their first approval. Lively shows new comments immediately. Blocked phrases in the name or words always wait, including moderator posts. A temporary pause can stop newcomers from posting. Turning comments off still allows a writer to retract. A rules change replaces the whole policy and leaves previous messages alone.

```js
await room.hear(owner("rules", { policy: {
  preset: "normal", blocked: ["example phrase"], pauseNewcomers: true
} }))
```

Moderators can approve, hide and ban within their authority. Hiding keeps the words. Only the owner can erase a comment with `owner("erase", {comment: id})`. Erasure and writer retraction leave the ID so replies keep their place. The private log records decisions and actors without copying comment text. It does not record every attempted action or provide an independent witness.

For a small local trial, [openCommunity](../prototype/community-store.mjs) stores signed content and the ledger together in SQLite on each accepted change. It needs Node 26, an existing private directory and the same group key on restart. Keep the key outside the database.

```js
const store = await openCommunity(file, key, { door: "open" }, { create: true })
const { room } = store
const { content, ledger } = store.snapshot()
const fingerprint = store.fingerprint // Keep this separately after the last write.
store.close()
const reopened = await openCommunity(file, key, { door: "open" }, { expected: fingerprint })
```

Creating a group refuses an existing file. Reopening refuses a missing database. A failed write stops the room until reopened. Use a single writer. The test covers a stale writer, abrupt exit and a parent process reading a committed snapshot. This implementation rewrites a whole snapshot per change. The 10,000-reader benchmark used memory and did not measure these writes.

For [migration](../research/community-migration.md), move the signed content backup and latest signed ledger. Use `{create: true, from: {content, ledger}, expected}` with byte buffers and the independently trusted current ledger fingerprint. A synchronous function returning that fingerprint can also detect a change during restore. Quiesce the source during the handoff. The new private database saves only the surviving words. Record its new fingerprint. [The model](../research/erasure.md) shows why verifying signatures alone cannot detect a stale pair.

**Limits.** A database opened without an external fingerprint trusts its own recorded version. Old files and independent copies can still contain erased words. The separate CLI discussion folder does not enforce these group rules. Public hosting and native controls remain open.
