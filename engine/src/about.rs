//! What a comic says about itself, in the `ComicInfo.xml` that most comic programs write. A stranger wrote it, so it's
//! only ever used to find and show things.
use crate::chapter::tongue;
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
                out.number = said.chars().take(12).collect();
                continue;
            }
            // Some programs put a year here.
            "Volume" => {
                out.volume = said.parse().ok().filter(|v| (1..1000).contains(v));
                continue;
            }
            "LanguageISO" => {
                out.lang = tongue(said).unwrap_or_default();
                continue;
            }
            "Year" => {
                year = said.parse().ok().filter(|y| (1000..=9999).contains(y));
                continue;
            }
            "Month" => {
                month = said.parse().ok().filter(|m| (1..=12).contains(m));
                continue;
            }
            "Day" => {
                day = said.parse().ok().filter(|d| (1..=31).contains(d));
                continue;
            }
            "Summary" => {
                out.blurb = said.chars().take(5000).collect();
                continue;
            }
            "Manga" => {
                out.leftward = said == "YesAndRightToLeft";
                continue;
            }
            _ => continue,
        };
        if field.tag_name().name() == "Translator" && said.chars().count() <= 200 {
            out.maker = said.to_string();
        }
        // A title can have a comma in it. The others are lists.
        let one = matches!(kind, Kind::Work | Kind::Also);
        for name in said.split(|c| c == ',' && !one).map(str::trim) {
            if !name.is_empty() && name.chars().count() <= 200 && out.names.len() < 64 {
                match kind {
                    Kind::Work => out.title = name.to_string(),
                    Kind::Also => out.series.push(name.to_string()),
                    _ => {}
                }
                out.names.insert((kind, name.to_string()));
            }
        }
    }
    out.date = match (year, month, day) {
        (Some(y), Some(m), Some(d)) => format!("{y}-{m:02}-{d:02}"),
        (Some(y), Some(m), None) => format!("{y}-{m:02}"),
        (Some(y), ..) => y.to_string(),
        _ => String::new(),
    };
    out
}

#[cfg(test)]
mod tests;
