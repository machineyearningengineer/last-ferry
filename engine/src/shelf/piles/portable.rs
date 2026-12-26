//! A reading list carries no sync facts, paths, invitations or pages. The recipient
//! always makes a fresh pile. A file cannot nominate an existing one to change.
use super::{Shelf, number, order};
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::{hex, unhex},
    entry::title,
    history::write_new,
    pile,
    shelf::liked::Rating,
};
use ferry_core::Print;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs::File, io::Read, path::Path};

const FILE: Need = Need { name: "file", kind: Kind::Text, must: true, says: "A reading list, as a JSON file" };
pub(crate) const LIST: Action = Action {
    name: "list-pile",
    says: "Save one pile as a reading list. Its name, note and titles go with it. No comics or invitations",
    needs: &[
        FILE,
        Need { name: "id", kind: Kind::Text, must: true, says: "The pile to save, by its id from piles" },
        may("page", Kind::Yes, "Write an offline web page instead of a JSON file"),
        may("ratings", Kind::Yes, "Include your ratings"),
    ],
    does: Does::Changes,
    run: list,
};
pub(crate) const OPEN: Action = Action {
    name: "open-pile",
    says: "See which comics on a reading list you have. Give its print to keep it as a new pile",
    needs: &[FILE, may("keep", Kind::Text, "The print from the preview")],
    does: Does::Changes,
    run: open,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct List {
    ferry_pile: u8,
    name: String,
    note: String,
    comics: Vec<Comic>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Comic {
    title: String,
    pages: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    release: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rating: Option<String>,
}
const LIMIT: u64 = 2 << 20;
const BAD: &str = "That isn't a Ferry reading list";
fn list(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let pile = pile::one(a, &shelf, "id")?;
    if !pile.shows() || pile.all.is_empty() || pile.all.len() > 500 {
        return Err("Choose a pile with 1 to 500 comics".into());
    }
    let mut comics = vec![];
    for one in &pile.all {
        let sql = "select value from yours.fact where about = ? and what = 'in' and spot = ?";
        let value: String = shelf.db.one(sql, rusqlite::params![pile.id, one.number], |r| r.get(0))?.ok_or(BAD)?;
        let (pages, name) = value.split_once(' ').ok_or(BAD)?;
        let sql = "select release from work where same = ? and part = ? and release is not null limit 1";
        let release = shelf
            .db
            .one(sql, rusqlite::params![unhex(pages).ok_or(BAD)?, one.part], |r| r.get::<_, Vec<u8>>(0))?
            .map(|v| hex(&v));
        let rating = if a.yes("ratings") {
            one.part
                .map(|part| shelf.series_by(part))
                .transpose()?
                .flatten()
                .and_then(|s| s.rating)
                .map(|r| r.name().into())
        } else {
            None
        };
        comics.push(Comic { title: name.into(), pages: pages.into(), release, rating });
    }
    let count = comics.len();
    let data = List { ferry_pile: 1, name: pile.called, note: pile.note, comics };
    let bytes = if a.yes("page") { data.page().into_bytes() } else { serde_json::to_vec_pretty(&data)? };
    if bytes.len() as u64 > LIMIT {
        return Err("That list is too large".into());
    }
    write_new(Path::new(a.text("file").unwrap_or("")), &bytes)?;
    Ok(Answer::new(json!({"count":count}), format!("Saved a list of {count}")))
}

impl List {
    /// A self-contained page. Text goes only in text nodes. No fingerprints or host names.
    fn page(&self) -> String {
        let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let name = if self.name.is_empty() { "Reading list".to_string() } else { safe(&self.name) };
        let mut rows = String::new();
        for comic in &self.comics {
            let rating = match comic.rating.as_deref() {
                Some("loved") => "Loved it",
                Some("liked") => "Liked it",
                Some("no") => "Not for me",
                _ => "",
            };
            rows.push_str(&format!("<li><bdi>{}</bdi><small>{rating}</small></li>", safe(&comic.title)));
        }
        let note = safe(&self.note);
        format!(
            r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<title>{name}</title><style>
body{{background:#f5f4eb;color:#122d32;max-width:42rem;padding:7vw;margin:auto;font:1.1rem/1.5 system-ui;overflow-wrap:anywhere}}
header{{border-top:6px solid #ffc845;padding-top:1rem;font-size:.9rem;letter-spacing:.07em}}
h1{{font: bold clamp(2rem,7vw,4rem)/1.1 Georgia,serif;margin:.5em 0}}
p{{white-space:pre-wrap}}ol{{padding-left:2.5rem}}li{{padding:1rem .5rem;border-top:1px solid #a1b6b6;font-weight:600}}
small{{display:block;font-weight:400}}li::marker,small{{color:#38616a}}
@media(prefers-color-scheme:dark){{body{{background:#101d20;color:#f5f4eb}}li::marker,small{{color:#a1cace}}}}
</style><header>LAST FERRY</header><main><h1 dir="auto">{name}</h1><p dir="auto">{note}</p><ol>{rows}</ol></main></html>"#
        )
    }
}

fn open(a: &Asked) -> R<Answer> {
    let file = File::open(a.text("file").unwrap_or(""))?;
    if !file.metadata()?.is_file() {
        return Err(BAD.into());
    }
    let mut bytes = vec![];
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err("That list is too large".into());
    }
    let print = Print::of(&bytes).to_string();
    let keep = a.text("keep");
    if keep.is_some_and(|p| p != print) {
        return Err("That list changed. Open it again to see what's in it".into());
    }
    let data: List = serde_json::from_slice(&bytes).map_err(|_| BAD)?;
    let count = data.comics.len();
    if data.ferry_pile != 1
        || !(1..=500).contains(&count)
        || title(&data.name) != data.name
        || title(&data.note) != data.note
    {
        return Err(BAD.into());
    }
    let shelf = a.shelf()?;
    let mut rows = vec![];
    let (mut names, mut seen, mut parts) = (None, BTreeSet::new(), BTreeSet::new());
    let mut here = 0;
    for comic in &data.comics {
        let same = unhex(&comic.pages).filter(|n| n.len() == 32).ok_or(BAD)?;
        if comic.title.is_empty()
            || title(&comic.title) != comic.title
            || comic.title.len() > 435
            || comic.rating.as_deref().is_some_and(|r| Rating::read(r).is_none())
            || comic.release.as_ref().is_some_and(|s| unhex(s).is_none_or(|n| n.len() != 32))
            || !seen.insert(number(&same))
        {
            return Err(BAD.into());
        }
        let part = shelf.in_pile(&same, &comic.title, &mut names)?;
        if let Some(id) = part {
            if !parts.insert(id) {
                return Err("Two entries point to the same comic on this shelf".into());
            }
            here += 1;
        }
        let sql = "select substr(c.value,instr(c.value,' ')+1) as who from yours.theirs t
            join yours.choice c on c.shelf=t.shelf and c.name='heard '||t.who
            where t.shelf=? and t.same=? and instr(c.value,' ')>0 limit 3";
        let sources: Vec<String> = shelf.db.all(sql, rusqlite::params![shelf.folder(), same], |r| r.get(0))?;
        rows.push(json!({"sources":sources,"title":comic.title,"here":part.is_some(),"rating":comic.rating,"release":comic.release}));
    }
    let id = if keep.is_some() { Some(shelf.accept_pile(&data)?) } else { None };
    let mut summary = format!("{}\n{here} of {count} on your shelf", data.name);
    if !data.note.is_empty() {
        summary.push('\n');
        summary.push_str(&data.note);
    }
    let mut text = rows.iter().fold(summary, |mut out, row| {
        out.push_str("\n  ");
        out.push_str(row["title"].as_str().unwrap_or(""));
        for source in row["sources"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            out.push_str(&format!(" — last listed by {source}"));
        }
        if let Some(rating) = row["rating"].as_str() {
            out.push_str(&format!(" ({rating})"));
        }
        out
    });
    if keep.is_none() {
        text.push_str(&format!("\nTo save this pile, repeat with --keep {print}"));
    }
    Ok(Answer::new(
        json!({"print":print,"name":data.name,"note":data.note,"comics":rows,"here":here,"count":count,"id":id}),
        text,
    ))
}

impl Shelf {
    fn accept_pile(&self, list: &List) -> R<String> {
        let change = self.begin()?;
        let name = if list.name.is_empty() && list.comics.len() == 1 {
            list.comics[0].title.clone()
        } else {
            list.name.clone()
        };
        let id = self.heap(None, &[("pile", "1".into()), ("called", name), ("note", list.note.clone())])?;
        let at = self.tick()?;
        for (n, comic) in list.comics.iter().enumerate() {
            let spot = number(&unhex(&comic.pages).ok_or(BAD)?);
            self.pile_says(&id, "in", spot, format!("{} {}", comic.pages, comic.title), at)?;
            self.pile_says(&id, "order", spot, order::nth(n, spot), at)?;
        }
        change.finish()?;
        Ok(hex(&id))
    }
}

#[cfg(test)]
mod tests {
    use crate::entry::tests::Home;
    use serde_json::{Value, json};
    use std::fs;
    #[test]
    fn a_list_is_a_copy_of_one_pile_and_never_a_copy_of_its_owners_records() {
        let a = Home::new("send-pile");
        a.put("Birch/1.cbz", 1);
        a.put("Ash/1.cbz", 2);
        a.put("Private/1.cbz", 3);
        let ids = a.series();
        a.ask("rate", json!({"series":ids["Ash"],"as":"loved"})).unwrap();
        let pile = a
            .ask("pile", json!({"name":"For you","note":"Start here","series":ids["Birch"],"with":ids["Ash"]}))
            .unwrap();
        let id = &pile["pile"]["id"];
        let file = a.0.join("list.json");
        let save = json!({"id":id,"file":file});
        a.ask("list-pile", save.clone()).unwrap();
        assert!(a.ask("list-pile", save).is_err());
        let s = fs::read_to_string(&file).unwrap();
        for word in ["Private", "rating", "facts", "invite", "address", "reading", "/1.cbz"] {
            assert!(!s.contains(word));
        }
        let page = a.0.join("list.html");
        a.ask("pile", json!({"id":id,"note":"<script> & friends"})).unwrap();
        a.ask("list-pile", json!({"id":id,"file":page,"page":true})).unwrap();
        let html = fs::read_to_string(page).unwrap();
        assert!(html.contains("&lt;script&gt; &amp; friends"));
        assert!(!html.contains("<script>") && !html.contains("Private") && !html.contains("Loved it"));
        let b = Home::new("receive-pile");
        b.put("Ash/1.cbz", 2);
        let _ = b.series();
        let shelf = super::Shelf::open(&b.0.join("home"), &b.0.join("comics").canonicalize().unwrap()).unwrap();
        let file_data: super::List = serde_json::from_str(&s).unwrap();
        let pages = super::unhex(&file_data.comics[0].pages).unwrap();
        shelf.heard_from("friend", "North Pier", 1).unwrap();
        shelf
            .db
            .run("insert into yours.theirs values(?,?,?)", rusqlite::params![shelf.folder(), "friend", pages])
            .unwrap();
        drop(shelf);
        let see = b.ask("open-pile", json!({"file":file})).unwrap();
        assert_eq!(see["here"], 1);
        assert_eq!(see["count"], 2);
        assert_eq!(see["comics"][0]["sources"], json!(["North Pier"]));
        assert_eq!(see["comics"][1]["sources"], json!([]));
        assert!(see["id"].is_null());
        assert_eq!(see["comics"][0]["title"], "Birch");
        let keep = json!({"file":file,"keep":see["print"]});
        fs::write(&file, s.replace("Start here", "Different")).unwrap();
        assert!(b.ask("open-pile", keep.clone()).is_err());
        assert_eq!(b.ask("piles", json!({})).unwrap()["piles"], json!([]));
        fs::write(&file, &s).unwrap();
        let kept = b.ask("open-pile", keep).unwrap();
        assert_ne!(kept["id"], *id);
        let read = || b.ask("piles", json!({"id":kept["id"]})).unwrap()["pile"].clone();
        assert_eq!(read()["note"], "Start here");
        assert_eq!(read()["here"], 1);
        b.put("Birch/1.cbz", 1);
        let _ = b.series();
        assert_eq!(read()["here"], 2);
        let rated = a.0.join("with.json");
        a.ask("list-pile", json!({"id":id,"file":rated,"ratings":true})).unwrap();
        let preview = b.ask("open-pile", json!({"file":rated})).unwrap();
        assert_eq!(preview["comics"][1]["rating"], "loved");
        let _ = b.ask("open-pile", json!({"file":rated,"keep":preview["print"]})).unwrap();
        assert_eq!(read()["comics"][1]["rating"], Value::Null);
        let mut bad: Value = serde_json::from_str(&s).unwrap();
        bad["facts"] = json!([]);
        fs::write(&file, bad.to_string()).unwrap();
        assert!(b.ask("open-pile", json!({"file":file})).is_err());
    }
}
