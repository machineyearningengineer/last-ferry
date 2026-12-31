//! Starring a page or a whole chapter, and everything you starred.
use super::work;
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    actions::{MOST, PLACE, RELEASE},
    answers::most,
    shelf::Mark,
};
use serde_json::json;

pub(crate) const MARK: Action = Action {
    name: "mark",
    says: "Star a page. Without one, that's the page you're on",
    needs: &[
        RELEASE,
        may("page", Kind::Number, "The first is 1"),
        PLACE,
        may("whole", Kind::Yes, "Star the whole chapter instead of a page"),
        may("off", Kind::Yes, "Take the star off"),
    ],
    does: Does::Records,
    run: mark,
};
pub(crate) const MARKS: Action = Action {
    name: "marks",
    says: "The pages and chapters you starred, the latest first. A whole chapter has no page",
    needs: &[
        may("before", Kind::Text, "Carry on from `next`. Older numeric timestamps still work"),
        may("series", Kind::Text, "Only what's in this series, all at once"),
        MOST,
    ],
    does: Does::Looks,
    run: marks,
};

fn mark(a: &Asked) -> R<Answer> {
    let (shelf, off) = (a.shelf()?, a.yes("off"));
    let work = work(a, &shelf)?;
    let page = if a.yes("whole") {
        if a.number("page").is_some() || a.text("place").is_some() {
            return Err("Star the whole chapter or one page, not both".into());
        }
        None
    } else {
        Some(match shelf.position(&work, a.number("page"), a.text("place"))? {
            Some(n) => {
                u32::try_from(n).ok().filter(|n| *n > 0 && u64::from(*n) <= work.pages).ok_or("There's no such page")?
            }
            None => work.at.page.ok_or("Which page? You haven't started this one")?,
        })
    };
    shelf.mark(&work, page.unwrap_or(0), off)?;
    let what = page.map_or(String::new(), |page| format!("page {page} of "));
    let text = format!("{} {what}{}", if off { "Took the star off" } else { "Starred" }, work.title);
    let (place, fragment) = page.map_or((None, None), |page| work.destination(Some(page)));
    let data = json!({ "marks": shelf.marks_in(&work)?, "starred": shelf.starred(&work)?, "place": place, "fragment": fragment });
    Ok(Answer::new(data, text))
}
fn marks(a: &Asked) -> R<Answer> {
    let (shelf, most) = (a.shelf()?, most(a));
    let legacy = a.number("before").unwrap_or(i64::MAX as u64).to_string();
    let all = if a.text("series").is_some() {
        shelf.marks_of(&super::series(a, &shelf)?.place, most)?
    } else {
        shelf.marks(a.text("before").unwrap_or(&legacy), most)?
    };
    let row = |m: &Mark| {
        let release = m.work.release.map(|p| p.to_string());
        let page = Some(m.page).filter(|page| *page > 0);
        let (place, fragment) = page.map_or((None, None), |page| m.work.destination(Some(page)));
        json!({ "title": m.work.title, "label": m.work.label, "series": m.work.series, "release": release, "page": page, "place": place, "fragment": fragment, "print": m.print.to_string() })
    };
    let line = |m: &Mark| {
        let series = m.work.series.as_deref().map(|s| format!("{s}, ")).unwrap_or_default();
        let name = if series.is_empty() { &m.work.title } else { &m.work.label };
        let page = if m.page == 0 { String::new() } else { format!(", page {}", m.page) };
        format!("{series}{name}{page}\n")
    };
    let text = if all.is_empty() { "Nothing starred".into() } else { all.iter().map(line).collect::<String>() };
    let next = all.last().filter(|_| all.len() == most && a.text("series").is_none()).map(|m| &m.cursor);
    let data = json!({ "marks": all.iter().map(row).collect::<Vec<_>>(), "next": next });
    Ok(Answer::new(data, text.trim_end().into()))
}
