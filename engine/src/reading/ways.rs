//! What you choose for how a whole series reads.
use super::{series, work};
use crate::{
    R,
    action::{Answer, Asked},
    shelf::Way,
};
use ferry_core::picture::Size;
use serde_json::json;

pub(crate) fn stay(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let series = series(a, &shelf)?;
    let maker = a.text("maker").filter(|m| !m.is_empty());
    if let Some(maker) = maker
        && !shelf.makers(&series)?.iter().any(|m| m == maker)
    {
        return Err(format!("Nothing in {} says it's by {maker}", series.display()).into());
    }
    shelf.stay(&series, maker)?;
    let text = match maker {
        Some(maker) => format!("{} opens {maker}'s edition when there is one", series.display()),
        None => format!("{} opens the edition most like the last one you read", series.display()),
    };
    Ok(Answer::new(json!({ "maker": maker }), text))
}
pub(crate) fn turn(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let series = series(a, &shelf)?;
    let way = match a.text("way").unwrap_or("") {
        "auto" => None,
        name => Some(Way::read(name).ok_or("It's ltr, rtl, down or auto")?),
    };
    shelf.turn(&series, way)?;
    let text = match way {
        Some(Way::Ltr) => "reads from left to right",
        Some(Way::Rtl) => "reads from right to left",
        Some(Way::Down) => "reads as one long strip",
        None => "reads whichever way it says",
    };
    Ok(Answer::new(json!({ "way": way.map(Way::name) }), format!("{} {text}", series.display())))
}
pub(crate) fn shift(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let work = work(a, &shelf)?;
    let series = shelf.series_of(work.id)?.ok_or("It isn't in a series")?;
    let sizes: Vec<Size> = shelf.pages_of(work.id)?.iter().map(|f| f.size).collect();
    let yes = !a.yes("off");
    shelf.shift(&series, shelf.shifted(&series)?.set(&sizes, yes))?;
    let text = if yes { "pairs its pages one page later" } else { "pairs its pages the way they suggest" };
    Ok(Answer::new(json!({ "shifted": yes }), format!("{} {text}", series.display())))
}

#[cfg(test)]
mod tests {
    use crate::entry::tests::Home;
    use serde_json::{Value, json};
    use std::fs;

    #[test]
    fn moving_the_pairs_is_for_the_whole_series_and_can_be_taken_back() {
        let home = Home::new("pairs");
        for chapter in 1..3u8 {
            let folder = home.0.join(format!("comics/Alpha/Chapter {chapter}"));
            fs::create_dir_all(&folder).unwrap();
            for page in 1..5u8 {
                let picture =
                    [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0"[..], &[chapter * 16 + page; 99]]
                        .concat();
                fs::write(folder.join(format!("{page}.png")), picture).unwrap();
            }
        }
        home.series();
        let works = home.ask("shelf", json!({})).unwrap()["works"].clone();
        let id = |at: usize| works[at]["release"].clone();
        let pairs = |at: usize| {
            let it = home.ask("pages", json!({ "release": id(at) })).unwrap();
            (it["rows"].clone(), it["shifted"].clone())
        };
        assert_eq!(pairs(1), (json!([2, 2]), Value::Bool(false)));
        home.ask("shift", json!({ "release": id(0) })).unwrap();
        assert_eq!(pairs(1), (json!([1, 2, 1]), Value::Bool(true)));
        home.series();
        home.ask("shift", json!({ "release": id(1), "off": true })).unwrap();
        assert_eq!(pairs(0), (json!([2, 2]), Value::Bool(false)));
    }
}
