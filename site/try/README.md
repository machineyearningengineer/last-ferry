# Try Ferry

Open the built `site/dist/try.html` to try the shelf without installing Ferry.
Choose a pile, open a sample, turn a page and bookmark it. Return to the shelf
and resume. Help lists shortcuts and starts a guided version of the same steps.

| Feature | Try Ferry | Installed app |
| --- | --- | --- |
| Shelf | Four samples and temporary JPEG or PNG pages | Your own library |
| Progress, notes and bookmarks | Lost on reset, reload or leaving | Kept on your device |
| Reading time | Optional, off by default, only in this tab | This report is a browser experiment |
| Sharing | No uploads or sync | Use the app for real copies |

Files you download survive reset. The separate network demo uses browser storage.

Run `npm run site` for the build and unit tests. With Playwright Core and its
Chromium installed, run `node site/try/browser.mjs` from the repository root.
Set `PLAYWRIGHT_CORE` to the module directory if installed elsewhere.
The test supplies the built document directly in an isolated browser context.
Touch emulation does not verify Safari or a physical phone.
