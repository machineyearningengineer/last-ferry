// Every screen, for the two kinds of people who use Ferry. The build stops if this and the program disagree.
//   does: actions from engine/src/actions.rs.   states: [what you see, the words in the code]. No words means it's planned.
const planned = names => names.map(n => [n])
export const MAPS = [
  {
    id: "reading", who: "Someone reading", line: "The shelf, a chapter, and not much else in the way.",
    start: [["Open your own folder", "The comics you already have", 1], ["Open a link", "Somebody sent it. HTTPS first", 0], ["Follow a source", "New chapters come to you", 0]],
    home: { name: "The shelf", note: "Everything starts here", does: ["series", "works"], states: [["Opening", "Opening…"], ["Empty", "Nothing here yet"], ["Didn’t open", "This shelf didn’t open"], ["Browser can’t check pages", "Browsers only check pages on a secure address"]] },
    groups: [
      ["Read", [
        { name: "A chapter", note: "Pages appear as you scroll. Each one is checked before it’s drawn.", does: ["pages"], states: [["Where you are, “3 of 40”", " of ${r.pages.length}"], ["One page won’t load", "Page ${e.n + 1}: "], ["The list was changed", "This list was changed"], ...planned(["Back where you left off", "Two pages, right to left"])] },
        { name: "Keep a copy", note: "It’s yours, even if the source goes dark.", does: ["copy"], states: [["Copied, and what you already had", "you already had"], ["Not enough room, so nothing changed", "Nothing was changed"], ["A page isn’t what was promised", "it was changed on the way"]] }]],
      ["Find", [
        { name: "Search", note: "By name, group or language.", states: planned(["Results as you type", "Nothing found"]) },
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
        { name: "Look again", note: "Only files that changed are read.", does: ["look", "works"], states: [["Couldn’t be read, and why", "was already damaged when Ferry first read it"], ["Kinds it can’t read yet", "this version can't read yet"]] },
        { name: "Check every page", note: "Reads from the disk itself, not from memory.", does: ["check"], states: [["Every page is what it was", "Every page is what it was"], ["Damaged on the disk", "damaged on the disk"], ["Edited since last time", "edited since last time"], ...planned(["Mended from another copy"])] }]],
      ["Sharing", [
        { name: "Share", note: "This computer, or everyone on your network.", does: ["share", "pause"], states: [["Only this computer", "Only this computer can see it"], ["Your network", "Anyone on your network can copy it"], ["Paused", "Nothing is being sent to anybody"], ...planned(["Everybody, over HTTPS", "A daily limit"])] },
        { name: "Copy a shelf", note: "Take in somebody else’s, page by checked page.", does: ["copy"], states: [["Stopped halfway, carries on next time", "already here"], ["Not enough room, so nothing changed", "Nothing was changed"]] }]],
      ["Keep up", [
        { name: "News", note: "What arrived, left or broke since you last looked.", does: ["news"], states: [["Nothing new", "Nothing new"], ["Work added", "work.added"], ["Work removed", "work.removed"], ["Page damaged", "page.damaged"]] },
        { name: "Connect an agent", note: "It gets the same actions as you, in the one folder you pick.", mcp: 1, states: [["Told when something changes", "events/poll"]] }]]
    ]
  }
]
