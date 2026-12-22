# The plan

**A comic you can open today still opens tomorrow, in any app, even if whoever served it is gone.** The one exception is a comic its publisher takes back.

## The problems

| Problem | What Last Ferry does |
|---|---|
| A site shuts down and its comics vanish | Anyone who kept a copy can hand it on |
| You can’t tell if a copy was changed | Every page is checked against the publisher’s signed list |
| Popular comics are expensive to host | People who keep a copy help send it |
| Your collection is stuck in one app | Pages stay ordinary pictures, in ordinary folders |
| Half your chapter is missing | Ferry sees which pages are missing and fetches those |
| Each language needs a full copy | A translation is a small file of words |

## The steps

Each step ends with something you can see working. We don’t start the next one until it does.

| Step | What you get | Finished when |
|---|---|---|
| **1. Two homes, one shelf** | A `ferry` command that opens, checks and shares a folder of comics. A page for reading them in a browser | Two people in two homes share a shelf. One switches off, and the other still opens everything |
| **2. For everyone** | Publish from a browser. iPhone and Android apps. Languages, comments, requests, sync, Komga and KOReader | Someone who has never seen a command line publishes a chapter, and a stranger reads it on a phone |
| **3. Hard to kill** | Phones that hand chapters over with no internet. Pages split so any 4 of 12 pieces rebuild them | We switch off four of six companies during a live test, and every page still opens |
| **4. Not ours any more** | A final format, with tests anyone can run | Somebody else’s ferry joins using only our documents |

## Step 1, in order

| | Part | State |
|---|---|---|
| 1 | **[The ferry program](../ferry/README.md).** Opens, checks, shares and copies a folder | First version works on one computer |
| 2 | **Split out the core.** One library that the program and every app use | Next |
| 3 | **A pretend network.** Sixty ferries running the real core, with lost messages, full disks and dead companies. Every failure can be replayed | Next |
| 4 | **HTTPS, many sources at once, repair, and a daily limit** | After that |
| 5 | **Two real homes.** One switches off, and the other still opens everything | Finishes step 1 |

How it treats files is in [Handling files](files.md). Phones and desktops are in [Clients](clients.md). Attacks are in [Overload and spam](overload.md).

## How we’ll know it’s right

| Kind of proof | Have | Missing |
|---|---|---|
| Formal models, in TLA+ | Repair, new versions, reading on several devices, and stolen keys | Sharing between ferries, and the real program checked against a model |
| Random tests | The CBZ opener, signed lists and page order | Two ferries talking over a bad network |
| Killed at any moment | Copying | The index, publishing and repair |
| Speed | One Mac | A cheap server, a Raspberry Pi, a spinning disk, and a fixed set of tests run on every change |
| Is sharing close to the best possible? | Compared with two simpler ways | Compared with the shortest time arithmetic allows |
| A standard | A first draft, and two programs that understand each other | A version number, and a set of test files anyone can run |
| Someone else’s eyes | Nothing | An outside security review before any public server |

What people will download is in [Downloads](downloads.md).
