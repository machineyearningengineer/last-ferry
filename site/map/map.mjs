// Every screen, for the two kinds of people who use Ferry. The build stops if this and the program disagree.
//   does: actions from engine/src/actions.rs.   states: [what you see, the words in the code]. No words means it's planned.
const planned = names => names.map(n => [n])
export const MAPS = [
  {
    id: "reading", who: "Someone reading", line: "The shelf, a chapter, and not much else in the way.",
    start: [["Open your own folder", "The comics you already have", 1], ["Open a link", "Somebody sent it. HTTPS first", 0], ["Follow a source", "New chapters come to you", 0]],
    home: { name: "The shelf", note: "Everything starts here", does: ["series", "reading"], states: [["Opening", "Opening…"], ["What you’re in the middle of", "Carry on with"], ["On the shelf, but not on this device", "Not saved here"], ["Empty", "Nothing here yet"], ["Didn’t open", "This shelf didn’t open"], ["Browser can’t check pages", "Browsers only check pages on a secure address"]] },
    groups: [
      ["Read", [
        { name: "A series", note: "What it’s about, how far you are, and one button that knows where you were.", does: ["about", "shelf", "stay"], states: [["“3 of 10 read”", " read`"], ["Chapters that aren’t here", " missing`"], ["Who has the rest, and when they said so", "last heard from"], ["Other people’s editions", "Always open"]] },
        { name: "A chapter", note: "Turn it like paper, or scroll it. It keeps your place.", does: ["pages", "read", "turn"], states: [["Where you are, “3 of 40”", " of ${r.files.length}"], ["One page won’t load", "Page ${e.n + 1}: "], ["The list was changed", "This list was changed"], ["The way back after a jump", "Back to page"], ["Finished, and what’s next", "You’ve finished"]] },
        { name: "Bookmarks", note: "Pages you want to find again, from every series.", does: ["mark", "marks"], states: [["None yet", "the page waits here"], ["A page you marked", "Remove bookmark"]] },
        { name: "Keep a copy", note: "It’s yours, even if the source goes dark.", does: ["copy"], states: [["Copied, and what you already had", "you already had"], ["Not enough room, so nothing changed", "Nothing was changed"], ["A page isn’t what was promised", "it was changed on the way"]] },
        { name: "Theme and layout", note: "One small file changes every colour, everywhere. Layout is a separate choice.", does: ["theme", "restyle"], states: [["The one you’re wearing", "Wearing "], ["Somebody else’s theme", "Open a theme file"], ["Too faint to read, so it’s refused", "dress-wrong"], ["A layout never hides what’s still arriving", "Whatever the layout hides"]] },
        { name: "Arriving", note: "Read what’s here while the rest comes. Stop it at any byte.", does: ["coming", "hold", "resume", "forget"], states: [["How much is here, “12 of 40 pages”", "of ${c.pages} pages`"], ["Paused, and what arrived is kept", "Paused, ${c.have}"], ["Their end went quiet, so it tries again by itself", "Waiting, ${c.have}"], ["It’s all here", "It’s all here."]] }]],
      ["Find", [
        { name: "Search", note: "Any part of a name, in any language, spelt roughly.", does: ["find"], states: [["Nothing fits, but these are close", "These are close"], ["Nothing found", "Nothing here is called"]] },
        { name: "Following", note: "The sources you chose, newest first.", states: planned(["A new chapter", "This source is dark, and who still has it"]) }]],
      ["Together", [
        { name: "Comments", note: "The same conversation, wherever you’re reading.", states: planned(["Waiting for a moderator", "Taken back"]) },
        { name: "Requests", note: "Ask for a work, or say you’re making it.", states: planned(["Open", "Somebody’s on it", "Filled"]) }]]
    ]
  },
  {
    id: "sharing", who: "Someone sharing", line: "One home screen that says if anything needs you. Usually nothing does.",
    start: [["Point it at a folder", "Your files are never changed", 1, "look"], ["Sharing is on", "With a switch, on the first run", 0]],
    home: { name: "How it’s doing", note: "What’s kept, what’s wrong and how much room is left", does: ["state"], states: [["Everything’s fine", "Everything’s fine"], ["A file needs you", "file needs"], ["Not checked yet", "Not checked yet"]] },
    groups: [
      ["Your files", [
        { name: "Look again", note: "Only files that changed are read.", does: ["look", "shelf"], states: [["Couldn’t be read, and why", "was already damaged when Ferry first read it"], ["Kinds it can’t read yet", "this version can't read yet"]] },
        { name: "Check every page", note: "Reads from the disk itself, not from memory.", does: ["check", "repair"], states: [["Every page is what it was", "Every page is what it was"], ["Damaged on the disk", "damaged on the disk"], ["Edited since last time", "edited since last time"], ["Mended from another copy", "Mended "]] }]],
      ["Sharing", [
        { name: "Share", note: "Only this computer, or people you’ve invited too.", does: ["share", "pause", "limit"], states: [["Only this computer", "Only this computer can see it"], ["Your network", "Only your own devices and people you invite can come in"], ["Paused", "Nothing is being sent to anybody"], ["A daily limit", "The next day begins in {} hours"], ...planned(["Everybody, over HTTPS"])] },
        { name: "Who may come in", note: "Your own devices, and people you gave a link to. Nobody else hears anything.", does: ["invite", "guests", "uninvite", "public", "private", "shown"], states: [["A link for one person", "Send this to {who}, and to nobody else"], ["Nobody yet", "Nobody is invited"], ["Ended", "'s link has stopped working"], ["Public", "This link is for anybody"], ["Their invitation ended", "Your invitation may have ended"], ["They need a link of their own", "Ask them for a link of your own"], ["What they can see", "Everybody you invite"], ["A series you keep private", "Your own devices still see it"]] },
        { name: "Moving house", note: "Everything in one file, and out again on another computer.", does: ["pack", "unpack"], states: [["Packed", "Every byte was read back and matches"], ["Unpacked", "already here"], ["Only part of it was copied", "The pack is damaged, or only part of it was copied"], ["Made to cause trouble", "This pack wants to put something where it shouldn't"]] },
        { name: "Your name", note: "No account. A spare code, kept somewhere else, gets it back.", does: ["spare", "restore"], states: [["Code moved off this computer", "Your spare code is in {to}, and nowhere else"], ["Back on a new computer", "You're {} again"], ["Stolen, so the key was replaced", "the old key can't change"], ["Already moved", "It was moved already"]] },
        { name: "Your devices", note: "Your library and what you’ve read, on all of them. No account, and none is in charge.", does: ["pair", "join", "sync"], states: [["A link for the next one", "It works once"], ["Paired", "Paired with "], ["One is off, so it hears later", "not now: "], ["Only this one so far", "Only this device is yours so far"], ["Scan a code", "point your phone’s camera at this"], ["Another device was further on", "was on page "]] },
        { name: "Make room", note: "A chapter leaves this device and stays on the shelf, because another of yours has it.", does: ["remove"], states: [["Gone from here, and back when you open it", "Opening one brings it back"], ["Nobody else has it, so it stays", "none of your other devices that can be reached has all of it"], ["You added it, so it stays", "you added it yourself, so only you can delete it"]] },
        { name: "Remove it everywhere", note: "Off the shelf on all your devices. Each keeps its files for 30 days it was on.", does: ["remove", "removed", "undo", "empty"], states: [["Gone, and you can undo it", "from all your devices. The others hear it"], ["What can still come back", "ferry undo "], ["Back on all of them", "Your other devices follow"], ["Only another device has it", "can only come from another device of yours"], ["Deleted now, to make room", "That can't be undone here"], ["Nothing to bring back", "Nothing was removed in the last month"]] },
        { name: "Websites", note: "Which ones may read what you share. You choose, one at a time.", does: ["sites", "allow"], states: [["None, until you let one", "No website can read this ferry"], ["Let in", "can read what you share"], ["Stopped at once", "can't read this ferry any more"]] },
        { name: "Copy a shelf", note: "Take in somebody else’s, page by checked page.", does: ["copy", "coming", "hold", "resume", "forget"], states: [["Arriving, “12 of 40 pages”", "{} of {} pages"], ["Paused, and what arrived is kept", "Everything that arrived is kept"], ["Stopped halfway, carries on from the same byte", "still to come"], ["Only listed, until you open it", "Each one comes when you open it"], ["Not wanted any more", "won't be copied"], ["Not enough room, so nothing changed", "Nothing was changed"]] }]],
      ["Keep up", [
        { name: "News", note: "What arrived, left or broke since you last looked.", does: ["news"], states: [["Nothing new", "Nothing new"], ["Work added", "work.added"], ["Work removed", "work.removed"], ["Page damaged", "page.damaged"], ["Page mended", "page.mended"]] },
        { name: "Connect an agent", note: "It gets the same actions as you, in the one folder you pick. Adding a device and moving your spare code need you.", mcp: 1, states: [["Told when something changes", "events/poll"]] }]]
    ]
  }
]
