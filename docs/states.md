# States and traps

Hidden state is where bugs live. Anything that can be in more than one state gets a table here, and the code refuses every move that isn’t in it.

## A request in a community

| State | Can become | When |
|---|---|---|
| Open | Claimed | A member says they’re working on it |
| Open | Filled | Somebody releases it |
| Open | Expired | Nobody asks again for 90 days |
| Claimed | Open | Nothing arrives in 30 days |
| Claimed | Filled | The person who claimed it, or a moderator, names the release |
| Claimed | Expired | Nobody asks again for 90 days |
| Filled | Nothing | The request is complete |
| Expired | Nothing | Asking again starts a new request |

Requests and comments run in the [community prototype](../prototype/community.mjs) only. The request table is called `WISH`.

## A comment

| State | Can become | When |
|---|---|---|
| Waiting | Shown, Hidden, Gone | A moderator decides, or the writer takes it back |
| Shown | Hidden, Gone | The same |
| Hidden | Shown, Gone | A moderator changes their mind, or the writer takes it back |
| Gone | Nothing | The words are deleted. Its place stays, so replies still make sense |

This one is `COMMENT` in the same prototype.

## A copy of a release

Never stored as a word like “complete”. Count the pages on disk against the list.

| State | How we know | Can become |
|---|---|---|
| Arriving | It’s in the queue, and some pages aren’t here | Paused, Whole, Forgotten |
| Paused | The same, with a file called `held` beside it | Arriving, Forgotten |
| Whole | Every page is in one CBZ, and it isn’t in the queue | Damaged |
| Damaged | A page’s fingerprint is wrong | Whole, once it’s mended |
| Forgotten | It left the queue, and its pages went with it | Arriving, if you ask again |

[`ferry/arrive.test.mjs`](../ferry/arrive.test.mjs) breaks a copy at each of these and checks that it comes back.

## A chapter on one of your devices

Which files are there says it, so nothing can remember it wrongly.

| State | How we know | Can become |
|---|---|---|
| Saved | Its file is on this disk | Listed, Removed |
| Listed | Only its signed list is here. The app says “not saved here”, who has it and when they last said so | Arriving, Removed |
| Removed | It’s in `.ferry-removed/`, with where it was | Saved or Listed if you undo it, Deleted after 30 days that this device was on |
| Deleted | Nothing’s here, and the fact that you removed it stays | Listed, if you undo it and another device still has it |

[What happens in each state, whatever happens to it](grid.md), has a square for everything we could think of, and the build fails if one is empty.

A chapter never goes from Saved to Deleted in one step, and [`research/proofs/Gone.tla`](../research/proofs/Gone.tla) checks that with one of three devices off for as long as it likes. [`ferry/gone.test.mjs`](../ferry/gone.test.mjs) does it with real ones.

## Two devices read the same chapter

If the tablet stops at page four and the phone then goes back to page one before they sync, both resume on page one. The reader offers the other position when it differs. Tap it to jump there, or keep reading to dismiss it. A jump can be undone. [Device test](../ferry/devices.test.mjs) · [Reader test](../app/app.test.contract)

## Another ferry, as we see it

One record for each ferry, kept while a chapter is copied. It’s [`core/src/crowd.rs`](../core/src/crowd.rs), and it runs against a pretend network of up to sixty ferries in [`core/laws/crowd.rs`](../core/laws/crowd.rs).

| State | Can become | When |
|---|---|---|
| New | Over | Its shelf never listed this chapter, so it isn’t asked at all |
| New | Ready | It says what it has, or answers without saying |
| New, Ready | Away | It can’t be reached |
| Ready | Resting | Nothing came. The wait doubles each time, and one good page ends the count |
| Resting | Ready | The wait is over |
| Away | Ready | It answers when eligible sources are checked again, about every two seconds during copying |
| Ready, Resting, Away | Over | It let us down 4 times in a row, or sent a whole page that’s wrong. For this chapter only |

A page is asked of one ferry at a time. If that goes wrong, it goes back for anybody to send, with the bytes that did come.

## Traps we found in our own code

| Trap | State |
|---|---|
| A claim wasn’t signed, so a stranger could remove a ferry from the list, or keep a dead one on it | Fixed, tested |
| A ferry that already held a release waited for somebody else’s list | Fixed, tested |
| One 8-second limit for a whole page, so a slow line could never load it | Fixed, tested |
| Two different notices with the same number were both accepted | Refused, tested |
| `number` meant both the chapter and the version | Step 1. `number` is the version. `label` is the chapter |
| A saved list meant “started” in one program and “finished” in another | Step 1. Count pages instead |
| A source could show an old shelf and say it was new | Copying refuses it, tested. The web reader still forgets the newest number it saw |

## Do we need the lists?

Yes. A fingerprint says what a page is. Only a list says the order, what’s missing and who published it. A list is written once and never edited. Its share of the transfer depends on the signature, the number of entries and the size of the pages.

One long shelf would be the wasteful part, because it changes every day. A shelf that points at other shelves fixes that. With 200,000 works, one new chapter costs 83 KB, where the flat list costs 7.8 MB. That’s arithmetic from `prototype/tree.mjs`. The real shelf isn’t built yet.
