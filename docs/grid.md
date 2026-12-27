# What happens to a chapter

Made from [`spec/grid.json`](../spec/grid.json) by `cargo gate make`. Every square says what happens and links to what proves it. The build fails if one is empty.

For any device of yours, a chapter is in one of these states:

| State | How we know |
|---|---|
| Saved | Its file is on this disk |
| Listed | Only its signed list is here |
| Arriving | Some of its pages are here |
| Removed | In the hidden folder, for 30 days |
| Deleted | Nothing’s here but the fact |

## You look at the shelf

| If it’s | Then |
|---|---|
| Saved | It’s on the shelf and counts as saved. [Proof](../engine/src/shelf/tests.rs) |
| Listed | It’s on the shelf. It says “not saved here”, who has it and when they last said so. [Proof](../ferry/room.test.mjs) |
| Arriving | It shows how much is here. [Proof](../ferry/arrive.test.mjs) |
| Removed, deleted | It isn’t on the shelf. “Removed” lists it for 30 days. [Proof](../ferry/gone.test.mjs) |

## You open it

| If it’s | Then |
|---|---|
| Saved | It opens. No network and no keys are needed. [Proof](../ferry/gone.test.mjs) |
| Listed | Its pages come, and the next chapter’s too. [Proof](../ferry/shelves.test.mjs) |
| Arriving | It opens, and says which pages aren’t here. [Proof](../ferry/arrive.test.mjs) |
| Removed, deleted | You can’t, until you undo it. [Proof](../ferry/gone.test.mjs) |

## You return to a chapter with a saved place

| If it’s | Then |
|---|---|
| Saved | Paired devices use the latest place, even when you went back. A different place on the other device is offered too. [Proof](../ferry/devices.test.mjs) |
| Listed | Your page and bookmark wait for the chapter to arrive. [Proof](../ferry/shelves.test.mjs) |
| Arriving | You can open the saved page once it arrives, even if other pages are missing. [Proof](../ferry/arrive.test.mjs) |
| Removed | Undo puts it back with your saved page. [Proof](../ferry/gone.test.mjs) |
| Deleted | The saved place cannot restore the file. Even syncing with a device that still had a copy leaves it off the shelf. [Proof](../ferry/gone.test.mjs) |

## You make room for something else

| If it’s | Then |
|---|---|
| Saved | It leaves if another of your devices has every page. If none can be reached, it stays and says why. [Proof](../ferry/room.test.mjs) |
| Listed, arriving | There’s nothing to let go of. You can stop one that’s arriving. [Proof](../ferry/arrive.test.mjs) |
| Removed | “Delete them now” empties the hidden folder on this device. [Proof](../ferry/gone.test.mjs) |
| Deleted | There’s nothing left to delete. [Proof](../ferry/gone.test.mjs) |

## Another device makes room at the same moment

| If it’s | Then |
|---|---|
| Saved | One of them keeps it, or both do. [Proof](../ferry/room.test.mjs) |
| Listed, arriving, removed, deleted | Nothing. Only a device with every page is counted on. [Proof](../research/proofs/Room.tla) |

## You remove it from all your devices, here or on another one

| If it’s | Then |
|---|---|
| Saved | Its file goes to the hidden folder, even if you added it yourself. [Proof](../ferry/gone.test.mjs) |
| Listed | Its list goes to the hidden folder. [Proof](../ferry/gone.test.mjs) |
| Arriving | It stops, and never lands. [Proof](../ferry/arrive.test.mjs) |
| Removed, deleted | Nothing more. It’s the same fact. [Proof](../research/proofs/Gone.tla) |

## You undo that, here or on another one

| If it’s | Then |
|---|---|
| Saved, listed, arriving | Nothing. It was never gone here. [Proof](../research/proofs/Gone.tla) |
| Removed | It’s back where it was, with your page. [Proof](../ferry/gone.test.mjs) |
| Deleted | It’s listed again if any of your devices still has it. If none does, it’s gone for good. [Proof](../ferry/gone.test.mjs) |

## You put the file back yourself

| If it’s | Then |
|---|---|
| Saved | It’s one more copy, and nothing is listed twice. [Proof](../ferry/shelves.test.mjs) |
| Listed, arriving | It’s saved, and nothing is fetched. [Proof](../ferry/shelves.test.mjs) |
| Removed, deleted | That counts as an undo, on all of them. [Proof](../ferry/gone.test.mjs) |

## Whoever it came from takes it off their shelf

| If it’s | Then |
|---|---|
| Saved | It stays. Nothing on your disk goes because of somebody else. [Proof](../ferry/shelves.test.mjs) |
| Listed | It leaves the shelf, because nobody we know has it. [Proof](../ferry/shelves.test.mjs) |
| Arriving | What came is kept. It waits, and says why. [Proof](../ferry/arrive.test.mjs) |
| Removed, deleted | Nothing. [Proof](../research/proofs/Gone.tla) |

## Everybody else is off

| If it’s | Then |
|---|---|
| Saved | Nothing. It opens as always. [Proof](../ferry/gone.test.mjs) |
| Listed, arriving | It waits, and says whose device has the rest. [Proof](../ferry/arrive.test.mjs) |
| Removed | Undo works here. The others hear it later. [Proof](../ferry/gone.test.mjs) |
| Deleted | Undo is remembered. It comes back when somebody who has it is on. [Proof](../ferry/gone.test.mjs) |

## This device was off for a year

| If it’s | Then |
|---|---|
| Saved | If you’d removed it, it’s hidden now, for 30 days of its own. [Proof](../ferry/gone.test.mjs) |
| Listed, arriving | The same, with its list. [Proof](../ferry/gone.test.mjs) |
| Removed | Its 30 days carry on from where they were. [Proof](../ferry/gone.test.mjs) |
| Deleted | It stays deleted, whoever still has it. [Proof](../ferry/gone.test.mjs) |

## The clock is years wrong

| If it’s | Then |
|---|---|
| Saved, listed, arriving | What you do next still comes last, on every device. [Proof](../engine/src/ours.rs) |
| Removed | It counts as one day. [Proof](../ferry/gone.test.mjs) |
| Deleted | Nothing. [Proof](../research/proofs/Sync.tla) |

## The plug is pulled

| If it’s | Then |
|---|---|
| Saved | A file is whole or it isn’t there. [Proof](../ferry/test.mjs) |
| Listed | Its list is whole, or it’s fetched again. [Proof](../ferry/gone.test.mjs) |
| Arriving | It carries on from the same byte. [Proof](../ferry/arrive.test.mjs) |
| Removed, deleted | Whatever was cut off is finished next time. [Proof](../engine/src/gone.rs) |

## The index is thrown away, or a new version makes a new one

| If it’s | Then |
|---|---|
| Saved, listed | Nothing is lost. The files say it all. [Proof](../ferry/shelves.test.mjs) |
| Arriving | What came is still there. [Proof](../ferry/arrive.test.mjs) |
| Removed | It stays hidden, and undo works. [Proof](../ferry/gone.test.mjs) |
| Deleted | It stays deleted, because the fact isn’t in the index. [Proof](../ferry/gone.test.mjs) |

## You move to a new phone, and everything is copied

| If it’s | Then |
|---|---|
| Anything | The new phone is one more device, with the same things in the same places. [Proof](../ferry/devices.test.mjs) |

## Its file goes bad

| If it’s | Then |
|---|---|
| Saved | It says so, and mends itself while Ferry is open, if somebody has a good copy and the repair would lose nothing. [Proof](../ferry/mend.test.mjs) |
| Listed | A bad list isn’t shown, and is fetched again. [Proof](../ferry/gone.test.mjs) |
| Arriving | That page is fetched again. [Proof](../ferry/arrive.test.mjs) |
| Removed | It comes back as it is if you undo it, and then it says so. [Proof](../ferry/gone.test.mjs) |
| Deleted | There’s no file. [Proof](../ferry/gone.test.mjs) |

## One of your devices has an older Ferry

| If it’s | Then |
|---|---|
| Anything | It passes on what it doesn’t understand, so nobody misses it. It can’t do what it doesn’t know. [Proof](../engine/src/ours.rs) |
