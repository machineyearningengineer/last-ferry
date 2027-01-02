# How Ferry looks, moves and talks

See it all working: run `npm run site`, then open `site/dist/look.html`.

**Our look, your device’s habits.** Colours, lettering, covers, marks, buttons and settings are ours on every device. Going back, scrolling, sheets and text size belong to the device, because your thumbs already know them.

## What a tap does

The same everywhere, so nobody has to guess.

| You press | It always |
|---|---|
| A cover, or its name | Opens it. Even while it’s still arriving, paused or damaged, because you can read whatever is here |
| The amber button | Goes straight to the page you were on |
| The ring, beside the words | Stops, pauses or carries on with that one. The mark inside says which: a square stops it, two bars pause it, an arrowhead carries on. It’s a button of its own, so it never gets in the way of opening |
| The cross, in Downloads | Stops that one for good and takes it off the list. Comics that already finished stay |
| Downloads, at the top | Lists everything on its way, and recent uploads. Pause downloads and guest sharing separately. Paired devices can still copy |
| Hold a cover or a chapter | Everything else you can do with it |

### What a right click opens

On a phone it’s a hold. It opens what you can do with that one thing, and choosing it with a click still does what it always did.

| On | In this order |
|---|---|
| A cover | About it, Open beside, Select several, Add to a pile. In a pile, also Use its cover, Take off this pile |
| A chapter | Its details |
| A page | What you can do on that page |
| One of our tabs | Open beside, Show hidden tabs, Hide this tab. The whole shelf always stays |
| A tab you made | Open beside, Change this tab, Remove this tab |
| A pile, on the shelf or in the rail | Open beside, About this pile, Remove this pile |
| A person | Open beside |
| A server | Your servers |

- Opening comes first and changing comes next. What takes something away is last, under a tear, and always has Undo.
- A row that can’t work right now isn’t there. A thing with no rows has no menu.
- It’s a shortcut, never the only way. Each of these is also behind a button you can see, apart from hiding a tab. More on the shelf brings hidden tabs back.

Pausing keeps every page that arrived. Resuming asks only for the rest. Pages arrive in reading order, and one you jump to goes first.

## Three marks

| Mark | Says | Moves when |
|---|---|---|
| The line, under a cover | How far **you** are | You read |
| The lamp, on its corner | **Other people.** An outline is shared, lit is being sent. No lamp is private | A page leaves. One ring for each |
| The picture itself | **Your copy.** It fills from the bottom as pages arrive, and a damaged piece is an empty place | A page arrives or is mended |

Each has one job, so all three fit on one cover. Each has its own shape and comes with words, so it works in black and white and with movement turned off.

**Nothing moves unless something happened.** No spinners and no shimmer. Movement is short, and stops when somebody has asked their device for less of it.

Every movement takes one of these times. A drawing of the sea keeps its own, and so does a book opening: half a second to lift, one more to open. It closes the same way in about a second, when you go back. It leaves from the cover you can see, big or folded, and lands on it. A strip opens onto what you’d see of it at your place, as one page, and closes from what’s on the screen. Nothing waits for it, a tap skips it, and it has a switch. A book from a server does the same, and its cover stays up for at most two and a half seconds while the first page comes. If it doesn’t come, the book fades away.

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
| `Lost` | The edge of a picture that isn't there, and words if there's room for them. Dashed, like everything still ahead. |
| `Picture` | Any picture that comes from the engine, as wide as what it's in. One that doesn't come leaves its edge, and it's asked for again, a little later each time. Nobody has to press anything. Ferry's own views do the same in `Lost.swift`. |
| `Cover` | Somebody’s picture. Always the same shape, so a shelf lines up. What you see is what you have: it fills from the bottom like the tide, and only moves when a page arrives. |
| `Hush` | Pauses one thing that's arriving, or carries on with it, inside a ring that shows how much is here. It sits beside the words, so it never gets in the way of opening. |
| `Cross` | Takes something out of a list, or stops it. |
| `Go` | The one main button on a screen. |
| `Plain` | Any other button with words. |
| `Pale` | The same, on the night, whatever theme the rest wears. |
| `Pill` | A button only as wide as its words, beside something else. `on` is `main`, `other`, or `over` when it floats over somebody’s pictures. `label` is what a screen reader says. |
| `TopBar` | The bar across the top, and its buttons. It's ours on a phone and on a Mac. Apple's bar on a phone would hold the whole screen still until its buttons had finished moving, so quick presses got lost. On a Mac you can drag the window by it. |
| `BarButton` | One of the buttons in it. `open` is for one with a menu hanging from it. |
| `Tool` | One of a few tools you hold one at a time, on the night. The one in your hand is filled in. |
| `SeekBar` | The bar while you look for something in it. The cross empties it and brings the buttons back. |
| `BarSeek` | The same, kept in the bar where there's room. The cross is only there when there's something to empty. |
| `SeekLine` | One line to type in, as low as the buttons beside it. |
| `Seek` | Somewhere to type what you're looking for. `now` puts the keyboard up as it arrives. |
| `Stage` | What a sheet shows now. Going further in comes from the right and a step back comes from the left, the way pages do. What was there fades where it stood first, so you never read two things at once. `way` is read once, as it arrives. |
| `Head` | The top of every sheet: what it is, and a way out. It stays put while the rest scrolls. |
| `Bend` | One corner of a dashed edge. Only `Stub` and `Lost` need it. It's solid, because a Mac can't dash a shape that follows the theme. |
| `Lit` | Round whatever you're typing in, and nothing else marks it: one solid line, where a field that's waiting has dashes or a thin edge. Every field has one, in place of the blue box a Mac would draw. |
| `Hug` | A field as wide as what's in it, for a word or two. The words lie under it unseen and give it its width; past `most` it scrolls. Put the input in it, at `position="absolute", left=0, top=0, width="100%"`, and let what's around it glide. |
| `Stub` | The edge of a ticket, round whatever you fill in: dashes are what's still ahead, and they close into one line while you're typing in it. They're drawings, because a Mac paints a dashed border solid. `Field` and the others already have it. |
| `NoteField` | A note uses the same paper and edge as a short field. Return adds a line. |
| `NightNote` | The same on the night, beside somebody’s pictures, whatever theme the rest wears. |
| `Field` | Somewhere to paste or type one thing. Return does the same as the button under it. |
| `Secret` | Somewhere to type a password. Nobody can read it over your shoulder, and your device can fill it in. |
| `NameField` | What you call something. It's kept when you leave it. |
| `Round` | A button with a picture, for floating over somebody's pages. |
| `Gauge` | What pressing it does, inside a ring of how much is here. The ring is empty while it waits its turn, and goes round when something is coming but nobody can say how much (`part` is below 0). |
| `Get` | Getting something, wherever it is: one chapter, or all of them. It's one button that does what it shows. An arrow starts it at once, a square stops it, a triangle carries on and a bent arrow tries again. A tick says it's here. |
| `Cap` | One key on a keyboard, in the list of them. |
| `Tag` | A short word that opens something, such as "+2". |
| `Rail` | One stop's piece of a longer route, running down the side of a list. |
| `Said` | What the first screen says, over the water. It's bigger on a big window, and it can wait and fade in. |
| `Problem` | Retry a read here. A failed edit stays with the controls that made it. A server's trouble brings its own way out. |
| `Pager` | Back and on through a long list, a page at a time. Neither shows when there's nothing that way. |
| `Quiet` | Something you may not need. It opens more, or takes something back, and never competes with the main button. |
| `QuietOn` | The same beside one thing of many. `about` says which, for a screen reader. The second click of a double click does nothing, because by then something else can be under the pointer. |
| `Ticket` | A link somebody can point a camera at. It's always dark on light, because some cameras need that. |
| `Choice` | Up to four things to choose between. Every one is on the screen with its picture, so nobody opens a menu to find out. |
| `Named` | One name you can choose. Filled is chosen. |
| `Names` | The same choice with no pictures, for names. It wraps, so there can be any number of them. |
| `Dial` | The route, with a handle. It draws itself, so the handle is always right under your finger, and it works with a screen reader and a keyboard too. |
| `Slide` | Some of it, from none to `most`. What you see is ours, and what you touch is the device's own slider. |
| `Switch` | On or off. The stop sails across. |
| `Swatch` | A theme to choose, wearing itself: its page, its words and a route in its own colours. |
<!-- end -->

## Room

When you scroll a series, its cover and its name shrink into the bar, and grow back as you return. They go exactly as far as the page does, with no time of their own. A name too long for one line fades into the short one. Once the big button has gone, the small one comes in, and so does the series’ route, which is the edge of the bar: solid for what you've read, a yellow stop where you are, dashes for the rest. When somebody has asked for less movement, the bar is there or it isn’t.

Draw the route once per view. The bar is the one exception, because by then the stops in the list may be far from where you are. When the chapter list is visible, put the count beside the language and leave the stops to the list. In About, the summary stands alone. Chapter lists and standalone summaries use the same 14-point stops and 2-point line. Leave 4 points between each stop and the next dash. A single chapter needs one stop. For two to six chapters, show each stop when all are unread or all are finished. For longer series, show the ends. While reading, use the progress route. The chapter list alone knows which chapters were skipped.

Keep the title, reading action and personal choices in that order beside a wide cover, starting at its top, so what grows only grows down. On a phone the personal choices get the full width under the reading action. Leave 24 points between the cover and the words. Rate, Tag and Pile share a 40-point outline, a 48-point tap area, 18-point icon slots and the same semibold label. Give each named pill 12 points inside each end. The three ratings show at once, and the fill slides to the one you choose. Keep 8 points between controls. In About, keep Rate and Pile together. Wrap whole controls when space runs out. The outline follows the button, including in Edit multiple series. Show a single pile by name and several by count. Use the same wide chevron for filters and rating choices. Keep button and field outlines solid, including add actions. Use ink for a selection and a lighter rule for an unset choice.

### What a shape means

A shape says what something is, before anybody reads it. Nothing gets one for looks.

| Shape | It’s | Where |
|---|---|---|
| A full round | Something you press | Buttons, filters and choices |
| A card’s corner | Something that holds other things, or that you write in | Cards, sheets, menus and fields |
| A cover’s corner | Paper | Covers and pages on the shelf |
| No corner | The page itself, edge to edge | The reader, and the boat |
| Dashes | Still ahead, or waiting for you | The route, a field to fill in, a tear between two kinds of thing |
| A solid line | Here, done or pressable | The route behind you, buttons and cards |
| Dots, like printed comics | A small round mark that stands for somebody or something without a picture | Marks only. Never a cover, the sea, a banner or behind words |

### How many buttons

One main button at a time, in yellow. One other, outlined, straight under it. A third is rare: it’s `Quiet`, in the middle under both, and it only opens more or takes something back. If two things do the same job, keep one. If something needs more than that, it needs another stage. A sheet never opens another sheet: it moves on a stage, with Back at its top.

Dashes mark the route ahead, the perforated edge of something that slides or a place waiting for content. A cover still arriving and an empty pile can show that placeholder. The dashes belong to the missing content, never to the tap target. A plus already says what you can add.

Every picture is drawn with `Picture`, so a missing one always looks the same: dashes round where it would be, and a few words only when it’s big enough to hold them. It’s asked for again by itself. If none of them can come, one notice says why, and it goes when they’re back.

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

- One thing is in front of the page at a time: nothing, a menu, a sheet or the reader’s drawer. `front` in app.contract says which, and it alone decides what’s drawn, what the keys go to and what closes. A menu takes the place of another menu. A sheet opened from a menu closes it. A sheet’s next step is a stage inside it, never a second sheet, and no menu opens over one.
- What lies over what is fixed. From the bottom: the page and its second side, a series, a server or the reader, a notice, the marks for a drag or the keys, then a menu. Sheets are the system’s, above all of it. App draws every menu, last, so nothing can be drawn over one. `cargo gate` keeps it that way.
- Leaving never waits for anything, and a chapter that hasn’t come yet still has Back. While you’re typing, Esc first leaves what you’re typing in. Then it takes away one thing at a time: what’s in front, the desk, a chapter’s details, the second side, the left drawer, the right rail, filters, an open pile, then the page. Clicking away from something closes it and does nothing else.
- A menu holds short commands. Open it by its button, clear of Search, and close it before opening the destination. Group related rows with a thin solid rule. Allow 36 points per row on Mac and 48 on touch. Let longer labels wrap. Keep imports under Add and shelf actions under More.
- The left rail chooses where you are. What’s yours is at the top, with no heading over it: tabs, piles, people. Under the tear is Browse, which is somewhere else you can look. A server has its own mark, never a tab’s stop.
- The right rail, on a Mac, is about the one thing you picked from a list: a book on the shelf, or a chapter of its series. The list stays in use beside it and nothing dims. There’s one at a time. Picking something else swaps what’s in it, and its own button, its cross or Esc puts it away. What you do there leaves you where you were.
- A rail gives the page room while 616 points are left for it. In a smaller window the same rail lies over the edge as a drawer. A drawer is never a different thing, only a rail without room.
- Only the sliding edges of the rails, and the one between two sides of the window, get perforations.
- Use a sheet for a task with steps or a form of its own. On a phone it’s also where a rail’s details go. Keep one way back to the item that opened it.
- Only block for a choice that can’t be undone, such as emptying Removed or discarding a draft. Offer Undo for everything else.
- Something that just happened is said on a notice, and there's one at a time. It's a ticket in the middle of the bottom edge on every page: a menu's panel and ink edge, as wide as its words, with Undo on a stub past a tear. It lies over the page and never pushes it. It rises 16 px in 240 ms and leaves in 90 ms. Undo goes by itself after ten seconds, but not while you point at it. Taking a comic off your devices waits for you, and so does anything that went wrong, so those have a cross. A failed Undo keeps its stub so you can try again.
- A question that isn’t about something you pressed is asked on a small dark card over the page, once, and never in the way. It has one line and a picture of each answer, and the one you have now has the edge. Pressing one does it at once, so what’s behind the card shows you the difference and the pictures stay still. Reading on puts it away, and so does waiting nine seconds. It’s asked three times at most, and never again once it’s answered.
- So there are four ways to say something. What just happened is a notice. A choice you could make is a question with pictures. Something in the way of reading is said where the page would be. Something that can’t be undone is the only one that stops you.
- A sheet says what it is on its first line, with a way to close it on the right. It’s as tall as what’s in it. A long list scrolls, and one you can search opens at half height. On a Mac it’s never wider than 520. Esc or a click outside closes it too.
- In the reader, chapters, pages and everything else you can do there open out of the bar at the bottom. It’s one drawer with three faces, and its buttons swap them. The bar grows sideways as well as up, keeps a gap from the window’s edges, and its own controls stay exactly where they were. It opens at half height, and pulling its top edge takes it nearly to the top or puts it away. Where it’s wide, it uses the room: pages become pictures in rows and the actions stand in two columns. Chapters stay in one column, because the route beside them is read downward.
- More about one chapter is a step further into the same drawer, with Back at its top, and never a sheet over it. Going back finds the list where you left it, with the same search and order. Esc takes one step back, then closes. Something with a page of its own, like a discussion, puts the drawer away first.
- “9 of 16” in the bar is also where you type a page. Press it, type `12` or `50%`, and press Return. Past either end goes to that end. Esc, or going anywhere else, puts the number back. A phone’s number keys have no %, so there’s one beside the field.
- The bar, its drawer and the buttons over a page stand on the night’s `panel`, one shade lighter than what’s round the page, and the bar has a hairline in `rule`. So you can see their shape on a black page and a white one. What you type into goes back down to `night`.
- One thing is open over a page at a time. Opening a menu closes the drawer, and opening the drawer closes the menu. Esc closes what’s on top and nothing else.
- Settings for the page you’re looking at never cover it. On a Mac they hang from their button, and on a phone they take the lower half. Nothing dims, and the page changes as you choose. They only offer what would change what’s in front of you. A choice you can undo by choosing again takes effect at once, with nothing to keep or cancel: themes, layouts and how a page turns.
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
- When a server’s in the way, say which kind of trouble it is and offer the one thing that helps: “Try again” when it can’t be reached, “Open Servers” when it won’t let you in, “Back” when the thing is gone. Anything else keeps a plain line of our own.
- “Pause” and “Resume” are for copying. “Carry on” is for reading.

## Themes and layouts

Somebody can change the colours, the corners and the lettering with one small file, and choose a layout apart from it. [Make it yours](docs/themes.md) says how. So a colour here is a job, not a paint: write `look.lamp` because it’s now, never because it’s yellow. Two colours are enough to make one: Ferry works out the rest. Try the seven we come with on the page above.

Three things stay the same in every theme: what the marks mean, words you can read, and buttons you can press. A layout may leave out a name, but never that something’s arriving, paused or wrong.

The shelf has four layouts: covers, a list, Flow and Spines. In Flow and Spines a series that isn’t all here fills from the bottom, like its cover does. A spine takes its colour from the cover, so it’s the one place a colour isn’t the theme’s, and its words are dark or light, whichever is easier to read. It’s thicker the more chapters there are, up to a point. When there are only a few and the window has room, they all stand taller, so a small shelf doesn’t look empty.

When a theme’s `panel` is the same as its `bg`, a card has nothing to stand out with, so `edge(look)` draws a line round it. Covers can be drawn in the theme’s two colours, `night` and `pale`. That’s off until someone asks, it’s never a negative, and it never touches a page being read.

Piles come before the comics, in the same rows. Opening a pile replaces its stack with the name, controls and covers. Start in its own column when the controls fit. Otherwise use the next full row. The books after it move aside, and closing restores their order. Respect Reduce Motion. Whatever you’re about to drop on has a ring round it, and in an open pile a line shows where it goes. Everything you can drag, you can also do from a menu, and every drop has an Undo.

The parts of your shelf are in one list: what you’re reading, what you haven’t started, what you’ve finished, what’s saved here, and your piles. On a Mac it sits beside the shelf, closed until you open it, and comes out by itself when you drag a comic to the edge. On a phone it’s a sheet. Each part is the same shelf with less on it, so nothing new has to be learned, and the order you pick holds everywhere.

There are three ratings, because nobody can tell a 7 from an 8. Pressing the one you chose takes it back. Tags you add look like the ones a comic came with, and you can take off either. They’re worked on where they stand, in the same row as the rating. The plus turns into a tag you type in, no wider than 240 points, and stays put while the ones you add line up after it. Pressing one opens it up, with how many others have it and a way to take it off. Past nine, the rest wait behind a count, except while you add. A private series says so beside its chapter count, with the same hand as the menu.

Filters are one short row at the top of every part, there from the start. They narrow the part you’re in, and each part keeps its own until you clear them, so coming back finds it as you left it. Hide them and one quiet button brings them back: in the bar, or on a narrow phone where the pills will be, so the name keeps its room. Progress is left out where the part already says it. Each pill opens a menu and then says what you chose. What’s in the search box is all there is: choosing writes it there, and typing `tag:rainy -is:read` fills in the pills. A person or a tag you open never changes what a part remembers.

A set of filters worth going back to becomes a tab of your own. Save, at the end of the pills, asks for a name where the pills were. Your tabs sit in the rail right under the built-in ones, and “Add a tab” is the last of them. Edit, in the same place as Save, renames one, changes what’s in it or removes it. Changing the pills in your own tab doesn’t change the tab until you save it.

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

Use the system window controls, our own bar and search, menus, file pickers and text selection. What the keyboard is on wears one ring everywhere, `lamp` inside `night`, drawn by `Steer.swift`. A field you’re typing in says so itself: its dashes or its thin edge close into one solid line in `ink`, drawn by `Lit`, and the caret is the colour of the words. Nothing wears the blue box a Mac would draw. Every key comes from the one table in `app/screens/keys.contract`. Either hand can do the whole of it: W, A, S and D do what the arrows do wherever you are, and Q and E are beside them for the chapter on each side. Those go by where the key is, so they’re together on any keyboard, and the list shows what’s printed on yours. Left is always the left of the screen. In a comic that reads the other way, that’s on. Arrows go to the next thing in that direction. Tab goes to the next part of the window (the bar, the sidebar, the page, the second side) and lands where you last were in it, so it never walks through every button. In a menu or a sheet it goes through each thing. In the list `?` opens, a key with an edge can be changed: press it, then the one you want. If something else has that key the two swap. Arrows, Return, Space, Tab, Esc, numbers and anything with Command have no edge and stay put, so nobody can lock themselves out. A blank one is dashed. A few keys come up at the bottom once you’ve used one and stopped, and each stops coming once you know it. They never cover a page by themselves. Let the system handle transparency there. Keep Ferry’s own controls and content legible when transparency or motion is reduced.

### Two sides of the window

A wide window can show two things at once: a shelf, a pile, a series, a chapter, your notes or your downloads. The second one stands beside the page, never over it.

- Anything with a place can stand there. The button in the bar opens it, Open beside in a cover’s menu fills it, and pressing its name says what else could go there.
- Each side keeps its own way back. What you open on a side opens on that side, and a sheet still covers both.
- The perforated edge between them has a grip. Pull it to share out the room, and pull it off the window to put that side away. The covers follow your hand.
- Both sides come back when Ferry opens again.
- It takes a window at least 900 wide, and wider than it’s tall. Anything smaller shows the page alone.
- On a Mac, a link’s address says what pressing it does, so dragging it and pressing it lead to the same place.

### Just the page

On a Mac, the window you read in is the shape of what you’re reading, and your desktop is in `dusk` around it.

- The window goes from the top of the screen to the bottom, or as tall as you’ve pulled it, and takes its width from the layout: one page, two, or a strip. It never changes as a page turns, even for a page that’s drawn across two.
- It takes that shape while the book is still shut, so the book opens once, onto the page where it stays.
- It’s 35% dark in a window and 92% when it fills the screen. In a window, a click still reaches whatever is under the dark. It lifts when you go to another app.
- Filling the screen is ours, so nothing slides away to a space of its own. The Mac’s own full screen still works, and keeps its own size.
- The shelf gets its size and place back when the book closes, and something beside the page gets the shelf’s window too.
- The first three books ask how big the window should be, with a picture of each. After that it’s a button, a key and a switch.

## Movement and focus

Everything of ours moves like a ferry, and each move means one thing. You should be able to tell what happened from how it went, before you read a word.

<!-- made: moves -->
| Move | It says | Milliseconds | Curve | How it goes |
|---|---|---:|---|---|
| `cast` | It’s leaving | 200 | `cubic-bezier(0.5, 0, 0.9, 0.55)` | A moment to get going, and then it’s gone. Quicker than arriving, because you’ve finished with it |
| `cross` | It’s the same thing, somewhere else | 240 | `cubic-bezier(0.45, 0, 0.1, 1)` | It sets off, crosses and comes to rest. Everything it moves aside goes with it |
| `dock` | It’s arriving | 240 | `cubic-bezier(0.2, 0.7, 0.1, 1)` | Way on at once, engines cut early, and a long drift in. It never stops dead |
| `give` | You touched it | 90 | `cubic-bezier(0.2, 0.6, 0.35, 1)` | It gives under your finger, and is back at once |
| `swell` | The sea has hold of it | 2600 | `cubic-bezier(0.33, 0, 0.67, 1)` | Only for a boat, and the water under it. It gathers way and loses it as slowly. In a strip your scrolling is its clock |
| `tide` | There’s more of it now | 1000 | `cubic-bezier(0.4, 0, 0.3, 1)` | It rises, slowly, and only when something came |
<!-- end -->

Pick the move by what happened, never by how it looks. A panel that pushes the page aside crosses with it, both ways, so the two never part. Something that only fades in has docked. A move can take longer when it goes further, from the times above, and its curve stays the same. Hold on to one meaning for each: if none of them fits, ask whether anything should move. `cargo gate` refuses any other curve, in a screen and in Swift. They’re defined in [brand/look.json](brand/look.json), and the same ones are made for screens and for what’s drawn natively.

Open from the control that was touched. Reverse the same path on close. A second tap reverses from the current position. Keep neighbours in the same transition, without bounce, stagger or a jump at the end. Keep the same editor mounted as its width changes. Focus belongs in the field while editing and returns to the trigger on dismissal. Move with the keyboard. Reduce Motion settles the layout immediately. Apply these rules to tags, filters, ratings, piles, search, corrections, reader bars and panels. Check rapid reversal and intermediate frames as well as the result.

On a Mac the window opens once. It waits out of sight until the shelf, or the page you were reading, is in it and it’s the size it’s going to be. Then it fills out from a short line in the middle in 240 ms, and nothing inside it moves. It never waits more than 0.9 seconds: after that it opens with what’s there. Covers that come later fade in where they already belong. The first start has its own way in, and with Reduce Motion the window is simply there.

A newer Ferry never takes the place of an open one by itself. Once all of it has arrived, one line says **New version ready**, with **Restart**. That closes Ferry and opens it again on the page you left. Over a page the line comes and goes once with the controls, then waits on the shelf. Put it away and the new one is simply there the next time you open Ferry.

Yellow marks the primary action or current choice. Solid routes and filled stops are complete. Dashes and hollow stops show what remains in a sequence. Never use a dashed border as decoration. A stack means a group. Use an outlined pill for a secondary action, an anchored menu for a choice and an inline field for editing content.

### The reader’s controls

| They come | They go | They stay |
|---|---|---|
| A chapter opens | You read on: a key, a tap, the wheel or a drag | A menu, the drawer, a sheet or a question is open |
| You tap the middle, or press the key for them | Four seconds after you last used them | You’re dragging the route, or **Back to page** is there |
| You reach for the top or the bottom of the window | You tap the middle again | VoiceOver or Switch Control is on |
| You jump, or there’s no more to read | | You’re pointing at them, or the keyboard is on them, until you read on |

Reading never brings them back, in either direction, because going back a page is still reading. Reading on wins over a pointer that was left lying on them, and that pointer doesn’t bring them straight back: it has to leave the edge and reach for it again. A quarter of the page at each side turns it and the half between shows or hides them. In a strip it’s the top third and the bottom third, because that’s the way it moves, and the sides do nothing of their own. It slides by part of a screen: half, most or all of one, and most unless you say so. Where the strip is made of ordinary pages, a press that would end near the top of one ends right at it, so a little nudge puts itself right at the next press and doesn’t follow you through the chapter. It never passes over anything you haven’t seen, a page just taller than the screen takes two even presses, and a long drawing has no edges to stop at. There it ends between the speech bubbles instead: a press that would cut through one goes a little further or less far, no bubble is passed before you’ve been able to see all of it, and no press is less than half of what you chose. The words are found on the device as each page comes. Until they have been, a press goes exactly as far as you chose. Only a tap or a key does this. Your own scrolling, a drag and a held key stop exactly where you leave them, so there’s no setting for it. Every tap acts at once. A second one in the middle takes the first back and looks closer, so nothing waits to see if it’s coming. They dock in and cast off where they are, and nothing on the page moves for them.

Point at the route and what you’d land on comes up right over it: a page, or the two you’d see together. The ones on either side stand lower and in the dark, like keys, and they slide as you go along. Small pictures are made before you point, nearest first, so a page is there when you get to it. Dragging does the same. Go up onto the pages and they follow your pointer there too: each one rises as you get to it and sinks as you leave, without the row ever jumping, and a press goes to the one that’s up. Looking ahead never asks a server for a page, so an online chapter shows only the number, unless you’ve already had that page. An outline round the light shows how much of the chapter you can see: part of a page, two side by side, or several in a narrow strip. It moves as you scroll, and it’s drawn under the light, so there’s still one thing to look at. It’s a faint pane with a clear edge in `pale`, so you can read it when it’s no wider than the light. It isn’t a handle. On most books it’s narrower than a fingertip, so how much fits is changed where there’s room to, by [looking further away](docs/readers.md#looking-closer-and-further-away) or in **How it reads**. The route stays a line, and not a row of pictures, because a line shows all of a book of any length.

A strip has a scroll bar at its side. It’s only a bar: no light, because the route has the one light on the screen, and no line behind it. It’s there while the strip moves and gone just under a second later, and it never shows at the same time as the other controls unless you’re reaching for it. Reach for it and it gets wider, and small marks show where your stars and notes are. Hold it and the page number comes beside it, it catches on each mark, and everything else goes. While it’s hidden it takes no presses, so the page underneath still has its whole edge.

A strip doesn’t stop at the end of a chapter. Scroll, drag, tap or press on, and the next one comes up under it, and the one before is there when you go back up. Between them is a stop on a route: the line you came along is solid, and dashes carry on to the next name. The ferry carries the light unless the controls are up, when the route has it, and your scrolling sails it from the one stop to the other. Stop and it stands still, go back and so does it. With Reduce Motion it stays at the stop you finished, with the light, and there are no rings. The stop is dark water between two pages, and the lamp’s light crosses it. The pages on either side run into it in small squares of their own edge colours, far in at the sides, and almost none of it is over the page, where there may be words. It thins out along a line that rises and falls a little, and there’s none behind the words. The route comes out of the page above and goes on into the one below. Round the ferry is a wide, faint pool of the same light, in the same squares, quieter than the pages. The light gathers at the stop you finished, goes with the ferry as a short tail on the line behind it, and fills the next stop as the ferry ties up. One ring goes out as it leaves and one as it arrives. Your scrolling does all of it, both ways, and it’s all drawn beforehand, so nothing moves while you’re still. Nothing on a stop has to be pressed. Under the chapter’s name is a line to say something on, a note on its last page, and a star. If you’ve had its discussion open, the line has the top comment on it, and the stop is no taller. They’re quiet, because most people are on their way to the next page, and nothing is asked for to draw them. Book pages have the same ones after the last page. A stop is as tall before the chapter is yours as after, so nothing moves as you go from one to the next. The chapter at the top of the screen is the one you’re reading, and passing its end is what finishes it. Only the chapter on each side is kept. One on somebody else’s server is asked for when you reach the end, and not before.

One press on a strip goes as far as you chose, give or take what keeps the words whole. Presses close together go further each time, up to three times as far, and a key that’s held gathers speed: seven screens a second after about a second, and twenty-four after two, so a long chapter is a few seconds from end to end. Presses alone never take it past seven. Let go and it slows from there, and runs on for less than a screen. The other way turns round at once. A push with the mouse adds to one that’s still running. It isn’t one of the moves above, because it has no set length: it follows your hand and always slows into its stop. Reduce Motion goes straight there.

A key to the side goes a whole page along a strip, and up and down scroll it. A few presses in a row go that many pages, and none of them wait for the last. Partway down a page, back is the top of it. At the end it’s the stop, then the next chapter. A held one goes a page at a time and never runs away.

Looking closer is reading too, so the controls go when you start. A sign with the percentage comes in the place of the route, over the page. It goes 1.9 seconds after the last change, unless you’re pointing at it, and it shows with the controls for as long as you’re not at 100%. 100% is the fit you chose, and pressing the sign goes back to it. There are no zoom buttons. The spot you point at stays where it is, and with a key it’s the middle. Close up, a drag moves the page and gives a little past its edge. Turning a page fits the next one, because you read each from its top. A strip has no turn, so it stays as close as you left it until you close the book. Reduce Motion goes straight to the size.

Going by panels is the same move, from one panel to the next with a little room round each. Nothing is dimmed or hidden: the rest of the page stays where it is. The page turns while you’re on your way to its first panel, so it’s one move and not two. The sign says how close you are when you start, and not at every panel. [How it works](docs/readers.md#one-panel-at-a-time).

Pages come in two either way from the ones on the screen, and a page from a server says its shape before you reach it, so there’s already the right room for it.

### Changing shelf views

Keep the search field, sidebar and reading surface in place when a reader changes the sort or switches between Everything, Reading now, Not started and Finished. The selected stop changes immediately. Keep the previous shelf visible until the new rows or empty message are ready. A comic that’s in both crosses to its new place at its new size. One that’s new here, or comes from more than three rows away, docks in where it stands. Never turn one cover into another. The same goes for sorting, filtering, and the rail pushing the shelf aside. A window being pulled moves its covers at once, since your hand is already doing it.

A shelf with no books offers one amber Add to shelf button. Every way to add something is inside it. When the library has books but the selected view has none, say which view is empty and keep the same navigation. A pending count is never evidence of an empty library.
