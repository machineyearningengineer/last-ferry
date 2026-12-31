//! The one kind of file that a list goes in and out by. Anybody's app can write one with `things` in it, and that's enough:
//! `spec/list.schema.json`. The one `export` writes also has `facts`, which is all of it exactly as your devices tell each other,
//! and then `import` goes by those.
use super::{
    plan::{FIRST, Plan},
    row::{Found, Row},
};
use crate::{
    R,
    answers::{hex, unhex},
    entry::{date, kind, link, state, title, upto},
    shelf::{Fact, Shelf, entries_in, liked, piles, spot},
    view,
};
use serde::{
    Deserialize, Deserializer,
    de::{SeqAccess, Visitor},
};
use serde_json::{Value, json, value::RawValue};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt,
};

/// What can go in and out this way. A file can come from anybody, so it can't remove a comic or open one that's private, and
/// it says nothing about your devices.
const PARTS: [&str; 19] = [
    "place", "done", "mark", "star", "fixed", "entry", "title", "state", "upto", "began", "ended", "off", "link",
    "joined", "is", "score", "jot", "jotted", "kept-in",
];
fn goes(fact: &Fact) -> bool {
    let private = fact.what == "private" && fact.spot != 0 && ["1", "name", "chapter"].contains(&fact.value.as_str());
    private
        || fact.what == view::WHAT
        || [&PARTS[..], &liked::WHAT, &piles::WHAT].iter().any(|all| all.contains(&fact.what.as_str()))
}

/// The file, how many chapters you opened and how many things you remember.
pub(super) fn write(shelf: &Shelf) -> R<(Vec<u8>, usize, usize)> {
    let mut things = vec![];
    for one in shelf.entries()?.iter().filter(|one| !one.off) {
        let some = |what: &str| Some(one.told(what)).filter(|text| !text.is_empty());
        let mut thing = json!({
            "title": one.told("title"), "kind": one.told("entry"), "state": some("state"), "upto": some("upto"),
            "score": one.told("score").strip_suffix("/100").and_then(|n| n.parse::<f64>().ok()),
            "began": some("began"), "ended": some("ended"), "links": one.links
        });
        if let Some(fields) = thing.as_object_mut() {
            fields.retain(|_, value| !value.is_null());
        }
        things.push(thing);
    }
    let read = shelf.begun()?;
    let read: Vec<Value> = read
        .iter()
        .map(|one| json!({ "series": one.series, "title": one.title, "page": one.at.page, "pages": one.pages, "finished": one.at.done }))
        .collect();
    let facts: Vec<Value> = shelf
        .facts()?
        .iter()
        .filter(|fact| goes(fact))
        .map(|f| json!([hex(&f.about), f.what, f.spot, f.value, f.at]))
        .collect();
    let (n, kept) = (read.len(), things.len());
    let all = json!({ "ferry": "list", "version": 1, "from": "Ferry", "things": things, "read": read, "facts": facts });
    Ok((serde_json::to_vec(&all)?, n, kept))
}
/// What a list like this one says: everything, if Ferry wrote it, or only what you read, if another app did.
pub(super) enum Says {
    All(Vec<Fact>),
    Read(Found),
}
#[derive(Deserialize)]
struct Mark {
    ferry: String,
    version: u64,
}
#[derive(Deserialize)]
struct List {
    from: Option<String>,
    things: Option<Each<Found>>,
    facts: Option<Each<Vec<Fact>>>,
}
/// Something that takes a long list one line at a time, so a file of nothing but brackets can't fill the memory.
trait Takes: Default {
    fn take(&mut self, line: &RawValue) -> R<()>;
}
struct Each<T>(T);
impl<'de, T: Takes> Deserialize<'de> for Each<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Lines<T>(T);
        impl<'de, T: Takes> Visitor<'de> for Lines<T> {
            type Value = Each<T>;
            fn expecting(&self, to: &mut fmt::Formatter) -> fmt::Result {
                to.write_str("a list")
            }
            fn visit_seq<A: SeqAccess<'de>>(mut self, mut all: A) -> Result<Each<T>, A::Error> {
                while let Some(line) = all.next_element::<&RawValue>()? {
                    self.0.take(line).map_err(serde::de::Error::custom)?;
                }
                Ok(Each(self.0))
            }
        }
        from.deserialize_seq(Lines(T::default()))
    }
}
/// The longest a line can be.
const LINE: usize = 1 << 16;
impl Takes for Found {
    fn take(&mut self, line: &RawValue) -> R<()> {
        if line.get().len() > LINE {
            return self.leave("", "It's too long".into());
        }
        match serde_json::from_str::<Thing>(line.get()) {
            Ok(one) => self.push(one.row()),
            Err(e) => {
                let one: Value = serde_json::from_str(line.get())?;
                self.leave(one["title"].as_str().unwrap_or(""), e.to_string())
            }
        }
    }
}
impl Takes for Vec<Fact> {
    fn take(&mut self, line: &RawValue) -> R<()> {
        let (about, what, spot, value, at) = serde_json::from_str(line.get())?;
        let about: String = about;
        let fact = Fact { about: unhex(&about).ok_or("a fact is about something in hex")?, what, spot, value, at };
        if goes(&fact) && fact.fits() {
            self.push(fact);
        }
        if self.len() > 1_000_000 { Err("it has more in it than anybody could do".into()) } else { Ok(()) }
    }
}
/// One of `things`. What it doesn't say can be left out or empty, and whatever else is in it doesn't matter.
#[derive(Default, Deserialize)]
#[serde(default, expecting = "It isn't written the way a list is")]
struct Thing {
    title: String,
    kind: String,
    links: Value,
    state: Value,
    upto: Value,
    began: Value,
    ended: Value,
    score: Value,
    note: Value,
}
impl Thing {
    fn row(self) -> Row {
        // Older Ferry exports used null for absent fields. A wrong type costs only that field.
        let mut partial = false;
        let links = match self.links {
            Value::Null => vec![],
            Value::Array(items) => items
                .into_iter()
                .filter_map(|item| {
                    if let Value::String(link) = item {
                        Some(link)
                    } else {
                        partial = true;
                        None
                    }
                })
                .collect(),
            _ => {
                partial = true;
                vec![]
            }
        };
        let score = self.score.as_f64().unwrap_or_default();
        partial |= !self.score.is_null() && (!self.score.is_number() || score < 0.0);
        let mut text = |field| match field {
            Value::String(value) => value,
            Value::Null => String::new(),
            _ => {
                partial = true;
                String::new()
            }
        };
        Row {
            title: self.title,
            kind: self.kind,
            links,
            state: text(self.state),
            // 43 and "43" are the same chapter.
            upto: match self.upto {
                Value::Number(n) => format!("{:.3}", n.as_f64().unwrap_or(-1.0)),
                other => text(other),
            },
            began: text(self.began),
            ended: text(self.ended),
            score: super::row::score(score, 100.0),
            scored: score > 0.0,
            noted: !text(self.note).trim().is_empty(),
            partial,
        }
    }
}
/// Nothing, if it's something else.
pub(super) fn read(raw: &[u8]) -> R<Option<Says>> {
    if raw.trim_ascii_start().first() != Some(&b'{') {
        return Ok(None);
    }
    // Whoever wrote it wants to know which line is wrong.
    let wrong = |e| format!("That list isn't written right: {e}");
    let mark: Mark = match serde_json::from_slice(raw) {
        Err(e) if e.is_data() => return Ok(None),
        // A Mihon manga field starts with a newline byte, followed by '{' for a 123-byte payload.
        Err(e) => match super::mihon::read(raw) {
            Ok(Some(found)) => return Ok(Some(Says::Read(found))),
            _ => return Err(wrong(e).into()),
        },
        Ok(mark) => mark,
    };
    if mark.ferry != "list" {
        return Ok(None);
    }
    if mark.version != 1 {
        return Err("A newer Ferry wrote that file. Update this one first".into());
    }
    let list: List = serde_json::from_slice(raw).map_err(wrong)?;
    if let Some(Each(facts)) = list.facts.filter(|all| !all.0.is_empty()) {
        return Ok(Some(Says::All(facts)));
    }
    let Each(mut found) = list.things.ok_or("That list has no `things` in it")?;
    found.from =
        Some(title(list.from.as_deref().unwrap_or(""))).filter(|from| !from.is_empty()).unwrap_or("another app".into());
    Ok(Some(Says::Read(found)))
}

/// What a thing you remember is told in.
const THING: [&str; 10] = ["score", "entry", "title", "state", "upto", "began", "ended", "off", "link", "joined"];
/// Whether one of those is written the way it should be.
fn sound(fact: &Fact) -> bool {
    let read = |read: fn(&str) -> R<String>| read(&fact.value).is_ok_and(|value| value == fact.value);
    match fact.what.as_str() {
        "entry" => read(kind),
        "state" => read(state),
        "score" => super::row::valid_score(&fact.value),
        "upto" => read(upto),
        "began" | "ended" => read(date),
        "link" => fact.value.is_empty() || (read(link) && spot(&fact.value) == fact.spot),
        _ => true,
    }
}

/// What a file of ours would add. It can be old, or somebody else's, so it never takes anything away. If nothing's remembered
/// here, what it remembers goes in as it is. Otherwise that's a list like any other, and goes through the plan. The rest counts
/// if it's news here and moves you on.
pub(super) fn sort(shelf: &Shelf, all: Vec<Fact>, plan: &mut Plan, odd: &mut Vec<(String, String)>) -> R<Vec<Fact>> {
    let bare = plan.is_empty();
    if !bare {
        for one in entries_in(&all).iter().filter(|one| !one.off) {
            let told = |what: &str| one.told(what).to_string();
            let row = Row {
                title: told("title"),
                kind: told("entry"),
                links: one.links.iter().cloned().collect(),
                score: told("score"),
                upto: told("upto"),
                state: told("state"),
                began: told("began"),
                ended: told("ended"),
                ..Row::default()
            };
            plan.add(row, odd, "Ferry", 0, Some(one.id))?;
        }
    }
    let (now, have) = (shelf.tick()?, shelf.facts()?);
    let here: HashMap<_, _> = have.iter().map(|f| ((&f.about, &f.what, f.spot), f)).collect();
    // A clock that was ahead can't make an old line win for ever. In which order they came is all that's left of those times.
    let ahead: BTreeSet<i64> = all.iter().map(|fact| fact.at).filter(|at| *at > now).collect();
    let ahead: HashMap<i64, i64> = ahead.into_iter().zip(FIRST..).collect();
    let mut out = BTreeMap::new();
    for fact in all {
        let fine = match (here.get(&(&fact.about, &fact.what, fact.spot)), fact.what.as_str()) {
            (_, what) if what == "is" || THING.contains(&what) => bare && sound(&fact),
            (Some(old), _) if fact.at <= old.at || fact.at > now => false,
            (Some(old), "place") => page(&fact) > page(old),
            (Some(old), _) => old.value.is_empty() && !fact.value.is_empty(),
            (None, _) => true,
        };
        if fine {
            let fact = Fact { at: ahead.get(&fact.at).copied().unwrap_or(fact.at), ..fact };
            let (about, what) = (fact.about.clone(), fact.what.clone());
            let old = out.entry((about, what, fact.spot)).or_insert_with(|| fact.clone());
            if (fact.at, &fact.value) > (old.at, &old.value) {
                *old = fact;
            }
        }
    }
    Ok(out.into_values().collect())
}
fn page(fact: &Fact) -> u32 {
    fact.value.parse().unwrap_or(0)
}
