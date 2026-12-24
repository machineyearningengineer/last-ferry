# What readers ask for

One big comic site kept a public list of what its readers wanted. We read through it. The site has since stopped showing comics and only tracks them, so its readers kept their lists and lost the pages. That’s the gap Last Ferry is for.

| Readers kept asking for | What we plan | Where it is |
|---|---|---|
| Stay with one translator. Follow a group, hide a group, hear only about its chapters | You follow publishers, not one big feed. The reader remembers your choice for each work | Following is tested. The app remembers. Hiding is step 2 |
| Bring my list in, take it out, change many at once. Export was removed, then asked for again | Your list is a file you own, in and out from the first version | Step 1 |
| Merge the doubles: works, chapters, authors, tags, comment threads | A community can sign “these are the same”. Your reader decides whose word to take | [Not decided](decisions.md) |
| Tell me when a chapter’s missing, and let me report a broken one | Missing pages show by themselves. Two people reporting a fault puts it on the page | Tested |
| Put me back where I was, even after I close it | Your place is saved on your device, and your others hear about it | Works in the app, and in a browser on the computer that has the comics |
| Two pages, right to left, fit to height, a widest width, page numbers, a cursor that hides | The first reader does all of these | The app does the first two. The rest is step 1 |
| Load everything now, and cut very long pictures up | Keep a chapter whole before the signal goes. Long pictures load in parts | Loading is tested. Cutting up is step 1 |
| Tell me when someone replies. Let me remove a comment. Sort by newest or best liked | You can take a comment back today | Replies and sorting are step 2 |
| An app for iPhone and Android | A real one, not a website in a box | Step 2 |

**The lesson.** Most of the list is small comforts in the reader, and trust that nothing you’ve built up will be lost. Almost none of it is about new ways to find comics.

## What we took from other readers

| From | We took | We left |
|---|---|---|
| [Mihon](https://github.com/mihonapp/mihon) | Working out chapter numbers from messy names, one row for each chapter, counting the missing ones, tapping the sides to turn, a direction for each series | Most of its settings. A setting has to earn its place |
| Paper books, and Apple’s Books | A page that curls under your finger. Two pages that meet in the middle | |
| E-readers | “Back to page 12” after you jump. The page shown while you drag | Percentages and minutes left |
| Webtoon apps | One long strip, where a tap moves most of a screen | |
| Comic sites | A short description, other names, chapter names and dates | Ratings, view counts and rows of buttons |
| Video apps | A card always opens, and pausing a copy is somewhere else. A picture that says how far you are | A screen of numbers about other computers. Playing something just because you pointed at it |
| Komga and Kavita | Reading what `ComicInfo.xml` says | |

**Still worth taking:** a link to an exact page, dimming, cropping white borders, and “everything up to here is read”.

## When several people make the same chapter

A chapter is listed once. Each person’s version of it is an **edition**: who made it, in which language, and which try. “+2” says there are two more.

Ferry opens, in this order:

1. The one you’re in the middle of.
2. The maker you chose for this series.
3. The language you last read in, from the same maker if they made this one.
4. The newest try.

Going on to the next chapter follows the same order, so **a story never changes language by itself**. Finishing one edition finishes the chapter.
