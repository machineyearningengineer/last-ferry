# Handling files

The rule: **don’t move bytes you don’t have to.** Speeds are from [one Mac](../ferry/bench.txt), with the files already in memory. A real disk will be slower.

## What `ferry` does now

| Practice | Why | State |
|---|---|---|
| Read pages where they sit inside the CBZ | No second copy, so 300 GB of comics needs 300 GB | **Tested** |
| Skip a file if its size, times and id haven’t moved | Looking again at 240 chapters took 11 ms | **Tested** |
| Several hands read, one hand writes the index | 1 hand read 1.9 GB/s, 8 read 16 GB/s | **Tested** |
| A short queue between them | If writing falls behind, reading waits, so memory stays flat | **Tested** by the 17 MB it used sharing 2.5 GB |
| Ask a file how big it says it is before reading any of it. A list of files inside a comic may take 16 MB, and everything in one comic 8 GB | 100 KB can claim to be anything. A 26 MB file that unpacks to 27 GB used to take 4.4 GB of memory and 46 seconds. Now it’s refused in under a second, in 5 MB | **Tested** |
| Hands that unpack enormous pages wait for each other, and share 128 MB | Twelve comics with one 63 MB page each used to take 1.1 GB to look at, and now take 139 MB | **Tested** |
| Biggest file first | Nobody is left finishing a huge file alone | Built |
| One hand on a spinning disk | It has one arm, and several readers make it jump about | Built, not tried on a real one |
| On Linux, plain file transfers can send a page straight from disk to the network | Sending 600 MB used a quarter of a second of processor, in a container on the same Mac | Measured |
| Check everything fits, and leave 2 GB free | Refuse before touching anything | **Tested** |
| Keep every byte as it arrives, in one hidden folder | Stop halfway through a page and only the rest is sent | **Tested** |
| Write under a hidden name, save, check, then name it | Killed 29 times mid-copy, and no half-finished CBZ was ever visible | **Tested** |
| Mend a damaged file by writing a whole new one beside it, proving every page, then swapping them in one step | It’s the only time Ferry replaces a file of yours. Killed again and again halfway, and the file was always the old one or a whole new one | **Tested** |
| Read a thirtieth of the shelf each day while open, with a daily minimum of 64 MB. Reopening catches up on missed days. After 30 days away it finishes the current round once | A weekly reader still gets through the shelf in about a month. A small shelf is checked in full each day it opens. `ferry state` shows when the last full check began | **Tested** after 7, 30 and 90 days away |
| Look for new files every five seconds while sharing, and never for more than a hundredth of the time | A network drive never tells anybody that something changed. Asking works everywhere, and a slow drive is asked less often | **Tested** on one Mac. A look at 20,000 chapters took less than a tenth of a second |
| Wait until a folder has been still for two looks before signing what’s in it | Half a chapter should never go out as a whole one | **Tested**, one picture every two seconds |
| Leave the shelf as it was if the folder is missing, empty or can’t be read | A drive that isn’t plugged in looks just like that. If you emptied the folder yourself, `ferry look --again` says so | **Tested**, also with a disk image that was taken out |
| Leave each device’s number in `.ferry-devices/`, beside your comics | Two devices with one folder have one copy, so neither may delete it to make room. Only delete it if no other device uses the folder and no program copies it anywhere else | **Tested** |
| Keep what was known of a comic that can’t be opened just then | A drive that drops out says nothing about the comic | **Tested** |
| The same for a folder inside yours that can’t be read, and while copying or keeping | Today its comics still count as taken out, and so does everything if you copy, or keep a comic from a server, into the empty place where a drive was | Not built |
| Mend by itself only when nothing would be left out | A damaged note beside the pages can’t be proved, so that file waits until you ask | **Tested** |
| Check past the computer’s own memory | Otherwise a check can miss a failing disk | Built |

## Which chapters need another copy?

Run `ferry copies ~/Comics` on the device that holds the files. It checks ten shelf entries at a time. Use `--most 50` for a larger batch and pass the printed `--after` cursor to continue. With `--json`, keep going until `next` is null, even if `short` is empty. The `checked` count excludes chapters that are only listed here.

Ferry reads the local pages and asks paired devices to verify the same release. The check can spin up disks and refresh the device markers used to identify shared folders. It never removes a chapter or grants access. Two devices pointing at the same folder cannot vouch for each other.

| State in `short` | What to do |
|---|---|
| `unsigned` | The local chapter has no signed release to compare. Keep the original. |
| `unverified` | Check the local files and whether the folder is shared. |
| `unreachable` | A paired device could not answer. Reconnect it and retry. |
| `unconfirmed` | No independent second copy was confirmed. Keep a copy on another device. |

`listed_by` names other people whose shelf had the same pages when Ferry last heard from them, and how long ago that was. They’re who to ask if yours goes bad. It’s what they told you, so a chapter stays in `short` however many listed it. An empty list means nobody has told this device they have it.

A warning does not prove a copy is lost. A clean result covers only the checked chapters at that moment. It cannot establish that two disks are in different homes or count pieces held by strangers. Making room always runs its own checks.

## Next, if measuring says so

| Idea | Worth it when |
|---|---|
| Copy-on-write (`clonefile`, `FICLONE`) | Copying between two folders on one disk. It takes no space until something changes. Reading in place already beats it for everything else |
| Line pages up with disk blocks inside our CBZs | Then a page can be lifted out with copy-on-write too, on Btrfs and XFS |
| One long save for many chapters, [as Git can](https://git-scm.com/docs/git-config#Documentation/git-config.txt-corefsyncMethod) | Copying thousands of small chapters |
| “Move” as well as copy | Check each page of a chapter, then delete that CBZ. Off by default |

## Turned down

| Idea | Why |
|---|---|
| Mapping files into memory | If the file shrinks while we read it, the whole program is killed. An ordinary read just says no |
| io_uring | [Docker blocks it by default](https://docs.docker.com/engine/security/seccomp/), and a home connection is the slow part anyway |
| An async library | **The core is never async. The engine uses threads. Async needs a measured reason, and stays inside the network edge.** A couple of hundred waiting threads used 7 MB. Two things would make us look again: thousands of open connections, which passing things on for others could bring, or a library for reaching homes behind routers that needs it. Files and SQLite stay on threads either way |
