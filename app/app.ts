// Asks the engine, and says what shape its answers have. Nothing is decided here.
import { ask, bare, carried, discussion, draft, fill, folder, hug, letters, lingers, notebookPlace, open, pointed, save, steer, uncarry, unveil } from "local/ferry";

// What each key from A to Z types here.
export async function typedHere(): Promise<string> {
  return letters();
}
// Whether this Mac is set to stop at every button with Tab, and not at each part of the window as Ferry does.
export async function everyStop(): Promise<boolean> {
  return steer({ way: "every-stop" });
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
  release: string; label: string; have: number; pages: number; part: number; whole: boolean; after: number; paused: boolean; stuck: boolean;
  from: string | null; why: string; over: boolean; odd: string[];
};
type Chapter = Edition & { cover: string | null; sending: boolean; missing: number; others: Edition[]; heading: string; ends: string; credit: string; came: boolean };
type About = Whose & Omit<Series, "matched" | "coming" | "job"> & { sources: string | null; rating: string | null; usual: string; blurb: string; also: string[]; people: string[]; tags: string[]; makers: string[]; maker: string | null; way: string | null; private: boolean; with: { name: string; yours: boolean; works: number; when: string }[] };
type Page = { at: number; print: string; wide: number; tall: number; opens: boolean; alt: string | null };

// Exact hands `code` on to a screen. Trouble of no kind has none.
const wrong = (why: string, kind?: string) => Object.assign(new Error(why), kind ? { code: kind } : {});
function read(text: string) {
  const answer = JSON.parse(text);
  if (answer && answer.error) throw wrong(answer.error, answer.kind);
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
  const which = titled(show), on = "story ";
  const more = async (from: string, most: number) => {
    const page = await titles(which ?? {}, from, most);
    return { series: page.series, next: page.next && on + page.next };
  };
  if (after.startsWith(on)) return more(after.slice(on.length), 60);
  const part = show.startsWith("where ") ? { where: show.slice(6) } : show === "updated" ? { where: "is:updated" } : show === "saved" ? { saved: true } : show ? { only: show } : {};
  const { series, next } = await act("series", { ...part, sort, after, most: 60 });
  if (next || !which) return { series: series.map(row), next };
  if (series.length >= 60) return { series: series.map(row), next: on };
  const rest = await more("", 60 - series.length);
  return { series: [...series.map(row), ...rest.series], next: rest.next };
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
export async function tally(_at: string, _visit: number): Promise<{ fresh: number; reading: number; read: number; lacking: number; updated: number; other: number; nocopy: number }> {
  const [{ new: fresh, reading, read, lacking, updated }, { counts: t }] = await Promise.all([act("state", {}), notHere({}, "", 1)]);
  // None of the titles are saved here, so they count as lacking.
  return { fresh: fresh + t.new, reading: reading + t.reading, read: read + t.read, lacking: lacking + t.new + t.reading + t.read, updated, other: t.other, nocopy: t.nocopy };
}
// Titles you brought from somewhere else, or wrote down, that nothing here is yet. They stand on the shelf by how far you are,
// after what you can open, with an empty cover. What you're reading on a server is there by its name already.
type Part = { only?: string; words?: string };
async function notHere(part: Part, after: string, most: number) {
  const online = (await begunOnline().catch(() => [])).map(({ s }) => `${s.id.slice(7)}\t${s.title}`).join("\n");
  return act("remembered", { away: true, ...part, online, after, most });
}
async function titles(part: Part, after: string, most: number): Promise<{ series: Series[]; next: string | null }> {
  const { remembered, next } = await notHere(part, after, most);
  const blank = { name: "", date: "", maker: "", lang: "", revision: 1, volume: null, number: null, release: null, page: null, pages: 0, done: false, newer: null, fixed: null, note: null, changed: null };
  return { next, series: remembered.map((e: Told & { at: string | null }) => ({
    // One you've linked to a server opens there.
    id: e.at ? `online/${e.at}` : `story/${e.id}`, title: e.title, here: 0, chapters: 1, missing: 0, read: 0, cover: null, first: null, sending: false, matched: null,
    now: e.upto ? { ...blank, title: "", label: `Up to ${e.upto}`, away: e.at ? "online" : "" } : null, coming: null, job: "",
  })) };
}
// Which of them are in a part of the shelf. Filters about files, tags or ratings are never about a title.
function titled(show: string): Part | null {
  const stages = ["new", "reading", "read"];
  if (!show) return {};
  if (!show.startsWith("where ")) return stages.includes(show) ? { only: show } : null;
  const all = show.slice(6).split(" ").filter(Boolean), is = all.filter((w) => w.toLowerCase().startsWith("is:"));
  const only = (is.at(0) ?? "").slice(3).toLowerCase(), words = all.filter((w) => !is.includes(w));
  return is.length === 1 && [...stages, "nocopy"].includes(only) && !words.some((w) => w.includes(":")) ? { only, ...(words.length ? { words: words.join(" ") } : {}) } : null;
}
async function howMany(show: string): Promise<number> {
  const part = titled(show);
  return part ? (await notHere(part, "", 1)).all : 0;
}
// Which title a series is, here or on a server, and how far that says you are. `reached` is in thousandths of a chapter.
type Story = { id: string; title: string; upto: string; reached: number };
type Whose = { is: Story | null; maybe: Story | null };
const story = (s: { id: string; title: string; upto: string | null; reached: number | null } | null): Story | null =>
  s && { id: s.id, title: s.title, upto: s.upto ?? "", reached: s.reached ?? 0 };
const whose = async (told: object): Promise<Whose> => {
  const { is, maybe } = await act("whose", told);
  return { is: story(is), maybe: story(maybe) };
};
// What is being linked: "here ID" for a series on the shelf, "there AT" for one on a server, and "story ID" for a title.
const subject = (key: string) => key.startsWith("there ") ? { at: key.slice(6) } : { series: key.slice(5) };
export async function link(key: string, title: string, to: string, yes: boolean): Promise<boolean> {
  const id = to.slice(6);
  if (key.startsWith("story ")) await act("whose", { series: to.slice(5), id: key.slice(6) });
  else if (to.startsWith("story ")) await act("whose", { ...subject(key), ...(key.startsWith("there ") ? { title } : {}), ...(yes ? { id } : { not: id }) });
  else if (key.startsWith("here ")) await act("remember", { series: key.slice(5), other: to.slice(5) });
  else {
    // A series here that nothing is remembered about becomes something you remember.
    const { is } = await act("whose", { series: to.slice(5) });
    const known = is ?? await act("remember", { series: to.slice(5) });
    await act("whose", { ...subject(key), title, id: known.id });
  }
  return true;
}
export async function forgetStory(id: string): Promise<boolean> {
  await act("remember", { id, off: true });
  return true;
}
// What a title could be, or what a series could go by.
type Tie = { id: string; title: string; detail: string };
export async function linkable(key: string, title: string, words: string, _visit: number): Promise<Tie[]> {
  // Before you type, a title offers what has exactly its name here.
  if (!words && !key.startsWith("story ")) return [];
  const same = (s: Series) => s.title.trim().toLowerCase() === title.trim().toLowerCase();
  const here: Tie[] = (await act("find", { words: words || title, most: 12 })).series.filter((s: Series) => `here ${s.id}` !== key && (words || same(s)))
    .map((s: Series) => ({ id: `here ${s.id}`, title: s.title, detail: `${s.chapters} ${s.chapters === 1 ? "chapter" : "chapters"} on your shelf` }));
  if (key.startsWith("story ")) return here;
  const { remembered } = await act("remembered", { words, most: 12 });
  // One that's on the shelf already is found by what it is there.
  const shown = new Set(here.map((p) => p.id));
  const known: Tie[] = remembered.filter((e: Told) => !(e.series as { id: string }[] ?? []).some((s) => shown.has(`here ${s.id}`))).map((e: Told) => ({ id: `story ${e.id}`, title: e.title, detail: e.upto ? `Up to ${e.upto}` : "On your list" }));
  return [...known, ...here].slice(0, 20);
}
// Here and online, whichever you read last first.
export async function reading(_visit: number): Promise<{ s: Series; preview: string | null }[]> {
  const [{ series }, away] = await Promise.all([act("reading", { most: 12 }), begunOnline().catch(() => [])]);
  const here = series.map((s: Series & { preview?: string; when?: number }) => ({ when: s.when ?? 0, s: row(s), preview: s.preview ?? null }));
  return [...here, ...away].sort((a, b) => b.when - a.when).slice(0, 12).map(({ s, preview }) => ({ s, preview }));
}
// A chapter you've opened on a server. `at` is the first page of its series there, and `next` is what comes after it: empty at
// the end, and nothing if nobody has said.
type Been = { id: string; page: number; count: number; done: boolean; title: string; series: string; when: number; at: string; next?: string; nextTitle?: string };
type Go = { release: string; label: string; page: number | null; pages: number };
// All of them, for when what you're in the middle of is all you're looking at.
export async function startedOnline(_visit: number): Promise<Series[]> {
  return (await begunOnline().catch(() => [])).slice(0, 60).map(({ s }) => s);
}
const been = async (): Promise<Been[]> => JSON.parse(await ask({ name: "online-reader", told: JSON.stringify({ list: true }) }));
const listOf = (id: string) => id.split("/")[1] ?? "";
const serverOf = (at: string) => at.split(".")[0] ?? "";
const labelOf = (title: string) => title.split(" · ")[0] ?? title;
const releaseOf = (id: string) => ["online", id.split("/")[2], listOf(id)].join(".");
// Where to go on in a series, from the chapter you read last.
const onFrom = (last: Been): Go | null => !last.done
  ? { release: releaseOf(last.id), label: labelOf(last.title), page: last.page, pages: last.count }
  : last.next ? { release: last.next, label: labelOf(last.nextTitle ?? ""), page: null, pages: 0 } : null;
// Everything here is on this device, so the shelf never waits for a server. One you've disconnected keeps your places, for if
// it comes back.
async function begunOnline() {
  const [all, { servers }] = await Promise.all([been(), act("browse", {})]);
  const on = new Set<string>(servers.map((s: Host) => serverOf(s.at))), seen = new Set<string>();
  const rows: { when: number; s: Series; preview: null }[] = [];
  for (const last of all) {
    const at = last.at;
    // Without a series of its own it's a loose chapter, or a note from before series were kept. That gets one the next time you
    // open it there.
    if (!at || !on.has(serverOf(at)) || !last.when || seen.has(at)) continue;
    seen.add(at);
    const go = onFrom(last);
    if (!go && last.next === "") continue;
    const now: Edition = {
      title: go?.label ?? "", label: go?.label ?? "", name: "", date: "", maker: "", lang: "", revision: 1, volume: null, number: null,
      release: go?.release ?? null, page: go?.page ?? null, pages: go?.pages ?? 0, done: false, away: "online", newer: null, fixed: null, note: null, changed: null,
    };
    rows.push({ when: last.when * 1000, preview: null, s: {
      id: `online/${at}`, title: last.series, here: 1, chapters: 1, missing: 0, read: 0, cover: null, first: go?.release ?? null,
      sending: false, matched: null, now, coming: null, job: "",
    } });
  }
  return rows;
}
// Your places in one series on a server. `lists` are the pages of it that are on the screen. `after` is what you finished last,
// when only the screen can say what follows it.
export async function onlineSeries(at: string, lists: string, title: string, _visit: number): Promise<Whose & { at: string; all: { id: string; page: number; count: number; done: boolean }[]; read: number; now: Go | null; after: string }> {
  const on = lists.split(" ");
  const mine = (await been()).filter((b) => b.at === at || on.includes(listOf(b.id)));
  const last = mine.find((b) => b.when), now = last ? onFrom(last) : null;
  let ties = await whose({ at, title });
  const finished = mine.filter((b) => b.done).map((b) => b.title);
  if (ties.is && finished.length) ties = await whose({ at, title, finished: finished.join("\n") });
  return {
    ...ties, at, all: mine.slice(0, 5000).map(({ id, page, count, done }) => ({ id, page, count, done })), read: mine.filter((b) => b.done).length,
    now, after: last?.done && !now ? last.id : "",
  };
}
// Which series this page of a server's list belongs to, so the shelf can say its name with no internet.
export async function noteSeries(lists: string, at: string, title: string): Promise<boolean> {
  for (const list of lists.split(" ")) await online(`online/${list}/`, { home: { at, title } });
  return true;
}
// Read or unread, from its row. The series it's in is noted first, so the shelf has its name by the time it asks.
export async function finishOnline(release: string, off: boolean, count: number, title: string, next: string, nextTitle: string, lists: string, at: string, name: string): Promise<boolean> {
  if (lists) await noteSeries(lists, at, name);
  return online(onlineID(release), { done: !off, count, title, next, nextTitle });
}
export async function find(words: string, _visit: number): Promise<{ series: Series[]; guess: boolean }> {
  const [{ series, guess }, told] = await Promise.all([act("find", { words, most: 60 }), titles({ words }, "", 60)]);
  // A title by that name is a better answer than a comic that's only spelt nearly like it.
  return guess && told.series.length ? { series: told.series, guess: false } : { series: [...series.map(row), ...told.series].slice(0, 60), guess };
}
export async function about(series: string, visit: number): Promise<About> {
  const credits = creditsFor(series, visit, "header");
  const [it, ties] = await Promise.all([act("about", { series }), whose({ series })]);
  const { matched: _, coming: __, job: ___, ...plain } = row(it);
  const { maker, lang } = await seriesCredits(credits);
  // Whoever made a chapter is named beside it, or in `usual`. Naming them here too would say it twice.
  const labels = new Map([["title", "Title"], ["creator", "Creator"], ["summary", "Summary"], ["genres", "Tags"]]);
  const sources = Object.entries(it.sources || {}).map(([field, label]) => (labels.get(field) || field) + ", " + label).join("\n");
  return { ...plain, ...ties, sources: sources || null, usual: maker ? [maker, lang && `in ${lang}`].filter(Boolean).join(", ") : lang && `In ${lang}`, blurb: it.blurb, also: it.also, people: it.people.filter((p: string) => !it.makers.includes(p)), tags: it.tags, makers: it.makers, maker: it.maker, way: it.way, rating: it.rating ?? null, private: it.private, with: it.with };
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
function onlineID(release: string) {
  const [,book,...source] = release.split(".");
  return "online/"+source.join(".")+"/"+book;
}
async function online(id: string, extra: object) {
  return JSON.parse(await ask({name:"online-reader", told:JSON.stringify({id,...extra})}));
}
// Which online pages sit side by side is up to the core too. A shape is known once its page has been here.
async function shapes(id: string): Promise<Map<number, [number, number]>> {
  const all: [number, number, number][] = JSON.parse(await ask({ name: "online-shapes", told: id }));
  return new Map(all.map(([at, wide, tall]) => [at, [wide, tall]]));
}
async function pairs(pages: Page[], shift: string, flip: [number, number] | null): Promise<{ rows: number[]; shift: string; shifted: boolean }> {
  return JSON.parse(await ask({ name: "pairs", told: JSON.stringify({ pages: pages.map((p) => [p.wide, p.tall]), shift, flip }) }));
}
// For every page, the first one it's seen with.
function firsts(rows: number[]): number[] {
  let from = 1;
  return rows.flatMap((n) => { const first = from; from += n; return Array.from({ length: n }, () => first); });
}
function cut(all: Page[], rows: number[]): string {
  let from = 0;
  return JSON.stringify(rows.map((n) => all.slice(from, (from += n))));
}
type Book = { number?: number | null; local_release?: string; local_at?: { page: number | null; pages: number; done: boolean }; stream_pages?: number | null; progress: boolean; title: string; book: string; here: boolean; why: string | null; keep: string };
function neighbour(b: Book | undefined, on: string): Edition | null {
  if (!b || !(b.stream_pages || b.local_release)) return null;
  const [label = "", maker = "", ...names] = b.title.split(" · ");
  return { title: b.title, label, name: names.join(" · "), maker, lang: "", date: "", revision: 1, volume: null, number: null,
    release: b.local_release || ["online", b.book, on].join("."), page: null, pages: b.stream_pages ?? 0,
    done: false, away: "", newer: null, fixed: null, note: null, changed: null };
}
export async function chapter(release: string, opening: number, linked: boolean) {
  if (release.startsWith("online.")) {
    const id = onlineID(release);
    const parts = id.split("/");
    const listing = await act("browse",{at:parts[1]});
    const books = listing.books;
    const index = books.findIndex((b: {book:string}) => b.book === parts[2]);
    if (index < 0) throw wrong("This chapter is unavailable.", "gone");
    if (!books.at(index).stream_pages) throw new Error("This chapter is unavailable.");
    const count = Math.min(5000,books.at(index).stream_pages);
    const [label="", maker="", ...names] = books.at(index).title.split(" · ");
    // The last one on this page of the list goes on to the first of the next.
    const later = index === books.length - 1 && listing.next ? await act("browse",{at:listing.next}).catch(() => null) : null;
    const before = index > 0 ? neighbour(books.at(index-1),parts[1] ?? "") : null;
    const after = index + 1 < books.length ? neighbour(books.at(index+1),parts[1] ?? "") : later ? neighbour(later.books.at(0),later.at) : null;
    // With no answer about the next page, nobody knows whether this is the end.
    const known = after ? {next:after.release,nextTitle:after.title} : listing.next && !later ? {} : {next:"",nextTitle:""};
    const state = await online(id,{count,title:books.at(index).title,series:listing.series ? listing.title : "",...known});
    // Nobody waits for a picture to open a chapter. Each page takes its own shape when it arrives. The first time, though,
    // only a page can say whether it's drawn as a strip, if its list doesn't.
    let looks = listing.flow || state.looks;
    if (!looks && state.way === "auto") {
      const first = JSON.parse(await ask({name:"online-shape", told:`${id}/${state.page}`}));
      looks = first.tall >= 2 * first.wide ? "down" : "ltr";
      await online(id,{looks});
    }
    const strip = looks === "down";
    const seen = await shapes(id);
    // Once two or more pages have come and most are strips, reading sideways would shrink each one to a sliver.
    const tall = [...seen.values()].filter(([wide,tall]) => tall >= 2 * wide).length;
    const way = tall > 1 && tall * 2 > seen.size ? "down" : state.way === "auto" ? (looks || "ltr") : state.way;
    const usual = strip && way === "down" ? [800,2400] : [2,3];
    const all: Page[] = Array.from({length:count},(_,i)=>{
      const [wide=2,tall=3] = seen.get(i+1) ?? usual;
      return {at:i+1,print:id+"/"+(i+1),wide,tall,opens:true,alt:null};
    });
    const {rows,shift,shifted} = await pairs(all,state.pairs ?? "",null);
    return {release, gaps:[], asks:false, id, title:label, label, name:names.join(" · "), maker, lang:"", series:state.series || (listing.title ?? null),
      all, usual:mostly(all), book:cut(all,rows),firsts:firsts(rows),shift,shifted,way,leftward:state.way==="rtl",chosen:state.way!=="auto",start:state.page,opening,marks:state.marks,
      others:[],before,after,missing:0,elsewhere:null};
  }
  const { series_id, rows, pages, before, after, others, way, leftward, way_chosen, marks, shifted, ...it } = await act("pages", { release });
  // It's only listed until somebody opens it. Then it comes, with the two after it, so there's something to read on a train.
  if (!linked && it.away === "asleep") await act("resume", { id: release, ahead: 2 });
  else if (!linked && after?.away === "asleep") await act("resume", { id: after.release, ahead: 1 });
  const all: Page[] = pages.map((p: Page, i: number) => ({ at: i + 1, print: p.print, wide: p.wide, tall: p.tall, opens: p.opens, alt: p.alt ?? null }));
  // Which pages sit side by side was decided by the core. This only cuts the list where it said.
  // Somebody who finished it is reading it again, so they start from the beginning, or at a page that was fixed since.
  const start = it.done && it.fixed?.length ? it.fixed[0] : it.page === null || (it.done && it.page >= all.length) ? 1 : it.page;
  return {
    release: it.release, gaps: it.missing, asks: it.asks, id: series_id, title: it.title, label: it.label, name: it.name, maker: it.maker, lang: tongue(it.lang), series: it.series, all, usual: mostly(all), book: cut(all, rows), firsts: firsts(rows), shift: "", shifted, way, leftward, chosen: way_chosen, start, opening, marks,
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
  if (release.startsWith("online.")) return online(onlineID(release), {page});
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
  if (release.startsWith("online.")) return online(onlineID(release), {page,off});
  return (await act("mark", { release, page, off })).marks;
}
// The whole chapter. One you read online isn't on your shelf, so only its pages can be starred.
export async function star(release: string, off: boolean): Promise<boolean> {
  return (await act("mark", { release, whole: true, off })).starred;
}
// The chapters of one series you starred all of.
export async function starred(series: string, _visit: number): Promise<string[]> {
  if (series.startsWith("online/")) return [];
  const { marks } = await act("marks", { series, most: 500 });
  return marks.filter((m: { page: number | null; release: string | null }) => m.page === null && m.release).map((m: { release: string }) => m.release);
}
type Jotting = { id: string; page: number; note: string; quote: string; boxes: number[][]; line: number[][]; pen: number | null; title?: string; series?: string | null; release?: string; print?: string };
const noted = (n: Jotting) => ({ id: n.id, page: n.page, kind: n.line.length ? "pen" : n.boxes.length ? "light" : "page", note: n.note, quote: n.quote, title: n.title ?? "", release: n.release ?? "", print: n.print ?? "" });
// What you wrote, highlighted and drew in one chapter.
export async function writtenIn(release: string, _opening: number): Promise<{ release: string; raw: string; all: ReturnType<typeof noted>[] }> {
  const { notes } = await act("notes", { release });
  const drawn = notes.map(({ id, page, note, quote, boxes, line, pen }: Jotting) => ({ id, page, note, quote, boxes, line, pen }));
  return { release, raw: JSON.stringify(drawn), all: notes.map(noted) };
}
// `how` is what it's about: a note, a highlight, a line or taking it away. Says the id of something new, and nothing otherwise.
// `@` and the desk's number, then the page's own note as the desk opened, is that note. Writing more before the first is kept
// doesn't start another, and a note the desk never showed is left alone.
let pageNote = { desk: "", id: "" };
export async function jot(release: string, page: number, id: string, how: string, text: string, boxes: string): Promise<string> {
  const desk = how === "note" && id.startsWith("@") ? id : "";
  if (desk) {
    id = pageNote.desk === desk ? pageNote.id : desk.split(" ")[1] ?? "";
    if (!text && !id) return "";
    if (!text) how = "off";
  }
  const what = how === "off" ? { off: true } : how === "note" ? { note: text } : how === "pen" ? { line: text, pen: 45 } : { boxes, ...(text ? { quote: text } : {}) };
  const made = await act("note", { release, page, ...(id ? { id } : {}), ...what });
  if (desk) pageNote = { desk, id: how === "off" ? "" : id || made.id };
  return id || how === "note" ? "" : made.id;
}
// Whether a chapter's name already starts with its series. "Salt 2" does for Salt, and "Salty Dogs" doesn't.
const begins = (title: string, series: string): boolean => {
  if (!title.toLowerCase().startsWith(series.toLowerCase())) return false;
  const rest = title.slice(series.length);
  return !/^[\p{L}\p{M}]/u.test(rest) && !(/\p{N}$/u.test(series) && /^\p{N}/u.test(rest));
};
// The latest first, with all of these words in it, and only in this series if there is one. Otherwise each says its series. However many lines you drew on a
// page, it's one drawing.
export async function jottings(_visit: number, before: string, words: string, series: string): Promise<{ items: ReturnType<typeof noted>[]; next: string }> {
  const items: ReturnType<typeof noted>[] = [], drawn = new Set<string>();
  let next: string | null = before;
  do {
    const more: { notes: Jotting[]; next: string | null } = await act("notes", { most: 100, ...(words ? { words } : {}), ...(series ? { series } : {}), ...(next ? { before: next } : {}) });
    for (const n of more.notes.map(n => noted(!series && n.series && !begins(n.title ?? "", n.series) ? { ...n, title: `${n.series}, ${n.title}` } : n))) {
      const page = `${n.release} ${n.page}`;
      if (n.kind === "pen" && !n.note && drawn.has(page)) continue;
      if (n.kind === "pen") drawn.add(page);
      items.push(n);
    }
    next = more.next;
  } while (next && items.length <= 100);
  return { items, next: next ?? "" };
}
// What you kept, as Markdown in a folder you chose. Asking writes what's new. `why` is what went wrong.
export async function notebook(_visit: number, _kept: number, _news: number): Promise<{ name: string; why: string }> {
  const to = await notebookPlace({ how: "where" });
  const last = to.split("/").filter(Boolean).at(-1) ?? "";
  // What a phone calls the top of its own files, which nobody has seen in the Files app.
  const name = last === "File Provider Storage" ? "Files" : last;
  if (!to) return { name: "", why: "" };
  if (!name) return { name: "", why: "Ferry can’t open the folder for your notes now." };
  try {
    await act("notebook", { to });
    return { name, why: "" };
  } catch (e) {
    return { name, why: e instanceof Error ? e.message : "Ferry couldn’t write there." };
  }
}
// The one you chose last is the one that writes there, if several devices use the same folder. Choosing nothing changes nothing.
export async function chooseNotebook(): Promise<boolean> {
  const to = await notebookPlace({ how: "choose" });
  if (to === "/") throw new Error("That folder can’t be used.");
  try {
    if (to) await act("notebook", { to, over: true });
  } catch (e) {
    // One that can't be written to, such as the folder with your comics, isn't kept. The one before it still is.
    await notebookPlace({ how: "back" });
    throw e;
  }
  return true;
}
export async function stopNotebook(): Promise<boolean> {
  if ((await notebookPlace({ how: "stop" })) === "/") throw new Error("Ferry couldn’t stop writing there.");
  return true;
}
export async function marks(_visit: number, before: string): Promise<{ items: { title: string; label: string; series: string | null; release: string | null; page: number; print: string }[]; next: string }> {
  const { marks, next } = await act("marks", before ? { most: 200, before } : { most: 200 });
  return { items: marks.map((m: { page: number | null }) => ({ ...m, page: m.page ?? 0 })), next: next ?? "" };
}
export async function turn(series: string, way: string): Promise<boolean> {
  if (series.startsWith("online/")) return online(series,{way});
  await act("turn", { series, way });
  return true;
}
// Moves the pairs of a series along by one page, or back, so what's on the screen from `first` to `last` pairs up another way.
export async function shiftPairs(release: string, book: string, was: string, off: boolean, first: number, last: number): Promise<boolean> {
  if (!release.startsWith("online.")) { await act("shift", { release, off }); return true; }
  const id = onlineID(release), known = await shapes(id);
  const all = (JSON.parse(book) as Page[][]).flat().map((p) => {
    const [wide, tall] = known.get(p.at) ?? [p.wide, p.tall];
    return { ...p, wide, tall };
  });
  return online(id, { pairs: (await pairs(all, was, [first, last])).shift });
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
  group?: string; whole?: boolean; now?: string | null; part?: number | null; left?: string[];
  place?: string | null; from?: string; comics?: number; over?: boolean; refused?: { title: string; why: string }[];
};
type Job = { id: string; group: string; whole: boolean; now: string; part: number; have: number; all: number; paused: boolean; over: boolean; left: string[] };
// Everything on its way. A series is one row, however many of its comics you asked for one at a time. `landed` is what came
// from a server since Ferry opened.
export async function coming(_visit: number): Promise<{ all: Series[]; jobs: Job[]; landed: string[] }> {
  const { coming: all, landed } = await act("coming", { most: 500 });
  const groups = new Map<string, Moving[]>();
  // What a server sends comes first, the newest of it.
  for (const c of [...(all as Moving[]).filter((c) => c.from).reverse(), ...(all as Moving[]).filter((c) => !c.from)]) {
    const key = c.group ?? c.id;
    groups.set(key, [...(groups.get(key) ?? []), c]);
  }
  const jobs = (all as Moving[]).filter((c) => c.from).map((c) => ({
    id: c.id, group: c.group ?? c.id, whole: c.whole ?? false, now: c.now ?? "", part: c.part ?? -1, have: c.have, all: c.comics ?? 0, paused: c.paused, over: c.over ?? false, left: (c.left ?? []).slice(0, 5000),
  }));
  // Two servers can have the same series. The first takes its place on the shelf, and the other is listed by itself.
  const taken = new Set((all as Moving[]).filter((c) => !c.from).map((c) => c.id));
  const rows = [...groups].slice(0, 60).map(([key, of]) => {
    const row = asOne(key, of);
    if (row.job && taken.has(row.id)) row.id = key;
    taken.add(row.id);
    return row;
  });
  return { all: rows, jobs, landed: landed.slice(-2000) };
}
function asOne(key: string, of: Moving[]): Series {
  // If you asked for all of it, that's what's counted. Otherwise it's each one you asked for.
  const whole = of.find((c) => c.whole && !c.over);
  const going = whole ? [whole] : of.some((c) => !c.over) ? of.filter((c) => !c.over) : of;
  const c = going.find((c) => c.now) ?? going[0];
  const server = Boolean(c.from);
  const have = server ? going.reduce((n, c) => n + c.have, 0) : c.have;
  const pages = !server ? c.pages : whole ? whole.comics ?? 0 : going.reduce((n, c) => n + Math.max(1, c.comics ?? 0), 0);
  const why = server ? of.map((c) => c.stuck ?? "").find((w) => w) ?? "" : "";
  return {
    // It takes its place on the shelf once some of it is there.
    id: (server ? of.map((c) => c.place).find((p) => p) : c.id) ?? key,
    title: c.series ?? c.title, here: c.here, chapters: c.chapters, missing: c.missing ?? 0, read: c.read, cover: of.map((c) => c.cover).find((p) => p) ?? null, first: c.release, sending: false, matched: null, now: null, job: server ? key : "",
    coming: {
      release: c.release ?? "", label: c.label ?? "", have, pages, part: Math.min(1, (have + (server ? c.part ?? 0 : 0)) / Math.max(1, pages)), whole: !server || Boolean(whole) || of.some((c) => c.whole),
      after: c.after, paused: going.every((c) => c.paused), stuck: going.some((c) => Boolean(c.stuck)), from: c.from ?? null, why, over: of.every((c) => c.over ?? false),
      odd: [...new Set(of.flatMap((c) => c.refused ?? []).map((o) => `${o.title}: ${o.why}`))].slice(0, 500),
    },
  };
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
// `of` is a series that goes on without this one.
export async function forget(id: string, of: string): Promise<boolean> {
  return (await act("forget", of ? { id, of } : { id })).forgotten > 0;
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
// Files in your folder with something wrong, and what. Some are comics that still open, with a page or two missing. Twenty are
// plenty to see, and `count` is how many there are.
export async function unread(_visit: number): Promise<{ count: number; all: { file: string; name: string; why: string; more: number }[] }> {
  const { troubles } = await act("state", {});
  const all = troubles.slice(0, 20).map(({ file, why }: { file: string; why: string }) => {
    const [first = "", ...more] = why.split("\n");
    return { file, name: file.split("/").at(-1) ?? file, why: first.charAt(0).toUpperCase() + first.slice(1), more: more.length };
  });
  return { count: troubles.length, all };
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
// A Mac's window, in the shape of the page. Nought is the shelf's own.
export async function hugged(shape: number): Promise<boolean> {
  return hug({ shape });
}
// What you left is in the window, so it can open.
export async function unveiled(reading: boolean): Promise<boolean> {
  return unveil({ reading });
}
export async function filled(): Promise<boolean> {
  return fill();
}
// How wide most of its pages are for their height. One drawn across two is left out, or a few would stretch the rest.
function mostly(all: Page[]): number {
  const each = all.filter((p) => p.wide > 0 && p.tall > p.wide && p.tall < 2 * p.wide).map((p) => p.wide / p.tall).sort((a, b) => a - b);
  return each.at(Math.floor(each.length / 2)) ?? 2 / 3;
}
// Asked as the reader's controls are about to go, so turning VoiceOver on halfway through a chapter counts. `reading` is that
// you've just read on.
export async function staying(reading: boolean): Promise<boolean> {
  return lingers({ reading });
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
export async function showCode(kind: string, name: string): Promise<{ link: string; code: string; typed: string | null }> {
  try {
    // For a community, the kind says which. `again` makes another for somebody, and a link nobody has used stops working.
    const [what, community] = kind.split(" ");
    const { link, code, typed } = await act(what === "pair" ? "pair" : what === "invite" ? "invite" : "community-invite", what === "pair" ? {} : what === "invite" ? { name } : what === "again" ? { community, name, again: true } : { community, name });
    return { link, code, typed: typed ?? null };
  } catch (e) {
    if (e instanceof Error && e.message.includes("has a link already")) throw new Error(kind === "invite" ? `${name} is already invited. End that invitation first.` : `${name} has a link already. Press New link beside their name to make another.`);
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
// Passwords for other reading apps. A new one is handed over once, for somebody to type in.
export async function passwords(_visit: number): Promise<{ name: string; private: boolean }[]> {
  return (await act("passwords", {})).apps.map((a: { name: string; private: boolean }) => ({ name: a.name, private: a.private }));
}
export async function newPassword(name: string, all: boolean): Promise<{ name: string; address: string; user: string; password: string }> {
  try {
    const { name: app, address, user, password } = await act("password", { name, private: all });
    return { name: app, address, user, password };
  } catch (e) {
    if (e instanceof Error && e.message.includes("has a password already")) throw new Error(`${name} already has a password. End it first.`);
    throw e;
  }
}
export async function endPassword(name: string): Promise<boolean> {
  await act("revoke", { name });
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
  const { wearing, layout, themes: all } = await act("theme", {});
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
// `on` is the page it's on, which is where to keep it from.
type Thing = { n: number; local: string; stream: number; progress: boolean; id: string; title: string; on: string; at: string | null; here: boolean; why: string; keep: string; spot: { page: number | null; pages: number; done: boolean } | null };
type Listing = { leaf: string; on: string; why: string; series: boolean; keep: string; things: Thing[]; next: string | null };
// `leaf` is a place, or a place, a space and what to search it for. When it can't be asked, the answer says why, because
// several are asked at once and each has its own trouble. A kind the screen has words for stands in for the engine’s.
export async function browse(leaf: string): Promise<Listing> {
  const [at = "", ...words] = leaf.split(" ");
  let page;
  try {
    page = await act("browse", words.length ? { at, words: words.join(" ") } : { at });
  } catch (e) {
    return { leaf, on: at, why: e instanceof Error ? (e as Error & { code?: string }).code ?? e.message : "The server didn’t answer", series: false, keep: "", things: [], next: null };
  }
  const folders: Thing[] = page.folders.map((f: Host) => ({
    local: "", stream: 0, progress: false, id: f.at, title: f.title, on: page.at, n: 0, at: f.at, here: false, why: "", keep: "", spot: null }));
  const books: Thing[] = page.books.map((b: Book) => ({
    local: b.local_release ?? "", stream: streamCount(b.stream_pages), progress: !!b.progress, id: b.book, title: b.title, on: page.at,
    n: b.number ?? 0, at: null, here: b.here, why: b.why ?? "", keep: b.keep, spot: b.local_at ?? null,
  }));
  // A server may list one thing twice, and a list on a screen can't.
  const things: Thing[] = [...folders, ...books];
  const seen = new Set<string>();
  const once = things.filter((t) => !seen.has(t.id) && seen.add(t.id));
  return { leaf, on: page.at, why: "", series: page.series, keep: page.keep, things: once.slice(0, 5000), next: page.next };
}
// OPDS counts fit a u32. Only one page is held at a time, regardless of the book’s length.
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
  ["is:new", "Not started"], ["is:reading", "Reading now"], ["is:read", "Finished"], ["is:unread", "Not finished"], ["is:saved", "Saved here"], ["is:private", "Private"], ["is:nocopy", "No copy yet"],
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
  const [it, more] = await Promise.all([act("series", { where, most: 1, filters: true }), howMany(`where ${where}`)]);
  const all = it.where.slice(0, 100).map((f: Filter) => ({ key: f.key, text: f.text, not: f.not, says: `${f.not ? "Not " : ""}${f.any.map((v) => says(f.key, v)).join(" or ")}` }));
  return { all, words: it.words, odd: it.odd, count: it.count + more, tags: offers(it.filters.tags), languages: offers(it.filters.languages, true), translators: offers(it.filters.translators) };
}
export async function kept(_visit: number): Promise<{ id: string; name: string; where: string; count: number }[]> {
  const { views } = await act("views", {});
  return Promise.all(views.map(async (v: { id: string; name: string; where: string; count: number }) => ({ id: v.id, name: v.name, where: v.where, count: v.count + await howMany(`where ${v.where}`) })));
}
// With an id it changes the tab you have, and undoing puts back what it was.
export async function keepView(id: string, where: string, name: string, old_where: string, old_name: string): Promise<Stacked> {
  const { view } = await act("view", { ...(id && { id }), where, name });
  return stacked(view.id, `Saved ${view.name}`, ["view", id ? { id, where: old_where, name: old_name } : { id: view.id, off: true }]);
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

// A community you started or joined. Ferry keeps what's said in it, so there's no folder to choose.
type Club = { key: string; name: string; about: string; mine: boolean; as: string; members: number; waiting: number; refused: number; state: string; hidden: number; why: string; ban: string; appeal: string };
type Spoken = { id: string; name: string; who: string; say: string; page: number | null; votes: number; voted: boolean; mine: boolean; sent: boolean; refused: string; later: boolean; under: boolean };
export async function clubs(_visit: number): Promise<Club[]> {
  const { communities } = await act("communities", {});
  return communities.map((c: Record<string, unknown> & { removed: { decision: string; why: string | null; appeal: string | null } | null }) => ({
    key: c.community, name: c.name, about: c.about ?? "", mine: c.mine, as: c.as ?? "", members: c.members, waiting: c.waiting, refused: c.refused, hidden: c.hidden,
    // Somebody who was removed may still have a link that works, so this comes before how the link is doing.
    state: c.removed && c.state !== "unreadable" ? "removed" : c.state, why: c.removed?.why ?? "", ban: c.removed?.decision ?? "", appeal: c.removed?.appeal ?? "",
  })).filter((c: Club) => c.state !== "ended" || !c.mine);
}
export async function startClub(name: string, about: string, as: string): Promise<string> {
  return (await act("community", about ? { name, about, as } : { name, as })).community;
}
// It says what the link is for, and joins nothing.
export async function lookClub(link: string): Promise<{ link: string; name: string; about: string; host: string }> {
  const it = await act("community-look", { link });
  return { link, name: it.name, about: it.about ?? "", host: it.host };
}
export async function joinClub(link: string, name: string): Promise<string> {
  return (await act("community-join", { link, name })).community;
}
type Member = { id: string; name: string; joined: boolean; twice: boolean; by: string; fresh: boolean; trusted: boolean };
export async function clubMembers(community: string, _visit: number): Promise<Member[]> {
  const { members } = await act("community-members", { community });
  return members.map((m: Omit<Member, "fresh"> & { by: string | null; new: boolean }) => ({ id: m.id, name: m.name, joined: m.joined, twice: m.twice, by: m.by ?? "", fresh: m.new, trusted: m.trusted }));
}
// `remove` takes one person out. `leave` and `end` are for all of it.
export async function partClub(how: string, community: string, who: string): Promise<string> {
  await act(`community-${how}`, how === "remove" ? { community, name: who } : { community });
  return how;
}
// Sends what's waiting and fetches what's new. There's nobody to ask about one you started, so that answers at once.
export async function syncClub(community: string, mine: boolean): Promise<string> {
  if (mine) return "ok";
  const { synced } = await act("community-sync", { community });
  return synced[0]?.state ?? "away";
}
export async function readClub(group: string, release: string, _visit: number): Promise<{ group: string; release: string; covered: number; last: string; said: Spoken[] }> {
  const { comments, covered } = await act("comments", { group, release });
  type Row = Omit<Spoken, "who" | "under" | "refused"> & { by: string; reply: string | null; refused: string | null };
  const all: Row[] = comments;
  // Anybody can take a name somebody else has. Only then does part of their key go beside it.
  const writers = new Map<string, Set<string>>();
  for (const m of all) writers.set(m.name, (writers.get(m.name) ?? new Set()).add(m.by));
  const row = (m: Row, under: boolean): Spoken => ({
    id: m.id, name: m.name, who: (writers.get(m.name)?.size ?? 0) > 1 ? m.by.slice(0, 6) : "", say: m.say, page: m.page,
    votes: m.votes, voted: m.voted, mine: m.mine, sent: m.sent, refused: m.refused ?? "", later: m.later, under,
  });
  // An answer goes under what it answers, one step in however deep it is. One whose start you can't see stands by itself.
  const ids = new Set(all.map(m => m.id));
  const answers = new Map<string, Row[]>();
  for (const m of all) if (m.reply && ids.has(m.reply)) answers.set(m.reply, [...(answers.get(m.reply) ?? []), m]);
  const said: Spoken[] = [];
  const waiting = all.filter(m => !m.reply || !ids.has(m.reply)).reverse().map(m => ({ m, under: false }));
  while (waiting.length > 0) {
    const { m, under } = waiting.pop()!;
    said.push(row(m, under));
    for (const a of (answers.get(m.id) ?? []).slice().reverse()) waiting.push({ m: a, under: true });
  }
  // They come in the order they got here, so the newest is the last one before the answers are moved.
  const last = all[all.length - 1]?.id ?? "";
  return { group, release, covered, last, said };
}
// What's being sent, and the newest thing there when you first sent it. Together they let Ferry tell a second press, after a slow
// answer, from saying the same thing again.
const sending = new Map<string, string>();
export async function sayClub(group: string, release: string, say: string, page: number, reply: string, last: string): Promise<string> {
  // No name means the one you joined with. An answer takes its page from what it answers.
  const it = { group, release, say, name: "", ...(reply ? { reply } : page > 0 ? { page } : {}) }, key = JSON.stringify(it);
  const after = sending.get(key) ?? last;
  sending.set(key, after);
  const { id } = await act("comment", { ...it, once: `${after} ${reply || page} ${say}` });
  sending.delete(key);
  return id;
}
export async function answerClub(group: string, release: string, comment: string, action: string): Promise<string> {
  await act("respond", { group, release, comment, action });
  return action;
}

// Looking after one: what was reported and decided, and how fast people can talk.
type Teller = { id: string; name: string; say: string; dismissed: number };
type Reported = { id: string; release: string; name: string; say: string; covered: boolean; page: number | null; tellers: Teller[] };
type Plea = { id: string; decision: string; action: string; name: string; why: string; about: string; covered: boolean; page: number | null; say: string };
type Decided = { id: string; action: string; pace: string; why: string; when: number; name: string; say: string; covered: boolean; page: number | null; mine: boolean; undone: boolean; back_why: string; appeal: string; can_appeal: boolean };
type Sent = { id: string; action: string; of: string; say: string; state: string; refused: string; about: string; called: string; covered: boolean; page: number | null };
type Care = { key: string; pace: string; more: number; reports: Reported[]; pleas: Plea[]; log: Decided[]; sent: Sent[] };
type Row = Record<string, string | null> & { number: number | null; when: number | null; covered?: boolean; page?: number | null; mine: boolean; undone: boolean; can_appeal: boolean; rules: { off: boolean; slow: boolean; trusted: boolean } | null };
// The same answer with every word in it. Only the ones that were asked for are taken from it.
const words = (all: { id: string; say: string }[], asked: string[]) => new Map(all.filter(one => asked.includes(one.id)).map(one => [one.id, one.say]));
const shown = <T extends { id: string; say: string; covered: boolean }>(all: T[], open: Map<string, string>): T[] => all.map(one => open.has(one.id) ? { ...one, say: open.get(one.id)!, covered: false } : one);
function decided(log: Row[]): Decided[] {
  // Taking something back is part of what it took back, so each decision is there once.
  const back = new Map(log.filter(d => d.action === "undo").map(d => [d.of, d.why ?? ""]));
  // The rules it started with aren't a decision anybody made.
  return log.filter(d => d.action !== "undo" && !(d.action === "rules" && d.number === 1)).map(d => ({
    id: d.id!, action: d.action!, pace: !d.rules ? "" : d.rules.off ? "off" : d.rules.trusted ? "trusted" : d.rules.slow ? "slow" : "open",
    why: d.why ?? "", when: d.when ?? 0, name: d.name ?? "", say: d.say ?? "", covered: d.covered ?? false, page: d.page ?? null, mine: d.mine, undone: d.undone, back_why: back.get(d.id) ?? "",
    appeal: d.appeal ?? "", can_appeal: d.can_appeal,
  }));
}
type Heard = { comment: string; release: string; name: string | null; called: string | null; say: string | null; covered?: boolean; page?: number | null; reports: (Teller & { name: string | null })[] };
// `whole` is the sheet, with everything that was decided. Beside a chapter it's only what waits for the host, or what you sent.
// `open` has the covered ones the host asked to see.
export async function careFor(community: string, mine: boolean, whole: boolean, open: string, _visit: number): Promise<Care> {
  const asked = open.split(" ").filter(Boolean);
  const read = (reveal: object) => Promise.all([act("community-reports", { community, ...reveal }), whole ? act("community-log", { community, ...reveal }) : { log: [], pace: "" }]);
  let [told, record] = await read({});
  // Only the record knows whether what an appeal is about is still covered.
  if (!whole && mine && told.appeals?.length) record = await act("community-log", { community });
  let log = decided(record.log);
  const heard = (all: Heard[] = []): Reported[] => all.map(r => ({
    id: r.comment, release: r.release, name: r.name ?? r.called ?? "", say: r.say ?? "", covered: r.covered ?? false, page: r.page ?? null,
    tellers: r.reports.slice(0, 500).map(t => ({ id: t.id, name: t.name ?? "", say: t.say, dismissed: t.dismissed })),
  }));
  let reports = heard(told.reports);
  const yours = (all: (Omit<Sent, "refused" | "about" | "called"> & { refused: string | null; about?: string | null; called?: string | null })[] = []): Sent[] => all.slice(-5000).reverse().map(s => ({
    id: s.id, action: s.action, of: s.of, say: s.say, state: s.state, refused: s.refused ? `${s.refused}.` : "", about: s.about ?? "", called: s.called ?? "", covered: s.covered ?? false, page: s.page ?? null,
  }));
  let sent = yours(told.mine);
  if ([...log, ...reports, ...sent].some(one => one.covered && asked.includes(one.id))) {
    const [all, every] = await read({ reveal: true });
    log = shown(log, words(decided(every.log), asked));
    // The name somebody chose is covered as well, so the whole report is taken.
    const bare = new Map(heard(all.reports).map(r => [r.id, r]));
    reports = reports.map(r => asked.includes(r.id) ? bare.get(r.id) ?? r : r);
    const whose = new Map(yours(all.mine).map(s => [s.id, s]));
    sent = sent.map(s => asked.includes(s.id) ? whose.get(s.id) ?? s : s);
  }
  const pleas = (told.appeals ?? []).slice(0, 500).map((p: Record<string, string | null>) => {
    const was = log.find(d => d.id === p.decision);
    return { id: p.id, decision: p.decision, action: p.action, name: p.name ?? "", why: p.why ?? "", about: was?.say ?? "", covered: was?.covered ?? p.action === "hide", page: was?.page ?? null, say: p.say };
  });
  return { key: community, pace: record.pace, more: told.more ?? 0, reports, pleas, log: log.slice(0, 4096), sent: mine ? [] : sent };
}
// How many things wait in each one you started. One that can't be read says so when it's opened, and never stops the list.
export async function clubAsks(communities: string, _visit: number): Promise<{ key: string; n: number }[]> {
  return Promise.all(communities.split(" ").filter(Boolean).map(async key => {
    try {
      const { reports, more, appeals } = await act("community-reports", { community: key });
      return { key, n: reports.length + more + appeals.length };
    } catch {
      return { key, n: 0 };
    }
  }));
}
// Everything a host decides, and the two things anybody else can ask of them.
export async function careClub(how: string, community: string, target: string, release: string, say: string): Promise<{ how: string; action: string; still: boolean; back: boolean | null; banned: boolean }> {
  const why = say ? { why: say } : {};
  // Showing a comment again because its writer asked also answers whoever reported it, or the same report would be back.
  const asked = how !== "undo" ? [] : (await act("community-reports", { community }).catch(() => ({ appeals: [] }))).appeals ?? [];
  const again = asked.find((a: { decision: string; action: string }) => a.decision === target && a.action === "hide");
  const done = how === "report" ? await act("community-report", { community, comment: target, say })
    : how === "appeal" ? await act("community-appeal", { community, decision: target, say })
    : how === "dismiss" ? await act("community-dismiss", { community, what: target })
    : how === "pace" ? await act("community-pace", { community, pace: target })
    : how === "remove" ? await act("community-remove", { community, name: target, ...why })
    : await act("moderate", { group: community, action: how, target, ...(release ? { release } : {}), ...why });
  // It may have none, and then there's nothing to close.
  if (again && !done.still) await act("community-dismiss", { community, what: again.target }).catch(() => {});
  return { how, action: done.undid ?? "", still: done.still ?? false, back: done.back ?? null, banned: done.banned ?? false };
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
  operation: string; from: string; started: string; state: string; total: number; committed: number;
  undone: number; skipped: number; conflicts: number;
};
export async function mihonHistory(skip: number): Promise<{ jobs: ImportJob[]; next: number }> {
  const { jobs, next } = await act("mihon", { list: true, most: 20, skip });
  return { jobs, next };
}

export async function feedbackDraft(category: string, observed: string, expected: string, reproduction: string, workaround: string): Promise<string> {
  return JSON.stringify(await act("feedback", { category, observed, expected, reproduction, workaround }), null, 2);
}

// How long you read for. The engine keeps it on this device and adds it up. This only puts it in words.
type Timed = { on: boolean; begun: boolean; left: string; since: string; missed: string; total: string; also: string; most: string; spoken: string; more: string; hours: { at: number; part: number }[]; series: { id: string; title: string; time: string; also: string }[] };
const spell = (seconds: number): string => {
  const [h, m] = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60];
  return h === 0 ? (m === 0 ? "Under a minute" : `${m} min`) : m === 0 ? `${h} h` : `${h} h ${m} min`;
};
const several = (n: number, one: string): string => `${n} ${one}${n === 1 ? "" : "s"}`;
const clock = (hour: number): string => `${String(hour % 24).padStart(2, "0")}:00`;
const longDay = (day: string): string => {
  const names = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
  const [year, month, date] = day.split("-").map(Number);
  return `${date} ${names[(month ?? 1) - 1]} ${year}`;
};
export async function timeSpent(over: string, _visit: number): Promise<Timed> {
  const it = await act("stats", { op: "look", over });
  const [hours, whole] = [it.hours as number[], it.seconds as number];
  const top = Math.max(1, ...hours);
  const share = (seconds: number): string => { const n = Math.round(100 * seconds / Math.max(1, whole)); return n === 0 ? "under 1%" : `${n}%`; };
  const ends = (n: number): string => n === 0 ? "" : `${several(n, "chapter")} finished`;
  const busiest = hours.indexOf(Math.max(...hours));
  return {
    on: it.on, begun: it.since !== null, left: it.owed ? "What you forgot is still in Ferry’s files, because something else is using them. Ferry will keep trying to clear it." : "", since: it.since === null ? "" : longDay(it.since),
    missed: it.missed === 0 ? "" : `${several(it.missed, "day")} in this time ${it.missed === 1 ? "wasn’t" : "weren’t"} counted`,
    total: whole === 0 && it.finished === 0 ? "" : spell(whole),
    also: [`On ${several(it.days, "day")}`, ends(it.finished)].filter(s => s !== "").join(", "),
    most: whole === 0 ? "" : `Most between ${clock(busiest)} and ${clock(busiest + 1)}`,
    spoken: hours.map((s, at) => s === 0 ? "" : `${clock(at)}, ${share(s)}`).filter(s => s !== "").join(". "),
    more: it.count > it.series.length ? `And ${it.count - it.series.length} more` : "",
    hours: hours.map((s, at) => ({ at, part: s / top })),
    series: it.series.map((s: { id: string; title: string; seconds: number; finished: number }) => ({ id: s.id, title: s.title, time: spell(s.seconds), also: ends(s.finished) })),
  };
}
export async function countTime(on: boolean): Promise<boolean> {
  await act("stats", { op: on ? "on" : "off" });
  return true;
}
// One series, or everything.
export async function forgetTime(series: string): Promise<boolean> {
  await act("stats", series ? { op: "forget", series } : { op: "forget" });
  return true;
}
export async function saveTime(): Promise<boolean> {
  const file = await draft({ name: "Reading stats.txt" });
  await act("stats", { op: "save", file });
  return save({ file });
}
