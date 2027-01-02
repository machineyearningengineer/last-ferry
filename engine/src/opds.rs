//! Your shelf as a catalogue for other reading apps, in OPDS 1.2 with page streaming. They see what's here and can show a page
//! of it or download a chapter. Whoever asks has shown a password from `apps.rs` already. Nothing here changes anything.
use crate::{
    R,
    about::Kind,
    answers::{hex, now, unhex},
    apps::App,
    chapter::shown,
    given::{Body, Reader, answer},
    history::day,
    share::Site,
    shelf::{Chapter, Sees, Series, Shelf, Sift, Sort, Stamp, Work, filter::Asks},
    sync,
    wire::Wire,
};
use ferry_core::{
    Print,
    http::{Refusal, Thing},
};
use ferry_integrations::apps::{Ask, Asked};
use std::{fmt::Write, fs::File, io, net::IpAddr};

/// Where the catalogue starts.
pub(crate) const PATH: &str = "/opds";
/// One screen of a list. An app asks for the next by itself.
const MOST: usize = 50;
const ATOM: &str = "application/atom+xml;profile=opds-catalog;kind=";
/// What a chapter that's one CBZ is called on the web.
const CBZ: &str = "application/vnd.comicbook+zip";

/// Something to send back, what it is, and the file name to give it.
pub(crate) type Said = (Body, String, Option<String>);

/// Answers an app that showed its password.
pub(crate) fn serve(site: &Site, s: &mut impl Wire, who: IpAddr, asked: &Asked, app: &App) -> io::Result<()> {
    reply(s, said(site, who, asked, app), asked.only_head, "")
}
/// Sends it, with these lines on top. Whatever went wrong, an app hears what a stranger does.
pub(crate) fn reply(s: &mut impl Wire, said: R<Option<Said>>, only_head: bool, more: &str) -> io::Result<()> {
    let said = said.inspect_err(|e| eprintln!("ferry: {e}")).ok().flatten();
    let Some((body, kind, name)) = said else { return s.write_all(Refusal::NotHere.reply().as_bytes()) };
    if matches!(body, Body::Busy) {
        return s.write_all(Refusal::Busy.reply().as_bytes());
    }
    let name = name.map(|name| format!("content-disposition: attachment; {}\r\n", named(&name))).unwrap_or_default();
    let head = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\ncontent-length: {}\r\n{name}{more}cache-control: no-store\r\n\
         x-content-type-options: nosniff\r\nreferrer-policy: no-referrer\r\ncross-origin-resource-policy: same-origin\r\n\
         content-security-policy: default-src 'none'; sandbox\r\n\r\n",
        body.size()
    );
    s.write_all(head.as_bytes())?;
    if only_head { Ok(()) } else { body.send(0, s, &mut |_| ()) }
}
/// A file name for any app: plain letters first, then all of it.
fn named(name: &str) -> String {
    let plain: String =
        name.chars().map(|c| if matches!(c, ' '..='~') && !matches!(c, '"' | '\\' | '%') { c } else { '_' }).collect();
    let mut all = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"-._".contains(&b) {
            all.push(char::from(b));
        } else {
            let _ = write!(all, "%{b:02X}");
        }
    }
    format!("filename=\"{plain}\"; filename*=UTF-8''{all}")
}

fn said(site: &Site, who: IpAddr, asked: &Asked, app: &App) -> R<Option<Said>> {
    let all = app.private;
    let feed = |feed: Option<Feed>| Ok(feed.map(|feed| (Body::Bytes(feed.out.into_bytes()), feed.kind, None)));
    match &asked.ask {
        Ask::Home => feed(Some(home())),
        Ask::All { after } => feed(site.with(|shelf| several(shelf, Sort::Name, after, all))?),
        Ask::Added { after } => feed(site.with(|shelf| several(shelf, Sort::Added, after, all))?),
        Ask::Reading => feed(Some(site.with(|shelf| carry_on(shelf, all))?)),
        Ask::Find { words } => feed(Some(site.with(|shelf| found(shelf, words, all))?)),
        Ask::Series { place, after } => feed(site.with(|shelf| chapters(shelf, place, after, all))?),
        Ask::Cover { place } => cover(site, who, place, app, asked.only_head),
        Ask::Page { book, page: n } => page(site, who, book, *n as usize, app, asked.only_head),
        Ask::Book { book } => site.with(|shelf| whole(shelf, book, all, asked.only_head)),
    }
}
fn picture(site: &Site, who: IpAddr, print: Option<Print>, only_head: bool) -> R<Option<Said>> {
    let Some(print) = print else { return Ok(None) };
    let found = answer(site, Reader::App(who), Thing::File(print), "", only_head)?;
    Ok(found.map(|(body, kind)| (body, kind.to_string(), None)))
}
pub(crate) fn cover(site: &Site, who: IpAddr, place: &str, app: &App, only_head: bool) -> R<Option<Said>> {
    let print = site.with(|shelf| Ok(one(shelf, place, app.private)?.and_then(|series| series.cover)))?;
    picture(site, who, print, only_head)
}
/// One page that an app can show. The first is 0.
pub(crate) fn page(site: &Site, who: IpAddr, book: &str, n: usize, app: &App, only_head: bool) -> R<Option<Said>> {
    let print = site.with(|shelf| {
        let Some(work) = book_of(shelf, book, app.private)? else { return Ok(None) };
        Ok(shelf.pictures(&work)?.get(n).map(|(_, page)| page.print))
    })?;
    picture(site, who, print, only_head)
}
pub(crate) fn one(shelf: &Shelf, place: &str, all: bool) -> R<Option<Series>> {
    let Some(series) = unhex(place).map(|place| shelf.series_at(&place)).transpose()?.flatten() else {
        return Ok(None);
    };
    Ok(shelf.app_sees(&series, all)?.then_some(series))
}
pub(crate) fn book_of(shelf: &Shelf, book: &str, all: bool) -> R<Option<Work>> {
    Ok(Print::read(book).map(|same| shelf.book(&same, all)).transpose()?.flatten())
}
/// The file itself, if it's still the one that was looked at.
fn whole(shelf: &Shelf, book: &str, all: bool, only_head: bool) -> R<Option<Said>> {
    let Some(work) = book_of(shelf, book, all)? else { return Ok(None) };
    let (Some(series), Some((at, was))) = (shelf.series_of(work.id)?, shelf.whole(&work)?) else { return Ok(None) };
    let mut file = File::open(at)?;
    let now = Stamp::of(&file.metadata()?);
    if now.size != was.size || (was.changed != -1 && now != was) {
        return Ok(None);
    }
    if let Some(same) = work.same().filter(|_| !only_head) {
        // Without this note KOReader can't sync its place in the chapter, but it can still be read.
        let _ = sync::handed(shelf, &mut file, &same).inspect_err(|e| eprintln!("ferry: {e}"));
    }
    let name = format!("{}.cbz", ferry_core::name::clean(&title(&series, &work)));
    Ok(Some((Body::Part(file, 0, now.size as u64), CBZ.into(), Some(name))))
}
fn title(series: &Series, work: &Work) -> String {
    let (series, out) = (series.display(), called(work));
    if out.starts_with(series) { out } else { format!("{series}, {out}") }
}
/// A chapter's own name. It says the volume too, because some series start again at 1 in each.
pub(crate) fn called(work: &Work) -> String {
    let mut out = if work.label.is_empty() { work.title.clone() } else { work.label.clone() };
    if !work.name.is_empty() && work.name != out {
        let _ = write!(out, ": {}", work.name);
    }
    if let Some(volume) = work.volume.filter(|_| work.number.is_some() && out.starts_with("Chapter ")) {
        out = format!("Volume {}, {out}", shown(volume));
    }
    out
}

/// One page of the catalogue.
struct Feed {
    out: String,
    kind: String,
}
/// Words inside XML. What a comic is called comes from a stranger.
fn safe(text: &str) -> String {
    let odd = |c: char| c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}');
    let plain = text.replace(odd, " ").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    plain.replace('"', "&quot;")
}
impl Feed {
    fn new(title: &str, id: &str, kind: &str) -> Feed {
        let when = format!("{}T00:00:00Z", day(i64::try_from(now()).unwrap_or(0).saturating_mul(1000)));
        let kind = format!("{ATOM}{kind}");
        let out = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\" \
             xmlns:pse=\"http://vaemendis.net/opds-pse/ns\">\n<id>ferry:{id}</id><title>{}</title><updated>{when}</updated>\
             <author><name>Ferry</name></author>\n<link rel=\"start\" type=\"{ATOM}navigation\" href=\"{PATH}\"/>\n\
             <link rel=\"search\" type=\"application/atom+xml\" href=\"{PATH}/find?words={{searchTerms}}\"/>\n",
            safe(title)
        );
        Feed { out, kind }
    }
    fn link(&mut self, rel: &str, kind: &str, to: &str) {
        let _ = writeln!(self.out, "<link rel=\"{rel}\" type=\"{kind}\" href=\"{PATH}/{to}\"/>");
    }
    fn next(&mut self, kind: &str, to: &str) {
        self.link("next", &format!("{ATOM}{kind}"), to);
    }
    /// Starts an entry. `by` is empty if nobody knows. KOReader makes up “Unknown Author” if that's left out.
    fn entry(&mut self, title: &str, id: &str, by: &str) {
        let when = format!("{}T00:00:00Z", day(i64::try_from(now()).unwrap_or(0).saturating_mul(1000)));
        let (title, by) = (safe(title), safe(by));
        let _ = writeln!(
            self.out,
            "<entry><id>ferry:{id}</id><title>{title}</title><updated>{when}</updated><author><name>{by}</name></author>"
        );
    }
    fn close(&mut self) {
        self.out.push_str("</entry>\n");
    }
    fn end(mut self) -> Feed {
        self.out.push_str("</feed>\n");
        self
    }
    fn cover(&mut self, series: &Series) {
        if series.cover.is_some() {
            let to = format!("cover/{}", hex(&series.place));
            self.link("http://opds-spec.org/image", "image/jpeg", &to);
            self.link("http://opds-spec.org/image/thumbnail", "image/jpeg", &to);
        }
    }
    fn series(&mut self, shelf: &Shelf, series: &Series) -> R<()> {
        let id = hex(&series.place);
        self.entry(series.display(), &format!("series:{id}"), &people(shelf, series)?);
        if !series.blurb.is_empty() {
            let _ = writeln!(self.out, "<summary>{}</summary>", safe(&series.blurb));
        }
        self.link("subsection", &format!("{ATOM}acquisition"), &format!("series/{id}"));
        self.cover(series);
        self.close();
        Ok(())
    }
    /// A chapter that's here. One that isn't signed yet has no name to ask for it by, so it's left out until it is.
    fn chapter(&mut self, shelf: &Shelf, series: &Series, by: &str, work: &Work, more: &str) -> R<()> {
        let Some(same) = work.same().filter(|_| work.here()) else { return Ok(()) };
        let pages = shelf.pictures(work)?;
        if pages.is_empty() {
            return Ok(());
        }
        self.entry(&format!("{}{more}", title(series, work)), &format!("chapter:{same}"), by);
        self.cover(series);
        if shelf.whole(work)?.is_some() {
            self.link("http://opds-spec.org/acquisition", CBZ, &format!("book/{same}.cbz"));
        }
        // An app counts only the pages it can show, and so does this.
        let at = work.at.page.filter(|_| !work.at.done).unwrap_or(0);
        let last = pages.iter().filter(|(n, _)| *n <= at).count();
        let last = if last > 0 { format!(" pse:lastRead=\"{last}\"") } else { String::new() };
        let _ = writeln!(
            self.out,
            "<link rel=\"http://vaemendis.net/opds-pse/stream\" type=\"image/jpeg\" \
             href=\"{PATH}/page/{same}/{{pageNumber}}\" pse:count=\"{}\"{last}/>",
            pages.len()
        );
        self.close();
        Ok(())
    }
}
fn people(shelf: &Shelf, series: &Series) -> R<String> {
    let all = shelf.called(series)?.into_iter().filter(|(kind, _)| *kind == Kind::Person).map(|(_, name)| name);
    Ok(all.take(3).collect::<Vec<_>>().join(", "))
}

fn home() -> Feed {
    let mut feed = Feed::new("Ferry", "home", "navigation");
    for (title, to, kind) in [
        ("Carry on reading", "reading", "acquisition"),
        ("All series", "all", "navigation"),
        ("Newest first", "added", "navigation"),
    ] {
        feed.entry(title, to, "");
        feed.link("subsection", &format!("{ATOM}{kind}"), to);
        feed.close();
    }
    feed.end()
}
fn several(shelf: &Shelf, sort: Sort, after: &str, all: bool) -> R<Option<Feed>> {
    let Some(from) = unhex(after) else { return Ok(None) };
    let asks = if all { Asks::default() } else { Asks::read("-is:private") };
    let (rows, next) =
        shelf.sifted(&Sift { sort, asks, sees: Sees::App { private: all }, ..Sift::default() }, &from, MOST)?;
    let (title, to) = if sort == Sort::Name { ("All series", "all") } else { ("Newest first", "added") };
    let mut feed = Feed::new(title, to, "navigation");
    for series in &rows {
        if series.saved > 0 && shelf.app_sees(series, all)? {
            feed.series(shelf, series)?;
        }
    }
    if let Some(next) = next {
        feed.next("navigation", &format!("{to}?after={}", hex(&next)));
    }
    Ok(Some(feed.end()))
}
fn found(shelf: &Shelf, words: &str, all: bool) -> R<Feed> {
    let mut feed = Feed::new(words, "find", "navigation");
    for hit in shelf.find_for(words, MOST, Sees::App { private: all })?.0 {
        feed.series(shelf, &hit.series)?;
    }
    Ok(feed.end())
}
fn carry_on(shelf: &Shelf, all: bool) -> R<Feed> {
    let mut feed = Feed::new("Carry on reading", "reading", "acquisition");
    for (series, work) in shelf.reading_for(MOST, Sees::App { private: all })? {
        feed.chapter(shelf, &series, &people(shelf, &series)?, &work, "")?;
    }
    Ok(feed.end())
}
fn chapters(shelf: &Shelf, place: &str, after: &str, all: bool) -> R<Option<Feed>> {
    let (Some(series), Some(from)) = (one(shelf, place, all)?, unhex(after)) else { return Ok(None) };
    let (rows, by) = (shelf.chapters_in(&series.place, &from, MOST)?, people(shelf, &series)?);
    let mut feed = Feed::new(series.display(), &format!("series:{place}"), "acquisition");
    for Chapter { work, others, .. } in &rows {
        // The one you'd open, then the other editions, each with who made it.
        for one in std::iter::once(work).chain(others) {
            let more =
                if others.is_empty() || one.maker.is_empty() { String::new() } else { format!(", by {}", one.maker) };
            feed.chapter(shelf, &series, &by, one, &more)?;
        }
    }
    if let Some(last) = rows.last().filter(|_| rows.len() == MOST) {
        feed.next("acquisition", &format!("series/{place}?after={}", hex(&last.spot)));
    }
    Ok(Some(feed.end()))
}
