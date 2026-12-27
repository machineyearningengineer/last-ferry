# Try Ferry

Open `site/dist/try.html` after building the site. You can use it offline.
Open **Night journeys**, choose **The Last Crossing** and start reading.
Bookmark a page, go back to **Shelf** and choose **Carry on**.
For a walkthrough, choose **Take a tour**. Skip or press Escape to return
to your previous book, page or search. Press **?** for keyboard help.

| Task | Try Ferry | [Ferry on Mac](../../app/README.md) |
| --- | --- | --- |
| Add books | Four samples or one temporary book of up to 12 JPEG or PNG pages, 16 MiB total | Keep folders, archives and PDFs in your library |
| Find a book | Search titles and tags with ⌘ K or Ctrl K | Press / to search the shelf |
| Read and resume | Bookmarks and progress last for this visit | Reopen the app to pick up where you stopped |
| Take notes | Write page notes and save a Markdown file | Add a note to a pile and include it in a reading list |
| Review reading time | Opt in to count reading in this tab. Save an image or text report | The reading review is a browser experiment |
| Share or pair | No connection to your devices or library | Run Ferry on your computer to serve a shelf and pair a device |
| Update | Reopen the website to get the current sample | A personal Mac build needs a rebuild. Updating the command line leaves the app alone |

Reset, reload or leave the page to clear the temporary shelf. Files you
download and screenshots you take stay on your device. Your browser can
keep a history of pages you visit and files you choose. The separate
[network experiment](../play/page.html) keeps data in IndexedDB across
visits. Delete it there, or reopen that page at least 24 hours after
publishing to let it clear the data.

## What the browser shares

The offline build uses the site's sample pages, lettering and theme tokens,
plus the same [preset host](../../maker/host.mjs) and schema as the maker
tools. The installed Exact screens call native file and device services.
This page uses HTML controls so it can run without those services.

The Rust core builds for `wasm32v1-none`. A small browser adapter could
validate [reading positions](../../core/src/place.rs) when the sample can
exchange real release references. Today each book is an array of images
with a temporary page index. There is no release to validate. Keep that
index in the tab and leave the engine, keys and network commands out of
the document. Building the Rust library alone produces no JavaScript API.

## Check the sample

Run `npm run site` and then `node site/try/browser.mjs` from the project
root. Install Playwright Core and its full Chromium build for the cache
test. Set `PLAYWRIGHT_CORE` to the module directory if installed elsewhere.
The test serves both documents through an isolated browser context and
rejects unexpected requests. It checks that Back restores a cached page,
that a draft disappears and that only the sample books remain.
Screenshots go in `target/try`. Keyboard focus checks and touch emulation
leave screen reader behavior, Safari and physical phones unverified.
