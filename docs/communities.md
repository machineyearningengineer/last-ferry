# Members, early chapters and comments

**Chapter discussions work locally through the command line.** Membership, public hosting, payment and moderation are still planned. The [prototype](../prototype/community.mjs) tries some of those ideas with fictional supporters.

## Try a discussion

Choose an existing folder outside both the library and Ferry’s private data. Use one folder per group. Exchange that folder with readers you trust. Nobody needs an account. Each writer keeps a separate signing key for each group.

Use the group’s public key (for example a publisher key from `ferry people Books --json`) and an exact release from `ferry shelf Books --json`. Replace the capitalised values below. Use an empty Books folder to follow a discussion without keeping the book.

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

Use the ID printed when posting. Only another reader can vote. Only the writer can retract. Replies keep their parent’s page. The saved reading position determines which comments are shown. Use `--reveal` to read ahead. A name can be reused by anyone, so compare the public keys too.

**Replies.** Run `replies` to see unread replies across chapters, or use `--wait` to wait up to 300 seconds. Ferry checks every two seconds while waiting. It needs an existing local identity and scans the folder each time. A reply to yourself never alerts you. Replies to withdrawn messages are omitted. Use `--seen` with a reply ID to acknowledge it privately. Spoiler protection applies unless you use `--reveal`. No background service, device notification or shared read receipt is involved.

**What travels with the folder.** Anyone who can open it can read the plain text, including covered spoilers, see who voted and copy the signed messages. Retraction hides the text in Ferry. The original file remains readable. A folder owner could omit a retraction or remove messages. Keep the files together when moving the discussion. There is no server or automatic sync. Comments entered on a command line may also remain in shell history.

**What stays private.** Back up the discussion directory inside Ferry’s private data separately. It contains signing keys. Never put it in Talk. Paired devices do not yet share these identities. The four commands are unavailable to agents over MCP. This local trial reads at most 4,096 messages per release. It has no moderation or membership checks.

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
| **2. Talk** | A code that brings your name back, comments kept on disk, replies, taking back, hiding, bans, erasing, backups | A community moves to another server with nothing missing, and nothing erased comes back |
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
