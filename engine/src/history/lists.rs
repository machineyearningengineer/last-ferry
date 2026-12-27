//! Lists from MyAnimeList, as the file it exports, and from AniList, as it answers.
use super::row::{Found, Row, date, state};
use crate::{
    R,
    fetch::{Fail, Line},
};
use roxmltree::{Document, Node, ParsingOptions};
use serde_json::{Value, json};
use std::collections::HashSet;

/// A date on MyAnimeList. A part that isn't known is zeros.
fn their_day(text: &str) -> String {
    let mut parts = text.trim().split('-').map(|part| part.parse().unwrap_or(0));
    let mut next = || parts.next().unwrap_or(0);
    date(next(), next(), next())
}
/// Each line of a list has about fifty, so this is forty thousand of them. A list that's all brackets stops here.
const NODES: u32 = 2_000_000;
/// What MyAnimeList exports: one file for what you read, and one for what you watched.
pub(super) fn my_anime_list(text: &str) -> R<Option<Found>> {
    let most = ParsingOptions { nodes_limit: NODES, ..ParsingOptions::default() };
    let Ok(all) = Document::parse_with_options(text, most) else { return Ok(None) };
    if !all.root_element().has_tag_name("myanimelist") {
        return Ok(None);
    }
    let mut found = Found { from: "MyAnimeList".into(), ..Found::default() };
    for one in all.root_element().children().filter(Node::is_element) {
        let manga = one.has_tag_name("manga");
        if !manga && !one.has_tag_name("anime") {
            continue;
        }
        let says = |name: &str| {
            let one = one.children().find(|child| child.has_tag_name(name));
            one.and_then(|child| child.text()).unwrap_or("").trim().to_string()
        };
        let [title, id, upto] = match manga {
            true => ["manga_title", "manga_mangadb_id", "my_read_chapters"],
            false => ["series_title", "series_animedb_id", "my_watched_episodes"],
        }
        .map(says);
        let id: u64 = id.parse().unwrap_or(0);
        if title.is_empty() || id == 0 {
            found.leave(&title, "It has no title or no number there".into())?;
            continue;
        }
        found.push(Row {
            title,
            kind: if manga {
                "comic"
            } else if says("series_type").eq_ignore_ascii_case("movie") {
                "film"
            } else {
                "show"
            }
            .into(),
            links: vec![format!("mal/{}:{id}", if manga { "manga" } else { "anime" })],
            upto: if upto == "0" { String::new() } else { upto },
            state: state(&says("my_status")).into(),
            began: their_day(&says("my_start_date")),
            ended: their_day(&says("my_finish_date")),
            score: super::row::score(says("my_score").parse().unwrap_or_default(), 10.0),
            scored: says("my_score").parse::<f32>().is_ok_and(|n| n > 0.0),
            partial: false,
            noted: !says("my_comments").is_empty(),
        })?;
    }
    Ok(Some(found))
}

pub(super) const ANILIST: &str = "https://graphql.anilist.co";
const ASK: &str = "query($n:String,$c:Int){
    manga:MediaListCollection(userName:$n,type:MANGA,chunk:$c,perChunk:500){...all}
    anime:MediaListCollection(userName:$n,type:ANIME,chunk:$c,perChunk:500){...all}}
    fragment all on MediaListCollection{hasNextChunk lists{entries{status progress score(format: POINT_100) notes
    startedAt{year month day} completedAt{year month day} media{id idMal type format title{userPreferred}}}}}";
/// More than anybody has. A broken answer can go on for ever.
const CHUNKS: u64 = 100;

/// The list somebody has on AniList. It only gives what anyone can see there, so it needs no password.
pub(super) fn anilist(line: &Line, name: &str) -> R<Found> {
    let mut found = Found { from: "AniList".into(), ..Found::default() };
    let mut seen = HashSet::new();
    let half = || "AniList only gave part of the list, so nothing was brought in. Try again later";
    for chunk in 1..=CHUNKS {
        let ask = json!({ "query": ASK, "variables": { "n": name, "c": chunk } });
        let said: Value = match line.post("/", &ask.to_string()) {
            Ok(raw) => serde_json::from_slice(&raw).map_err(|_| "AniList's answer isn't one Ferry understands")?,
            Err(Fail::Nothing) => return Err(format!("AniList doesn't know “{name}”, or their list is private").into()),
            Err(Fail::Login) => return Err("AniList isn't answering Ferry right now. Try again later".into()),
            Err(e) => return Err(format!("AniList didn't give the list. {e}").into()),
        };
        let both = ["manga", "anime"].map(|kind| &said["data"][kind]);
        if !said["errors"].is_null() || both.iter().any(|all| !all["lists"].is_array()) {
            return Err(half().into());
        }
        let mut more = false;
        for all in both {
            more |= all["hasNextChunk"] == true;
            answered(all, &mut found, &mut seen)?;
        }
        if !more {
            return Ok(found);
        }
    }
    Err(half().into())
}
/// What's in one answer. Something can be in several lists of yours, and then it's here several times.
fn answered(all: &Value, found: &mut Found, seen: &mut HashSet<u64>) -> R<()> {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    for one in list(&all["lists"]).iter().flat_map(|one| list(&one["entries"])) {
        let media = &one["media"];
        let (title, id) = (media["title"]["userPreferred"].as_str().unwrap_or("").trim(), media["id"].as_u64());
        let Some(id) = id.filter(|_| !title.is_empty()) else {
            found.leave(title, "It has no title or no number there".into())?;
            continue;
        };
        if !seen.insert(id) {
            continue;
        }
        let manga = media["type"] == "MANGA";
        let their = media["idMal"].as_u64().map(|n| format!("mal/{}:{n}", if manga { "manga" } else { "anime" }));
        let when = |name: &str| {
            let [y, m, d] = ["year", "month", "day"].map(|part| one[name][part].as_u64().unwrap_or(0));
            date(y, m, d)
        };
        found.push(Row {
            title: title.into(),
            kind: match (manga, media["format"].as_str()) {
                (true, Some("NOVEL")) => "book",
                (true, _) => "comic",
                (false, Some("MOVIE")) => "film",
                (false, _) => "show",
            }
            .into(),
            links: [Some(format!("anilist:{id}")), their].into_iter().flatten().collect(),
            upto: one["progress"].as_u64().filter(|n| *n > 0).map(|n| n.to_string()).unwrap_or_default(),
            state: state(one["status"].as_str().unwrap_or("")).into(),
            began: when("startedAt"),
            ended: when("completedAt"),
            score: super::row::score(one["score"].as_f64().unwrap_or_default(), 100.0),
            scored: one["score"].as_f64().is_some_and(|n| n > 0.0),
            partial: false,
            noted: one["notes"].as_str().is_some_and(|note| !note.trim().is_empty()),
        })?;
    }
    Ok(())
}
