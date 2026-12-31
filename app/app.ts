// Asks the engine, and says what shape its answers have. Nothing is decided here.
import { ask, bare, carried, discussion, draft, folder, menuInset, onlinePlace, onlineShape, open, pointed, save, uncarry } from "local/ferry";

// AppKit owns the toolbar. Measure it again on opening and resizing.
export async function toolbarInset(_width: number, _menu: string): Promise<number> {
  return menuInset();
}

// Where the pointer is in the window, so a menu opens where you clicked. Noughts, if it isn't over it.
export async function pointedAt(_id: string, _n: number): Promise<{ x: number; y: number; width: number; height: number }> {
  const [x, y] = (await pointed()).split(" ").map(Number);
  return { x: x ?? 0, y: y ?? 0, width: 0, height: 0 };
}

type Edition = {
  title: string; label: string; name: string; date: string; maker: string; lang: string; revision: number;
  volume: string | null; number: string | null; release: string | null; page: number | null; pages: number; done: boolean; away: string;
  newer: string | null; fixed: number[] | null; note: string | null; changed: string | null;
};
type Series = {
  id: string; title: string; here: number; chapters: number; missing: number; read: number; cover: string | null; first: string | null; sending: boolean;
  matched: { kind: string; name: string; release: string | null } | null; now: Edition | null; coming: Coming | null; job: string;
};
type Coming = {
  release: string; label: string; have: number; pages: number; after: number; paused: boolean; stuck: boolean;
  from: string | null; why: string; over: boolean; odd: string[];
};
type Chapter = Edition & { cover: string | null; sending: boolean; missing: number; others: Edition[]; heading: string; ends: string; credit: string; came: boolean };
type About = Omit<Series, "matched" | "coming" | "job"> & { sources: string | null; rating: string | null; usual: string; blurb: string; also: string[]; people: string[]; tags: string[]; makers: string[]; maker: string | null; way: string | null; private: boolean; with: { name: string; yours: boolean; works: number; when: string }[] };
type Page = { at: number; print: string; wide: number; tall: number; opens: boolean; alt: string | null };

function read(text: string) {
  const answer = JSON.parse(text);
  if (answer && answer.error) throw new Error(answer.error);
  return answer;
}
const TONGUES = new Map([
  ["ar", "Arabic"], ["de", "German"], ["en", "English"], ["es", "Spanish"],
  ["fr", "French"], ["hi", "Hindi"], ["id", "Indonesian"], ["it", "Italian"], ["ja", "Japanese"],
  ["ko", "Korean"], ["ms", "Malay"],
  ["nl", "Dutch"], ["pl", "Polish"], ["pt", "Portuguese"], ["pt-br", "Brazilian Portuguese"],
  ["ru", "Russian"], ["th", "Thai"], ["tl", "Filipino"], ["tr", "Turkish"], ["uk", "Ukrainian"],
  ["vi", "Vietnamese"], ["zh", "Chinese"],
]);
const tongue = (code: string) => TONGUES.get(code) ?? code.toUpperCase();
const act = async (name: string, told: object) => read(await ask({ name, told: JSON.stringify(told) }));
const edition = (e: Edition): Edition => ({
  title: e.title, label: e.label, name: e.name, date: e.date, maker: e.maker, lang: tongue(e.lang), revision: e.revision,
  volume: e.volume, number: e.number, release: e.release, page: e.page, pages: e.pages, done: e.done, away: e.away,
  newer: e.newer ?? null, fixed: e.fixed ?? null, note: e.note ?? null, changed: e.changed ?? null,
});

const row = (s: Series): Series => ({
  id: s.id, title: s.title, here: s.here, chapters: s.chapters, missing: s.missing ?? 0, read: s.read, cover: s.cover, first: s.first, sending: s.sending,
  matched: s.matched ?? null, now: s.now ? edition(s.now) : null, coming: null, job: "",
});

// `_visit` goes up when the folder may have changed, or you've read something, so the answer is asked for again.
// It opens before anybody has looked at what changed. `look` goes up each time somebody is asked to.
export async function home(_visit: number): Promise<{ at: string; look: number }> {
  const at = read(await open());
  return { at, look: (await act("looking", {})).asked };
}
// How that's going. `done` is how many looks have ended, and `found` is how many of them found something.
export async function looking(_look: number): Promise<{ on: boolean; done: number; found: number; why: string }> {
  const { on, done, found, why } = await act("looking", {});
  return { on, done, found, why: why ?? "" };
}
export async function shelf(after: string, show: string, sort: string): Promise<{ series: Series[]; next: string | null }> {
  // A pile is asked for by itself.
  if (show.startsWith("pile ")) return { series: [], next: null };
  const part = show.startsWith("where ") ? { where: show.slice(6) } : show === "saved" ? { saved: true } : show ? { only: show } : {};
  const { series, next } = await act("series", { ...part, sort, after, most: 60 });
  return { series: series.map(row), next };
}
// Activity includes paired devices. Only guests count towards the daily allowance or obey the sharing pause.
function amount(n: number) {
  if (n < 1000) return n === 1 ? "1 byte" : `${n} bytes`;
  const unit = n >= 1e9 ? 1e9 : n >= 1e6 ? 1e6 : 1000;
  return `${Math.round(n * 10 / unit) / 10} ${unit === 1e9 ? "GB" : unit === 1e6 ? "MB" : "KB"}`;
}
export async function sharing(_visit: number) {
  const { sending_to: recent, paused } = await act("state", {});
  const { guests, public: open } = await act("guests", {});
  const { sent_today: sent, limit } = await act("limit", {});
  const today = limit === null ? amount(sent) : `${amount(sent)} of ${amount(limit)}`;
  // An invitation to a pile does not give the reader access to the whole shelf.
  const audience = open ? "public" : guests.some((g: { limited: boolean }) => !g.limited) ? "shelf" : guests.length ? "piles" : "none";
  return { recent, paused, sent, today, enabled: paused || open || guests.length > 0, audience };
}
export async function pauseSharing(pause: boolean): Promise<boolean> {
  const answer = await act("pause", pause ? {} : { off: true });
  if (answer.paused !== pause) throw new Error("Sharing didn’t change");
  return answer.paused;
}

// How many comics are in each part of the shelf.
export async function tally(_at: string): Promise<{ fresh: number; reading: number; read: number; lacking: number }> {
  const { new: fresh, reading, read, lacking } = await act("state", {});
  return { fresh, reading, read, lacking };
}
export async function reading(_visit: number): Promise<{ s: Series; preview: string | null }[]> {
  const { series } = await act("reading", { most: 12 });
  return series.map((s: Series & { preview?: string }) => ({ s: row(s), preview: s.preview ?? null }));
}
export async function find(words: string, _visit: number): Promise<{ series: Series[]; guess: boolean }> {
  const { series, guess } = await act("find", { words, most: 60 });
  return { series: series.map(row), guess };
}
export async function about(series: string, visit: number): Promise<About> {
  const credits = creditsFor(series, visit, "header");
  const it = await act("about", { series });
  const { matched: _, coming: __, job: ___, ...plain } = row(it);
  const { maker, lang } = await seriesCredits(credits);
  // Whoever made a chapter is named beside it, or in `usual`. Naming them here too would say it twice.
  const labels = new Map([["title", "Title"], ["creator", "Creator"], ["summary", "Summary"], ["genres", "Tags"]]);
  const sources = Object.entries(it.sources || {}).map(([field, label]) => (labels.get(field) || field) + ", " + label).join("\n");
  return { ...plain, sources: sources || null, usual: maker ? [maker, lang && `in ${lang}`].filter(Boolean).join(", ") : lang && `In ${lang}`, blurb: it.blurb, also: it.also, people: it.people.filter((p: string) => !it.makers.includes(p)), tags: it.tags, makers: it.makers, maker: it.maker, way: it.way, rating: it.rating ?? null, private: it.private, with: it.with };
}
// The header and list can start together. Share their read, then retain only
// the two strings for searches. A later refresh gets its own result.
type Credits = {
  series: string; visit: number; source: "header" | "list" | "search"; joined?: boolean;
  usual?: { maker: string; lang: string }; reading?: Promise<Chapter[]>;
};
let currentCredits: Credits | undefined;
function creditsFor(series: string, visit: number, source: Credits["source"]): Credits {
  const last = currentCredits;
  if (last?.series === series && last.visit === visit) {
    if (source === "search") return last;
    if (!last.joined && last.source !== source && !last.usual && last.source !== "search") {
      last.joined = true;
      return last;
    }
  }
  return currentCredits = { series, visit, source };
}
async function allChapters(credits: Credits): Promise<Chapter[]> {
  // Keep only the visible list, but count credits even beyond its 5,000 rows.
  const all: Chapter[] = [], makers = new Map<string, number>(), languages = new Map<string, number>();
  let after = "", total = 0;
  const count = (tally: Map<string, number>, name: string) => tally.set(name, (tally.get(name) ?? 0) + 1);
  // An unnamed chapter must never be attributed to the majority.
  const usual = (tally: Map<string, number>) => {
    if (!tally.has("")) for (const [name, n] of tally) if (n * 2 > total) return name;
    return "";
  };
  do {
    const { works, next } = await act("shelf", { series: credits.series, after, most: 500 });
    for (const work of works) {
      total++;
      if (all.length < 5000) all.push(work);
      count(makers, work.maker);
      count(languages, tongue(work.lang));
    }
    after = next ?? "";
  } while (after);
  credits.usual = { maker: usual(makers), lang: usual(languages) };
  return all;
}
function unfiltered(credits: Credits) {
  return credits.reading ??= allChapters(credits).finally(() => { credits.reading = undefined; });
}
async function seriesCredits(credits: Credits) {
  if (!credits.usual) await unfiltered(credits);
  return credits.usual!;
}
// Every chapter, so any of them is one flick away. Each is a few hundred bytes, and only what's on the screen is drawn.
export async function chapters(series: string, words: string, newest: boolean, visit: number): Promise<Chapter[]> {
  const credits = creditsFor(series, visit, words ? "search" : "list");
  const all: Chapter[] = words
    ? (await act("shelf", { series, words, most: 60 })).works
    : await unfiltered(credits);
  const { maker, lang } = await seriesCredits(credits);
  if (newest && !words) all.reverse();
  const volumes = !words && all.some((c) => c.volume);
  return all.map((c, i) => {
    const begins = volumes && (i === 0 || all.at(i - 1)?.volume !== c.volume);
    const e = edition(c);
    const credit = [e.maker === maker ? "" : e.maker, e.lang === lang ? "" : e.lang].filter(Boolean).join(", ");
    return { ...e, credit, came: Boolean(all.at(newest ? i + 1 : Math.max(0, i - 1))?.done), cover: c.cover, sending: c.sending, others: c.others.map(edition), missing: words ? 0 : c.missing, heading: !begins ? "" : c.volume ? `Volume ${c.volume}` : "Not in a volume yet", ends: words ? "top bottom" : `${i === 0 ? "top" : ""} ${i === all.length - 1 ? "bottom" : ""}` };
  });
}
// A chapter you read from a server without keeping it. Its release is `online.BOOK.AT`, and `AT` may have dots of its own.
// The device knows it as `online/AT/BOOK`, and its pages by a number after that.
const onServer = (release: string) => release.startsWith("online.");
function onlineId(release: string): string {
  const [, book = "", ...at] = release.split(".");
  return `online/${at.join(".")}/${book}`;
}
async function placed(release: string, told: object) {
  return JSON.parse(await onlinePlace({ told: JSON.stringify({ id: onlineId(release), ...told }) }));
}
type Book = { title: string; book: string; stream_pages?: number | null; local_release?: string | null; progress: boolean; here: boolean; why: string | null; keep: string };
async function onlineChapter(release: string, opening: number) {
  const id = onlineId(release), [, at = "", book = ""] = id.split("/");
  const listing = await act("browse", { at });
  const books: Book[] = listing.books, n = books.findIndex((b) => b.book === book), it = n < 0 ? undefined : books.at(n);
  const count = Math.min(5000, streamCount(it?.stream_pages));
  if (!it || !count) throw new Error("The server doesn’t have this chapter any more");
  const series: string | null = listing.series ? listing.title : null;
  const place = await placed(release, { count, series: series ?? "" });
  // Nobody waits for a picture to open a chapter. Each page takes its own shape when it comes. The first time, though,
  // only a page can say whether this is drawn as a strip, because the catalogue doesn't.
  let { looks } = place;
  if (!looks && place.way === "auto") {
    const { wide, tall } = JSON.parse(await onlineShape({ page: `${id}/${place.page}` }));
    looks = tall >= 2 * wide ? "down" : "ltr";
    await placed(release, { looks });
  }
  const way = place.way === "auto" ? looks : place.way, [wide, tall] = (looks || way) === "down" ? [1, 3] : [2, 3];
  const all: Page[] = Array.from({ length: count }, (_, i) => ({ at: i + 1, print: `${id}/${i + 1}`, wide, tall, opens: true, alt: null }));
  const book_of = all.flatMap((_, i) => (i % 2 ? [] : [all.slice(i, i + 2)]));
  const beside = (b: Book | undefined, on: string): Edition | null => !b || !(b.local_release || streamCount(b.stream_pages)) ? null : {
    title: b.title, label: b.title, name: "", date: "", maker: "", lang: "", revision: 1, volume: null, number: null,
    release: b.local_release || `online.${b.book}.${on}`, page: null, pages: streamCount(b.stream_pages), done: false, away: "", newer: null, fixed: null, note: null, changed: null,
  };
  // The next one can be on the server's next page. If that can't be asked now, this one still opens.
  let after = beside(books.at(n + 1), listing.at);
  if (n + 1 === books.length && listing.next) {
    const more = await act("browse", { at: listing.next }).catch(() => null);
    after = beside(more?.books.at(0), more?.at);
  }
  return {
    release, gaps: [], asks: false, id, title: it.title, label: it.title, name: "", maker: "", lang: "", series, all, book: JSON.stringify(book_of), way, chosen: place.way !== "auto",
    start: Math.min(place.page, count), opening, marks: place.marks, others: [], before: n > 0 ? beside(books.at(n - 1), listing.at) : null, after, missing: 0, elsewhere: null,
  };
}
export async function chapter(release: string, opening: number, linked: boolean) {
  if (onServer(release)) return onlineChapter(release, opening);
  const { series_id, rows, pages, before, after, others, way, way_chosen, marks, ...it } = await act("pages", { release });
  // It's only listed until somebody opens it. Then it comes, with the two after it, so there's something to read on a train.
  if (!linked && it.away === "asleep") await act("resume", { id: release, ahead: 2 });
  else if (!linked && after?.away === "asleep") await act("resume", { id: after.release, ahead: 1 });
  const all: Page[] = pages.map((p: Page, i: number) => ({ at: i + 1, print: p.print, wide: p.wide, tall: p.tall, opens: p.opens, alt: p.alt ?? null }));
  // Which pages sit side by side was decided by the core. This only cuts the list where it said.
  let from = 0;
  const book: Page[][] = rows.map((n: number) => all.slice(from, (from += n)));
  // Somebody who finished it is reading it again, so they start from the beginning, or at a page that was fixed since.
  const start = it.done && it.fixed?.length ? it.fixed[0] : it.page === null || (it.done && it.page >= all.length) ? 1 : it.page;
  return {
    release: it.release, gaps: it.missing, asks: it.asks, id: series_id, title: it.title, label: it.label, name: it.name, maker: it.maker, lang: tongue(it.lang), series: it.series, all, book: JSON.stringify(book), way, chosen: way_chosen, start, opening, marks,
    others: others.map(edition), before: before && edition(before), after: after && edition(after), missing: after?.missing ?? 0,
    elsewhere: it.elsewhere.at(0) ?? null,
  };
}
// This telling of a chapter first, then everybody else's.
export async function editions(release: string, _visit: number): Promise<Edition[]> {
  const it = await act("pages", { release });
  return [{ ...it, pages: it.pages.length }, ...it.others].map(edition);
}
// The native reader currently has one window. Only a plain reading position belongs to it.
// A draft, comparison, selection or newer format remains untouched, even when a page turns.
async function readerWindow() {
  const state = await act("checkpoint", { op: "load", window: 1 }).catch(() => null);
  if (!state || !Number.isSafeInteger(state.revision) || state.revision < 0) return null;
  const { record } = state;
  if (record !== null && !(record?.version === 2 && record.intent === "read" && record.primary &&
      record.primary.selection === undefined && record.secondary === undefined && record.draft === undefined)) return null;
  return state;
}
export async function localPage(_screen: string): Promise<{
  release: string; page: number; caption: string; available: boolean; revision: number;
  alternative: { release: string; page: number } | null;
}> {
  const state = await readerWindow();
  const anchor = state?.record?.primary;
  if (!anchor) return { release: "", page: 0, caption: "", available: false, revision: 0, alternative: null };
  // Only the shelf can resolve the same page in a newer release. Keep the original
  // separate so checking the preview never promotes it to the saved position.
  const original = { release: anchor.release, page: Number(anchor.place), caption: state.caption ?? "", available: state.available, revision: state.revision };
  const next = state.alternative;
  return { ...original, alternative: !state.available && next ? { release: next.release, page: Number(next.place) } : null };
}
export async function readTo(release: string, page: number, skipped: boolean): Promise<boolean> {
  if (onServer(release)) return placed(release, { page });
  const [state, saved] = await Promise.all([readerWindow(), act("read", { release, page, skipped })]);
  const previous = state?.record?.primary;
  if (state && saved.place && (previous?.release !== release || previous?.place !== saved.place)) {
    // Never retry a stale revision. A failed local save must not replay the successful reading edit.
    const record = { version: 2, intent: "read", primary: { release, place: saved.place } };
    await act("checkpoint", { op: "save", window: 1, revision: state.revision, record }).catch(() => null);
  }
  return saved.done;
}
// All of it, or none of it.
export async function finish(release: string, off: boolean): Promise<boolean> {
  return (await act("read", { release, off })).done;
}
// It and every chapter before it.
export async function finishTo(release: string): Promise<Stacked> {
  const { was } = await act("read", { release, upto: true });
  const back = was.flatMap((w: { release: string; page: number | null }): [string, object][] => [
    ["read", { release: w.release, off: true }], ...(w.page === null ? [] : [["read", { release: w.release, page: w.page, skipped: true }] as [string, object]]),
  ]);
  return stacked(release, `Marked ${was.length} chapter${was.length === 1 ? "" : "s"} as read`, ...back);
}
export async function mark(release: string, page: number, off: boolean): Promise<number[]> {
  if (onServer(release)) return placed(release, { page, off });
  return (await act("mark", { release, page, off })).marks;
}
export async function marks(_visit: number, before: string): Promise<{ items: { title: string; label: string; series: string | null; release: string | null; page: number; print: string }[]; next: string }> {
  const { marks, next } = await act("marks", before ? { most: 200, before } : { most: 200 });
  return { items: marks, next: next ?? "" };
}
export async function turn(series: string, way: string): Promise<boolean> {
  if (series.startsWith("online/")) return JSON.parse(await onlinePlace({ told: JSON.stringify({ id: series, way }) }));
  await act("turn", { series, way });
  return true;
}
// Says which other series went with it.
export async function keepPrivate(series: string, off: boolean): Promise<string> {
  const { also } = await act("private", { series, off });
  return also.length > 0 ? `The same goes for ${also.join(", ")}: it has the same name, or some of the same chapters.` : "";
}
// What the people you invite can see, and what only you can.
type Shown = { id: string; title: string; chapters: number; shared: boolean };
type Seen = { open: boolean; all: number; kept: number; series: Shown[] };
export async function seen(_visit: number): Promise<Seen> {
  const { public: open, all, series, private: hidden } = await act("shown", { most: 500 });
  const rows: Shown[] = [
    ...series.map((s: Shown) => ({ ...s, shared: true })),
    ...hidden.slice(0, 500).map((s: Shown) => ({ ...s, chapters: 0, shared: false })),
  ];
  // One list in one order, so a series stays where it is when you switch it.
  const by = (s: Shown) => `${s.title.toLowerCase()} ${s.id}`;
  return { open, all, kept: hidden.length, series: rows.sort((a, b) => (by(a) < by(b) ? -1 : 1)) };
}
export async function stay(series: string, maker: string): Promise<boolean> {
  await act("stay", maker ? { series, maker } : { series });
  return true;
}
type Moving = {
  id: string; title: string; series: string | null; cover: string | null; here: number; chapters: number; missing: number; read: number; release: string | null;
  label: string | null; have: number; pages: number; after: number; paused: boolean; stuck: string | null;
  // Only from a server.
  place?: string | null; from?: string; comics?: number; over?: boolean; refused?: { title: string; why: string }[];
};
// Series with something on its way. They look like any other, with how much is here.
export async function coming(_visit: number): Promise<Series[]> {
  const { coming: all } = await act("coming", { most: 60 });
  const rows: Series[] = [];
  // What a server sends comes first, the newest of it, because a page there says "Kept" of whatever isn't in this list.
  const [theirs, ours] = [(all as Moving[]).filter((c) => c.from), (all as Moving[]).filter((c) => !c.from)];
  for (const c of [...theirs.slice(-60), ...ours].slice(0, 60)) {
    // One from a server takes its place on the shelf once some of it is there. Two on their way to one place can't share it.
    const place = c.from ? c.place : c.id;
    const id = place && !rows.some((r) => r.id === place) ? place : c.id;
    rows.push({
      id, title: c.series ?? c.title, here: c.here, chapters: c.chapters, missing: c.missing ?? 0, read: c.read, cover: c.cover, first: c.release, sending: false, matched: null, now: null, job: c.from ? c.id : "",
      coming: {
        release: c.release ?? "", label: c.label ?? "", have: c.have, pages: c.comics ?? c.pages, after: c.after, paused: c.paused, stuck: Boolean(c.stuck),
        from: c.from ?? null, why: c.from ? c.stuck ?? "" : "", over: c.over ?? false, odd: [...new Set((c.refused ?? []).map((o) => `${o.title}: ${o.why}`))].slice(0, 500),
      },
    });
  }
  return rows;
}
// Pages that aren't here yet, in a chapter that's still arriving, and whether nobody who has them can be reached.
export async function gaps(release: string): Promise<{ release: string; pages: number[]; stuck: boolean; with: string | null }> {
  const { missing, stuck, with: who } = await act("pages", { release });
  return { release, pages: missing, stuck: Boolean(stuck), with: who };
}
// One series, or everything if you don't say which.
const which = (id: string) => (id ? { id } : {});
export async function hold(id: string): Promise<boolean> {
  return (await act("hold", which(id))).paused > 0;
}
export async function resume(id: string): Promise<boolean> {
  return (await act("resume", which(id))).left > 0;
}
export async function forget(id: string): Promise<boolean> {
  return (await act("forget", { id })).forgotten > 0;
}
// Takes the pages off this device, if another of yours has them. Says why something had to stay.
export async function remove(id: string): Promise<string> {
  const { kept } = await act("remove", { id });
  return kept.length > 0 ? `${kept[0].title} stays, because ${kept[0].why}.` : "";
}
// A chapter or a whole series, off the shelf on every device of yours.
export async function removeEverywhere(id: string, title: string): Promise<{ id: string; removed: number; title: string }> {
  const { id: at, removed: n } = await act("remove", { id, everywhere: true });
  return { id: at ?? "", removed: n, title };
}
export async function undo(id: string): Promise<boolean> {
  await act("undo", { id });
  return true;
}
export async function emptyBin(): Promise<boolean> {
  return (await act("empty", {})).deleted > 0;
}
type Removed = { id: string; title: string; chapters: number; days: number; here: number; bytes: number };
export async function removed(_visit: number): Promise<(Omit<Removed, "bytes"> & { size: string })[]> {
  const { removed: all } = await act("removed", {});
  return all.map(({ bytes, ...r }: Removed) => ({ ...r, size: bytes < 1e6 ? `${Math.ceil(bytes / 1e3)} KB` : `${Math.round(bytes / 1e6)} MB` }));
}
export async function readerLink(release: string, n: number): Promise<string> {
  const { portable, pages } = await act("pages", { release, portable: true });
  if (n === 0) return portable;
  const page = pages[n - 1];
  if (!page?.portable || pages.findIndex((p: Page) => p.print === page.print) !== n - 1)
    throw new Error("This page repeats. Copy the chapter link instead.");
  return page.portable;
}

// An incoming link can be inspected locally. Only an explicit second press may look on another shelf.
export async function openComic(link: string, via: string, fetch: boolean): Promise<{ release: string; page: number }> {
  if (fetch) {
    const copy = await act("copy", via ? { link, via } : { link });
    if (!copy.release || copy.removed) throw new Error("This chapter is unavailable.");
  }
  const it = await act("pages", { release: link });
  if (!fetch && it.away) throw new Error("This chapter is not on this device.");
  return { release: it.release, page: it.target_page ?? 0 };
}

export async function copyFrom(link: string, via: string): Promise<{ from: string; queued: number; coming: number; unreadable: number }> {
  const { from, queued, coming, unreadable } = await act("copy", via ? { link, via } : { link });
  return { from, queued, coming, unreadable: unreadable.length };
}
// A Mac's own window buttons, hidden while you read.
export async function chromeless(yes: boolean): Promise<boolean> {
  return bare({ yes });
}
// Your other devices. Asking swaps what's new with each of them, and `news` is when something last came of it.
type Device = { id: string; name: string; link: string | null; heard: number | null; why: string | null; on: number | null; unreadable: number; folder: boolean };
export async function devices(_visit: number): Promise<{ all: Device[]; news: number }> {
  const notes = await carried();
  const { devices: all, news } = await act("sync", notes ? { shelves: true, folder: notes } : { shelves: true });
  // A folder is known by where it is, and shown by its name.
  return { all: all.map((d: Device) => (d.id.startsWith("/") ? { ...d, name: d.id.split("/").filter(Boolean).at(-1), folder: true } : { ...d, folder: false })), news };
}
// A folder that iCloud or anything else carries, for devices that are never on together. Says what it's called.
export async function carry(): Promise<string> {
  const name = await folder();
  // No folder you can choose is called this. It's how the device says it can't keep the one you chose.
  if (name === "/") throw new Error("That folder can’t be used. Make a new one, and choose that.");
  return name;
}
export async function stopCarrying(): Promise<boolean> {
  if (!(await uncarry())) throw new Error("Ferry couldn’t stop using the folder. Try again.");
  await act("sync", { folder: "" });
  return true;
}
// A link and its drawing, for one more device of yours or for somebody you invite.
export async function showCode(kind: string, name: string): Promise<{ link: string; code: string }> {
  try {
    const { link, code } = await act(kind === "pair" ? "pair" : "invite", kind === "pair" ? {} : { name });
    return { link, code };
  } catch (e) {
    if (e instanceof Error && e.message.includes("has a link already")) throw new Error(`${name} is already invited. End that invitation first.`);
    throw e;
  }
}
export async function invited(_visit: number): Promise<string[]> {
  return (await act("guests", {})).guests.map((g: { name: string }) => g.name);
}
export async function uninvite(name: string): Promise<boolean> {
  await act("uninvite", { name });
  return true;
}
export async function join(link: string, again: boolean): Promise<{ with: string | null; heard: number; others: string[] }> {
  return await act("join", { link, again });
}
// Everything a theme can change, as one list in the order `Look` has it in look/style.contract.
type Side = Record<string, string>;
type Worn = { name: string; mine: boolean; light: Side; dark: Side; corner: Record<string, number>; lettering: string };
const FONTS = new Map([["ferry", "Ferry Words"], ["device", "system-ui"], ["serif", "ui-serif"]]);
const both = (light: string, dark: string) => (light === dark ? light : `light-dark(${light}, ${dark})`);
const list = (t: Worn): string[] => [
  ...Object.values(t.light).map((light, i) => both(light, Object.values(t.dark).at(i) ?? light)),
  ...Object.values(t.corner).map((px) => `${px}px`), FONTS.get(t.lettering) ?? "Ferry Words", both(t.light.ink ?? "", t.dark.lamp ?? ""),
];
type Closet = { wearing: string; look: string[]; covers: string; under: string; shelf: string; themes: { name: string; mine: boolean; look: string[] }[] };
export async function closet(_visit: number): Promise<Closet> {
  return previewCloset("");
}
export async function previewCloset(file: string): Promise<Closet> {
  const { wearing, layout, themes: all } = await act("theme", file ? { preview: file } : {});
  const themes = all.map((t: Worn) => ({ name: t.name, mine: t.mine, look: list(t) }));
  return { wearing, ...layout, themes, look: themes.find((t: { name: string }) => t.name === wearing).look };
}
// One thing at a time: the theme, a part of the layout, or a theme to forget.
export async function restyle(part: string, to: string): Promise<boolean> {
  await act("restyle", Object.fromEntries([[part, to]]));
  return true;
}
// The servers of comics you've connected, and what's on them. Their links stay in the engine.
type Host = { at: string; title: string };
export async function servers(_visit: number): Promise<Host[]> {
  return (await act("browse", {})).servers.map((s: Host) => ({ at: s.at, title: s.title }));
}
// Parse locally for the confirmation screen. Never echo a private path, query or user info.
export async function destination(address: string, kind: string) {
  const match = /^(https?):\/\/(\[[0-9a-f:]+\]|[a-z0-9.-]+)(:\d{1,5})?(?:[/?]|$)/i.exec(address);
  if (!match || /[\s\\#]/.test(address)) throw new Error("Check the server address.");
  const plain = match[1].toLowerCase() === "http";
  const host = match[2].toLowerCase();
  const port = match[3] || "";
  const loop = host === "127.0.0.1" || host === "[::1]";
  const octets = host.split(".");
  const local = loop || (octets.length === 4 && octets.every(n => /^(0|[1-9][0-9]{0,2})$/.test(n) && +n <= 255) &&
    (octets[0] === "10" || (octets[0] === "192" && octets[1] === "168") || (octets[0] === "172" && +octets[1] >= 16 && +octets[1] <= 31)));
  if ((port && (+port.slice(1) > 65535 || +port.slice(1) < 1)) ||
      (plain && (!local || (kind === "Kavita" && !loop) || (!loop && address.replace(match[0], "") !== "")))) {
    throw new Error("Use HTTPS for this connection.");
  }
  return { origin: (plain ? "http://" : "https://") + host + port, plain };
}
export async function connect(address: string, user: string, password: string, kind: string, origin: string): Promise<Host> {
  const checked = await destination(address, kind);
  if (origin !== checked.origin || ((checked.plain || kind === "Kavita") && (user || password))) throw new Error("Review this address again.");
  try {
    const extra = kind === "Kavita" ? { profile: "opds:kavita-atom:0" } : user ? { user, password } : {};
    const { at, server } = await act("connect", { address, ...extra });
    return { at, title: server };
  } catch (e) {
    if (e instanceof Error && e.message.includes("--user") && !checked.plain && kind !== "Kavita") throw new Error("Sign in to this server.");
    throw new Error(checked.plain ? "Try a secure HTTPS address." : user ? "Check your name and password." : "Couldn’t connect. Check the address and try again.");
  }
}
export async function disconnect(server: string): Promise<boolean> {
  await act("disconnect", { server });
  return true;
}
type ServerSharing = { server: string; series: { id: string; title: string; private: boolean }[]; public: boolean; confirm: string; applied: boolean };
// Keep the entire list visible for review. The engine checks that the confirmation still covers it.
export async function serverSharing(server: string, mode: string, confirm: string): Promise<ServerSharing> {
  if (!["", "share", "hide"].includes(mode) || (!mode && confirm)) throw new Error("Choose whether to share or hide these series.");
  const change = mode === "share" ? { share: true } : mode === "hide" ? { hide: true } : {};
  const result = await act("server-sharing", { server, ...change, ...(confirm ? { confirm } : {}) });
  return { server: result.server, series: result.series, public: result.public, confirm: result.confirm ?? "", applied: result.applied ?? false };
}
// `on` is the page it's on, which is where to keep it from. `local` is the chapter on your shelf, once you've kept it.
type Thing = { local: string; stream: number; progress: boolean; id: string; title: string; on: string; at: string | null; here: boolean; why: string; keep: string };
type Listing = { leaf: string; on: string; why: string; series: boolean; keep: string; things: Thing[]; next: string | null };
// `leaf` is a place, or a place, a space and what to search it for. When it can't be asked, the answer says why, because
// several are asked at once and each has its own trouble.
export async function browse(leaf: string): Promise<Listing> {
  const [at = "", ...words] = leaf.split(" ");
  let page;
  try {
    page = await act("browse", words.length ? { at, words: words.join(" ") } : { at });
  } catch (e) {
    return { leaf, on: at, why: e instanceof Error ? e.message : "The server didn’t answer", series: false, keep: "", things: [], next: null };
  }
  const folders = page.folders.map((f: Host) => ({ local: "", stream: 0, progress: false, id: f.at, title: f.title, on: page.at, at: f.at, here: false, why: "", keep: "" }));
  const books = page.books.map((b: Book) => ({
    local: b.local_release ?? "", stream: streamCount(b.stream_pages), progress: !!b.progress, id: b.book, title: b.title, on: page.at,
    at: null, here: b.here, why: b.why ?? "", keep: b.keep,
  }));
  // A server may list one thing twice, and a list on a screen can't.
  const things: Thing[] = [...folders, ...books];
  const seen = new Set<string>();
  const once = things.filter((t) => !seen.has(t.id) && seen.add(t.id));
  return { leaf, on: page.at, why: "", series: page.series, keep: page.keep, things: once.slice(0, 5000), next: page.next };
}
// OPDS counts fit a u32.
function streamCount(n?: number | null): number {
  return typeof n === "number" && Number.isInteger(n) && n > 0 && n <= 4294967295 ? n : 0;
}
// A comparison never sends the local page. Only the button for that direction includes a flag.
export async function serverProgress(at: string, book: string, direction: string): Promise<{ server: string; here: string; there: string; ahead: boolean; behind: boolean }> {
  const result = await act("server-progress", { at, book, ...(direction === "send" ? { send: true } : direction === "take" ? { take: true } : {}) });
  return { server: result.server, here: result.here, there: result.there, ahead: result.send, behind: result.take };
}
// One comic, or everything in a series if you don't say which. It comes by itself, like anything else that's arriving.
export async function keepFrom(at: string, book: string): Promise<boolean> {
  await act("keep", book ? { at, book } : { at });
  return true;
}
// What you remember, whether or not it's here.
type Kept = { id: string; title: string; kind: string; along: string; upto: string; score: string; here: boolean; maybe: { id: string; title: string } | null };
type Told = { id?: string; title: string; kind: string; state: string | null; upto: string | null; score?: string | null; series?: unknown[]; maybe?: { id: string; title: string }[] };
const told = (e: Told, n: number): Kept => ({
  id: e.id ?? `${n}`, title: e.title, kind: e.kind, along: e.state ?? "", upto: e.upto ?? "", score: e.score ?? "", here: Boolean(e.series?.length), maybe: e.maybe?.[0] ?? null,
});
// An existing entry keeps its state, dates and progress.
export async function rememberTitle(title: string): Promise<string> {
  const entry = await act("remember", { title });
  return entry.title;
}
export async function remembered(words: string, _visit: number): Promise<{ all: Kept[]; count: number }> {
  if (words) {
    const { remembered: all, all: count } = await act("remembered", { words, most: 100 });
    return { all: all.map(told), count };
  }
  // The ones it has a question about come first, or you'd never find them in a long list.
  const [asks, last] = [await act("remembered", { maybe: true, most: 30 }), await act("remembered", { most: 70 })];
  const first = new Set(asks.remembered.map((e: Told) => e.id));
  return { all: [...asks.remembered, ...last.remembered.filter((e: Told) => !first.has(e.id))].map(told), count: last.all };
}
// Whether something you remember is this series here.
export async function matchUp(id: string, series: string, yes: boolean): Promise<boolean> {
  await act("remember", yes ? { id, series } : { id, not: series });
  return true;
}
type Trial = { picks: string; uncertain: number; review: (BackupChoice & { choices: BackupChoice[]; separate: boolean })[]; source: string; whole: boolean; fresh: number; more: number; filled: number; same: number; removed: number; lost: number; parts: number; hides: number; scores: number; notes: number; odd: string[]; rows: Kept[] };
type MatchedField = { key: string; name: string; heading: string };
export async function csvHeadings(file: string): Promise<{ names: string[]; fields: MatchedField[] }> {
  const { headers, fields } = await act("import", { file, headings: true });
  const labels = { title: "Title", kind: "Kind", state: "Status", upto: "Last chapter", began: "Started", ended: "Finished", stars: "Stars out of 5", score: "Score out of 100", link: "External ID", note: "Note (count only)" };
  const suggestions = new Map(Object.entries(fields as Record<string, string>));
  return { names: headers, fields: Object.entries(labels).map(([key, name]) => ({ key, name, heading: suggestions.get(key) ?? "" })) };
}
// A list from somewhere else: a file, or your name at a place that can be asked. `only` says what it would bring, and changes nothing.
export async function importList(file: string, from: string, name: string, only: boolean, fields: MatchedField[], previous: string, row: string, choice: string): Promise<Trial> {
  const picks = previous ? JSON.parse(previous) : {};
  const resolve = JSON.stringify(row ? { ...picks, ...Object.fromEntries([[row, choice]]) } : picks);
  const columns = fields.length ? { columns: JSON.stringify(Object.fromEntries(fields.map(f => [f.key, f.heading]))) } : {};
  const it = await act("import", { ...(file ? { file, ...columns } : { from, name }), try: only, most: 50, resolve });
  const odd = it.odd.map((o: { title: string; why: string }) => `${o.title}. ${o.why}`);
  return {
    picks: resolve, uncertain: it.uncertain, review: it.review, source: it.from, whole: it.whole, fresh: it.new, more: it.more, filled: it.filled, same: it.same, removed: it.removed, lost: it.left, parts: it.parts, hides: it.private, scores: it.scores, notes: it.notes, odd: [...new Set<string>(odd)], rows: it.rows.map(told),
  };
}
// The engine writes it, and then you choose where it goes.
export async function exportAll(): Promise<boolean> {
  const file = await draft({ name: "What I read.json" });
  await act("export", { file });
  return save({ file });
}

// Piles: comics you put together. Each change says what it did, and how to take it back.
type Heap = { id: string; name: string; title: string; note: string; count: number; here: number; covers: string[] };
type Comic = Series & { number: number };
type Stacked = { id: string; says: string; undo: string };
const heap = (h: Heap & { first_title?: string }): Heap => ({ id: h.id, name: h.name, title: h.name || (h.count > 1 && h.first_title ? `${h.first_title} + ${h.count - 1}` : h.title), note: h.note, count: h.count, here: h.here, covers: h.covers });
const stacked = (id: string, says: string, ...back: [string, object][]): Stacked => ({ id, says, undo: back.length ? JSON.stringify(back) : "" });

export async function piles(_at: string): Promise<Heap[]> {
  return (await act("piles", {})).piles.slice(0, 200).map(heap);
}
export async function pilesWith(series: string, _turn: number): Promise<string[]> {
  return (await act("piles", { series })).piles.slice(0, 200).map((h: Heap) => h.id);
}
export async function inPile(id: string, _at: string) {
  const { pile, removed } = await act("piles", { id });
  const none = { here: 0, chapters: 0, missing: 0, read: 0, cover: null, first: null, sending: false, matched: null, now: null, coming: null, job: "" };
  const all = pile.comics.slice(0, 500).map((c: Comic) => ({ number: c.number, s: c.id ? row(c) : { ...none, id: "", title: c.title } }));
  return { id: removed ? "" : pile.id, name: pile.name, note: pile.note, tags: pile.tags ?? [], all };
}
// One cover on another.
export async function together(one: string, other: string): Promise<Stacked> {
  const { pile } = await act("pile", { series: one, with: other });
  return stacked(pile.id, "Made a pile", ["pile", { id: pile.id, off: true }]);
}
export async function newPile(name: string, series: string): Promise<Stacked> {
  const { pile } = await act("pile", { name, series });
  return stacked(pile.id, `Made ${pile.title}`, ["pile", { id: pile.id, off: true }]);
}
// From the shelf it's added, and from another pile it's moved. `place` is the number of the comic it goes before, 0 for the end,
// or -1 for wherever it is, or the end if it's new.
export async function putIn(pile: string, series: string, from: string, place: number): Promise<Stacked> {
  const was = (await act("piles", { id: pile })).pile.comics as Comic[];
  const at = was.findIndex((c) => c.id === series);
  // Something that isn't on this device can't be pointed at, so it goes before the next one that is.
  const next = (n: number) => was.slice(n).find((c) => c.id && c.id !== series)?.id;
  const before = place > 0 ? next(was.findIndex((c) => c.number === place)) : undefined;
  const moved = from !== "" && from !== pile;
  if (!moved && at >= 0 && place >= 0 && before === next(at + 1)) return stacked(pile, "");
  const where = before ? { before } : place < 0 ? {} : { last: true };
  const now = (await act("put", { series, pile, ...(moved ? { from } : {}), ...where })).pile;
  const back: [string, object][] = [];
  if (at < 0) back.push(["put", { series, from: pile }]);
  else if (place >= 0) back.push(["put", { series, pile, ...(next(at + 1) ? { before: next(at + 1) } : { last: true }) }]);
  if (moved) back.push(["put", { series, pile: from, back: true }]);
  const called = now.name || "the pile";
  if (!back.length) return stacked(pile, `Already in ${called}`);
  return stacked(pile, moved ? `Moved to ${called}` : at < 0 ? `Added to ${called}` : "Moved", ...back);
}
export async function takeOut(pile: string, number: number, series: string): Promise<Stacked> {
  await act("put", series ? { from: pile, series } : { from: pile, number });
  return series ? stacked(pile, "Taken off the pile", ["put", { series, pile, back: true }]) : stacked(pile, "");
}
export async function changePile(id: string, what: string, value: string): Promise<Stacked> {
  await act("pile", what === "name" ? { id, name: value } : what === "note" ? { id, note: value } : { id, cover: value });
  return stacked(id, "");
}
export async function removePile(id: string): Promise<Stacked> {
  const { pile } = await act("pile", { id, off: true });
  return stacked("", `Removed ${pile.title}`, ["pile", { id, back: true }]);
}
export async function stepBack(undo: string): Promise<boolean> {
  for (const [name, told] of JSON.parse(undo) as [string, object][]) await act(name, told);
  return true;
}

// What you made of a comic, and your tags.
type Candidate = { print: string; title: string; label: string; wide: number; tall: number; small: boolean; page: number; pages: number; release: string };
export async function coverChoices(series: string, release: string, skip: number, _visit: number): Promise<{ pictures: Candidate[]; current: string | null; picked: boolean; next: number }> {
  return await act("covers", { series, ...(release ? { release } : {}), skip });
}
export async function setCover(series: string, cover: string): Promise<boolean> {
  await act("correct", { series, cover });
  return true;
}
type Suggestion = { id: string; title: string; year: string; creator: string; summary: string; genres: string };
export async function lookup(title: string, source: string): Promise<{ matches: Suggestion[] }> {
  if (!title.trim()) throw new Error("Enter a title.");
  if (source === "library") {
    const { series } = await act("find", { words: title, most: 5 });
    const matches = await Promise.all(series.map(async (s: Series) => {
      const book = await act("about", { series: s.id });
      return { id: s.id, title: book.original_title || book.title, year: "", creator: book.people.filter((p: string) => !book.makers.includes(p)).join(", "), summary: book.blurb, genres: book.tags.slice(0, 12).join(", ") };
    }));
    return { matches };
  }
  if (source === "anilist") {
    const { matches } = await act("lookup", { from: source, title });
    return { matches };
  }
  if (source.startsWith("server:")) {
    const at = source.slice(7);
    if (!at || !(await servers(0)).some(h => h.at === at)) throw new Error("Select a connected server.");
    // A search may return only acquisition entries. Read the supplied fields
    // without opening a folder, downloading a book or contacting another site.
    const page = await act("browse", { at, words: title.trim() });
    type Hit = { book: string; title: string; details?: Pick<Suggestion, "creator" | "summary" | "genres"> };
    const matches: Suggestion[] = [];
    const add = (id: string, title: string, fields?: Hit["details"]) => {
      if (!id || matches.some(m => m.id === id)) return;
      matches.push({ id, title, year: "", creator: fields?.creator ?? "", summary: fields?.summary ?? "", genres: fields?.genres ?? "" });
    };
    // Keep both series and books reachable in a mixed catalogue.
    for (let i = 0; i < Math.max(page.books.length, page.folders.length) && matches.length < 5; i++) {
      const book: Hit | undefined = page.books[i];
      const folder: Host | undefined = page.folders[i];
      if (book) add(book.book, book.title, book.details);
      if (folder && matches.length < 5) add(folder.at, folder.title);
    }
    return { matches };
  }
  throw new Error("Choose where to find details.");
}
export async function saveDetails(series: string, title: string, creator: string, summary: string, genres: string, source: string): Promise<boolean> {
  await act("correct", { series, source, ...(title ? { title } : {}), ...(creator ? { creator } : {}), ...(summary ? { summary } : {}), ...(genres ? { genres } : {}) });
  return true;
}
export async function correct(target: string, chapter: boolean, title: string, number: string, reset: boolean): Promise<boolean> {
  await act("correct", { ...(chapter ? { release: target } : { series: target }), ...(title ? { title } : {}), ...(number ? { number } : {}), reset });
  return true;
}
export async function rate(series: string, how: string): Promise<boolean> {
  await act("rate", { series, as: how });
  return true;
}
export async function tags(_visit: number): Promise<{ tag: string; count: number }[]> {
  return (await act("tags", { most: 500 })).tags;
}
// On one comic you see it change where you pressed. On a pile it's said, and only the ones that changed go back.
export async function tagIt(series: string, pile: string, tag: string, off: boolean): Promise<Stacked> {
  if (pile) return batchResult(await act("batch", { pile, tag, off }));
  await act("tag", { series, tag, off });
  return stacked("", "");
}
const batchResult = (result: { says: string; undo: string }) => result.undo
  ? stacked("", result.says, ["batch", { undo: result.undo }]) : stacked("", result.says);
export async function editSeveral(series: string, tag: string, off: boolean, rating: string, replace: boolean): Promise<Stacked> {
  return batchResult(await act("batch", { series, tag, off, as: rating, replace }));
}

// What was typed, as pills. The words are ours, and what they mean is the engine's.
type Filter = { key: string; not: boolean; any: string[]; text: string };
const SAYS = new Map([
  ["is:new", "Not started"], ["is:reading", "Reading now"], ["is:read", "Finished"], ["is:unread", "Not finished"], ["is:saved", "Saved here"], ["is:private", "Private"],
  ["rated:loved", "Loved it"], ["rated:liked", "Liked it"], ["rated:no", "Not for me"], ["rated:none", "Not rated"],
  ["added:today", "Added today"], ["added:week", "Added this week"], ["added:month", "Added this month"], ["added:year", "Added this year"],
  ["opened:today", "Opened today"], ["opened:week", "Opened this week"], ["opened:month", "Opened this month"], ["opened:year", "Opened this year"],
]);
const HOW = new Map([["by", "By "], ["translator", "Translated by "], ["pile", "In "], ["from", "From "], ["added", "Added "], ["opened", "Opened "]]);
const says = (key: string, value: string) => SAYS.get(`${key}:${value}`) ?? (key === "lang" ? tongue(value.toLowerCase()) : `${HOW.get(key) ?? ""}${value}`);
type Offered = { value: string; text: string; on: boolean; off: boolean; include: string; exclude: string };
const offers = (all: Offered[], language = false) => all.map(({ value, text, on, off, include, exclude }) =>
  ({ text, on, off, include, exclude, says: language ? tongue(value.toLowerCase()) : value }));
export async function sought(where: string, _visit: number) {
  const it = await act("series", { where, most: 1, filters: true });
  const all = it.where.slice(0, 100).map((f: Filter) => ({ key: f.key, text: f.text, not: f.not, says: `${f.not ? "Not " : ""}${f.any.map((v) => says(f.key, v)).join(" or ")}` }));
  return { all, words: it.words, odd: it.odd, count: it.count, tags: offers(it.filters.tags), languages: offers(it.filters.languages, true), translators: offers(it.filters.translators) };
}
export async function kept(_visit: number): Promise<{ id: string; name: string; where: string; count: number }[]> {
  return (await act("views", {})).views.map((v: { id: string; name: string; where: string; count: number }) => ({ id: v.id, name: v.name, where: v.where, count: v.count }));
}
export async function keepView(where: string, name: string): Promise<Stacked> {
  const { view } = await act("view", { where, name });
  return stacked(view.id, `Kept ${view.name}`, ["view", { id: view.id, off: true }]);
}
export async function dropView(id: string, name: string, where: string): Promise<Stacked> {
  await act("view", { id, off: true });
  return stacked("", `Removed ${name}`, ["view", { id, where }]);
}
// Your own devices have a page of their own.
export async function others(_visit: number): Promise<{ name: string; where: string; count: number }[]> {
  const { people } = await act("people", {});
  return people.filter((p: { yours: boolean }) => !p.yours).map((p: { name: string; where: string; count: number }) => ({ name: p.name, where: p.where, count: p.count }));
}

// A reading list has no addresses or invitations. Only the recipient decides to keep it.
export async function writePile(id: string, ratings: boolean, page: boolean): Promise<boolean> {
  const file = await draft({ name: page ? "Reading list.html" : "Reading list.json" });
  await act("list-pile", { id, file, ratings, page });
  return save({ file });
}
export async function previewPile(file: string) {
  const list = await act("open-pile", { file });
  const comics = list.comics.map((c: { title: string; here: boolean; sources?: string[]; rating: string | null }, i: number) =>
    ({ id: String(i), title: c.title, here: c.here, source: (c.sources ?? []).join(", "), rating: c.rating ?? "" }));
  return { name: list.name, note: list.note, print: list.print, here: list.here, comics };
}
export async function acceptPile(file: string, print: string): Promise<Stacked> {
  const { id } = await act("open-pile", { file, keep: print });
  return stacked(id, "Made a pile", ["pile", { id, off: true }]);
}

// Native selection keeps folder access separate from private device sync. No path crosses into a link.
type TalkRoom = { key: string; title: string };
type TalkMessage = { id: string; by: string; name: string; say: string; page: number | null; votes: number; release: string; state: string };
const localTalk = async (action: string, group: string, body: object) =>
  read(await discussion({ action, group, told: JSON.stringify(body) }));

export async function chooseTalk(group: string): Promise<TalkRoom> {
  const title = await localTalk("attach", group, {});
  return title ? { key: group, title } : { key: "", title: "" };
}

export async function readTalk(group: string, release: string, _visit: number) {
  // The combined view is local and read-only. No folder receives any other group's key.
  if (group.startsWith("all:")) {
    const messages: TalkMessage[] = [];
    let covered = 0;
    const rooms = group.slice(4).split(",");
    if (rooms.length > 16) throw new Error("Choose fewer communities.");
    for (const key of rooms) {
      const data = await localTalk("comments", key, { release, top: true });
      covered += data.covered;
      for (const m of data.comments) {
        if (m.release !== release || m.state !== "shown" || messages.length >= 4096) throw new Error("Open one community at a time.");
        messages.push({ ...m, id: key + ":" + m.id });
      }
    }
    messages.sort((a, b) => b.votes - a.votes);
    return { group, release, messages, covered };
  }
  const data = await localTalk("comments", group, { release, top: true });
  const messages: TalkMessage[] = data.comments;
  if (messages.length > 4096 || messages.some(m => m.release !== release || m.state !== "shown")) throw new Error("Check this discussion.");
  return { group, release, messages, covered: data.covered };
}

export async function writeTalk(group: string, release: string, name: string, say: string, page: number, retract: string) {
  const result = retract
    ? await localTalk("respond", group, { release, action: "retract", comment: retract })
    : await localTalk("comment", group, page > 0 ? { release, name, say, page } : { release, name, say });
  if (!result?.by || !result?.id) throw new Error("Couldn’t confirm the change.");
  return { group, by: result.by, release, retracted: Boolean(retract) };
}

type BackupChoice = { id: string; title: string; state: string; upto: string };
type BackupRow = BackupChoice & { change: string; choices: BackupChoice[] };
type Backup = {
  operation: string; state: string; confirm: string; total: number; committed: number; undone: number;
  skipped: number; conflicts: number; uncertain: number; rows: BackupRow[]; next: number; picks: string;
};
export async function mihonBackup(file: string, previous: string, row: string, choice: string, skip: number, confirm: string, mode: string, operation: string): Promise<Backup> {
  const picks = previous ? JSON.parse(previous) : {};
  const resolve = JSON.stringify(row ? { ...picks, ...Object.fromEntries([[row, choice]]) } : picks);
  if (mode && (!operation || !["status", "resume", "cancel", "undo"].includes(mode))) throw new Error("Check this import.");
  const result = await act("mihon", mode === "status" ? { status: operation } : mode === "resume" ? { resume: operation } :
    mode === "undo" ? { undo: operation } : mode === "cancel" ? { cancel: operation } :
    { file, resolve, skip, most: 20, ...(confirm ? { confirm } : {}) });
  return { ...result, picks: resolve };
}

type ImportJob = {
  operation: string; started: string; state: string; total: number; committed: number;
  undone: number; skipped: number; conflicts: number;
};
export async function mihonHistory(skip: number): Promise<{ jobs: ImportJob[]; next: number }> {
  const { jobs, next } = await act("mihon", { list: true, most: 20, skip });
  return { jobs, next };
}

export async function feedbackDraft(category: string, observed: string, expected: string, reproduction: string, workaround: string): Promise<string> {
  return JSON.stringify(await act("feedback", { category, observed, expected, reproduction, workaround }), null, 2);
}
