//! What a comic says about itself, in the `ComicInfo.xml` that most comic programs write, or in the publisher's signed
//! list. A stranger wrote it, so it's only ever used to find and show things.
use crate::chapter::tongue;
use ferry_core::format;
use std::{collections::BTreeSet, path::Path};

/// What a name is the name of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Kind {
    Series,
    Work,
    /// Another name for the series.
    Also,
    Person,
    Tag,
}
impl Kind {
    pub(crate) const ALL: [Kind; 5] = [Kind::Series, Kind::Work, Kind::Also, Kind::Person, Kind::Tag];
    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::Series => "series",
            Kind::Work => "work",
            Kind::Also => "also",
            Kind::Person => "person",
            Kind::Tag => "tag",
        }
    }
}
#[derive(Clone, Default, Debug, PartialEq)]
pub(crate) struct About {
    pub(crate) names: BTreeSet<(Kind, String)>,
    /// Read from right to left, like most manga.
    pub(crate) leftward: bool,
    /// What it's about.
    pub(crate) blurb: String,
    /// A chapter's own name, such as “The Lamplighter”.
    pub(crate) title: String,
    /// Which chapter it is, as it was written: `10.5`.
    pub(crate) number: String,
    pub(crate) volume: Option<u32>,
    /// Who translated it.
    pub(crate) maker: String,
    pub(crate) lang: String,
    /// The series it says it's in.
    pub(crate) series: Vec<String>,
    /// When it came out, as much as is known: `2026`, `2026-12` or `2026-12-22`.
    pub(crate) date: String,
    /// Where else it's known, like `anilist:30013`. It stays on this device.
    pub(crate) links: BTreeSet<String>,
}

/// The longest name worth keeping, in letters. A longer one is left out.
const LONG: usize = 200;
/// One line of a stranger's words, if there's anything in it.
fn line(said: &str) -> Option<String> {
    let line = said.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect::<Vec<_>>();
    Some(line.join(" ")).filter(|line| !line.is_empty() && line.chars().count() <= LONG)
}
impl About {
    fn call(&mut self, kind: Kind, said: &str) {
        let Some(name) = line(said).filter(|_| self.names.len() < 64) else { return };
        if kind == Kind::Work {
            self.names.retain(|(kind, _)| *kind != Kind::Work);
            self.title.clone_from(&name);
        }
        let also = kind == Kind::Also;
        if self.names.insert((kind, name.clone())) && also {
            self.series.push(name);
        }
    }
    fn numbered(&mut self, said: &str) {
        self.number = said.trim().chars().filter(|c| !c.is_control()).take(12).collect();
    }
    fn explain(&mut self, said: &str) {
        let some: String = said.trim().chars().filter(|c| *c == '\n' || !c.is_control()).take(5000).collect();
        self.blurb = some.trim().into();
    }
    fn came_out(&mut self, year: Option<u16>, month: Option<u8>, day: Option<u8>) {
        let year = year.filter(|y| (1000..=9999).contains(y));
        let (month, day) = (month.filter(|m| (1..=12).contains(m)), day.filter(|d| (1..=31).contains(d)));
        self.date = match (year, month, day) {
            (Some(y), Some(m), Some(d)) => format!("{y}-{m:02}-{d:02}"),
            (Some(y), Some(m), None) => format!("{y}-{m:02}"),
            (Some(y), ..) => y.to_string(),
            _ => String::new(),
        };
    }
    /// What to put in the signed list, so a copy still knows it. Nothing else the file says is passed on, because it may
    /// be private.
    pub(crate) fn to_sign(&self) -> Option<format::About> {
        let text = |s: &String| Some(s.clone()).filter(|s| !s.is_empty());
        let all = |kind| {
            let all: Vec<_> = self.names.iter().filter(|(k, _)| *k == kind).map(|(_, name)| name.clone()).collect();
            Some(all).filter(|all| !all.is_empty())
        };
        let about = format::About {
            chapter: text(&self.number),
            volume: self.volume.map(u64::from),
            name: text(&self.title),
            maker: text(&self.maker),
            lang: text(&self.lang),
            way: self.leftward.then(|| "rtl".into()),
            date: text(&self.date),
            blurb: text(&self.blurb),
            also: Some(self.series.clone()).filter(|all| !all.is_empty()),
            people: all(Kind::Person),
            tags: all(Kind::Tag),
        };
        (about != format::About::default()).then_some(about)
    }
    /// The same again as a `ComicInfo.xml`, so every other comic program knows it too.
    pub(crate) fn write(&self, pages: usize) -> String {
        let safe = |c| if "<>&\"".contains(c) { format!("&#{};", c as u32) } else { String::from(c) };
        let all = |of| {
            let all = self.names.iter().filter(move |(kind, _)| *kind == of);
            all.map(|(_, name)| name.as_str()).collect::<Vec<_>>().join(", ")
        };
        let (volume, way) = (self.volume.map(|v| v.to_string()), if self.leftward { "YesAndRightToLeft" } else { "" });
        let mut date = self.date.split('-').map(|n| n.trim_start_matches('0'));
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo>");
        let mut add = |name: &str, said: &str| {
            if !said.is_empty() {
                out += &format!("<{name}>{}</{name}>", said.chars().map(safe).collect::<String>());
            }
        };
        add("Title", &self.title);
        self.series.iter().for_each(|series| add("Series", series));
        add("Number", &self.number);
        add("Volume", &volume.unwrap_or_default());
        add("Summary", &self.blurb);
        for name in ["Year", "Month", "Day"] {
            add(name, date.next().unwrap_or(""));
        }
        // It doesn't say who did what, so they're all writers. Whoever translated it is known.
        add("Writer", &all(Kind::Person));
        add("Translator", &self.maker);
        add("Tags", &all(Kind::Tag));
        add("PageCount", &pages.to_string());
        add("LanguageISO", &self.lang);
        add("Manga", way);
        out + "</ComicInfo>"
    }
}
/// What a signed list says. The signature only proves who wrote it, so it's cut down like anybody's.
pub(crate) fn signed(said: &format::About) -> About {
    let mut out = About::default();
    let text = |s: &Option<String>| s.clone().unwrap_or_default();
    out.call(Kind::Work, &text(&said.name));
    for (kind, all) in [(Kind::Also, &said.also), (Kind::Person, &said.people), (Kind::Tag, &said.tags)] {
        for name in all.iter().flatten().take(64) {
            out.call(kind, name);
        }
    }
    out.numbered(&text(&said.chapter));
    out.volume = said.volume.and_then(|v| v.try_into().ok()).filter(|v| VOLUMES.contains(v));
    out.maker = line(&text(&said.maker)).unwrap_or_default();
    out.lang = tongue(&text(&said.lang)).unwrap_or_default();
    out.leftward = said.way.as_deref() == Some("rtl");
    out.explain(&text(&said.blurb));
    let date = text(&said.date);
    let mut date = date.splitn(3, '-');
    out.came_out(
        date.next().and_then(|y| y.parse().ok()),
        date.next().and_then(|m| m.parse().ok()),
        date.next().and_then(|d| d.parse().ok()),
    );
    out
}
const VOLUMES: std::ops::Range<u32> = 1..1000;

/// What Ferry calls it in every CBZ it makes.
pub(crate) const INSIDE: &str = "ComicInfo.xml";
/// What it puts there, for a chapter that's called `title` here if its publisher gave it no name of its own.
/// Room is only made for a file that says exactly this. If it changes, what it said before has to be accepted too, or older
/// chapters never leave.
pub(crate) fn inside(list: &format::Release, title: &str) -> String {
    let mut about = list.about.as_ref().map(signed).unwrap_or_default();
    if about.title.is_empty() {
        about.title = title.into();
    }
    about.write(list.files.len())
}
/// Bigger than any real one.
pub(crate) const MOST: usize = 1 << 20;
/// Whether this file inside a CBZ is the one that says.
pub(crate) fn is(name: &str) -> bool {
    name.rsplit('/').next().is_some_and(|n| n.eq_ignore_ascii_case("comicinfo.xml"))
}
/// Whether it's the one beside a folder of loose pictures. Only spelled the way the programs that write it do.
pub(crate) fn beside(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == "ComicInfo.xml")
}
/// Anything that isn't understood is left out. A comic with a broken one still opens.
pub(crate) fn read(raw: &[u8]) -> About {
    let mut out = About::default();
    let (mut year, mut month, mut day): (Option<u16>, Option<u8>, Option<u8>) = (None, None, None);
    let limits = roxmltree::ParsingOptions { nodes_limit: 2000, ..Default::default() };
    let Some(text) = std::str::from_utf8(raw).ok().filter(|t| t.len() <= MOST) else { return out };
    let Ok(page) = roxmltree::Document::parse_with_options(text, limits) else { return out };
    for field in page.root_element().children().filter(roxmltree::Node::is_element) {
        let said = field.text().unwrap_or("").trim();
        let kind = match field.tag_name().name() {
            "Title" => Kind::Work,
            "Series" | "LocalizedSeries" => Kind::Also,
            "Writer" | "Penciller" | "Inker" | "Colorist" | "Letterer" | "CoverArtist" | "Translator" | "Publisher" => {
                Kind::Person
            }
            "Genre" | "Tags" | "Characters" => Kind::Tag,
            "Number" => {
                out.numbered(said);
                continue;
            }
            // Some programs put a year here.
            "Volume" => {
                out.volume = said.parse().ok().filter(|v| VOLUMES.contains(v));
                continue;
            }
            // Several can be here, with spaces between them.
            "Web" => {
                out.links = said.split_whitespace().take(16).filter_map(crate::entry::address).collect();
                continue;
            }
            "LanguageISO" => {
                out.lang = tongue(said).unwrap_or_default();
                continue;
            }
            "Year" => {
                year = said.parse().ok();
                continue;
            }
            "Month" => {
                month = said.parse().ok();
                continue;
            }
            "Day" => {
                day = said.parse().ok();
                continue;
            }
            "Summary" => {
                out.explain(said);
                continue;
            }
            "Manga" => {
                out.leftward = said == "YesAndRightToLeft";
                continue;
            }
            _ => continue,
        };
        if field.tag_name().name() == "Translator" {
            out.maker = line(said).unwrap_or_default();
        }
        // A title can have a comma in it. The others are lists.
        let one = matches!(kind, Kind::Work | Kind::Also);
        for name in said.split(|c| c == ',' && !one) {
            out.call(kind, name);
        }
    }
    out.came_out(year, month, day);
    out
}

#[cfg(test)]
mod tests;
