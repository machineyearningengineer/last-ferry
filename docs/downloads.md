# Downloads

None of these exist yet. This is what we’re aiming for.

**One program does it all.** `ferry` is a dock, a ferry and a beacon, with switches for each. Most people will never need it, because reading works in a browser.

| You are | You get | Step |
|---|---|---|
| A reader | A link. Nothing to install | 1 |
| A site owner | One small file, `ferry.js`, and one tag | 1 |
| Keeping comics on a Mac | `ferry` for Apple and Intel chips, from Homebrew or as a download | 1 |
| Running a home server, NAS or Raspberry Pi | `ferry` for Linux on 64-bit Intel and ARM, or a container | 1 |
| On Windows | `ferry.exe` | 2 |
| A creator | Studio, in the browser | 1 basic, 2 full |
| Reading on a phone | iPhone and Android apps | 2 |

## What each one must do

| Goal | How we check |
|---|---|
| The web reader stays under 50 KB | Measured on every change |
| `ferry` is one file, with nothing else to install | A clean machine with only that file |
| It idles under 20 MB of memory | Measured on the cheapest server we support |
| Anyone can rebuild a download and get the same file | Built twice on different machines, then compared |
| Unpacking a stranger’s file can’t touch the rest of your computer | An attack test on each system |

On Linux the last one uses Landlock and seccomp, and has been [tested](../research/metal/hostile.txt). Mac and Windows need their own versions, so Linux is the safest place for a public ferry at first.
