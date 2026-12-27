//! Use one of the pictures already on this device. A choice never asks anyone for a page.
use super::{
    Series, Shelf,
    rows::{WORK, Work},
};
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    actions::SERIES,
    reading,
};
use ferry_core::Print;
use rusqlite::params;
use serde_json::{Value, json};

pub(crate) const COVERS: Action = Action {
    name: "covers",
    says: "Show saved pictures to use as a private cover. Give a series and, for more pages, a release in it. Use correct with cover to choose one",
    needs: &[
        SERIES,
        may("release", Kind::Text, "One saved chapter, for its pages instead of chapter covers"),
        may("skip", Kind::Number, "How many to skip. See next for the rest"),
    ],
    does: Does::Looks,
    run: covers,
};

const MANY: usize = 6;
const HELD: &str = "work.away = 0 and file.hurt = 0 and page.packed > 0 and page.kind in ('image/avif','image/webp','image/png','image/jpeg')";
const MISSING: &str = "Choose a picture saved in this series on this device";

impl Shelf {
    pub(crate) fn pick_cover(&self, series: &Series, value: &str) -> R<()> {
        if !value.is_empty() {
            let print = Print::read(value).ok_or(MISSING)?;
            let sql = format!(
                "select 1 from page join file on file.id = page.file join work on work.id = page.work
                where page.print = ? and work.part = ? and {HELD} limit 1"
            );
            if self.db.one(&sql, params![print.as_bytes(), series.id], |_| Ok(()))?.is_none() {
                return Err(MISSING.into());
            }
        }
        self.choose(series, "jacket", 0, value)
    }
    // Number the pages in reading order before leaving out pictures we can't show.
    fn cover_pages(&self, work: &Work, skip: i64, count: i64) -> R<Vec<Value>> {
        let sql = format!(
            "select * from (select page.print, page.wide, page.tall,
            row_number() over (order by file.spot, file.id, page.spot), ({HELD}) as held
            from file join page on page.file = file.id join work on work.id = file.work where file.work = ?)
            where held limit ? offset ?"
        );
        let row = |r: &rusqlite::Row| {
            let print = Print::from_bytes(r.get(0)?);
            let (wide, tall, page) = (r.get::<_, u32>(1)?, r.get::<_, u32>(2)?, r.get::<_, u32>(3)?);
            Ok(json!({"print":print.to_string(),"wide":wide,"tall":tall,"page":page,"small":wide<600,
                "release":work.release.map(|p|p.to_string()),"title":work.title,"label":work.label,"pages":work.pages}))
        };
        self.db.all(&sql, params![work.id, count, skip], row)
    }
}
fn covers(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let series = reading::series(a, &shelf)?;
    let skip = i64::try_from(a.number("skip").unwrap_or_default()).map_err(|_| MISSING)?;
    let mut pictures = vec![];
    let count = (MANY + 1) as i64;
    if let Some(id) = a.text("release") {
        let release = Print::read(id).ok_or(MISSING)?;
        let sql = format!("{WORK} where part = ? and release = ? and away = 0 limit 1");
        let work = shelf.db.one(&sql, params![series.id, release.as_bytes()], Work::read)?.ok_or(MISSING)?;
        pictures = shelf.cover_pages(&work, skip, count)?;
    } else {
        let sql = format!(
            "{WORK} where part = ? and release is not null and away = 0 and exists(
            select 1 from file join page on page.file = file.id where file.work = work.id and {HELD})
            order by spot, id limit ? offset ?"
        );
        for work in shelf.db.all(&sql, params![series.id, count, skip], Work::read)? {
            pictures.extend(shelf.cover_pages(&work, 0, 1)?);
        }
    }
    let next = if pictures.len() > MANY { skip + MANY as i64 } else { 0 };
    pictures.truncate(MANY);
    let choice = shelf.choice(&series, "jacket")?;
    let lines = pictures
        .iter()
        .map(|p| format!("{} page {}, {} × {}  {}", p["title"], p["page"], p["wide"], p["tall"], p["print"]))
        .collect::<Vec<_>>();
    let text = if lines.is_empty() { "No saved pictures here".into() } else { lines.join("\n") };
    Ok(Answer::new(
        json!({"pictures":pictures,"next":next,"picked":choice.is_some(),"current":series.cover.map(|p|p.to_string())}),
        text,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::tests::Home;

    #[test]
    fn covers_sync_privately_without_changing_the_published_shelf() {
        use crate::shelf::hidden::tests::Here;
        let files: &[(&str, &[u32])] = &[("A/1.cbz", &[1, 2, 3])];
        let (desk, phone) = (Here::new(files), Here::new(files));
        let original = desk.shelf.own("library").unwrap().unwrap();
        let series = |here: &Here| here.shelf.series_at(b"A/").unwrap().unwrap();
        let picked = Print::of(&3u32.to_le_bytes());
        let all = desk.shelf.works(&[], 1).unwrap();
        let inside = desk.shelf.cover_pages(&all[0], 2, 1).unwrap();
        assert_eq!(inside[0]["page"], 3);
        assert_eq!(inside[0]["print"], picked.to_string());
        desk.shelf.pick_cover(&series(&desk), &picked.to_string()).unwrap();
        desk.sign();
        assert_eq!(desk.shelf.own("library").unwrap().unwrap(), original);
        phone.shelf.hear(&desk.shelf.facts().unwrap()).unwrap();
        assert_eq!(series(&phone).cover, Some(picked));
        phone.shelf.pick_cover(&series(&phone), "").unwrap();
        desk.shelf.hear(&phone.shelf.facts().unwrap()).unwrap();
        assert_eq!(series(&desk).cover, Some(Print::of(&1u32.to_le_bytes())));
    }

    #[test]
    fn covers_stay_with_the_series_and_fall_back_when_the_file_goes_away() {
        let home = Home::new("your-covers");
        for i in 1..=8 {
            home.put(&format!("A/{i}.cbz"), i);
        }
        home.put("B/1.cbz", 99);
        let series = home.series();
        let id = &series["A"];
        let ask = |skip| home.ask("covers", json!({"series":id,"skip":skip})).unwrap();
        let list = ask(0);
        assert_eq!(list["next"], 6);
        assert_eq!(ask(6)["pictures"].as_array().unwrap().len(), 2);
        let p = &list["pictures"][1];
        assert_eq!(p["wide"], 800);
        assert_eq!(p["tall"], 1200);
        assert_eq!(p["page"], 1);
        let page = home.ask("covers", json!({"series":id,"release":p["release"]})).unwrap();
        assert_eq!(page["pictures"][0], *p);
        assert!(home.ask("covers", json!({"series":series["B"],"release":p["release"]})).is_err());
        assert!(home.ask("correct", json!({"series":series["B"],"cover":p["print"]})).is_err());
        let pick = |cover: &Value| home.ask("correct", json!({"series":id,"cover":cover})).unwrap();
        pick(&p["print"]);
        assert_eq!(home.ask("about", json!({"series":id})).unwrap()["cover"], p["print"]);
        assert_eq!(ask(0)["picked"], true);
        pick(&json!(""));
        assert_eq!(ask(0), list);
        pick(&p["print"]);
        std::fs::remove_file(home.0.join("comics/A/2.cbz")).unwrap();
        home.series();
        assert_eq!(ask(0)["current"], list["current"]);
        home.put("A/2.cbz", 2);
        home.series();
        assert_eq!(ask(0)["current"], p["print"]);
    }
}
