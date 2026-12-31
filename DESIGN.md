# How Ferry looks, moves and talks

See it all working: run `npm run site`, then open `site/dist/look.html`.

**Our look, your device’s habits.** Colours, lettering, covers, marks, buttons and settings are ours on every device. Going back, scrolling, sheets and text size belong to the device, because your thumbs already know them.

## What a tap does

The same everywhere, so nobody has to guess.

| You press | It always |
|---|---|
| A cover, or its name | Opens it. Even while it’s still arriving, paused or damaged, because you can read whatever is here |
| The amber button | Goes straight to the page you were on |
| Pause, beside the words | Stops that one arriving. It’s a button of its own, so it never gets in the way of opening |
| The lamp at the top | Shows downloads and recent uploads. Pause downloads and guest sharing separately. Paired devices can still copy |
| Hold a cover or a chapter | Everything else you can do with it |

Pausing keeps every page that arrived. Resuming asks only for the rest. Pages arrive in reading order, and one you jump to goes first.

## Three marks

| Mark | Says | Moves when |
|---|---|---|
| The line, under a cover | How far **you** are | You read |
| The lamp, on its corner | **Other people.** An outline is shared, lit is being sent. No lamp is private | A page leaves. One ring for each |
| The picture itself | **Your copy.** It fills from the bottom as pages arrive, and a damaged piece is an empty place | A page arrives or is mended |

Each has one job, so all three fit on one cover. Each has its own shape and comes with words, so it works in black and white and with movement turned off.

**Nothing moves unless something happened.** No spinners and no shimmer. Movement is short, and stops when somebody has asked their device for less of it.

Every movement takes one of these times. A drawing of the sea keeps its own, and so does a book opening: half a second to lift, one more to open. It closes the same way in about a second, when you go back. Nothing waits for it, a tap skips it, and it has a switch.

<!-- made: pace -->
| Thousandths of a second | For |
|---|---|
| 90 | Press feedback |
| 160 | Icon or chevron |
| 200 | Insert or remove a tag |
| 240 | Reveal and move neighbours |
| 250 | Leaving, and the wait before the next thing |
| 280 | Open or fold a pile |
| 300 | Panel |
| 500 | Arriving |
| 700 | Arriving on the first screen |
| 1000 | A page landing on a cover |
<!-- end -->

## Lettering

Commissioner, in every size, in the app, on the website and in the logo. It covers Vietnamese, Cyrillic and Greek, so a translated name doesn’t change lettering halfway through. Other alphabets use the device’s own, and a theme can choose those for everything.

What changes from one screen to the next is bold, and what stays the same is quiet. In the reader that’s the chapter first, then the series.

<!-- made: lettering -->
| Name | Size | Weight | For |
|---|---|---|---|
| `title` | 34 | 700 | What this screen is about |
| `name` | 20 | 700 | What something’s called |
| `strong` | 17 | 600 | Buttons, and names in a list |
| `body` | 17 | 400 | Everything you read |
| `small` | 15 | 400 | Everything else. Nothing is smaller |
<!-- end -->

## Colour

Night isn’t day turned inside out. It’s the sea after dark: three depths of blue-green, and the lamp as the only light. Pictures keep their own colours in both.

One amber button on a screen. If everything’s lit, nothing is.

<!-- made: colours -->
| Colour | Day | Night | For |
|---|---|---|---|
| `alarm` | `#b3341f` | `#ff9b87` | Something’s wrong. Always with words |
| `bg` | `#f2f0e8` | `#0e1b1e` | The page behind everything. Paper by day, the sea by night |
| `ink` | `#0e1b1e` | `#e9eeed` | Words, lines and stops |
| `lamp` | `#ffc845` | `#ffc845` | Now, or the one main button |
| `mist` | `#a6b6b9` | `#a6b6b9` | Words that matter less, on the night |
| `night` | `#0e1b1e` | `#0e1b1e` | Controls that float over somebody’s pictures |
| `on` | `#0e1b1e` | `#0e1b1e` | Words on the lamp |
| `pale` | `#eef2f2` | `#eef2f2` | Words on the night |
| `panel` | `#fbfaf6` | `#17282c` | Something lifted off the page |
| `rule` | `#d3cfc1` | `#34494f` | Thin lines, and edges you don’t need to notice |
| `sub` | `#525c5a` | `#a6b6b9` | Words that matter less |
<!-- end -->

### Paint

What the sea, the lamp and blank paper are drawn with. They're the same in every theme, and only native code uses them, as `Shade.foam`. A screen can't.

<!-- made: scene -->
| Paint | Day | Night | For |
|---|---|---|---|
| `blank` | `#ebebeb` | `#1f1f1f` | Where a page is about to be |
| `deep` | `#060d0f` | `#060d0f` | The night before anything is lit, and what’s behind the sea |
| `dusk` | `#04090b` | `#04090b` | Night over your own desktop |
| `edge` | `#dbd6c9` | `#dbd6c9` | The edges of all the pages under it |
| `ember` | `#ff801e` | `#ff801e` | The edge of the lamp’s light |
| `faint` | `#666666` | `#999999` | The number of a page that isn’t here yet |
| `far` | `#33535a` | `#33535a` | Things the lamp doesn’t reach |
| `flame` | `#ffb240` | `#ffb240` | The middle of the lamp’s light |
| `foam` | `#4a6e74` | `#4a6e74` | The top of a wave, and the line where the sky starts |
| `glow` | `#ffbe50` | `#ffbe50` | Mist with the lamp in it |
| `hull` | `#203539` | `#203539` | A boat with no light on it |
| `paper` | `#f2f0e8` | `#f2f0e8` | Paper with nothing printed on it |
| `teal` | `#21575f` | `#21575f` | Mist, near |
| `trough` | `#1b2f34` | `#1b2f34` | Between two waves |
| `unknown` | `#808080` | `#808080` | A cover whose colour can’t be worked out |
| `violet` | `#4a5078` | `#4a5078` | Mist, further off |
| `warm` | `#ffe2a0` | `#ffe2a0` | Something right beside the lamp |
| `water` | `#0b1619` | `#0b1619` | The sea at night |
<!-- end -->

## Parts

Every screen is made of these, from [`app/look/`](app/look). Need something new? Add it there, with a line above it saying when to use it, and it shows up here.

<!-- made: parts -->
| Part | When |
|---|---|
| `Stop` | Solid is done. Amber is where you are. Hollow is ahead. The shapes differ too, for a screen with no colour. |
| `Dashes` | Dashes are what's ahead. They're a drawing, so the two halves between stops always meet evenly. |
| `Route` | How far you are, drawn the way maps draw a ferry: solid behind you, dashes ahead. It's always about the person reading, and it never moves by itself. Sharing has the lamp. |
| `Drawn` | One of our own pictures, in any colour. The words beside it say what it means. |
| `Lamp` | Other people. An outline when it's shared, lit while somebody is being sent it. It sits on a cover's corner, away from the route. |
| `Cover` | Somebody’s picture. Always the same shape, so a shelf lines up. What you see is what you have: it fills from the bottom like the tide, and only moves when a page arrives. |
| `Hush` | Pauses one thing that's arriving, or carries on with it. It sits beside the words, so it never gets in the way of opening. |
| `Go` | The one main button on a screen. |
| `Plain` | Any other button with words. |
| `Pale` | The same, on the night, whatever theme the rest wears. |
| `Pill` | A button only as wide as its words, beside something else. `on` is `main`, `other`, or `over` when it floats over somebody’s pictures. `label` is what a screen reader says. |
| `Head` | The top of every sheet: what it is, and a way out. It stays put while the rest scrolls. |
| `Bend` | One corner of a field. Only `Stub` needs it. It's solid, because a Mac can't dash a shape that follows the theme. |
| `Stub` | The edge of a ticket, round whatever you fill in: dashes are what's still ahead. They're drawings, because a Mac paints a dashed border solid. `Field` and the others already have it. |
| `NoteField` | A note uses the same paper and edge as a short field. Return adds a line. |
| `Field` | Somewhere to paste or type one thing. Return does the same as the button under it. |
| `Secret` | Somewhere to type a password. Nobody can read it over your shoulder, and your device can fill it in. |
| `NameField` | What you call something. It's kept when you leave it. |
| `NumberField` | A number, on the keys a phone has for them. It's the only thing you came to do, so it's ready to type in. |
| `Round` | A button with a picture, for floating over somebody's pages. |
| `Get` | Getting something, wherever it is: one chapter, or all of them. An arrow asks for it, a ring fills as it comes, and a tick says it's here. The ring only moves when something arrives, and pressing it shows what is. `part` is how much has, from 0 to 1. |
| `Tag` | A short word that opens something, such as "+2". |
| `Rail` | One stop's piece of a longer route, running down the side of a list. |
| `Said` | What the first screen says, over the water. It's bigger on a big window, and it can wait and fade in. |
| `Problem` | Retry a read here. A failed edit stays with the controls that made it. |
| `Quiet` | Something you may not need. It opens more, or takes something back, and never competes with the main button. |
| `Ticket` | A link somebody can point a camera at. It's always dark on light, because some cameras need that. |
| `Choice` | Up to four things to choose between. Every one is on the screen with its picture, so nobody opens a menu to find out. |
| `Named` | One name you can choose. Filled is chosen. |
| `Names` | The same choice with no pictures, for names. It wraps, so there can be any number of them. |
| `Dial` | The route, with a handle. What you see is ours, and what you touch is the device's own slider, so it works with a screen reader, a keyboard or a thumb. |
| `Slide` | Some of it, from none to `most`. What you see is ours, and what you touch is the device's own slider. |
| `Switch` | On or off. The stop sails across. |
| `Swatch` | A theme to choose, wearing itself: its page, its words and a route in its own colours. |
<!-- end -->

## Room

Draw the route once per view. When the chapter list is visible, put the count beside the language and leave the stops to the list. In About, the summary stands alone. Chapter lists and standalone summaries use the same 14-point stops and 2-point line. Leave 4 points between each stop and the next dash. A single chapter needs one stop. For two to six chapters, show each stop when all are unread or all are finished. For longer series, show the ends. While reading, use the progress route. The chapter list alone knows which chapters were skipped.

Keep the title, reading action and personal choices in that order beside a wide cover. Leave 24 points between the cover and the words. Rate, Tag and Pile share a 40-point outline, a 48-point tap area, 18-point icon slots and the same semibold label. Give each named pill 12 points inside each end. Add room for the chevron on Rate. Keep 8 points between controls. In About, keep Rate and Pile together. Wrap whole controls when space runs out. The outline follows the button, including in Edit multiple series. Show a single pile by name and several by count. Use the same wide chevron for filters and rating choices. Keep button and field outlines solid, including add actions. Use ink for a selection and a lighter rule for an unset choice.

Dashes mark the route ahead, the perforated edge of a sliding rail or a place waiting for content. A cover still arriving and an empty pile can show that placeholder. The dashes belong to the missing content, never to the tap target. A plus already says what you can add.

Every gap is one of these.

<!-- made: room -->
| Points | For |
|---|---|
| 2 | A name and the line under it |
| 4 | Inside something small |
| 8 | Things that belong together |
| 12 | Buttons in a stack, and parts of a row |
| 16 | The edge of a phone, and inside a card |
| 20 | The edge of a sheet |
| 24 | Between covers on a wide screen |
| 32 | One part of a sheet and the next |
| 40 | The end of a long sheet |
| 64 | Around the words on the first screen |
<!-- end -->

### Where a choice opens

- A menu holds short commands. Open it by its button, clear of Search, and close it before opening the destination. Group related rows with a thin solid rule. Allow 36 points per row on Mac and 48 on touch. Let longer labels wrap. Keep imports under Add and shelf actions under More.
- The left rail changes which books you see. The right rail shows details for the selected book while you browse. Only these sliding edges get perforations. When the list would squeeze the covers, slide it over the shelf as a temporary drawer.
- Use a sheet for a focused task with several steps, a form, or details that need more room on a narrow screen. Keep one way back to the item that opened it. Reserve a blocking confirmation for a consequential choice such as discarding a draft. Offer Undo for reversible changes.
- A sheet says what it is on its first line, with a way to close it on the right. It’s as tall as what’s in it. A long list scrolls, and one you can search opens at half height. On a Mac it’s never wider than 520. Esc or a click outside closes it too.
- Settings for the page you’re looking at never cover it. On a Mac they hang from their button, and on a phone they take the lower half. Nothing dims, and the page changes as you choose. They only offer what would change what’s in front of you.
- Nobody gets stuck. Every step of the first start has a way on for somebody with nothing to add.
- Covers line up. Names start level whether or not there’s a line above them.
- A wide row is always full. The card for what you’re reading is two covers wide and as tall as one, and the shelf starts beside it.
- Nothing sits on a crease or under a camera.
- A Mac’s window has no bar of its own. Our page runs to its top edge and its buttons float over it. They leave with ours while you read, and come back when you move to the top.

## Words

[How we talk about it](docs/words.md) has the rest. On a screen:

- A button says what it does: “Carry on”, “Add to shelf”, “Copy”. Never “OK” or “Submit”.
- Say what every row shares once, above them all: “In English”. A row says only what’s different about it, and most have nothing to add but their name.
- Two facts on one line have a comma between them, never a dot. A button has one.
- Numbers come first: “9 of 40 pages”, “3 of 8 read”.
- When something’s wrong, say what, then what happens next: “2 pages damaged”, “Mending from another copy”.
- “Pause” and “Resume” are for copying. “Carry on” is for reading.

## Themes and layouts

Somebody can change the colours, the corners and the lettering with one small file, and choose a layout apart from it. [Make it yours](docs/themes.md) says how. So a colour here is a job, not a paint: write `look.lamp` because it’s now, never because it’s yellow. Try the six we come with on the page above.

Three things stay the same in every theme: what the marks mean, words you can read, and buttons you can press. A layout may leave out a name, but never that something’s arriving, paused or wrong.

The shelf has four layouts: covers, a list, Flow and Spines. In Flow and Spines a series that isn’t all here fills from the bottom, like its cover does. A spine takes its colour from the cover, so it’s the one place a colour isn’t the theme’s, and its words are dark or light, whichever is easier to read. It’s thicker the more chapters there are, up to a point. When there are only a few and the window has room, they all stand taller, so a small shelf doesn’t look empty.

Piles come before the comics, in the same rows. Opening a pile replaces its stack with the name, controls and covers. Start in its own column when the controls fit. Otherwise use the next full row. The books after it move aside, and closing restores their order. Respect Reduce Motion. Whatever you’re about to drop on has a ring round it, and in an open pile a line shows where it goes. Everything you can drag, you can also do from a menu, and every drop has an Undo.

The parts of your shelf are in one list: what you’re reading, what you haven’t started, what you’ve finished, what’s saved here, your piles, and the servers you’ve connected. On a Mac it sits beside the shelf, closed until you open it, and comes out by itself when you drag a comic to the edge. On a phone it’s a sheet. Each part is the same shelf with less on it, so nothing new has to be learned, and the order you pick holds everywhere.

There are three ratings, because nobody can tell a 7 from an 8. Pressing the one you chose takes it back. Tags you add look like the ones a comic came with, and you can take off either. They’re worked on where they stand. The plus turns into a tag you type in, and pressing one opens it up, with how many others have it and a way to take it off. Past nine, the rest wait behind a count.

Filters are one short row over the shelf, and only there when you ask for them. Each pill opens a menu and then says what you chose. What’s in the search box is all there is: choosing writes it there, and typing `tag:rainy -is:read` fills in the pills. The bookmark keeps them as a view, which sits in the rail above your piles.

Pull a chapter to the left and let go to mark it read, or unread again. The word for what will happen comes in from the edge as you pull. Its sheet says the same, and can mark everything before it too, with an Undo.

## Who we learn from

- **How things behave:** [Apple’s Human Interface Guidelines](https://developer.apple.com/design/human-interface-guidelines). When this page says nothing, do what they say.
- **How values are kept:** one file with a name and a job for each, like the [Design Tokens format](https://www.designtokens.org/tr/2025.10/). Ours is simpler. If another design tool ever has to read it, `cargo gate make` could write that format too.

## Changing it

Colours, sizes, corners and icons are in [`brand/look.json`](brand/look.json). Change one, then run `cargo gate make`. The site, the app and the tables on this page follow.

Gaps and times are there too, but as a list to pick from. A screen writes the number, and `cargo gate` refuses one that isn’t on the list. It checks those in the app only. In the site’s stylesheets it refuses a copy of a named colour, and a curve that isn’t ours.

`cargo gate` refuses words too faint to read, a colour that a theme couldn’t reach, buttons too small to press, a screen that picks its own colour, size, gap, corner or time, a word we don’t say, and a table here that’s out of date.

## Paper and controls

Keep the reading surface and side panels opaque. Use the theme’s panel colour, card corners and a two-point dashed rule for text fields, passwords and notes: a blank line on a ticket, waiting for you to fill it in. A solid rule is something you press. Align adjacent field edges. Return adds a line inside a note. In a search or single-line field, preserve its submit action.

Use the system window controls, toolbar search, menus, file pickers, text selection and keyboard focus. Let the system handle transparency there. Keep Ferry’s own controls and content legible when transparency or motion is reduced.

## Movement and focus

Everything of ours moves like a ferry, and each move means one thing. You should be able to tell what happened from how it went, before you read a word.

<!-- made: moves -->
| Move | It says | Milliseconds | Curve | How it goes |
|---|---|---:|---|---|
| `cast` | It’s leaving | 200 | `cubic-bezier(0.5, 0, 0.9, 0.55)` | A moment to get going, and then it’s gone. Quicker than arriving, because you’ve finished with it |
| `cross` | It’s the same thing, somewhere else | 240 | `cubic-bezier(0.45, 0, 0.1, 1)` | It sets off, crosses and comes to rest. Everything it moves aside goes with it |
| `dock` | It’s arriving | 240 | `cubic-bezier(0.2, 0.7, 0.1, 1)` | Way on at once, engines cut early, and a long drift in. It never stops dead |
| `give` | You touched it | 90 | `cubic-bezier(0.2, 0.6, 0.35, 1)` | It gives under your finger, and is back at once |
| `swell` | The sea has hold of it | 2600 | `cubic-bezier(0.33, 0, 0.67, 1)` | Only for a boat, and the water under it. It gathers way and loses it as slowly |
| `tide` | There’s more of it now | 1000 | `cubic-bezier(0.4, 0, 0.3, 1)` | It rises, slowly, and only when something came |
<!-- end -->

Pick the move by what happened, never by how it looks. A panel that pushes the page aside crosses with it, both ways, so the two never part. Something that only fades in has docked. A move can take longer when it goes further, from the times above, and its curve stays the same. Hold on to one meaning for each: if none of them fits, ask whether anything should move. `cargo gate` refuses any other curve, in a screen and in Swift. They’re defined in [brand/look.json](brand/look.json), and the same ones are made for screens and for what’s drawn natively.

Open from the control that was touched. Reverse the same path on close. A second tap reverses from the current position. Keep neighbours in the same transition, without bounce, stagger or a jump at the end. Keep the same editor mounted as its width changes. Focus belongs in the field while editing and returns to the trigger on dismissal. Move with the keyboard. Reduce Motion settles the layout immediately. Apply these rules to tags, filters, ratings, piles, search, corrections, reader bars and panels. Check rapid reversal and intermediate frames as well as the result.

Yellow marks the primary action or current choice. Solid routes and filled stops are complete. Dashes and hollow stops show what remains in a sequence. Never use a dashed border as decoration. A stack means a group. Use an outlined pill for a secondary action, an anchored menu for a choice and an inline field for editing content.

### Changing shelf views

Keep the search field, sidebar and reading surface in place when a reader changes the sort or switches between Everything, Reading now, Not started and Finished. The selected stop changes immediately. Keep the previous shelf visible until the new rows or empty message are ready. Do not animate unrelated covers into each other. Reserve the sliding rows for opening and closing a pile.

A shelf with no books offers one amber Add to shelf button. Copy a shelf and Pair a device are quieter alternatives. When the library has books but the selected view has none, say which view is empty and keep the same navigation. A pending count is never evidence of an empty library.
