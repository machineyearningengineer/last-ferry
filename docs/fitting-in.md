# Fitting in

For a working link, start with [invitations](#i-want-to-send-someone-a-link). The prototype examples below show designs you can try in the source tree.

## I run a comic site

You can [save a signed catalogue](#save-a-signed-catalogue), export [RSS](#follow-new-releases-with-rss) or let a [website read your shelf](#i-make-an-app-or-a-server).

### Save a signed catalogue

Use `ferry catalogue` to index a shelf without downloading comic pages. Ask the shelf owner for their public key through a channel you already trust. Check it separately from the link. Anyone can sign a list with a key of their own.

Replace `KEY` with that key and `LINK` with a link to the same shelf. Use your comics folder for `Books` and your private Ferry data directory for `HOME`. Choose a **new directory** for `PATH`, outside any folder you publish or share.

```sh
ferry catalogue KEY PATH Books --from 'LINK' --json --data HOME
```

Ferry verifies the signed notice and saves it as `by/KEY.json` under `PATH`. The root list and its parts go in `f/HASH`, each named by its fingerprint. This is a snapshot. Ferry won’t subscribe to updates. To check again later, use `--from` with a new destination and keep the same local data.

**Export a cached listing** with `--saved` in place of `--from`. This works even after the publisher goes offline if you ran `ferry copy` or `ferry copy --opened` with a build that caches signed listings. Use the same `Books` and `HOME` as the copy and choose a new destination. An older copy without that cache won’t work.

```sh
ferry catalogue KEY PATH Books --saved --json --data HOME
```

**Read an existing catalogue offline** by leaving out both `--from` and `--saved`. Opening these files doesn’t add the publisher as a download source. All three forms return the same JSON fields. The first command below reads the saved catalogue. For the second, replace `LISTPRINT` with the exact `list` fingerprint you expect.

```sh
ferry catalogue KEY PATH Books --json --data HOME
ferry catalogue KEY PATH Books --expect LISTPRINT --words 'Sea Glass' --most 20 --skip 0 --json --data HOME
```

- `by`, `number`, `list` and `name` identify the shelf and the signed version you read. `--expect` rejects a different list, even a newer one.
- `items` contains release IDs, publisher keys (`from`), titles and series information. A release can have a different publisher from the shelf owner.
- `--words` checks each series name, title and chapter label locally. Words can appear in any order. The same Latin readings as library search work here. If none of the selected catalogues has a direct match, Ferry tries nearby spellings, including typos in a Latin reading. These results include `guess: true` and stay in shelf order.
- `total` counts all matches after `--words` filtering. `--most` returns 50 at a time by default, up to 500. Use `next` as `--skip` for the next page and keep the same filter and list fingerprint.

Rollback detection uses what Ferry has already seen locally. On a first visit, a valid signature alone can’t tell you whether a newer list exists. If you need one particular version, get its fingerprint through a trusted channel too.

**Search several communities offline.** Choose the shelf keys yourself. Create a private file called `trusted.json` like the one below. Replace the example key and point the path at a second catalogue, relative to the JSON file. You can include up to 31 additional shelves. Add an optional `expect` field to each entry to require a specific list fingerprint.

```json
[{"by":"SECOND_KEY","path":"Second"}]
```

```sh
ferry catalogue KEY First Books --also trusted.json --words 'Sea Glass' --json --data HOME
```

The first matching shelf supplies the title. Each result lists the matching shelf keys under `shelves`. Identical release fingerprints appear once. Different editions with the same title stay separate. The `catalogues` array identifies every list searched. Pin each fingerprint for consistent pagination, using `--expect` for the first shelf. If any list fails verification, the search stops. The command sends nothing to the communities and doesn’t add them to your library.

**Check what changed.** Keep the previous folder and compare a newer copy from the same owner. A friend can pass along the newer folder even if the owner’s server has disappeared.

```sh
ferry catalogue KEY Current Books --since Previous --json --data HOME
ferry catalogue KEY Next Books --from 'LINK' --since Current --wait 30 --json --data HOME
```

Ferry verifies both lists and shows each newly listed release once. The counts `added`, `removed` and `unchanged` compare release fingerprints before any search or pagination. Renaming a title keeps its fingerprint if the release itself hasn’t changed. A missing entry doesn’t delete your copy.

With `--since`, use `--wait` to check the signed notice once a second for up to 300 seconds. This works with a folder that someone updates or a live link. Network requests can take extra time. If the list stays the same, the command succeeds with no additions. A live link still saves the full snapshot. The command exits after one check or wait. It doesn’t run in the background.

**Keep private catalogues private.** Filtering limits the output. The saved files still contain the full list the link allowed you to see. [What the publisher and anyone with the files can learn](privacy.md#before-you-share).

### Combining several shelves in the prototype

The [site prototype](../prototype/open.test.mjs) tries the following steps with sample releases.

1. **Follow a shelf.** It’s one signed list of series, chapters and releases. **Tested**
2. **Ask again later.** You learn only what’s new. A beacon can tell you sooner. **Tested**
3. **Choose where pictures come from.** List your own dock first, then theirs, then any ferry. If the first fails, the next one is used. **Tested**
4. **Show it your way.** You get data, not a theme. If you’d like ours, [it can be changed](themes.md).

You can follow ten shelves and merge them. Each chapter still carries its own publisher’s seal, so your visitors can check it without trusting you or the shelf.

The prototype also writes an OPDS catalogue. The program can read OPDS from other servers, and [serve your own shelf](other-apps.md) to an app you choose.

### Follow new releases with RSS

If your shelf is already public and you serve its web reader at an HTTPS address, write a new file with

```sh
ferry rss https://comics.example releases.xml ~/Comics
```

Use the address where the reader opens, without a path, invitation or token. Ferry never visits it. The command writes an RSS 2.0 file on this computer and leaves existing files alone. You choose whether to publish it. To let people subscribe, serve it at a stable address such as `https://comics.example/releases.xml`. After a new `ferry look`, export to a fresh file and replace the copy you serve.

Readers see the shelf name and up to 100 distinct public releases, most recently added to the index first. Each links to the chapter and keeps its signed release ID across exports. Ferry leaves dates out because it doesn’t know when you published a chapter. A private title, your own notes and your reading history stay out. If you hide a series, refresh your published file too. If you close the shelf, remove the feed from your site. Copies people already have stay with them.

## I have a folder of comics

CBZ files stay CBZ files. If a release came from Ferry, the CBZ holds the publisher’s signed list, so opening it anywhere gives the proof back. **Tested**

Files made by other software open too. They have no seal until you match them to a release.

**Matching mixed copies is a [prototype](../prototype/mine.mjs).** It compares fingerprints with the releases it knows, then tells you “8 pages from this release, 1 from that one, 1 of your own, and 4 missing”. Nothing is recorded, because it can be worked out again at any time. **Tested**

If somebody re-saved a page, its fingerprint is new. When the pages either side match, the prototype says which page it probably is and asks you. It doesn’t compare pictures. **Tested**

## I want to send someone a link

**To share comics today**, run `ferry share --network ~/Comics` on a computer the reader can reach. Leave it running. In another terminal, run `ferry shown ~/Comics` to check what guests can see, then `ferry invite Sam ~/Comics`. For fewer titles, [invite Sam to one pile](#include-the-comics) instead.

Send the `ferry://` invitation privately. Anyone with it can copy what it covers. Sam can paste it into **Open a link** in the app or run `ferry copy 'LINK' ~/Comics`. Keep pairing links for your own devices.

If the same shelf has a second reachable address, give Sam that address separately. For example, `ferry copy 'LINK' ~/Comics --fallback 192.0.2.8:7077` tries the address from the invitation first. Replace the example with the actual IP address and port. This also works with `--opened` or `--later`. The JSON field `fallback_used` describes the initial shelf connection.

Ferry tries the second address only when it cannot connect to the first. It still checks the same publisher key and invitation. A refusal or a failed identity check stops the request. The working address and its alternative stay with the invitation for queued pages and repairs. To remove the alternative, successfully copy from the working invitation again without `--fallback`. Both addresses must already be reachable by the reader when in use. A second address doesn’t set anything up. The next part does.

### Someone in another home

An invitation normally works on your own network, because your router turns away whoever calls from outside. To let in the people you’ve invited, turn on **Let in other homes** where you invite someone in the app, or run this while `ferry share --network ~/Comics` is running.

```sh
ferry outside ~/Comics         # asks your router to let them in
ferry guests ~/Comics          # says whether they can get in, and what to do if they can’t
ferry outside --off ~/Comics   # only your own network again
```

Then invite them. An invitation made before you turned this on still leads to your own network, so end it and make another. If other homes can’t reach you, Ferry says so and won’t make a link that leads nowhere.

**If your router can’t do it,** someone you trust can help. They need a computer that’s always on and that other homes can reach, like a small rented server or one behind a router they’ve set up. They run `ferry helper` and send you its link privately.

```sh
ferry helper                                # on their computer. It prints a link for the people they help
ferry outside --helper 'LINK' ~/Comics      # on yours
ferry outside --router ~/Comics             # go back to asking your router
```

The helper passes on sealed bytes. [What it can see](privacy.md#when-another-home-calls) is who called, when and how much. Nobody runs one for you, and Ferry never picks one by itself. Anyone with a helper’s link can use its connection, so the person running it should only give it to people they want to help. `ferry helper --new` makes a new link and ends the old one.

It may still not work if your router says yes and something further out says no. If you’re both on the same Wi-Fi, a link for other homes may not work either, because some routers can’t call themselves. Ask them to try from where they’ll use it.

Already have the same chapter? Send just the [bookmark fragment](#open-a-bookmarked-picture). To share titles without giving access, [send a reading list](#give-someone-a-reading-list).

### Portable comic links

A portable link identifies a shelf, a chapter or a page. It carries no invitation. Anyone who already has the chapter can open a page link offline. In the [Apple reader](../app/README.md#share-a-chapter-or-page), tap the chain to copy a link. Tap a Ferry link to open it, or paste it into **Open a link**.

| Link | What Ferry looks for |
|---|---|
| `ferry:KEY` | The latest signed list from this shelf owner |
| `ferry:KEY/RELEASE` | One exact release signed by this publisher |
| `ferry:KEY/RELEASE?page=PRINT` | The first occurrence of that page fingerprint in this release |
| `https://any-reader.example/#ferry:KEY` | The link after the hash, without visiting the website |

**Send a page.** Find the release fingerprint in `ferry shelf Books --json`. Replace `RELEASE` with it and run the following command.

```sh
ferry pages RELEASE Books --portable --json
```

Send the top-level `portable` link for the chapter, or the `portable` field of one entry in `pages`. Keep any invitation separate and private. These links reveal the publisher’s public key and identify the release and selected page.

**Receive a page.** Replace `PORTABLE` with the link. If the release is already on your shelf, only the last command is needed. Otherwise, use `--via` with an invitation or public shelf link you trust.

```sh
ferry copy 'PORTABLE' Books --via 'LINK' --json
ferry pages 'PORTABLE' Books --json
```

The copy result gives the release fingerprint and the linked page, counting from one. The pages result separates `target_page` from your saved `page`. Neither step marks it read. An exact copy leaves other downloads in the queue. Use `--later` to queue the chapter or `--opened` with a whole shelf.

A shelf run by someone else can supply the exact chapter. Ferry checks the shelf’s signed listing, the original publisher’s signature and the release and page fingerprints. Without `--via`, Ferry can use a saved source. If the publisher cannot be reached, it tries known shelves that previously listed the same release from that publisher. A connected source’s refusal or failed verification stops the request.

The CLI ignores `at` address hints. It never uses a web wrapper to choose whom to contact. It cannot discover an unknown source from the key alone. Paste HTTPS wrappers into the app. Only the Ferry scheme is registered with the system. The [local mirror trial](../research/portable-copy.md) uses links written by the [JavaScript prototype](../prototype/link.mjs).

## I run a community or a translation group

The app lets you rate a series for yourself and include ratings in a reading list. Community scores, comments, membership and early access are [planned](communities.md). **Tested** in this table means the [community prototype](../prototype/community.test.mjs) exercises the rules.

| You want to | How it would work | Step |
|---|---|---|
| Ask for a series | A signed wish. Members back it, and it expires after 90 days. **Tested** | 2 |
| Bring back a series that’s running low | The same wish, for something that exists. Ferries with space can answer it | 2 |
| Have comments on your own site | One tag, or plain data you draw yourself. Works with your existing login or with none. **Tested** | 2 |
| Say “we’re working on this” | A signed claim. It frees itself after 30 days. **Tested** | 2 |
| Rate things | Three answers for a story: loved, liked, not for me. For a copy, people report faults instead. **Tested** | 2 |
| Remove someone | Ban their key. It works on the next message, takes their votes with it, and leaves the people they invited alone. **Tested** | 2 |
| Split the work | Each person signs their own part: words, clean-up, checking. Credits come from the signatures | 2 |
| Set your own rules | Each community has its own moderators. Leaving takes your shelf with you | 2 |
| Share a block list | Subscribe to somebody else’s list, and overrule it where you disagree | 2 |
| Show a release schedule | Publisher’s dates on the shelf, plus RSS | 2 |

**What a ban can’t do.** It can’t delete what they already downloaded, and a new key is free. That’s why joining needs an invitation, and new members wait three days before they can rate.

A wish never fetches anything from a site by itself. A person or a publisher has to answer it.

**Planned translation layers.** Ferry would carry a clean page, a layer of words and small picture patches. Cutting art away from text is a job for a drawing tool or an AI model, and Studio will accept what they produce.

## I make an app or a server

A static dock can serve the publisher’s newest note, signed lists and pages as ordinary files. See [the format](../spec/README.md). A [saved catalogue](#save-a-signed-catalogue) contains the shelf lists only. To display a chapter you still need its signed release and pages.

**From a web page.** Any page can read a dock that allows it. A ferry is somebody’s own computer, so its owner decides which websites may read it. It starts with none. **Tested**

```sh
ferry allow https://reader.example ~/Comics        # one site, and only what’s shared anyway. It prints a link
ferry sites ~/Comics                               # who can, and their links
ferry allow https://reader.example ~/Comics --off  # changed your mind
```

In a browser on the computer that’s sharing, give the site the link `allow` prints. It works for that site and no other. From another computer, a site can only read a [public shelf](../spec/README.md#who-may-come-in), at its usual address.

No site can ever have your reading place, your bookmarks or your list of damaged files. Browsers also stop an `https` page from asking a plain `http` ferry, unless it’s on the same computer. Ferries’ own [private lines](../spec/README.md#private-lines) don’t help here, because a browser wants a certificate from a company it knows.

### Connect a private Kavita catalogue

Under **Add to shelf**, choose **From a server**, then **Kavita**. In Kavita’s settings copy your private OPDS link. Keep it out of screenshots and shell history. Paste it into the private field and choose **Review address**. This checks the address locally. Check the server name and port before choosing **Connect**. Ferry reads the catalogue and saves the connection on this device. Choose **Browse** to look around.

This experimental [Atom profile](../spec/integrations/README.md) accepts a direct HTTPS link ending in `/api/opds/KEY`. A redirect stops the request. Check the original link in Kavita if it fails. Only synthetic loopback tests use HTTP. Streamed pages request `saveProgress=false`. Older or modified servers can ignore this and move your bookmark. Keep makes a private copy. Sending progress and sharing are separate decisions. Forgetting the server stops transfers and leaves saved books on the shelf.

### Review a Mihon backup

Choose **Add to shelf**, **From another app**, then **Mihon**. Pick a backup made in Mihon’s data settings. Review the titles and positions. For each uncertain match, choose the existing entry, keep it separate when available, or skip it. Two conflicting source identities require skipping. Confirm the count once you’ve checked your choices. This imports reading history offline. It doesn’t fetch comics.

Titles you brought in that have no comic here stand on your shelf with an empty cover, under **Reading now**, **Not started** or **Finished**. Paused and dropped ones are only in **Everything**. To see just the ones with no copy, open **Filter**, then **Progress**, then **No copy yet**. Open one to look for it on a server, add its files, or pick a series that’s here already. Once it’s linked, you carry on after the chapter you got to. To change a link, open the series or its page on a server and choose **Linked title**. A title can be linked to as many series as you like. They share one place.

From the command line, `ferry remembered --away` lists what has no comic here, and `--only reading` or `--only nocopy` narrows it. `ferry whose --series ID` says which title a series is, `--id` links it to one and `--not` takes that back. `--at` and `--title` do the same for a series on a server. `ferry export` writes your whole list, its links and your place in each to one JSON file.

**Past imports** lists what you’ve brought in from anywhere, newest first, and can undo it. A file saved from Ferry isn’t listed, because it can hold more than reading history. Older receipts without dates appear last. Select one to check its status before making changes. **Reopen selected import** returns to your last selection. On the command line use `ferry mihon --list ~/Comics --json`. Continue an unfinished import, stop it or undo changes. You can edit unrelated titles between batches. If a pending entry, its source links or a possible match for a new title changes, the affected batch stops without saving any of it. Review the file again. Imports started in older versions still require unchanged history. Undo checks each imported field and leaves later edits in place. Completed and stopped imports allow undo for 30 days. Expired data is cleaned up on the next approved import.

The same local operation is available to a person on the command line. Start with `ferry mihon --file BACKUP ~/Comics --json`. Use `--skip` with the returned `next` until zero. For ambiguous rows supply `--resolve '{"ROW_ID":"ENTRY_ID"}'` or choose `new` or `skip` in place of the entry ID. Repeat the reviewed selection with `--confirm TOKEN`. Keep the operation ID for `--status ID`, `--resume ID`, `--cancel ID` or `--undo ID`. These take the same shelf folder and need no backup. Repeat an interrupted undo with the same ID. A batch normally processes up to 500 entries.

### Read one page from a server

**Streaming can change your bookmark on the server.** Ferry cannot verify the installed server version from its catalogue. [Kavita 0.9.2.0 honored the opt-out in our trial](../research/server-pages.md). A different deployment may move your saved place forward or backward when it serves a page.

In **From a server**, open a series and press **Read**, or choose a chapter. Choose **Continue streaming** to request the first image, or go back without requesting it. Ferry asks once for each server while the app is open. The book opens in the reader you use for your shelf, and fetches a few pages ahead of you. A slow page holds up nothing else, and one that fails is asked for again by itself. Moving the slider shows a page number. Let go to fetch that page.

The catalogue doesn’t say which way a book reads. If its first page is at least twice as tall as it’s wide, it opens as one long strip, and otherwise left to right. Change it under **AA**. Your choice stays with that series on that server, but pages that turn out to be strips always scroll. **Next chapter** follows the order the server lists them in.

Ferry keeps your page and bookmarks for these books [on this device](privacy.md#whats-written-down). A series you’ve started is on your shelf too, marked **Online**. Pages you star there aren’t in **Starred**, you can’t write notes on them, and nothing about them reaches your other devices. Download the chapter for those, or to read offline.

On the command line, use `ferry browse --at NAME ~/Comics --json`. For a book with a `stream_pages` count, use the catalogue’s `at` and the book’s `book` to ask for one picture.

```sh
ferry server-page AT BOOK ~/Desktop/sample --page 3 --width 1200 ~/Comics
```

Ferry checks the current catalogue and asks for page 3 without downloading the archive. Leave off `--page` for page 1. Servers with a width option get a request for up to 1600 pixels unless you choose another width. Give a new filename outside your shelf and Ferry’s data folder. Ferry adds the picture’s extension if you omit it.

This needs a book with a download link and a compatible [OPDS page stream](https://vaemendis.net/opds-pse/) on the same server. Ferry checks the picture header and size. There’s no publisher signature for the picture. The server sees which page you request and may record it. This command leaves your shelf and local reading place alone. The Apple apps can stream pictures up to 16 MiB each. For a larger page, keep the book.

### Compare reading progress

In **From a server**, choose **Compare places** beside a comic you kept. Ferry asks the connected server which page you reached, using the same sign-in and the server’s own book or chapter ID. Choose **Use the server’s place** to advance your copy. **Send my place** sends your page or completion to that server once. Kavita also needs its own library, series and volume IDs. No other titles, bookmarks or ratings go with it. An agent cannot perform this action.

The command line uses the page’s `at` and a `book` from `ferry browse --json`. Compare first. Use either `--take` or `--send` to advance just the side that’s behind.

```sh
ferry server-progress AT BOOK ~/Comics
ferry server-progress AT BOOK ~/Comics --take
ferry server-progress AT BOOK ~/Comics --send
```

Ferry checks the IDs and page count again before changing anything. Only **Send my place** sends your local reading place. The server may separately update its own bookmark when you stream a page. Ferry asks Kavita to leave your place alone with `saveProgress=false`. If the server is older, lacks the usual catalogue links, or refuses access to the progress API, read locally as before. Kavita uses zero for both the first page and an unread chapter, so Ferry waits until page two to send a place there. The server may record when you made the change.

We [tested Komga 1.30.3 and Kavita 0.9.2.0](../research/server-pages.md) on one computer. The automated tests use a local copy of each API. Komga documents [reading a book’s progress](https://komga.org/docs/openapi/get-book-by-id/) and [updating it](https://komga.org/docs/openapi/mark-book-read-progress/). Kavita uses its [OPDS auth key](https://wiki.kavitareader.com/guides/features/opds/) to [read progress](https://skmtc.dev/kareadita/apis/kavita/docs/api/Reader/get-progress/get) and [save it](https://skmtc.dev/kareadita/apis/kavita/docs/api/Reader/progress/post).

### Open a bookmarked picture

For a comic, `ferry marks --json` gives a `release` and a [place](../spec/README.md#a-place-inside-a-release) such as `"3"`. Pass those back with `ferry read RELEASE --place 3` or `ferry mark RELEASE --place 3`. The older `--page 3` works too. Use one at a time. A place must point to an existing picture.

Append the bookmark’s `fragment`, such as `#/RELEASE/3`, to your own web shelf address to open that picture. A chapter address without the last number still resumes where you left off. Share only the fragment with someone who already has that chapter. Your own shelf address contains a secret.

### My app knows what somebody reads

Write one small file, and `ferry import` brings it in. **Tested**

```json
{ "ferry": "list", "version": 1, "from": "My reader", "things": [
  { "title": "Mars Mail", "kind": "comic", "links": ["anilist:30013"], "state": "reading", "upto": 43 }
] }
```

Only a title and a kind are needed. [The schema](../spec/list.schema.json) has the rest, and [the rules](../spec/README.md#a-list-from-anywhere) say what happens to it. A script can send one straight in: `my-script | ferry import --file /dev/stdin`.

There’s one importer. Mihon, MyAnimeList, AniList and CSV readers all fill in these same lines. `ferry export` writes this file too, with everything you did here in it.

### A spreadsheet, Goodreads or Letterboxd

In **Import reading history**, choose **Goodreads** for a library export or **Letterboxd** for one CSV from an unzipped export. Keep the filenames. `watchlist.csv` marks films you want to watch. `watched.csv` uses its Date column, and `diary.csv` uses Watched Date. A date in `ratings.csv` is when you rated the film, so Ferry leaves the viewing date empty. Import the diary and ratings separately if you have both. The same Letterboxd ID brings them together.

For other spreadsheets, save a comma-separated UTF-8 file with one row of column names. Choose **A CSV file** and match each field to a column. **Title** is required. **Kind** defaults to comic. Use **Stars out of 5** for a rating such as 4.5 or **Score out of 100** for 90. Zero means unrated. These scores stay separate from the ratings you give in Ferry. Notes and reviews are counted and left in the file.

From the command line, see the fields and try the match first. Leave out `--try` to save it.

```sh
ferry import ~/Comics --file books.csv --headings --json
ferry import ~/Comics --file books.csv --columns '{"title":"Work","upto":"Last chapter","stars":"My rating"}' --try
```

The available fields are `title`, `kind`, `state`, `upto`, `began`, `ended`, `stars`, `score`, `link` and `note`. A heading set to `""` skips the field. A link is a source and ID such as `myreader:42`. Write dates as `2024-02-29` or `2024/02/29`. Quoted cells can hold commas, doubled quotes and line breaks. The limits are 64 MiB per file, 200,000 entries, 80 columns and 1 MiB per row. Nothing in the file asks a site for information.

| You already use | How Ferry meets it |
|---|---|
| Any web host, S3 or R2 | It’s a dock. To copy from one with `ferry`, put `?plain` before the `#` in its link. Tested with plain file servers, not yet with S3 or R2 |
| CBZ | In and out. **Tested** |
| RSS, OPDS | Export [RSS](#follow-new-releases-with-rss) from a public shelf. Read OPDS from a server, and [serve your own shelf as OPDS](other-apps.md) to an app you choose. **Tested with KOReader** |
| Komga, Kavita, Suwayomi | `ferry connect` it, then `browse` and `keep` a series. In the app, press **+**, then **From a server**. It’s private until you share it. **Tested with all three**, but Suwayomi only as far as browsing. Or share the folder they read |
| What you read in Mihon, on MyAnimeList, on AniList, on Goodreads, on Letterboxd, in a CSV file or in [any app that writes a list](#my-app-knows-what-somebody-reads) | Bring it in with `ferry import`, or **+**, then **From another app** in the app. You get the names and how far you were, and no comics. `--try` says what it would do first. **Tested** |
| KOReader | It reads your shelf over Wi-Fi, with a password you can end, and your place follows you. [Set it up](other-apps.md). **Tested** |
| Mihon | It reads your shelf through its Komga extension, with a password you can end, and finished chapters follow you. [Set it up](other-apps.md#mihon). **Tested** |
| BitTorrent | Export public work as a torrent. Step 3 |

## Give someone a reading list

Open a pile, choose **About this pile**, then **Save a reading list**. Send the JSON file however you like. On the other device, choose **+**, then **Open a list**. Ferry shows how many titles are on that shelf before offering to make a new pile. Missing titles stay on the list. A match on the shelf doesn't mean the pages are saved on that device.

**Save as a web page** makes a single HTML file you can read offline or put on your own site. Both files include the name, note, titles and order. Ratings are optional. Check the note before sharing it. No comics, invitations or reading history go with the list. The JSON also carries fingerprints to help match editions. Ratings on someone else's list never change yours.

From a terminal, get the pile's id with `ferry piles`. Use a new file name each time.

```sh
ferry list-pile --id ID --file list.json ~/Comics
ferry list-pile --id ID --file list.html --page --ratings ~/Comics
ferry open-pile --file list.json --json ~/Comics
ferry open-pile --file list.json --keep PRINT ~/Comics
```

Use the print from the preview. If the file changes, open it again. Each accepted list creates a separate pile. A list can hold up to 500 comics.

### Include the comics

While sharing from the command line, send the reading list and a separate invitation. Check who can see each title with `ferry shown` first. Public shelves must turn off public sharing before using this option.

```sh
ferry invite Sam --pile ID ~/Comics
ferry uninvite Sam ~/Comics
```

Give the link only to Sam. The invitation covers the chapters on this device at the time you made it. Adding titles later never expands it. Editing or removing the pile does not cancel the link. Use `uninvite` to end it. Making a series private hides its pages and closes the list while it is hidden. Rebuilding the index also closes the list. End the old invitation and make a fresh one to share again. Copies already received stay with the reader.
