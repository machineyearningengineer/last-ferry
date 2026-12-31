//! Which pages go side by side on a wide screen, like an open book.
use crate::{
    R, chapter,
    shelf::{Found, Sealed},
};
use ferry_core::picture::Size;
use serde::Deserialize;
use serde_json::{Value, json};

/// The same picture can occur twice with different descriptions. Match the whole
/// edition in order, even when only some of the pictures have arrived.
pub(crate) fn pages(found: &[Found], seal: Option<Sealed>) -> Value {
    let mut files = seal.filter(|s| s.fits(found)).into_iter().flat_map(|s| s.list.files);
    let row = |f: &Found| {
        let mut page =
            json!({ "print": f.print.to_string(), "wide": f.size.wide, "tall": f.size.tall, "opens": f.opens() });
        if let Some(alt) = files.next().and_then(|f| f.alt).filter(|text| !text.trim().is_empty()) {
            page["alt"] = alt.into();
        }
        page
    };
    found.iter().map(row).collect()
}

/// Shaped like one page of a book. A drawing across two pages is wider than it's tall, and a strip is far taller.
fn upright(p: &Size) -> bool {
    p.wide < p.tall && p.tall < p.wide.saturating_mul(2)
}
/// A drawing across two pages. Whatever is before it has to end in a pair.
fn across(p: &Size) -> bool {
    p.wide >= p.tall
}

/// That you moved the pairs of a series along by one page. A drawing across two pages already says how the pages around it
/// pair up, so chapters with one are moved apart from chapters without. Then moving those that say nothing never spoils
/// the ones that do.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Shift {
    plain: bool,
    drawn: bool,
}
impl Shift {
    const ALL: [(&str, Shift); 4] = [
        ("", Shift { plain: false, drawn: false }),
        ("plain", Shift { plain: true, drawn: false }),
        ("drawn", Shift { plain: false, drawn: true }),
        ("both", Shift { plain: true, drawn: true }),
    ];
    /// One that this version doesn't know moves nothing.
    pub(crate) fn read(name: &str) -> Shift {
        Shift::ALL.into_iter().find(|(is, _)| *is == name).map_or_else(Shift::default, |(_, shift)| shift)
    }
    pub(crate) fn name(self) -> &'static str {
        Shift::ALL.into_iter().find(|(_, shift)| *shift == self).map_or("", |(name, _)| name)
    }
    /// Whether it moves these.
    pub(crate) fn moves(self, pages: &[Size]) -> bool {
        if pages.iter().any(across) { self.drawn } else { self.plain }
    }
    /// The same, but for chapters like this one.
    pub(crate) fn set(self, pages: &[Size], yes: bool) -> Shift {
        if pages.iter().any(across) { Shift { drawn: yes, ..self } } else { Shift { plain: yes, ..self } }
    }
}

/// Whether the first page is a cover, because its file is called one.
pub(crate) fn covered(found: &[Found]) -> bool {
    found.first().is_some_and(|f| chapter::cover(&f.name))
}

/// How many pages are in each row: one or two. Only upright pages share a row.
///
/// A drawing across two pages has a pair on each side of it. So if an odd number of pages come before the first one,
/// the very first page is a cover and stands alone. Without that, every pair would be a page out. Pages start again in
/// pairs after it.
///
/// `cover` is a first page that's known to stand alone. `shift` moves every pair along by one.
pub(crate) fn rows(pages: &[Size], cover: bool, shift: Shift) -> Vec<usize> {
    around(pages, &[], cover, shift)
}
/// The same, around rows that somebody has seen: where each starts, and how many pages it has. Those never move, unless one
/// turns out to hold a page that can't share. Online, a page's shape is only known once it arrives.
fn around(pages: &[Size], kept: &[(usize, usize)], cover: bool, shift: Shift) -> Vec<usize> {
    let (shift, mut out, mut at) = (shift.moves(pages), Vec::new(), 0);
    let mut kept = kept.to_vec();
    kept.sort_unstable();
    for (from, count) in kept {
        let Some(row) = pages.get(from..from.saturating_add(count)).filter(|row| from >= at && !row.is_empty()) else {
            continue;
        };
        gap(pages, at..from, true, cover, shift, &mut out);
        // The second of two that can't share is free to pair up with what follows.
        let stays = if row.iter().all(upright) { count.min(2) } else { 1 };
        out.push(stays);
        at = from + stays;
    }
    gap(pages, at..pages.len(), false, cover, shift, &mut out);
    out
}
/// Pairs up the pages between two rows that stay. `meets` is whether there's one after these.
fn gap(pages: &[Size], span: std::ops::Range<usize>, meets: bool, cover: bool, shift: bool, out: &mut Vec<usize>) {
    let mut at = span.start;
    for run in pages.get(span.clone()).unwrap_or_default().chunk_by(|a, b| upright(a) && upright(b)) {
        let (start, next) = (at == 0, at + run.len());
        let follows = at == span.start && at > 0 && pages.get(at - 1).is_some_and(upright);
        let cover = start && cover;
        // Whether the first of these stands alone.
        let odd = !run.len().is_multiple_of(2);
        let alone = if meets && next == span.end && pages.get(next).is_some_and(upright) {
            odd // the row after these stays where it is
        } else if follows || start {
            let drawn = pages.get(next).is_some_and(across);
            let first = if drawn { odd } else { cover };
            first != (shift && (drawn || start))
        } else {
            shift
        };
        let (one, rest) = run.split_at(usize::from(alone));
        out.extend(one.iter().map(|_| 1));
        let (one, rest) = rest.split_at(if cover && !alone { rest.len().min(2) } else { 0 });
        out.extend(one.iter().map(|_| 1));
        out.extend(rest.chunks(2).map(<[Size]>::len));
        at = next;
    }
}

/// What a reader asks about a chapter whose pages aren't on this shelf: every shape it knows or expects, which rows have
/// been on the screen, and what was chosen for the series.
#[derive(Deserialize)]
struct Online {
    pages: Vec<(u32, u32)>,
    #[serde(default)]
    kept: Vec<(usize, usize)>,
    #[serde(default)]
    shift: String,
    /// Pair these pages another way: the first and the last on the screen, counted from 1. Drawings that came since may have
    /// moved every other pair already, and then this only has to catch up.
    #[serde(default)]
    flip: Option<(usize, usize)>,
}
/// The rows, whether they're shifted, and what to remember for the series.
///
/// # Errors
/// When it wasn't asked properly.
pub fn online(told: &str) -> R<Value> {
    let told: Online = serde_json::from_str(told)?;
    let pages: Vec<Size> = told.pages.iter().map(|&(wide, tall)| Size { wide, tall }).collect();
    let was = Shift::read(&told.shift);
    let same = |(first, last): (usize, usize)| {
        let mut end = 0;
        let row = rows(&pages, false, was).into_iter().find(|n| {
            end += n;
            end >= first
        });
        row == Some((last + 1).saturating_sub(first)) && end == last
    };
    let mut shift = if told.flip.is_some_and(same) { was.set(&pages, !was.moves(&pages)) } else { was };
    // The next chapter opens before anybody knows it has a drawing, so it has to start out this way too.
    if let Some((first, last)) = told.flip.filter(|_| pages.iter().any(across)) {
        shift.plain = if last > first { first % 2 == 1 } else { first != 1 && shift.plain };
    }
    let rows = around(&pages, &told.kept, false, shift);
    Ok(json!({ "rows": rows, "shift": shift.name(), "shifted": shift.moves(&pages) }))
}

#[cfg(test)]
mod tests;
