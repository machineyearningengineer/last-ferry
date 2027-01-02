//! Part of the shelf, as it was asked for.
use super::{chapter_count, hex, more, most, one_series, sending, spot};
use crate::{
    R,
    actions::{Answer, Asked},
    shelf::{
        Sees, Series, Sift, Sort, Stage,
        filter::{Asks, Filter},
    },
};
use serde_json::json;

/// Which part of the shelf was asked for, and in what order.
fn sift(a: &Asked) -> R<Sift> {
    let one = |name: &str, all: [&str; 3]| -> R<Option<usize>> {
        let Some(said) = a.text(name) else { return Ok(None) };
        let n = all.iter().position(|one| *one == said);
        n.map(Some).ok_or_else(|| format!("`{name}` is {}, {} or {}", all[0], all[1], all[2]).into())
    };
    let stage = one("only", Stage::ALL.map(Stage::name))?.map(|n| Stage::ALL[n]);
    let sort = one("sort", Sort::ALL.map(Sort::name))?.map_or(Sort::Name, |n| Sort::ALL[n]);
    let asks = Asks::read(a.text("where").unwrap_or(""));
    Ok(Sift { stage, saved: a.yes("saved"), sort, asks, sees: Sees::You })
}
pub(crate) fn series(a: &Asked) -> R<Answer> {
    let (shelf, most) = (a.shelf()?, most(a));
    let sift = sift(a)?;
    let after = spot(a.text("after").unwrap_or(""))?;
    let (all, end) = shelf.sifted(&sift, &after, most)?;
    let sending = sending(&shelf)?;
    let row = |s: &Series| one_series(s, &sending);
    let mut data = json!({ "series": all.iter().map(row).collect::<Vec<_>>(), "next": end.as_deref().map(hex) });
    if a.yes("filters") {
        data["filters"] = shelf.offers(&sift.asks)?;
    }
    if a.text("where").is_some() || a.yes("filters") {
        let one = |f: &Filter| json!({ "key": f.key.name(), "not": f.not, "any": f.any, "text": f.text() });
        data["where"] = sift.asks.all.iter().map(one).collect();
        data["words"] = sift.asks.words.as_str().into();
        data["odd"] = sift.asks.odd.clone().into();
        if after.is_empty() {
            data["count"] = shelf.how_many(&sift.asks)?.into();
        }
    }
    let line = |s: &Series| format!("{} ({})\n", s.display(), chapter_count(s));
    let none = all.is_empty() && (sift.stage.is_some() || sift.saved || !sift.asks.is_empty());
    let last = if none { "None of them".into() } else { more(&data["next"], all.is_empty()) };
    let odd = sift.asks.odd.iter().map(|odd| format!("Left out: {odd}\n")).collect::<String>();
    let text = odd + &all.iter().map(line).collect::<String>() + &last;
    Ok(Answer::new(data, text))
}
