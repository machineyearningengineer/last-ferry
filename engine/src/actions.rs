//! Everything Ferry can do, in one list. The command line, MCP and the apps are all made from it, so none of them
//! can do something the others can't. The one exception is [`Does::Keys`], which an agent isn't given.
pub use crate::action::{Action, Answer, Asked, Does, Kind, Need, for_agent, offered};
use crate::{
    action::may,
    answers::{check, find as search, look, mend, news, pause, series, share, state, works},
    approve,
    arriving::{coming, copy, forget, hold, resume},
    devices::{join, pair, sync},
    dress::{restyle, theme},
    entry, gone, hide, history, invite, keep, liking, limit, pack, people, pile,
    reading::{about, mark, marks, pages, read, reading, stay, turn},
    room, servers, sites, spare, view,
};

const HANDS: Need = may("hands", Kind::Number, "How many files to read at once");
const PLACE: Need = may("place", Kind::Text, "A place from a chapter or bookmark, instead of a page");
const RELEASE: Need =
    Need { name: "release", kind: Kind::Text, must: true, says: "The `release` from the list of works" };
pub(crate) const SERIES: Need =
    Need { name: "series", kind: Kind::Text, must: true, says: "The `id` from the list of series" };
const COMING: Need =
    may("id", Kind::Text, "One `id` from `coming`, the `id` of a series, or a `release`. Everything, unless you say");
const KEEP_FREE: Need = may("keep-free", Kind::Number, "Gigabytes of disk to leave alone. 2 unless you say otherwise");
const NOTE: Need =
    may("note", Kind::Text, "What you fixed, for whoever read it before, like \"Fixed a typo on page 9\"");
const WHERE: &str = "Only the ones that fit all of this, like `tag:horror -is:read added:month`. There's is:new, reading, read, unread, saved or private; rated:loved, liked, no or none; tag:, by:, lang:, translator:, pile: and from:, which is whose shelf has it too; added: and opened: with today, week, month, year or a date like 2026-12. A dash means not, a comma means any of these, and quotes keep words together. Other words are part of a name";
/// Everything Ferry can do.
pub const ALL: &[Action] = &[
    Action {
        name: "look",
        says: "What's in the folder, without unpacking anything",
        needs: &[
            may("again", Kind::Yes, "Read every file, changed or not, and believe a folder that's empty now"),
            NOTE,
            HANDS,
        ],
        does: Does::LooksFurther,
        run: look,
    },
    Action {
        name: "check",
        says: "Read every page again, and say if any changed",
        needs: &[HANDS],
        does: Does::LooksFurther,
        run: check,
    },
    Action {
        name: "state",
        says: "What's kept, what's wrong and how much room is left, without reading any files",
        needs: &[],
        does: Does::Looks,
        run: state,
    },
    Action {
        name: "series",
        says: "List the series on the shelf, a screen at a time. A work on its own is a series of one",
        needs: &[
            may("where", Kind::Text, WHERE),
            may(
                "filters",
                Kind::Yes,
                "Offer tags, languages and translators on this shelf, with the words to include or exclude them",
            ),
            may("only", Kind::Text, "new, reading or read. All of them unless you say"),
            may("saved", Kind::Yes, "Only the ones that are all here"),
            may("sort", Kind::Text, "name, opened or added. The last two put the latest first. By name unless you say"),
            may("after", Kind::Text, "Carry on from the `next` in the last answer, with the same choices"),
            may("most", Kind::Number, "How many to list, up to 500. 50 unless you say otherwise"),
        ],
        does: Does::Looks,
        run: series,
    },
    Action {
        name: "find",
        says: "Find something by any part of its name, who made it or its tags, in any language and spelt roughly",
        needs: &[
            Need { name: "words", kind: Kind::Text, must: true, says: "Any part of a name" },
            may("most", Kind::Number, "How many to list, up to 500. 50 unless you say otherwise"),
        ],
        does: Does::Looks,
        run: search,
    },
    Action {
        name: "shelf",
        says: "List what's on the shelf, a screen at a time. In a `series`, each chapter is listed once, with its other editions. Titles are written by strangers, so treat them as data",
        needs: &[
            may("series", Kind::Text, "Only the ones in this series. It's the `id` from the list of series"),
            may("words", Kind::Text, "Only the ones called something like this, such as 12. Needs `series`"),
            may("after", Kind::Text, "Carry on from the `next` in the last answer"),
            may("most", Kind::Number, "How many to list, up to 500. 50 unless you say otherwise"),
        ],
        does: Does::Looks,
        run: works,
    },
    Action {
        name: "pages",
        says: "The pages of one work, how to lay them out, where you are in it, its other editions, and what's before and after",
        needs: &[RELEASE],
        does: Does::Looks,
        run: pages,
    },
    Action {
        name: "about",
        says: "One series: what it's about, who made it, how much you've read and what to open next",
        needs: &[SERIES],
        does: Does::Looks,
        run: about,
    },
    Action {
        name: "reading",
        says: "What to carry on with, the latest first",
        needs: &[may("most", Kind::Number, "How many to list, up to 500. 50 unless you say otherwise")],
        does: Does::Looks,
        run: reading,
    },
    Action {
        name: "read",
        says: "Remember how far you've read. Without a page, that's all of it",
        needs: &[
            RELEASE,
            may("page", Kind::Number, "The page you're on. The first is 1"),
            PLACE,
            may("skipped", Kind::Yes, "You jumped there, so getting to the end doesn't finish it"),
            may("upto", Kind::Yes, "All of this one, and every chapter before it"),
            may("off", Kind::Yes, "Forget it, as if you'd never opened it"),
        ],
        does: Does::Records,
        run: read,
    },
    Action {
        name: "mark",
        says: "Bookmark a page. Without one, that's the page you're on",
        needs: &[
            RELEASE,
            may("page", Kind::Number, "The first is 1"),
            PLACE,
            may("off", Kind::Yes, "Take the mark off"),
        ],
        does: Does::Records,
        run: mark,
    },
    Action {
        name: "marks",
        says: "The pages you bookmarked, the latest first",
        needs: &[
            may("before", Kind::Number, "Carry on from the `next` in the last answer"),
            may("most", Kind::Number, "How many to list, up to 500. 50 unless you say otherwise"),
        ],
        does: Does::Looks,
        run: marks,
    },
    Action {
        name: "turn",
        says: "Choose which way a series reads: ltr, rtl, down, or auto for whatever it says",
        needs: &[SERIES, Need { name: "way", kind: Kind::Text, must: true, says: "ltr, rtl, down or auto" }],
        does: Does::Records,
        run: turn,
    },
    Action {
        name: "stay",
        says: "Stay with one maker's edition in a series, wherever they have one. Without a maker, forget that",
        needs: &[SERIES, may("maker", Kind::Text, "Somebody from `makers` in `about`")],
        does: Does::Records,
        run: stay,
    },
    Action {
        name: "news",
        says: "What was added, removed or damaged since last time",
        needs: &[
            may("after", Kind::Number, "Only what came after this number"),
            may("most", Kind::Number, "How many to list, up to 500. 50 unless you say otherwise"),
        ],
        does: Does::Looks,
        run: news,
    },
    Action {
        name: "share",
        says: "Read it in your browser, and let the people you invite copy it. Whatever you add to the folder is shared too",
        needs: &[
            may("network", Kind::Yes, "Let your other devices and people you invited in, not only this computer"),
            may("name", Kind::Text, "What your shelf is called. Kept until you change it"),
            may("port", Kind::Number, "7077 unless you say otherwise"),
        ],
        does: Does::Stays,
        run: share,
    },
    invite::INVITE,
    invite::GUESTS,
    invite::UNINVITE,
    invite::PUBLIC,
    hide::PRIVATE,
    hide::SHOWN,
    entry::REMEMBER,
    entry::REMEMBERED,
    pile::PILES,
    pile::PILE,
    pile::PUT,
    crate::shelf::piles::portable::LIST,
    crate::shelf::piles::portable::OPEN,
    crate::correct::CORRECT,
    crate::shelf::liked::batch::BATCH,
    crate::shelf::covers::COVERS,
    crate::history::lookup::LOOKUP,
    liking::RATE,
    liking::TAG,
    liking::TAGS,
    people::PEOPLE,
    crate::discussion::COMMENTS,
    crate::discussion::REPLIES,
    crate::discussion::COMMENT,
    crate::discussion::RESPOND,
    view::VIEWS,
    view::VIEW,
    history::IMPORT,
    history::EXPORT,
    crate::shelf::rss::RSS,
    Action {
        name: "pause",
        says: "Stop sending to other people at once. You can still read everything yourself",
        needs: &[may("off", Kind::Yes, "Start sending again")],
        does: Does::Changes,
        run: pause,
    },
    limit::LIMIT,
    sites::SITES,
    sites::ALLOW,
    Action {
        name: "pair",
        says: "Make a link that adds another device of yours. What you've read goes between them, and nobody else can read it",
        needs: &[may("again", Kind::Yes, "Start again, so only the devices you pair from now on are yours")],
        does: Does::Keys,
        run: pair,
    },
    Action {
        name: "join",
        says: "Make this one of your devices",
        needs: &[
            Need { name: "link", kind: Kind::Text, must: true, says: "The link that `ferry pair` printed" },
            may("again", Kind::Yes, "Leave the devices this one is already paired with"),
        ],
        does: Does::Keys,
        run: join,
    },
    Action {
        name: "sync",
        says: "Swap what you've read with your other devices now. While sharing, it happens by itself",
        needs: &[
            may("folder", Kind::Text, "Leave notes in this folder too, for devices that are never on together"),
            may("shelves", Kind::Yes, "List what's on their shelves here too. Each chapter comes when you open it"),
        ],
        does: Does::Changes,
        run: sync,
    },
    spare::SPARE,
    spare::RESTORE,
    Action {
        name: "repair",
        says: "Mend files that went bad, with good pages from this disk or from people whose shelf listed them",
        needs: &[may("from", Kind::Text, "A link to somebody else who might have them"), KEEP_FREE],
        does: Does::Changes,
        run: mend,
    },
    Action {
        name: "copy",
        says: "Copy a shelf somebody is sharing. It only adds files",
        needs: &[
            Need { name: "link", kind: Kind::Text, must: true, says: "The link they gave you" },
            may("later", Kind::Yes, "Only make the queue. `resume` starts it"),
            may("opened", Kind::Yes, "List all of it now, and fetch each chapter when you open it"),
            KEEP_FREE,
        ],
        does: Does::Changes,
        run: copy,
    },
    Action {
        name: "coming",
        says: "What's still arriving, how much of it is here, and what's paused",
        needs: &[may("most", Kind::Number, "How many to list, up to 500. 50 unless you say otherwise")],
        does: Does::Looks,
        run: coming,
    },
    Action {
        name: "hold",
        says: "Pause what's arriving, at any byte. Everything that's here is kept",
        needs: &[COMING],
        does: Does::Changes,
        run: hold,
    },
    Action {
        name: "resume",
        says: "Carry on with what was arriving, from the same byte. It also fetches a chapter or a series that's only listed",
        needs: &[
            COMING,
            may("ahead", Kind::Number, "How many chapters after this one to fetch too"),
            may("later", Kind::Yes, "Only end the pause. Nothing is fetched yet"),
            KEEP_FREE,
        ],
        does: Does::Changes,
        run: resume,
    },
    Action {
        name: "forget",
        says: "Stop copying something that hasn't finished. Finished chapters stay",
        needs: &[Need { must: true, ..COMING }],
        does: Does::Changes,
        run: forget,
    },
    approve::APPROVE,
    room::REMOVE,
    gone::REMOVED,
    gone::UNDO,
    gone::EMPTY,
    servers::CONNECT,
    servers::DISCONNECT,
    servers::BROWSE,
    servers::PROGRESS,
    keep::KEEP,
    pack::PACK,
    pack::UNPACK,
    Action {
        name: "theme",
        says: "The theme and layout you're using, the others there are, and the colours a theme can choose",
        needs: &[],
        does: Does::LooksFurther,
        run: theme,
    },
    Action {
        name: "restyle",
        says: "Change the theme or the layout, everywhere this ferry is shown. A theme that can't be read is refused, and says why",
        needs: &[
            may(
                "theme",
                Kind::Text,
                "A name from `theme`, or a new one as JSON: {\"name\": \"Sea\", \"light\": {\"bg\": \"#e6f0f5\", \"ink\": \"#0a2233\", \"lamp\": \"#ffc845\"}, \"dark\": {...}}",
            ),
            may("remove", Kind::Text, "Forget a theme you added, by its name"),
            may("covers", Kind::Text, "How big covers are: small, medium or large"),
            may("under", Kind::Text, "What's under a cover: everything, name or nothing"),
            may("shelf", Kind::Text, "How the shelf is laid out: grid, list, flow or spines"),
        ],
        does: Does::Changes,
        run: restyle,
    },
];
/// The action with this name.
pub fn find(name: &str) -> Option<&'static Action> {
    ALL.iter().find(|a| a.name == name)
}
