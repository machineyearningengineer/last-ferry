# Downloads

`ferry` is one file. It shares, copies, checks and mends, with an action for each.

## Mac and Linux

Install a current [GitHub CLI](https://cli.github.com/) (`gh`) and [jq](https://jqlang.org/download/) first. The installer and updater use them alongside `curl`, `tar` and a SHA-256 utility. You do not need a GitHub account. Ferry itself runs without these installation tools.

```sh
curl -fsSL https://lastferry.page/install.sh | sh
```

It works on Apple and Intel Macs, and on 64-bit Intel and ARM Linux, including a Raspberry Pi. [The script](../site/online/install.sh) fetches the newest build from GitHub, checks its SHA-256, [verifies the Ship workflow](releases.md#checking-a-download) before unpacking it and puts it in `~/.local/bin`.

| To | Do this |
|---|---|
| Check without installing | `ferry update --check` shows installed and offered versions, the check time and a link to the release notes |
| Update | `ferry update` checks the download before replacing the command. [How sharing continues](releases.md#updating) |
| Check a channel | `ferry update --check --stable` or `ferry update --check --edge`. Omit `--check` to install. Stable stays put if there is no suitable release |
| Recover offline | With `jq` installed, `ferry update --restore` checks a temporary shelf before switching to the [previous CLI](releases.md#recover-the-command) saved by a successful update |
| Put it somewhere else | `curl -fsSL https://lastferry.page/install.sh \| FERRY_DIR=/some/folder sh` |
| Get one particular build | The same, with `FERRY_TAG=v0.1.0` |
| Remove it | Delete `~/.local/bin/ferry` and its saved copy `~/.local/bin/.ferry-previous` if present |
| Move to another computer | `ferry pack shelf.ferry ~/Comics` here, and `ferry unpack shelf.ferry ~/Comics` there. To be the same person there too, move your spare code with `ferry spare` |
| Be ready to lose a device | Choose a folder that outlives it with `ferry sync --folder ~/Cloud ~/Comics`, then `ferry recovery --make ~/Comics`. Write the code down, and type it back with `ferry recovery --code ~/Comics` |
| Get everything back | `ferry recovery --back --at ~/Cloud --code ~/Comics` on the new computer. Your comics come from your other devices, or wherever you kept the files |
| Shut out a stolen device | `ferry recovery --make --stolen --code ~/Comics`, type the new code back, and pair the devices you still have again. It can still share under its own name. If you have its own code, get that name with `ferry recovery --back --again --at ~/Cloud --code ~/Comics` and shut it out once more |
| Go on when what you’ve read never arrives | `ferry recovery --lost ~/Comics`. What’s in the folder is set aside there |
| Make it forget everything | On a Mac, check the [shared data folders](privacy.md#mac-data-folders) first. On Linux, check `~/.local/share/ferry`. **Deleting these files removes your key and saved choices**, including those used by the Mac app. Back up your data and spare code first |

Until `v0.1.0`, you get [an edge build](releases.md): last night’s work, with every test passed.

## By hand

1. Fetch the file for your computer from [Releases](https://github.com/machineyearningengineer/last-ferry/releases).
2. Follow the [provenance checks](releases.md#checking-a-download) for that archive and version. Stop if verification fails.
3. Unpack it, and run `./ferry`.

The Mac build isn’t signed with Apple yet. If you fetch it with a browser, your Mac will refuse to open it. The line above doesn’t have that problem.

## What it asks for

| | |
|---|---|
| Administrator access | Never. If you connect to a server that requires a password, you can supply its credentials |
| Your files | Ferry reads the folders you choose and adds copies there. It can replace damaged files during repair. Removing or deleting a comic can move or delete files |
| Network | Installation and updates contact GitHub and the verifier’s trust services. Sharing, copying, pairing, syncing, checking for updates, browsing servers and requesting AniList data use the network. Sharing starts locally. With `--network`, invited readers can connect. A public shelf lets anyone who can reach it read it |
| Running by itself | Never. It stops when you stop it |
| Calling home | No automatic update checks. Run `ferry update` to request one |

## Everything else

| You are | You get | Now |
|---|---|---|
| Reading somebody’s shelf | A link. Nothing to install | Works |
| A site owner | Serve `ferry.js`, `keys.js` and `mldsa.js` together. Reference only `ferry.js` in the page | [A test version](https://lastferry.page/docs) |
| Reading on an iPhone or iPad | An app | Works, and isn’t in the App Store yet |
| Reading on Android | An app | Not started |
| On Windows | `ferry.exe` | Doesn’t build yet. Nine files in the engine use calls only Mac and Linux have |
| Using a container | [Build a local image](../ferry/container/README.md) with persistent comics and data | Linux on Intel and ARM, CLI only |
| Using Homebrew | The same program | After `v0.1.0` |

## What each one must do

| Goal | How we check |
|---|---|
| The web reader stays under 50 KB | Measured on every change |
| `ferry` is one file, with nothing else to install | The finished file is tested on each kind of computer before it goes out |
| It idles under 20 MB of memory | Measured on the cheapest server we support |
| Anyone can rebuild a download and get the same file | [Rebuild](../.github/workflows/rebuild.yml) checks the Intel Linux program on request. Other targets are still to come |
| Unpacking a stranger’s file can’t touch the rest of your computer | An attack test on each system |

**The last one isn’t done.** Locking `ferry` in with Landlock and seccomp [worked in a test on Linux](../research/metal/hostile.txt), but it isn’t in the program yet. Until it is, `ferry` relies on being written in Rust with no unsafe code, on limits for everything it opens, and on [attack tests](../engine). Don’t run it on a public server.

## Check a published build

In GitHub Actions choose **Rebuild**, then **Run workflow** on main. Enter the full tag from [Releases](https://github.com/machineyearningengineer/last-ferry/releases), including the `v`. Edge tags work too.

Two fresh Linux machines build the same commit with the version from the tag. A third checks the download against `SHA256SUMS`, then compares both programs and the one inside the download byte for byte. The log shows all three fingerprints. The archive itself includes timestamps, so only the program is compared across builds.

This check runs on request and publishes nothing.
