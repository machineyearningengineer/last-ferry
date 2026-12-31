//! Which comics on a server you mean, when you ask for a series or for one of them.
use crate::{
    R,
    feed::Holds,
    fetch::plainly,
    keeping::called,
    servers::{Server, Spot, cannot},
};
use ferry_core::name;
use std::{collections::HashSet, fmt};

/// Stop a broken server from keeping the caller waiting forever.
const PAGES: usize = 1000;

/// Trying again wouldn't change this.
#[derive(Debug)]
pub(crate) struct Never(pub(crate) String);
impl fmt::Display for Never {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Never {}

/// The title of one that can't be kept, and why.
pub(crate) type Odd = (String, String);
/// One comic on the server.
pub(crate) struct Wanted {
    pub(crate) id: String,
    /// What it's known by on its way, the same as `browse` says.
    pub(crate) keep: String,
    pub(crate) pages: Option<u32>,
    pub(crate) path: String,
    pub(crate) title: String,
    pub(crate) series: Option<String>,
}
/// Everything that was asked for, from every page of the list, and what can't be kept.
pub(crate) fn wanted(server: &Server, mut spot: Spot, only: Option<&str>) -> R<(Vec<Wanted>, Vec<Odd>)> {
    let (mut odd, mut wanted, mut been, mut inside) = (vec![], vec![], HashSet::new(), false);
    for n in 1..=PAGES {
        let page = server.page(&spot)?;
        if only.is_none() && page.series.is_none() {
            return Err(Never("Keep one series at a time. `ferry browse` opens one, and its `at` goes here. Or --book keeps one comic".into()).into());
        }
        let at = server.close(&spot)?;
        inside |= !page.feed.folders.is_empty();
        for book in &page.feed.books {
            let Some((id, path)) = server.book(&page, book) else { continue };
            if only.is_some_and(|only| only != id) || !been.insert(path.clone()) {
                continue;
            }
            match cannot(book.holds) {
                Some(why) => odd.push((book.title.clone(), why)),
                None => {
                    let (keep, pages) = (called(&at, Some(&id)), book.stream.as_ref().map(|(_, pages)| *pages));
                    let (title, series) = (book.title.clone(), page.series.clone());
                    wanted.push(Wanted { id, keep, pages, path, title, series });
                }
            }
        }
        let found = only.is_some() && !(wanted.is_empty() && odd.is_empty());
        match server.after(&page).filter(|to| !found && been.insert(to.path().into())) {
            Some(_) if n == PAGES => {
                return Err(Never(format!(
                    "The server still offers more after {PAGES} pages. Keep a smaller series or one comic at a time"
                ))
                .into());
            }
            Some(to) => spot = to,
            None => break,
        }
    }
    if !wanted.is_empty() {
        return Ok((wanted, odd));
    }
    let absent = cannot(Holds::Nothing);
    Err(Never(match (odd.first(), only) {
        (Some((_, why)), None) if odd.iter().all(|(_, w)| w == why) && Some(why) == absent.as_ref() => {
            "The server hasn't downloaded any of them. Download them there first, then keep them here".into()
        }
        (Some((title, why)), _) => format!("Nothing there can be kept. {title}: {why}"),
        (None, Some(_)) => "That comic isn't on this page of the server any more".into(),
        (None, None) if inside => "The comics are one step further in. Open one of the folders there first".into(),
        (None, None) => "There's nothing there to keep".into(),
    })
    .into())
}
/// What to call its file: what the server calls it, if that's the name of a comic.
pub(crate) fn titled(sent: Option<&str>, book: &Wanted) -> String {
    let last = book.path.split('?').next().and_then(|path| path.rsplit('/').next()).map(plainly);
    let comic = |name: &str| {
        let (title, kind) = name.rsplit_once('.')?;
        ["cbz", "zip"].iter().any(|k| kind.eq_ignore_ascii_case(k)).then(|| title.to_string())
    };
    let named = sent.and_then(comic).or_else(|| last.as_deref().and_then(comic));
    name::clean(&named.filter(|name| !name.trim().is_empty()).unwrap_or_else(|| book.title.clone()))
}
