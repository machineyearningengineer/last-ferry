# What readers ask for

One big comic site kept a public list of what its readers wanted. We read through it. The site has since stopped showing comics and only tracks them, so its readers kept their lists and lost the pages. That’s the gap Last Ferry is for.

| Readers kept asking for | What we plan | Where it is |
|---|---|---|
| Stay with one translator. Follow a group, hide a group, hear only about its chapters | You follow publishers, not one big feed. The reader remembers your choice for each work | The app remembers your edition. Following a publisher is a prototype. Hiding is step 2 |
| Bring my list in, take it out, change many at once. Export was removed, then asked for again | Keep your list as a file | The program imports and exports lists. The app can tag or rate several series at once |
| Merge the doubles: works, chapters, authors, tags, comment threads | A community can sign “these are the same”. Your reader decides whose word to take | [Not decided](decisions.md) |
| Tell me when a chapter’s missing, and let me report a broken one | Ferry counts missing chapters. The prototype collects reports from readers | Chapter counts work in the app. Community reports are planned |
| Put me back where I was, even after I close it | Your place is saved on your device, and your others hear about it | Works in the app, and in a browser on the computer that has the comics |
| Two pages, right to left, fit to height, a widest width, page numbers, a cursor that hides | The first reader does all of these | The app does the first two. The rest is step 1 |
| Load everything now, and cut very long pictures up | Keep a chapter whole before the signal goes. Long pictures load in parts | The app saves chapters and displays tall pages in tiles |
| Tell me when someone replies. Let me remove a comment. Sort by newest or best liked | The writer can take a comment back in the [prototype](../prototype/community.test.mjs) | Comments, replies and sorting are planned |
| An app for iPhone and Android | Read on your phone | You can build the iPhone app from source. Android is planned |

**The lesson.** Most of the list is small comforts in the reader, and trust that nothing you’ve built up will be lost. Almost none of it is about new ways to find comics.

## What we took from other readers

| From | We took | We left |
|---|---|---|
| [Mihon](https://github.com/mihonapp/mihon) | Working out chapter numbers from messy names, one row for each chapter, counting the missing ones, tapping the sides to turn, a direction for each series, a screen that stays on. Ours may sleep ten minutes after you last did anything, because so may you. Blank edges trimmed off, a page darker than the screen goes, and holding a page to share it | Most of its settings. A setting has to earn its place |
| Paper books, and Apple’s Books | A page that curls under your finger. Two pages that meet in the middle | |
| Honbako | The cover lifts off the shelf and opens at your page. You can turn it off. The page you point at comes up with the ones beside it | A strip of every page along the bottom. In a long volume it never shows the whole way |
| Paper Comic Reader | The window fits the page, and the shelf gets its own back | Changing size as you turn |
| E-readers | “Back to page 12” after you jump. The page shown while you drag | Percentages and minutes left |
| Webtoon apps | One long strip, where a tap moves most of a screen. Ours is the top or the bottom, where your eyes are going, and never the sides. Their scroll bar only says where you are. Ours has your stars and notes on it, when you reach for it. Chapters that run on into each other | Comments and adverts between them |
| Comic sites | A short description, other names, chapter names and dates | Public scores, view counts and rows of buttons |
| Video apps | A card always opens, and pausing a copy is somewhere else. A picture that says how far you are | A screen of numbers about other computers. Playing something just because you pointed at it |
| Komga and Kavita | Reading what `ComicInfo.xml` says | |

**Which way it reads.** A chapter drawn as a strip always scrolls down, because turned sideways each page would shrink to a sliver. For the rest, your choice for a series comes first. If you haven’t made one, it’s what the chapter says. If it says nothing, the rest of its series decides: a “Long Strip” or “Webtoon” tag scrolls down, and anything in Japanese goes right to left, with its translations. When nothing says, it’s left to right.

**Fitting the width** isn’t a setting. Pressing a page twice fills the width with it, and choosing Down scrolls a whole comic that way, with a gap between its pages. A comic that’s drawn as a strip never gets the gap.

## Keys for either hand

| Left hand | Right hand | In pages | In a strip |
|---|---|---|---|
| A, D | ←, → | The page on that side | A whole page back or on |
| W, S | ↑, ↓ | Back or on | Scrolls |
| Q, E | ⇧←, ⇧→ | The chapter on that side | The chapter before or after |
| Space, ⇧Space | Space, ⇧Space | On, or back | Scrolls |

In a comic that reads right to left, left is on, in pages and in a strip. N and P are always the next chapter and the one before. Outside a book, both hands move around the shelf. Tab goes to the next part of the window, such as the bar, the sidebar or the page, and ⇧Tab to the one before. Press `?` for all of them, as they’re printed on your keyboard. Press one of them there, then the key you’d rather have. If that’s already something else, the two swap. Arrows, Return, Space, Tab, Esc, numbers and anything with ⌘ stay where they are, and “Put them all back” undoes the rest.

## Looking closer, and further away

100% is the page as it fits. Pinch, hold ⌘ and turn the wheel, tap the middle twice, or press ⌘+ and ⌘−. What’s under your fingers or the pointer stays there. With a key it’s the middle. A small sign says how close you are while it changes, goes two seconds later, and fits the page again if you press it. So does ⌘0.

- **A page** goes from 100% to 400%, and the next one starts as it fits.
- **A strip on a Mac** goes from 50% to 400% and stays like that until you leave the book. Further away, more pages are on the screen and a press goes past more of them, but never past one you haven’t seen. On an iPhone a strip fills the width. Turned sideways it’s as wide as you chose in Settings, and a keyboard’s keys go through those widths.
- **Near 100% it settles there.** How wide a strip is at 100% is **Width** in **How it reads**.

We looked at how others do it, and took the parts that agree.

| From | We took | We left |
|---|---|---|
| [Chromium’s zoom sign](https://chromium.googlesource.com/chromium/src/+/HEAD/chrome/browser/ui/views/location_bar/zoom_bubble_view.cc) and [its steps](https://chromium.googlesource.com/chromium/src/+/HEAD/third_party/blink/common/page/page_zoom.cc) | A sign that comes when it changes, goes by itself, waits while you point at it, and resets | Sixteen steps. We have eight |
| [Mihon’s strip](https://github.com/mihonapp/mihon/blob/main/app/src/main/java/eu/kanade/tachiyomi/ui/reader/viewer/webtoon/WebtoonRecyclerView.kt) | Half size at the least, and two taps for twice as close at that spot | A setting to turn it off |
| [YACReader](https://github.com/YACReader/yacreader/blob/develop/YACReader/viewer.cpp) | A percentage of the fit, not of the file | Keeping it from page to page, which starts each page in the middle of something |
| [Sumatra](https://www.sumatrapdfreader.org/docs/Scrolling-and-zooming) and [Figma](https://help.figma.com/hc/en-us/articles/360041065034-Adjust-your-zoom-and-view-options) | ⌘ and the wheel, at the pointer, and ⌘0 to fit | A percentage that’s always there, and a key for each fit |
| [Apple’s gestures](https://developer.apple.com/design/human-interface-guidelines/gestures) | Pinching, and two taps in and out | |

Studies point the same way. Moving between close and far smoothly helps people [remember where things are](https://www.cs.umd.edu/projects/hcil/jazz/learn/papers/CS-TR-3964.pdf), and [a review of the field](https://www.microsoft.com/en-us/research/wp-content/uploads/2008/01/cockburn-ComputingSurveys09.pdf) compares it with keeping an overview beside the page, which the route already does. Some viewers [move further away by themselves as you scroll faster](https://www-ui.is.s.u-tokyo.ac.jp/~takeo/papers/uist2000.pdf). That’s for finding a place. Here it would change the size of a drawing while you read it, so we left it.

**Sharing a page.** A [bookmark fragment](fitting-in.md#open-a-bookmarked-picture) works in the web reader for someone who has that release. The Apple reader and CLI also make and open [portable comic links](fitting-in.md#portable-comic-links) for exact chapters and pages.

## One panel at a time

On a page of a book, Ferry can go from one panel to the next and fill the window with each. [`core/panels`](../core/panels/src/lib.rs) finds them and says which comes next, on your own device, while you read the page before.

- **To start,** look closer: press the middle twice, or `z`. If Ferry is sure of the panels, the one you pressed fills the window, or the nearest one if you pressed between two. With the key, it’s the first. If it isn’t sure, you look closer at the page as before. There’s no button or setting, and pinching still goes wherever you like.
- **To move,** do what turns a page: press a side, swipe, or use the arrows or Space. Each goes to the next panel, and Shift+Space goes back. After the last one the page turns to the first panel of the next. Going back lands on the last. One press in the middle still shows the controls.
- **To stop,** press the middle twice, press `z`, pinch out, or press the sign that says how close you are. You’re back on the same page. Esc and the key for the fit do it too, and the next Esc closes the book. You never have to wait for a move to end.
- **A page it isn’t sure of** is shown whole, and the next press goes on. You’re still going by panels on the page after. A wrong guess hides part of the story, and a whole page never does. Esc on one closes the book, because it’s whole already.
- **Two pages side by side** go one page at a time, in the order you read. A wide picture of two pages works the same way. If it’s only sure of one of them, the other is a stop of its own.
- **Closer than the panel,** a drag moves the page around, and the next press goes on to the next panel.
- **Strips don’t have it.** Their panels already come one after another, and a press already moves down.
- **On a phone** it’s for reading small words, and turning the phone fits the panel again. **On a Mac** the window stays the size it is. Neither draws a dot of the picture bigger than a point and a half, or goes past 400%.
- **The move** takes 240 ms, and pressing again goes on from where it’s got to. The rest of the page stays around the panel, so a drawing that runs over its edge isn’t cut. With Reduce Motion it’s just there. VoiceOver says “Panel 3 of 7”.

The page never waits for its panels. If you get there first it’s shown whole, and goes to its first panel when they’re found.

**Not built:** the route in the controls still shows the page and not the panel you’re at.

**Where it goes wrong,** on [pages we drew ourselves](../research/panels/README.md):

| Page | What happens |
|---|---|
| A small panel set inside a bigger one | The small one never gets its own stop. You still see it inside the big one |
| Panels that lie over each other | Mostly shown whole. About a third of the time, two come up as one |
| Panels with no border | About a third come out right. The rest are shown whole, have a side cut off, or come up two as one |
| Panels with one line between them and no gap | Always shown whole |
| Drawings that run off the edge of the paper, or cross a gap | Mostly right. Sometimes two come up as one, or the page is shown whole |
| Gaps that lean | Mostly right. On real pages, rows sometimes come up as one |

## When several people make the same chapter

A chapter is listed once. Each person’s version of it is an **edition**: who made it, in which language, and which try. “+2” says there are two more.

Ferry opens, in this order:

1. The one you’re in the middle of.
2. The maker you chose for this series.
3. The language you last read in, from the same maker if they made this one.
4. The newest try.

If the one it picks was fixed by whoever published it, the fixed one opens instead.

Going on to the next chapter follows the same order, so **a story never changes language by itself**. Finishing one edition finishes the chapter.

Open **+2** and choose a maker under **Always open** to set a preference for this series. Choose **Whoever I read last** to clear it. In the terminal, use `ferry stay SERIES Books --maker "Blue Moon"`. Omit `--maker` to clear the choice.

### Finding extra copies

Run `ferry look Books` to update the index, then `ferry duplicates Books` to see which saved files contain exactly the same pages in the same order. Different titles and folders can appear together. Changing a page or swapping two pages keeps the copies separate. Ferry leaves every file and edition in place.

For a long list, use `ferry duplicates Books --json --most 50 --skip 0`. The limit counts copies. Pass the returned `next` number as `--skip` until it is null. A group can span several results. Its `same` fingerprint stays the same across them.

### Fixing a chapter

**If you made it:** change the file, or put the new one beside it with `v2` straight after the chapter’s number, like `Blue Hour 003v2.cbz` or `Chapter 3 v2.cbz`. Ferry signs it as a fix of the old one the next time it looks at your folder. To say what you fixed:

```sh
ferry look ~/Comics --note "Fixed a typo on page 9"
```

Close the app and stop `ferry share` before you change the file. If they see the change first, they sign it without your words. The note goes on every fix that’s waiting, so do them one at a time if they need different ones.

- It has to be signed with the same key as the old one, so fix it on the computer you published it from.
- With no chapter number, or in a name like `Blue Hour 003 v2.cbz`, `v2` means volume 2. So fix a one-shot by changing its file.
- Two files that were both signed before Ferry could do this aren’t joined up. They stay two editions.

**If you read it:** the fixed one opens once it’s on your device, if you get that person’s chapters as they come out. Until then you keep reading the old one.

- **You stay on the same page,** and so do your bookmarks, even if a page was added before it. A bookmark on a page that was taken out stays in the old one.
- **If you’d finished it, it stays finished,** and Ferry knows which pages are different.
- **The old one stays** under the other editions, until you remove it.
- **Somebody else can’t fix it for them.** A chapter signed with another key is one more edition, and never opens instead.
