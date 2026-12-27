//! Which pages go side by side on a wide screen, like an open book.
use crate::shelf::{Found, Sealed};
use ferry_core::picture::Size;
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

/// How many pages are in each row: one or two. Only upright pages share a row.
///
/// A drawing across two pages has a pair on each side of it. So if an odd number of pages come before the first one,
/// the very first page is a cover and stands alone. Without that, every pair would be a page out.
pub(crate) fn rows(pages: &[Size]) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, run) in pages.chunk_by(|a, b| upright(a) && upright(b)).enumerate() {
        let across = pages.get(run.len()).is_some_and(|next| next.wide >= next.tall);
        let cover = i == 0 && across && !run.len().is_multiple_of(2);
        let (alone, pairs) = run.split_at_checked(usize::from(cover)).unwrap_or((&[], run));
        out.extend(alone.iter().map(|_| 1));
        out.extend(pairs.chunks(2).map(<[Size]>::len));
    }
    out
}

#[cfg(test)]
mod tests;
