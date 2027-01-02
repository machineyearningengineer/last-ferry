# Edge and releases

There are two channels. Routine Edge builds come from `main`. Maintenance builds can come from a release branch.

| | Edge | Release |
|---|---|---|
| For | Anyone who wants today’s work | Everyone else |
| When | Each night, if `main` changed and every test passed | When somebody pushes a tag such as `v0.2.0` |
| Looks like | `0.2.0-edge.202612221405.g4730700` | `0.2.0` |
| Kept | The last 14 | For ever |

**A release is an edge build that people have already used.** A commit that never went to edge can’t become one. It’s built again from the same commit with the same compiler, because the version is part of the program.

`ferry version` says which one you have. A build you made yourself ends in `-dev`.

Before publication, [Town](../research/town/README.md) copies a chapter to 100 simulated homes behind separate routers. Both channels wait for it to pass.

## The first release

`v0.1.0` waits until all of it works end to end, on real things:

- Two homes share a shelf over the internet, with a router in the way. One switches off, and the other still opens everything.
- A real phone joins, reads, and keeps its place.
- Somebody who isn’t us sets it up using only the README.

## Updating

If Edge build `a76dac8` stops with “bundle file extension not supported”, its embedded installer gave the verification file no extension. The existing program and library stay in place. From an updated checkout, run `FERRY_EDGE=1 sh site/online/install.sh` to install the current Edge build with the corrected verifier. Set `FERRY_DIR` to the existing program’s directory if you installed outside `~/.local/bin`. Use the same command for the next Edge update if the installed build is still `a76dac8`.

`ferry update` uses the installer embedded in the running program. The current installer needs [GitHub CLI](https://cli.github.com/) and [jq](https://jqlang.org/download/), with no GitHub login. It verifies the build before extraction and swaps it in. Older binaries carry their original checks. To get the new verification on that first upgrade, use the [current installer](downloads.md#mac-and-linux). When a running server notices the change, it tries to hand over the open connection.

1. A ferry that’s sharing notices that its own file changed.
2. It has the new one read your folder first, while it carries on serving. A version that can’t do that never takes over.
3. It gives active transfers up to 30 seconds to finish. Longer downloads may need to resume.
4. It becomes the new version: the same process and the same port.

If the new program fails, the running server keeps sharing. It tries the same file again after two seconds, then after four more. After three failures it stops trying that file and tells you why. Replace it with a working copy or [restore the previous command](#recover-the-command) before restarting the server. Ferry remembers failed attempts only while that server is running. Time spent waiting for a disconnected drive does not count as a failed start.

If you replace the program while the check is running, Ferry stops that check and tries the replacement. Each check can run for up to 15 minutes and return up to 16 MiB of JSON. If a large shelf reaches either limit, run `ferry look` on that folder to finish indexing it before trying the update again.

[A test](../ferry/update.test.mjs) does it twice with eight people asking non-stop and one on a slow line. None of over 20,000 calls failed. It works however the file got there, so a package manager is fine too. [`handover.rs`](../engine/src/handover.rs) has all of it.

An update never goes backwards by itself, even when a fix for an older version came out last. `ferry update --only v0.1.0` does when you ask, and `--edge` gets last night’s work.

### Check before installing

Updates are manual. Run `ferry update --check` to compare the installed version with the public release information. The check contacts GitHub and may use api.github.com. Those services can see your network address. The request does not include your installed version, identity, shelf or reading history. Ferry compares versions locally. It does not download a build or send an installation receipt during a check.

Use `--stable` to request a full release or `--edge` to include previews. These options apply to this command. A Stable check reports when no release exists. If the offer is older, Ferry keeps the current installation. Use `--only TAG` only after checking that the older program can read your data. Release notes and version checks do not verify an archive. Installation verifies the download separately.

### Recover the command

On an update, Ferry copies the verified program beside the installed command, compares the bytes and runs its version check there. Only one writer can activate a build at a time. On filesystems that cannot keep a hard link to the existing program, replacement stops. After a successful update, `.ferry-previous` holds the prior program.

Use `ferry update --restore` to return to that build offline. You need `jq`. Before switching, Ferry makes a two-page comic in a temporary folder. The current command saves a page and a bookmark. The saved command has to read both, turn back a page and replace the bookmark. Both commands then reopen the comic and check those edits. Installing a pinned older build runs the same check. If it fails, both programs stay in place. The check never opens your library. It covers only the sample.

Restoring replaces only the command. It does not restore earlier library data or undo a migration. If the command itself cannot start, run `~/.local/bin/.ferry-previous version` to check the saved program. You can run that file directly or reinstall a verified compatible release. A fresh install has no recovery copy.

If an interrupted update left `.ferry-update` in the install folder, first confirm no installer is running. Move that directory aside before retrying. Leave the installed command and `.ferry-previous` in place.

## Making a release

1. Use the edge build for a few days.
2. Tag that same commit and push the tag: `git tag v0.2.0 COMMIT && git push origin v0.2.0`.
3. Raise the version in `Cargo.toml`. Edge stops until you do, so it can never look older than the release.

To fix a release after `main` has moved on, branch from its tag, raise the version, make the fix, and run **Test** by hand on that branch. When it has passed, run **Ship** there the same way. That makes the edge build to tag. Then bring the fix to `main`. Ship only marks a release as the latest when it has the highest version number, so a fix for 0.1 never replaces 0.2.

## Checking a download

The [installer](../site/online/install.sh) checks the archive against `SHA256SUMS`, then requests its [public attestation by digest](https://docs.github.com/en/rest/repos/attestations#list-attestations). It passes the bundle to [GitHub CLI](https://cli.github.com/manual/gh_attestation_verify) using a temporary configuration. GitHub CLI verifies the archive and SLSA provenance, including the repository, the [Ship workflow](../.github/workflows/ship.yml), the GitHub Actions issuer and a hosted runner. A checksum alone cannot establish who built a file.

For releases, the source must be the pushed tag. For Edge, Ship creates the tag after the build. The installer resolves that tag to a full commit, checks the short commit in its name and requires the same full commit in the attestation. A missing attestation, unavailable verifier, API failure or mismatch stops the install before unpacking. An existing installation stays in place.

To verify a single downloaded release by hand with an authenticated GitHub CLI, set `archive` to its path and `tag` to its release tag. For a login-free check, use the installer above.

```sh
repo=machineyearningengineer/last-ferry
gh attestation verify "$archive" --repo "$repo" \
  --signer-workflow "$repo/.github/workflows/ship.yml" \
  --cert-oidc-issuer https://token.actions.githubusercontent.com \
  --predicate-type https://slsa.dev/provenance/v1 \
  --deny-self-hosted-runners --source-ref "refs/tags/$tag"
```

For a manual Edge check, replace `--source-ref "refs/tags/$tag"` with `--source-digest "$commit"`, using the full commit you expect. Verification establishes where the archive came from. It still requires trust in the installer, the verifier and the workflow at the selected revision.

## Updating the Mac app

**Not open yet.** Nobody has chosen the key that signs updates, and no Mac app is published. The app has everything below, and [tests](../app/tests/swap.py) run it with a key made for tests.

An update is a ZIP of the app and a [signed note](../spec/format.json) about it, `build` in the format. The note says which channel, version and kind of Mac it’s for, how long the ZIP is, its fingerprint, and which app is inside. Ferry takes it only if all of these hold:

1. The key in the app signed the note.
2. It’s for this channel and this kind of Mac, it’s newer than what’s open, and it hasn’t failed here before.
3. The ZIP has exactly that length and fingerprint.
4. The app inside is whole and is exactly the one in the note. It says the same version, and has the same name, Apple team and update key as the one that’s open.

Ferry doesn’t read the fingerprint of a new app off a list. It asks Apple’s `codesign` whether this is the app in the note, and the answer is yes or no for every half of its program. The app and the folder it waits in have to be real folders. A link isn’t taken in place of either.

The note stays beside the new app while it waits. All of this except the ZIP is checked again when Ferry offers a restart. That offer looks at the program but not at every other file, and pressing Restart looks at all of them. Once every other Ferry has closed, the helper checks it all again, right before the two change places. Then it looks at the new app once more where it is now, before it opens it. If something changed it in between, the two change back. An app with no key takes nothing at all. The channel is the one you chose, and Ferry writes that down beside its own things, not beside the update.

Your app stays where it is while that happens. The new one waits in a folder beside it, `.Ferry.app.update`. When you choose Restart, a small helper waits for Ferry to close and has the two change places in one step. There’s never a moment without an app there.

| What happens next | What Ferry does |
|---|---|
| Its window opens, and it’s still open ten seconds later | Keeps it. The old one stays in that folder until the next update |
| It crashes, or there’s no window after two minutes | Tries once more, then puts the old one back and opens it. That version isn’t offered again |
| You quit it before its window opens | Nothing. That says nothing about the new version, so it isn’t counted |
| You quit it after that | Keeps it, and it stays closed |
| The Mac stops halfway | Carries on from where it was the next time Ferry opens |
| The disk is full, or fills up later | Changes nothing. The new one tells the helper that it works without writing a file, and a little room is set aside to go back |
| A second Ferry is open | Nothing moves until it’s closed. Restart says so |
| A second Ferry is open when the old one has to come back | Ferry asks you to close the other one. Once it’s closed, the old one comes back and opens by itself. If you open Ferry again before that, it says so again |
| The system won’t say which programs are open | Nothing moves, and Ferry opens again as it was |
| The new one was damaged while it waited | Throws it away, and you can get it again. If it can’t be thrown away, the one you had still opens |
| You change from Edge to Stable | Throws a waiting Edge away. A waiting Stable stays, because both channels take it |
| You move or rename Ferry | Brings the waiting one along the next time it opens. On another disk it’s thrown away, and you can get it again |
| The old one was damaged or changed while it was kept | Leaves it where it is and says to get Ferry again, if the new one doesn’t start either |

Only the app changes places. Your comics, keys, notes and drafts are somewhere else, and no step opens them. A new version may add to the file that holds what’s yours, but it never renames or removes anything there, so the version before can still use it. [A test](../engine/src/shelf/db.rs) asks it everything an older Ferry would.

A download stops when you press Cancel, and by itself after half an hour.

**Going back.** Nobody signs a note that says an older app is fine, so this is checked another way. The app that’s failing has to be the one in the publisher’s note, and that note has to be one the kept app would have taken as an update. The kept app also has to be whole, with the same name, team and key. Which app was kept is only in Ferry’s own record, and nobody signed that.

**What it can’t do.** A program that runs as you can write in that folder. With a real note it could pass off an app of its own as the one that was kept. It could also just replace Ferry itself, and nothing here stops that. There’s a moment between the last look at an app and opening it, too. And if you open Ferry yourself in the same few milliseconds as the helper does, two can end up open. If the helper is stopped and the new version can’t run at all, nothing is left to put the old one back. Move the app from `.Ferry.app.update/other` yourself. A disk that can’t swap two folders, such as one in the older Mac format, can’t update this way. An app that opens but can’t read your library isn’t taken back, because an unplugged disk looks the same.

### The publisher’s key

`FerryUpdateKey` in [`build.mjs`](../app/build.mjs) is empty, and an app with no key installs nothing. To open updates, whoever publishes Ferry makes a key, keeps the secret half out of this repository and its workflows, and puts the public half there. Every app built after that believes that key and no other. An app built before it has to be replaced by hand.

Each release then needs `Ferry-macos-arm64.zip` and `Ferry-macos-arm64.json`, and the app has to be built with `FERRY_VERSION`. A key that’s kept offline can’t sign a build every night, so Edge either gets a key of its own or waits for a person. That’s still to be decided.

## Rules, and what keeps each one

| Rule | Kept by |
|---|---|
| Nothing ships untested, twice, or with the wrong version | [`gate/src/ship.rs`](../gate/src/ship.rs), which has its own tests |
| The file you download passed the tests, not just the code | [`ship.yml`](../.github/workflows/ship.yml) checks the version and runs the program, line and script suites on that file for each target |
| Nobody can swap a file afterwards, including us | GitHub’s immutable releases. Everything is attached to a draft first |
| A borrowed step can’t change under us | `cargo gate` refuses one that isn’t named by its exact commit |
| Everyone uses the same compiler | [`rust-toolchain.toml`](../rust-toolchain.toml) |
| The Linux download borrows nothing from the system | [`ferry/linux.sh`](../ferry/linux.sh) builds it in Alpine, and it’s tested on Ubuntu |
| Edge can’t harm what a release remembers | The index is named after its own shape, so different shapes are different files. The first look after a change reads everything again, and damage found earlier is forgotten until the next check |
| A Mac app that doesn’t start makes way for the one before it | [`core/renewal`](../core/renewal/src/lib.rs) decides, and [its laws](../core/laws/renewal.rs) stop it at every step |
| Half-finished work doesn’t show | An action isn’t in [`actions.rs`](../engine/src/actions.rs) until it works |

There’s one long-lived branch, `main`, and it always works. Ferry only looks for updates when you ask it to, and only updates when you tell it to.

## The website

[lastferry.page](https://lastferry.page) is `npm run site`, put on GitHub Pages by the last job in [`test.yml`](../.github/workflows/test.yml). It goes out when `main` changes and the rules, proofs, models, paper and small programs have all passed. No password or key is kept anywhere for it.

**Not yet:** Windows, Homebrew, a Mac build signed with Apple, and channels for the phone apps. TestFlight and Google Play’s testing tracks will be edge there.
