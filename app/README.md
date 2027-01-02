# The app, on a phone and a Mac

**The whole engine runs inside the app.** So your shelf opens with no internet, no account and no server.

```
app.contract          what the app is holding, and which screen you’re on
screens/              the shelf, a series, the reader and its settings, in Exact
look/                 the parts every screen is made of, dressed by your theme
assets/               our lettering and icons
app.ts                gives the engine’s answers their shapes
modules/ferry/        Swift that passes a question through, and turns the pages
door/                 the engine as three C functions
../engine             everything else
```

The screens ask the same actions as the [command line and MCP](../ferry/README.md). Answers come back by a direct call. Pictures load from a private address inside the phone, which changes and takes a new password each time.

On an empty shelf, choose **Add to shelf**. The **+** button opens the same menu. Choose **From this device** for local files, **From a server** to browse, or **From another app** to import reading history. **Copy a shelf** takes a shared invitation. Use **Open a link** for a chapter or page, and **Open a list** for a saved list.

| Screen | Phone, or folded | Unfolded | Mac window |
|---|---|---|---|
| Shelf | Two covers across | Four, two each side of the crease | Two to six, as wide as you make it |
| Series | Cover above the chapters | The same, with more room beside the cover | The same as unfolded |
| Reader | One page | Two pages that meet at the crease, like a book | Two pages side by side |

A tablet is laid out like an open Duo, with six covers across. Held upright it shows one page at a time, because two would be tiny.

Folding or unfolding keeps your page, and what you were searching for.

## Read from a server

Choose **Browse** in the list beside the shelf, then a server. A series there works like one of yours: **Continue** goes back to your page, and each chapter shows whether you’ve read it or downloaded it. Once you’ve started one, it’s on your shelf too, marked **Online**. Forgetting the server takes it off the shelf and keeps your place.

## Reopen a page offline

Choose **⋯ → Starred → Reopen page** to return to the last page you saved on this device, even if you read further on another one. Opening it leaves your shared reading position alone until you turn a page.

If that page is missing, Ferry may find the same page in a newer version of the chapter. Choose **Preview page** to see it at its new page number. To open the original, put that copy back on your shelf and choose **Check again**.

## Share a chapter or page

Tap **•••** beside the page count. Choose **Copy chapter link** or the page number you want. A spread offers both pages. A page link identifies a picture by its fingerprint. If the same picture appears twice, send the chapter link instead. Holding a picture still shares the image.

Tap a `ferry:` link, or use **Open a link** in the add menu and paste it. Press **Open** to look on this device. If you need a copy, choose **Copy and open** to use a saved source, or paste a shelf invitation first. This copies the linked chapter. A publisher link offers **Copy shelf** instead. A link containing an invitation grants access, so send it privately.

The linked page opens without changing the saved position. Turn to another page to resume saving. [How portable links work](../docs/fitting-in.md#portable-comic-links).

## Publish your own comic

Open a series you added and choose **⋯ → Publish**. Check the title, who made it, the language and the chapters. Choose the name you publish under and an empty folder. Ferry signs the chapters into that folder. It uploads nothing, so [put the folder on a web host](../docs/fitting-in.md#i-want-to-publish-my-own-comic) and Ferry makes the link to send. Something that came from another publisher or a server is refused, with the reason.

**Your profile** has your name, a line about you and your links. It says where your key is kept, and saves the spare code that gets your name back. To use the code, run `ferry restore` on a computer.

On a series somebody published, press **Published by** to see their profile and everything else you have from them. If two publishers use one name, both show the start of their key.

## Adding a CBR or CB7

Choose **Add to shelf**, then **From this device**. Select the file itself on a Mac or iPhone. Ferry makes a folder of numbered pictures in natural filename order, so page 2 comes before page 10. JPEG, PNG, WebP and AVIF pictures keep their original bytes. The original archive stays where it is. Other files inside it stay behind. A CBR or CB7 inside a folder you add stays untouched.

Choose an unlocked, single-volume comic the system archive reader can open. If a solid RAR4 comic fails, use an archive app to make a CBZ or non-solid RAR copy. Changing the filename alone won’t convert it. Each archive can be up to 128 MiB, with at most 32 MiB per entry. One selection shares a limit of 256 MiB of archives, 384 MiB unpacked, 2,000 entries, 500 pictures and 1.2 billion pixels. A failed import leaves no partial book.

## Adding a PDF

Choose **Add to shelf**, then **From this device**. Select the PDF itself. On a Mac or iPhone, Ferry saves the pages as a folder of numbered JPEGs alongside your comics. The original stays where it is. A PDF already inside a folder you bring aboard stays untouched.

Each PDF can be up to 128 MiB and must allow copying. One selection can contain up to 500 PDF pages, 256 MiB of PDFs, 1.2 billion rendered pixels and 384 MiB of JPEGs. The longest side of a saved page is at most 2560 pixels. If a book fails, its partial pages are discarded.

## Organising the shelf

On a Mac, drop a folder, CBZ, ZIP, PDF, CBR or CB7 onto the window. To put the imported series in a pile too, drop them onto its stack or the header of an open pile. The outline shows the destination. If a copied item has no readable comics, the copies stay on the shelf and the pile stays unchanged. When only some files work, the message shows how many arrived and names up to three that failed. Retry just the ones that failed to avoid duplicates.

Press `/` on a Mac to search when you aren’t typing in another field. Close a sheet with Escape, its close button or a click behind it. Unfinished feedback is kept.

- **Find a translation.** Choose **Language** or **Translator** in the filters. Pick more than one to match any of those choices. Tags work together, so selecting two requires both. Use **Exclude** to leave out several choices. You can also type `lang:ja translator:"Blue Moon" -tag:horror -tag:crime`.
- **Tag or rate several series.** Open **⋯** and choose **Edit multiple series**, or open a pile’s details to start with that pile selected. Check the selection, choose the changes and save. Existing ratings stay unless you choose **Replace existing ratings**. One undo covers the batch.
- **Find details.** Search **On this shelf** or **Enter details** offline. Select a connected server or AniList to review the title before sending it. Server results can include series and book titles, authors, plain summaries and tags. Ferry reads the catalogue without downloading a book. Select the fields to keep. Ferry remembers the source label for each selected field locally.
- **Keep a cover beside the chapters.** A picture called `cover`, `folder` or `poster` beside a series’ chapters is its cover, not one more chapter. A cover you choose comes first.
- **Choose a cover.** Open the series menu, then **Find details** and **Choose a saved cover**. This uses pages on your device. Only **Ask AniList** sends the search title to AniList.
- **Share a list.** In a pile’s details, save a reading list for another Ferry reader or a web page that opens offline. Both include the note. Ratings are optional. Neither includes comic files.

In **About it**, **Include on shared shelf** chooses whether the series is available to people with shelf access. On a public shelf, anyone who can reach it can copy included series. The switch never sends an invitation or starts sharing. Check the full list under **More → Shared series** before [inviting someone from the command line](../docs/fitting-in.md#i-want-to-send-someone-a-link). Anyone with the invitation can use it. Turning a series off cannot recall copies.

## Privacy and feedback

Open **More → Privacy** to review shelf access. To report a problem, choose **Write feedback → Continue**. Check for private details, then save a JSON file or copy the text. You decide where to share it. [What stays on your device](../docs/privacy.md#feedback-drafts).

## Reading

| You want to | You do |
|---|---|
| Carry on | The amber button, at the top of the shelf and on every series |
| See the chapters | Tap a cover, including the big one you’re in the middle of |
| Turn the page | Swipe, or tap a side. A strip scrolls instead: tap the top or the bottom, or drag it, with the mouse too. How far a tap goes is in **How it reads**. Tap or press again quickly, or hold the key down, and it gathers speed. On a Mac, use the arrow keys, Space to go forward or Shift-Space to go back. At the end of a chapter a strip carries on into the next one, and back up into the one before |
| Get somewhere in a strip | Drag the bar at its right side. It shows while the strip moves. On a Mac, point at the edge to bring it up, and on a phone hold it for a moment first. Dots are your stars and dashes are your notes, and it catches on each one. **Back to page** takes you back |
| See the controls | Tap the middle or press Return on a Mac. Turning a page hides them |
| Go to a page | Tap the page count and pick it from the pictures, or choose Page or Percent and enter a whole number. A percentage shows the destination before you go. Or drag the light along the route |
| Use only the keyboard | Press **?** for every key. The arrows, or H J K L, move around the shelf, a menu or a sheet, and an amber ring shows where you are. Return opens, Escape goes back, **/** searches, **C** carries on. While you read, 0–9 jump to 0–90% of the chapter, N and P change chapter, B keeps the page and Z looks closer. On a Mac the ones with ⌘ are in the menus too |
| Go to a chapter | Use the chapter arrows, or tap the current chapter to search by number, volume or name. The list opens out of the bar: pull its top edge up to see more, or down to put it away. In paged mode, Shift with Left or Right changes chapters in the book’s reading direction |
| Read two things at once | On a wide window, drag a chapter out of its list to the right, or press **⋯** beside it and choose **Read beside**. It opens next to what you’re reading, or read last. Each side turns and keeps its page by itself. Tab moves the keys to the other side. Drag the line between them to give one more room, or to the edge to close it. Escape closes the second one first. Both come back after you quit |
| See just the page, on a Mac | It’s already on. The window takes the shape of what you read, one page or two, and your desktop dims behind it. Close the book and your shelf has its window back. **V**, or the button at the top, switches to the whole window and back. The green button or **F** fills the screen. Pull a corner to read bigger or smaller, and it’s that size next time |
| Look ahead | On a Mac, point at the route for a look at that page, or the two you’d see together. The pages on either side stand beside it. Nothing turns until you press. An online chapter shows only the number, unless you’ve already had that page. On a phone, drag the light. Your starred pages are small lights along the way |
| Look closer | Tap the middle twice, or pinch. On a Mac, ⌘ and the wheel, or ⌘+ and ⌘−. ⌘0 fits it again |
| Star a page or a chapter | The star at the top is for the page. For the whole chapter, use **⋯** beside the page number, or beside the chapter in its series. **⋯ → Starred** on the shelf lists them all and opens straight to each |
| Write on a page | **⋯** beside the page number, then **Write on page**. Drag across words to highlight them, or anywhere else to highlight part of the picture, and type a note about it. The pen draws with a finger, a pencil or the mouse. Two fingers move the page and get closer. **⋯ → Your notes** on the shelf lists everything. The comic itself never changes |
| Read what you kept without Ferry | **⋯ → Your notes → Keep these as files too**, then choose a folder, such as one in Obsidian. Ferry writes one Markdown file for each series, with your stars, highlights and notes by chapter and page, and keeps it up to date. What you drew is a picture in **Drawings**, beside them. The page under it isn’t copied. Each page links back to Ferry. If you change, move or rename a file, it’s yours: Ferry leaves it alone and starts another. Take back everything in a series and its file goes, if you never changed it. If two devices use one folder, the one that chose it last writes there |
| Change how it reads | **AA** at the top. The page stays in view and changes as you choose. Tap the page to put it away |
| Change direction | Left to right, right to left or one long strip. It’s kept for that series |
| Put the right two pages side by side | A wide page, and a cover that’s called one, stand alone, and the pages around them pair up. If the wrong two still sit together, **AA**, then **Move pairs by one page**. It’s kept for that series |
| Change how a page turns | Curl, slide, fade or none. If your phone is set to reduce motion, it fades |
| Open a comic like a book | It’s already on. The cover lifts off the shelf and opens at your page. When you go back it closes, and lands on its cover. A tap skips it, **Open like a book** in the same settings turns it off, and it doesn’t run with reduced motion or VoiceOver. A long strip opens the same way, onto the part of it you’re at |
| See what’s arriving | The lamp at the top lights for active downloads or recently sent pages. **Pause downloads** stops everything arriving |
| Check guest sharing | Open the lamp. While guests can copy, it shows how much went to guests today. **Pause guest sharing** stops new guest requests. Your own paired devices can still copy. Resuming downloads leaves guest sharing alone |
| Pause one of them | The button beside its name. The cover still opens it, and you can read whatever is here |
| Change how it looks | **⋯**, then **Theme and layout**. Choose a swatch or open a theme file, and you’re wearing it, with your shelf beside it. [Two colours](../docs/themes.md#a-theme) make a whole theme. **Covers in two colours** draws the covers to match. **Shelf** is covers, a list, **Flow** (one cover in front of you) or **Spines** (books standing side by side) |
| Make room | **⋯** beside a chapter, then **Remove from this device**. It stays on your shelf and comes back when you open it. You only see this if another device of yours could have it, and Ferry asks that device first |
| Read on several devices | **⋯**, then **Your devices**. Choose **Show a code** and scan it with the other device. If that one has no camera, choose **Enter a code** on it and type the 8 digits, on the same network. Either works once, for 10 minutes. If that doesn’t work, or there are no digits, copy the link and paste it in the same place. Your place, what you’ve finished and your stars and notes go both ways, every 20 seconds while the app is open. Their whole library is on your shelf, and a chapter comes when you open it, with the next two |
| Read in KOReader or Mihon | **⋯**, then **Read in another app**. Name it and press **Make a password**, then type the address, username and password into the other app. **End** stops it. [Step by step](../docs/other-apps.md) |
| Bring comics from a server of yours | **Add to shelf**, then **From a server**. Works with Komga, Kavita and Suwayomi. Look around, then **Keep them all**, or **Keep** beside one. They arrive by themselves while the app is open, a pause or a lost connection loses nothing, and only your own devices see them until you share them |
| Read without keeping the book | Press **Read** beside a book in **From a server**. Review the bookmark warning and choose **Continue streaming** to request page one. If the server offers [page streaming](../docs/fitting-in.md#read-one-page-from-a-server), the arrows and slider request one page at a time. Use **Keep** for offline reading |
| Compare reading progress | In **From a server**, open a comic you kept from Komga or Kavita and press **Compare places**. To advance the side that’s behind, press **Send my place** or **Use the server’s place**. [What goes to the server](../docs/fitting-in.md#compare-reading-progress) |
| Bring in what you read elsewhere | **+**, then **From another app**. Say where: Mihon, MyAnimeList, AniList, [Goodreads, Letterboxd, a CSV file](../docs/fitting-in.md#a-spreadsheet-goodreads-or-letterboxd), another app or Ferry. Then choose the file, or type your name there. You see what it would bring before anything changes. **Save it all to a file** there writes down everything you did here |
| Read with no internet | Open a series and press **Save all**. It says how many are saved |
| Pick whose version you read | “+2” beside a chapter means two more people made it. You can always open one maker’s |

**How far you are** is a ferry route, and it’s the same one everywhere: under a cover for the series, down the side for its chapters, and along the bottom while you read. Solid is behind you, amber is where you are and dashes are ahead. Nothing shows one until you’ve started.

## Keeping a source change

If you maintain your own version of Ferry, [replay a source profile](profiles.md) in an isolated Git repository. The normal reader needs none of these tools.

## Build it

On Mac, Tab and Shift-Tab move between fields in notes and feedback. Return adds a line. The Swift adapter compiles a temporary copy of Exact’s note editor. It leaves the Exact checkout alone.

You need Xcode, Rust, Node 24.8 or newer and a checkout of [Exact](https://github.com/expo/exact).

Some versions of Exact can crash the Mac app when the pointer moves. The Mac build stops if yours is one, and tells you how to apply [our fix](patches/exact-hover.patch). Some also cut off the bottom of a sheet. The build stops for that as well, and [another fix](patches/exact-sheet.patch) puts it right. To record a recipe, commit the fix in your Exact checkout first.

```sh
rustup target add aarch64-apple-ios-sim
EXACT=~/dev/exact node app/build.mjs simulator
EXACT=~/dev/exact node app/build.mjs mac      # makes app/.exact/build/macos/Ferry.app
cargo build --release -p ferry
node app/tests/fixtures.mjs
sh app/tests/words.sh     # the words of a PDF, and highlights that stay on them
python3 app/tests/keep.py app/.exact/build/macos/Ferry.app OUT # pictures of stars, notes and drawings in the real app
sh app/tests/stream.sh    # temporary image storage and decoding on Mac
sh app/tests/online.sh    # your places on a server, and the heading that follows the page
node app/tests/online.mjs # which of them the shelf shows
python3 app/tests/lab.py APP OUT wide-rtl # pages of odd shapes from a made-up server. Also wide-ltr and covers-late
python3 app/tests/look.py APP OUT # pictures of the shelf, a server and a series, from made-up comics
node app/tests/fixtures.mjs --sharing   # optional loopback transfer and guest pause
(cd app && exact test --target macos) # screen tests without a phone
EXACT=~/dev/exact sh app/tests/shelf-mac.sh  # check toolbars, redelivered events, touch and Mac layouts
BIN=target/release/ferry python3 app/tests/publish-mac.py OUT [APP]  # one throwaway shelf publishes and two others read it, in the built Mac app
python3 app/tests/keys-mac.py  # work the built Mac app with keys, on a throwaway shelf
python3 app/tests/walk.py  # press things at random, and fail if anything you can see can't be pressed or Esc can't get you home
python3 app/tests/reopen-mac.py  # quit in a chapter, and open again while the library is slow
python3 app/tests/lab.py APP OUT count-strip # the page count under a strip, while it’s still moving
```

The fixture check builds three comics in a temporary library, finishes one and runs the app’s own TypeScript against the local Ferry binary. It compares the shelf, series details, chapter list and next chapter with the answers in `app.test.contract`. Only the release IDs change with each temporary signing identity. The check verifies their links before giving them stable names. The default check needs no server or personal library. With `--sharing`, a temporary publisher listens only on loopback. A guest fetches a page, waits for the cover lamp to go out, and verifies requests stop and resume when the app changes sharing.

After an intentional change, run `node app/tests/fixtures.mjs --write` from the repository root. Review `git diff -- app/app.test.contract` and rerun both checks. The generator replaces only the marked answers, leaving the screen assertions alone.

### Check the inputs to a personal Mac build

Start with clean Git checkouts of Ferry and Exact on an Apple silicon Mac. Commit any changes you want to keep in your personal build. Use a separate folder for the recipe. Run these commands from the Ferry checkout.

```sh
export EXACT=~/dev/exact
(cd "$EXACT" && cargo build --release --locked -p exact-cli --bin exact)
node app/build.mjs mac --record-recipe ../ferry-mac.json
node app/build.mjs mac --check-recipe ../ferry-mac.json
node app/build.mjs mac --recipe ../ferry-mac.json
```

The first Node command creates a new file and refuses to overwrite it. The second checks it without building. The third checks again before and after the build. If the final check fails, discard that build. To repeat a build, use the original recipe unchanged and check out the recorded commits. Skip the recording step.

The recipe pins both Git revisions and trees, the lockfiles, Rust toolchains, Exact executable, driver files, Node, Xcode, Swift, SDK build, target and build arguments. This mode fixes deployment targets, locale, time zone and incremental compilation. It drops inherited compiler flags and wrappers. It keeps local paths for finding tools and caches out of the recipe.

In recipe mode, the Swift compiler gets relative paths for Ferry sources. The linker leaves out local debug records that name build folders. A runtime diagnostic may therefore show a relative source path. Ordinary builds keep their normal diagnostics.

Keep the source with your working build by running the following command from its clean checkout. Choose an output folder that does not exist yet.

```sh
node app/mac-sources.mjs ../ferry-mac.json ../ferry-sources
```

The folder contains the checked recipe and two Git repositories with one revision each. They include committed files and commit metadata, including names and email addresses. Review them before sharing. They exclude local settings and uncommitted work. Keep the recorded Exact executable available. Rebuilding Exact elsewhere may produce a different compiler hash, which the recipe check will reject.

To edit an offline copy, run these commands from the exported folder. Cloning is local. Building can still need downloads for missing toolchains or dependencies.

```sh
git clone --no-local Ferry.git Ferry
git clone --no-local Exact.git Exact
```

To compare two trusted personal builds on a Mac, run `node app/compare-mac.mjs FIRST.app SECOND.app`. It verifies each signature, then removes signatures on temporary copies to compare the payloads. It lists differences in file contents or permissions and exits with an error for a payload mismatch. It expects regular Ferry files, without symlinks. It ignores timestamps, extended attributes and empty folders. Check signing identities and entitlements separately before distributing a build.

Use trusted tools and clean build directories. Git ignores caches and generated files. Local compiler configuration and path differences can still affect output. Matching inputs alone cannot establish that two app bundles match or that an app came from a trusted publisher. The command leaves the locally signed app under `app/.exact/build/macos`. It does not install it.

## Test a copy and repair on the iPhone simulator

On an Apple Silicon Mac with Xcode, the iPhone 17 simulator profile and an iOS runtime, run these commands from the repository root.

```sh
cargo build --release -p ferry
cargo build --release -p ferry-door --target aarch64-apple-ios-sim
node app/tests/journey.mjs
```

The [test](tests/journey.mjs) creates a temporary simulator and a local publisher. It uses the app’s native bridge to copy three generated pictures, decode them and save page two. It then removes the invitation file and simulates silent damage in the temporary copy. A fresh process must fetch just one page, recover the exact bytes and remember the same book and page. A second profile copies just one linked chapter from a two-chapter shelf. After the publisher stops, it resolves the direct and wrapped page links offline, keeps a different saved page and rejects other publishers and pages. The test deletes its simulator afterward. It exercises the bridge without tapping through the screens.

## Not done yet

**The first time you open it,** a lamp warms up, you come aboard, and your own covers sail in. It asks for nothing until you press the button that needs it. There’s no account, no notifications and no tracking. The one thing iOS asks is whether Ferry may use your network, and only when you copy from somebody or pair a device. The sea is drawn by the graphics chip in [`Sea.swift`](modules/ferry/apple/Sea.swift) and [`Light.swift`](modules/ferry/apple/Light.swift), and holds still if your phone is set to reduce motion.

**On a Mac, the ferry crosses your desktop first.** Your screen goes dark, it sails in, and its light grows into the window. It takes about ten seconds, once. A click, a key or going to another app skips it. It doesn’t run if you already have comics here, or use VoiceOver or reduced motion. It never looks at your screen, so it needs no permission. It’s in [`Opening.swift`](modules/ferry/macos/Opening.swift).

**Ready for a store, and not in one.** The icons, version, privacy form and network wording are in place, and `node app/build.mjs device` builds it for a real iPhone. Still to do: sign it, use it on a real phone for a while, answer Apple’s question about encryption, and Android. The icons come from [`brand/app-icon.mjs`](../brand/app-icon.mjs).

Tried on a Mac, and on simulators of an iPhone Duo, a small iPhone and a 13-inch iPad. Not on a real phone or Android. The Mac app isn’t signed by Apple, so there’s no download yet. Of the [three marks](../DESIGN.md#three-marks), it draws the line, and the lamp while something’s being sent. A cover fills from the bottom as its pages arrive. It doesn’t yet show what’s shared or damaged. Copying stops while the app is closed, and carries on when you open it. It can’t open EPUB files yet. It can’t share its own shelf yet, so it calls your other devices and they can’t call it. What you add on the phone stays on the phone for now.
