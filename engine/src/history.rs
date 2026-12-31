//! What you read elsewhere, brought in, and everything you did here, written out to keep or to take with you.
//!
//! Bringing in the same list twice changes nothing. An older list never takes back what you did since, and nothing you
//! removed comes back with one.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::{many, most},
    fetch::Line,
    shelf::{Fact, Shelf, receipts::Item},
};
use ferry_core::Print;
use miniz_oxide::inflate::decompress_to_vec_with_limit;
use plan::{Did, One, Plan};
use row::Found;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fmt::Write as _,
    fs::{self, File},
    io::{Read, Write as _},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

mod csv;
mod journey;
mod lists;
pub(crate) use journey::MIHON;
pub(crate) mod lookup;
mod mihon;
mod out;
mod plan;
mod row;
pub(crate) use row::day;
#[cfg(test)]
mod tests;

pub(crate) use row::STATES;

pub(crate) const IMPORT: Action = Action {
    name: "import",
    says: "Bring in what you read elsewhere: a Mihon backup, a MyAnimeList, Goodreads, Letterboxd or CSV export, your list on AniList, or a list that any app or script can write, as `export` does. It brings what you read and how far you were, and no comics",
    needs: &[
        may("file", Kind::Text, "Where the file is"),
        may("headings", Kind::Yes, "Only list the CSV headings and their suggested fields"),
        may(
            "columns",
            Kind::Text,
            r#"CSV fields and their headings as JSON, like {"title":"Book","stars":"My rating"}. An empty heading skips a field"#,
        ),
        may(
            "from",
            Kind::Text,
            "Somewhere to ask instead of a file: `anilist`. It gives the list that anyone can see there",
        ),
        may("name", Kind::Text, "Your name there"),
        may("resolve", Kind::Text, "JSON from review row id to a matching entry id, new or skip"),
        may("try", Kind::Yes, "Only say what it would do"),
        may("most", Kind::Number, "How many to name, up to 500. 50 unless you say otherwise"),
    ],
    does: Does::Changes,
    run: import,
};
pub(crate) const EXPORT: Action = Action {
    name: "export",
    says: "Write down everything you read, marked and remember, in one file that `import` can read. Your comics aren't in it, and neither is anything that lets somebody in",
    needs: &[Need { name: "file", kind: Kind::Text, must: true, says: "Where to put it. Nothing is ever replaced" }],
    does: Does::Changes,
    run: export,
};

/// More than any list, unpacked or not. A damaged file can say it's endless.
const MOST: usize = 128 << 20;
/// Words take several times their own room once they're read.
const WORDS: usize = 64 << 20;

/// What's in a file, unpacked if it was squeezed.
fn open(at: &Path) -> R<Vec<u8>> {
    let long = || format!("{} is too big to be a list of what you read", at.display());
    let (mut raw, file) = (vec![], File::open(at).map_err(|e| format!("I can't open {}: {e}", at.display()))?);
    file.take(MOST as u64 + 1).read_to_end(&mut raw).map_err(|e| format!("I can't read {}: {e}", at.display()))?;
    if raw.len() > MOST {
        return Err(long().into());
    }
    if raw.starts_with(&[0x1f, 0x8b]) {
        unzip(&raw).ok_or_else(|| "That file is damaged, or it's cut short".into())
    } else {
        Ok(raw)
    }
}
/// One gzip file: ten bytes, then whatever its flags say, then what's in it, and at the end a checksum and how long it was.
fn unzip(raw: &[u8]) -> Option<Vec<u8>> {
    let (head, end) = (raw.get(..10)?, raw.len().checked_sub(8)?);
    let (squeezed, flags, mut from) = (head.get(2)? == &8, *head.get(3)?, 10usize);
    if flags & 4 != 0 {
        let long = raw.get(from..from + 2)?;
        from += 2 + usize::from(u16::from_le_bytes(long.try_into().ok()?));
    }
    for flag in [8, 16] {
        if flags & flag != 0 {
            from += raw.get(from..)?.iter().position(|byte| *byte == 0)? + 1;
        }
    }
    from += if flags & 2 != 0 { 2 } else { 0 };
    let all = decompress_to_vec_with_limit(raw.get(from..end)?, MOST).ok()?;
    let sum = u32::from_le_bytes(raw.get(end..end + 4)?.try_into().ok()?);
    (squeezed && crc32fast::hash(&all) == sum).then_some(all)
}
/// What a list from somewhere else says.
fn read(raw: &[u8]) -> R<Found> {
    let words = (raw.len() <= WORDS).then(|| std::str::from_utf8(raw).ok()).flatten();
    // A backup can start with the same letters as one of those, so it only counts if all of it reads as one.
    let list = words.map(|text| text.trim_start_matches('\u{feff}').trim_start()).filter(|text| text.starts_with('<'));
    if let Some(found) = list.map(lists::my_anime_list).transpose()?.flatten() {
        return Ok(found);
    }
    mihon::read(raw)?.ok_or_else(|| {
        "Ferry doesn't know this kind of file. It reads a Mihon backup (.tachibk), what MyAnimeList exports (.xml.gz), a CSV list, and a list any app can write, which is also what `ferry export` writes".into()
    })
}

fn import(a: &Asked) -> R<Answer> {
    let (shelf, only) = (a.shelf()?, a.yes("try"));
    let found = match (a.text("file"), a.text("from")) {
        (Some(file), None) => {
            let file = Path::new(file);
            let raw = open(file)?;
            if a.yes("headings") {
                return csv::headings(&raw, file);
            }
            if let Some(found) = csv::read(&raw, file, a.text("columns"))? {
                return bring(&shelf, found, only, most(a), a.text("resolve"));
            }
            match if raw.len() <= WORDS { out::read(&raw)? } else { None } {
                Some(out::Says::All(all)) => return taken(&shelf, all, only, most(a), a.text("resolve")),
                Some(out::Says::Read(found)) => found,
                None => read(&raw)?,
            }
        }
        (None, Some(from)) => {
            if a.yes("headings") || a.text("columns").is_some() {
                return Err("CSV columns need a file".into());
            }
            if from.trim() != "anilist" {
                return Err("`from` can be anilist. A list from anywhere else comes in a `file`".into());
            }
            let name = a.text("name").map(str::trim).filter(|name| !name.is_empty()).ok_or("Say your `name` there")?;
            lists::anilist(&Line::new(lists::ANILIST, None)?, name)?
        }
        _ => return Err("Say which `file`, or where it's `from` and your `name` there".into()),
    };
    bring(&shelf, found, only, most(a), a.text("resolve"))
}
fn bring(shelf: &Shelf, found: Found, only: bool, most: usize, picks: Option<&str>) -> R<Answer> {
    let Found { from, rows, odd } = found;
    let [scores, notes] = [rows.iter().filter(|row| row.scored).count(), rows.iter().filter(|row| row.noted).count()];
    // Nothing else can change what's remembered between looking at it and adding to it.
    let (change, mut odd) = (shelf.begin()?, odd);
    let mut plan = Plan::new(&shelf.entries()?).resolving(picks, most)?;
    for (i, row) in rows.into_iter().enumerate() {
        plan.add(row, &mut odd, &from, i, None)?;
    }
    let brought = Brought { from, plan, odd, scores, notes, facts: None };
    let answer = brought.say(shelf, only, most)?;
    if !only {
        change.finish()?;
    }
    Ok(answer)
}
/// What `export` wrote goes back in whole where nothing is yet. Where something is, it only adds to it.
fn taken(shelf: &Shelf, all: Vec<Fact>, only: bool, most: usize, picks: Option<&str>) -> R<Answer> {
    let (change, mut odd) = (shelf.begin()?, vec![]);
    let mut plan = Plan::new(&shelf.entries()?).resolving(picks, most)?;
    let facts = out::sort(shelf, all, &mut plan, &mut odd)?;
    shelf.heard(&facts)?;
    let brought = Brought { from: "Ferry".into(), plan, odd, scores: 0, notes: 0, facts: Some(facts) };
    let answer = brought.say(shelf, only, most)?;
    if !only {
        change.finish()?;
    }
    Ok(answer)
}

/// A list that's been read, and what it comes to.
struct Brought {
    from: String,
    plan: Plan,
    odd: Vec<(String, String)>,
    scores: usize,
    notes: usize,
    /// What else it adds, if Ferry wrote it.
    facts: Option<Vec<Fact>>,
}
impl Brought {
    /// Writes it down, and says what that did.
    fn say(self, shelf: &Shelf, only: bool, most: usize) -> R<Answer> {
        let Brought { from, mut plan, odd, scores, notes, facts } = self;
        let (review, uncertain) = (plan.answers()?, plan.uncertain);
        let (parts, done) = (plan.parts, plan.done());
        let count = |did: Did| done.iter().filter(|one| one.did == did).count();
        let [new, more, filled, same, removed] = [Did::New, Did::More, Did::Filled, Did::Same, Did::Removed].map(count);
        let whole = facts.is_some();
        let facts = facts.unwrap_or_default();
        let hides = facts.iter().filter(|fact| fact.what == "private" && fact.value == "1").count();
        // Everything a file of ours changes is one more thing, whatever kind it is.
        let new = if whole { facts.len() + done.iter().map(|one| one.says.len()).sum::<usize>() } else { new };
        let mut text = match (whole, new + more + filled, only) {
            (true, 0, _) => "Everything in that file is here already".into(),
            (true, _, true) => {
                format!("That file would change {}. Leave out --try to do it", many(new as u64, "thing"))
            }
            (true, ..) => format!("Changed {} from that file", many(new as u64, "thing")),
            (_, 0, _) => format!("Nothing new in this list from {from}"),
            (.., true) => format!("This list from {from} would add {new} and move {more} on. Leave out --try to do it"),
            _ => format!("Added {new} from {from}, and moved {more} on"),
        };
        if uncertain > 0 {
            if new + more + filled == 0 {
                text = format!("Review this list from {from}");
            }
            write!(
                text,
                "\n  {uncertain} left out for review. Use --json to see matches and --resolve to choose an entry, new or skip"
            )?;
        }
        let asides = [
            (filled, "here already, and got a link, date or score"),
            (same, "already here"),
            (removed, "left out, because you removed them"),
            (odd.len(), "couldn't be read"),
            (parts, "with a part left out, because it isn't written right"),
            (hides, "of your series kept private, as they were there"),
            (scores, "with a score in the list"),
            (notes, "with a note, which stays where it is"),
        ];
        for (n, says) in asides.iter().filter(|(n, _)| *n > 0) {
            write!(text, "\n  {n} {says}")?;
        }
        let named: Vec<_> = done.iter().filter(|one| matches!(one.did, Did::New | Did::More)).collect();
        for one in named.iter().take(most) {
            write!(text, "\n{} {}", if one.did == Did::New { "+" } else { ">" }, one.text())?;
        }
        if named.len() > most {
            write!(text, "\nand {} more", named.len() - most)?;
        }
        for (title, why) in odd.iter().take(most) {
            write!(text, "\n! {title}: {why}")?;
        }
        let rows: Vec<Value> = named.iter().take(most).map(|one| one.row()).collect();
        let left = odd.len();
        let odd: Vec<Value> = odd.iter().take(most).map(|(title, why)| json!({ "title": title, "why": why })).collect();
        let data = json!({
            "uncertain": uncertain, "review": review, "from": from, "whole": whole, "tried": only, "new": new, "more": if whole { 0 } else { more },
            "filled": if whole { 0 } else { filled }, "same": same, "removed": removed, "left": left, "parts": parts,
            "private": hides, "scores": scores, "notes": notes, "rows": rows, "odd": odd
        });
        if whole {
            for one in done {
                one.says.into_iter().try_for_each(|(says, at)| shelf.note(&one.id, [says], at))?;
                shelf.carry_on([one.id])?;
            }
            shelf.meet_all()?;
        } else if !only {
            record(shelf, &from, done, same + removed)?;
        }
        Ok(Answer::new(data, text))
    }
}

/// Writes down what a list changed, with a receipt, so it can be looked up and undone later.
fn record(shelf: &Shelf, from: &str, done: Vec<One>, skipped: usize) -> R<()> {
    let entries = shelf.entries()?;
    let before: HashMap<_, _> = entries.iter().map(|e| (e.id, e)).collect();
    let changed = done.into_iter().filter(|one| !one.says.is_empty());
    let mut items: Vec<_> = changed.map(|one| Item::new(one.id, before.get(&one.id).copied(), one.says)).collect();
    if items.is_empty() {
        return Ok(());
    }
    let operation = Print::of(&serde_json::to_vec(&(from, shelf.folder(), shelf.history_snapshot()?, &items))?);
    let (operation, all) = (operation.to_string(), items.len());
    let mut job = shelf.start_history(from, &operation, &mut items, skipped)?;
    shelf.advance_history(&operation, &mut job, "resume", all)
}

fn export(a: &Asked) -> R<Answer> {
    let (shelf, at) = (a.shelf()?, Path::new(a.text("file").unwrap_or("")));
    let (all, read, remembered) = out::write(&shelf)?;
    write_new(at, &all)?;
    let text = format!(
        "Wrote {}: {} you opened and {} you remember",
        at.display(),
        many(read as u64, "chapter"),
        many(remembered as u64, "thing")
    );
    Ok(Answer::new(
        json!({ "file": at, "read": read, "remembered": remembered, "print": Print::of(&all).to_string() }),
        text,
    ))
}

/// Save a list without replacing an existing file.
pub(crate) fn write_new(at: &Path, all: &[u8]) -> R<()> {
    let taken = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::AlreadyExists => format!("There's something at {} already", at.display()),
        _ => format!("I can't write {}: {e}", at.display()),
    };
    let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(at).map_err(taken)?;
    // Half a file would look like all of it.
    if let Err(e) = file.write_all(all).and_then(|()| file.sync_all()) {
        let _ = fs::remove_file(at);
        return Err(taken(e).into());
    }
    Ok(())
}
