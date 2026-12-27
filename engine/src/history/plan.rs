//! What a list would change, before anything is.
use super::row::{Row, onward, rank};
use crate::{
    R,
    entry::{date, kind, link, state, title, upto},
    find::plain,
    shelf::{Entry, Id, LISTS, Says, by_link, spot},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Write,
};

pub(super) mod selective;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Did {
    New,
    /// It was here, and the list is further along.
    More,
    /// It was here, and the list has a link or a day that it didn't.
    Filled,
    Same,
    /// You removed it, so it stays removed.
    Removed,
}
/// Something you remember, with what the list adds.
pub(super) struct One {
    pub(super) id: Id,
    pub(super) did: Did,
    /// What to say, and when to say it was said.
    pub(super) says: Vec<(Says, i64)>,
    links: BTreeSet<String>,
    places: BTreeSet<i64>,
    told: BTreeMap<&'static str, (Option<i64>, String)>,
}
impl One {
    fn is(&self, what: &str) -> &str {
        self.told.get(what).map_or("", |(_, value)| value)
    }
    /// A list is old news, so nothing it says may beat what you did on a device that isn't here to ask. Each thing is said just
    /// after what it changes, or else at the beginning of time, and between two lists the furthest one is the latest.
    fn say(&mut self, what: &'static str, value: String, far: i64) {
        let old = self.told.get(what).and_then(|(at, _)| *at);
        let at = old.map_or(far, |at| far.max(at + 1));
        self.says.retain(|((old, ..), _)| *old != what);
        self.says.push(((what, 0, value.clone()), at));
        self.told.insert(what, (old, value));
    }
    fn link(&mut self, link: String) {
        // It has one number at each place. Yours stays, and so does taking it back.
        if self.places.insert(spot(&link)) {
            self.says.push((("link", spot(&link), link.clone()), FIRST));
            self.links.insert(link);
        }
    }
    /// Known at the same place by another number, or you said it isn't that one, so it's something else.
    fn apart(&self, links: &[String]) -> bool {
        links.iter().any(|link| self.places.contains(&spot(link)))
            && !links.iter().any(|link| self.links.contains(link))
    }
    /// You said this yourself, or took it back.
    fn myself(&self, what: &str) -> bool {
        self.told.get(what).is_some_and(|(at, _)| at.is_some_and(|at| at >= LISTS))
    }
    /// Takes what the list knows and this doesn't.
    fn learn(&mut self, row: &Row) {
        let before = self.says.len();
        let n = |text: &str| text.parse::<f64>().unwrap_or(0.0);
        let (mine, theirs) = (n(self.is("upto")), n(&row.upto));
        // Before there was a word for it, a day you finished said it.
        let (was, by) = if self.is("state").is_empty() && !self.is("ended").is_empty() {
            ("finished", "ended")
        } else {
            (self.is("state"), "state")
        };
        // What you took back stays that way.
        let taken = |what: &str| self.is(what).is_empty() && self.myself(what);
        let [no_state, no_upto, no_began, no_ended] = ["state", "upto", "began", "ended"].map(taken);
        // Valid chapters have at most three decimals. Truncation would give 1 and 1.001 the same clock.
        let far = (theirs * 1000.0).round() as i64;
        // An unchanged list state still needs the new chapter's clock when devices compare their lists.
        let refresh = !no_upto
            && theirs > mine
            && !row.state.is_empty()
            && self.is("state") == row.state
            && !self.myself("state");
        if !no_state && (refresh || onward((was, mine, self.myself(by)), (&row.state, theirs))) {
            self.say("state", row.state.clone(), FIRST + 8 * far + rank(&row.state));
        }
        if !no_upto && theirs > mine {
            self.say("upto", row.upto.clone(), FIRST + far);
        }
        let on = self.says.len() > before;
        if self.is("score").is_empty() && !self.myself("score") && super::row::valid_score(&row.score) {
            self.say("score", row.score.clone(), FIRST);
        }
        row.links.iter().for_each(|link| self.link(link.clone()));
        for (what, day, no) in [("began", &row.began, no_began), ("ended", &row.ended, no_ended)] {
            if self.is(what).is_empty() && !day.is_empty() && !no {
                self.say(what, day.clone(), FIRST);
            }
        }
        self.did = match self.did {
            Did::Same | Did::Filled if on => Did::More,
            Did::Same if self.says.len() > before => Did::Filled,
            did => did,
        };
    }
    pub(super) fn text(&self) -> String {
        let mut text = self.is("title").to_string();
        for (what, says) in [("state", ""), ("upto", "up to "), ("ended", "ended "), ("score", "score ")] {
            let value = self.is(what);
            if !value.is_empty() {
                let _ = write!(text, ", {says}{value}");
            }
        }
        text
    }
    pub(super) fn row(&self) -> Value {
        let some = |what: &str| Some(self.is(what)).filter(|text| !text.is_empty());
        json!({
            "title": self.is("title"), "kind": self.is("entry"), "new": self.did == Did::New, "state": some("state"),
            "score": some("score"), "upto": some("upto"), "began": some("began"), "ended": some("ended"), "links": self.links
        })
    }
}
/// When something was said that nobody knows the time of.
pub(super) const FIRST: i64 = 1;

/// Every list is held to the same rules, whoever read it. A line needs a name and a kind. Any other part that isn't written
/// right is left out, and this says if one was.
fn checked(row: Row) -> R<(Row, bool)> {
    let (title, kind, all) = (title(&row.title), kind(&row.kind)?, row.links.len());
    if title.is_empty() {
        return Err("It has no title".into());
    }
    let links: Vec<_> = row.links.iter().filter_map(|one| link(one).ok()).collect();
    let mut bad = row.partial || links.len() < all || (row.scored && !super::row::valid_score(&row.score));
    let mut part = |read: R<String>| {
        read.unwrap_or_else(|_| {
            bad = true;
            String::new()
        })
    };
    let (upto, state, began, ended) =
        (part(upto(&row.upto)), part(state(&row.state)), part(date(&row.began)), part(date(&row.ended)));
    let links = links.into_iter().filter(|link| !link.ends_with(':')).collect();
    Ok((Row { title, kind, links, upto, state, began, ended, ..row }, bad))
}
/// What's known by a link, a name or a number: what's there, and what you removed.
#[derive(Default)]
struct Known {
    link: HashMap<String, usize>,
    name: HashMap<(String, String), Vec<usize>>,
}
pub(super) struct Plan {
    picks: BTreeMap<String, String>,
    pub(super) review: Vec<Value>,
    pub(super) uncertain: usize,
    limit: usize,
    all: Vec<One>,
    here: Known,
    off: Known,
    ids: HashMap<Id, usize>,
    /// Which ones the list has.
    seen: BTreeSet<usize>,
    /// How many lines came without a part that wasn't written right.
    pub(super) parts: usize,
}
impl Plan {
    pub(super) fn new(all: &[Entry]) -> Plan {
        let mut plan = Plan {
            picks: BTreeMap::new(),
            review: vec![],
            uncertain: 0,
            limit: 0,
            all: vec![],
            here: Known::default(),
            off: Known::default(),
            ids: HashMap::new(),
            seen: BTreeSet::new(),
            parts: 0,
        };
        for entry in all {
            let told = ["title", "entry", "score", "upto", "state", "began", "ended"]
                .map(|what| (what, (entry.when(what), entry.told(what).to_string())));
            let one = One {
                id: entry.id,
                did: if entry.off { Did::Removed } else { Did::Same },
                says: vec![],
                links: entry.links.clone(),
                places: entry.places.clone(),
                told: told.into_iter().collect(),
            };
            plan.put(one, &entry.every);
        }
        plan
    }
    pub(super) fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
    fn put(&mut self, one: One, every: &[Id]) -> usize {
        let n = self.all.len();
        let known = if one.did == Did::Removed { &mut self.off } else { &mut self.here };
        known.link.extend(one.links.iter().map(|link| (link.clone(), n)));
        known.name.entry((one.is("entry").into(), plain(one.is("title")))).or_default().push(n);
        self.ids.extend(every.iter().map(|id| (*id, n)));
        self.all.push(one);
        n
    }
    pub(super) fn resolving(mut self, picks: Option<&str>, limit: usize) -> R<Self> {
        self.picks =
            serde_json::from_str(picks.unwrap_or("{}")).map_err(|_| "Expected a JSON object of row choices")?;
        self.limit = limit;
        Ok(self)
    }
    pub(super) fn answers(&mut self) -> R<Vec<Value>> {
        if !self.picks.is_empty() {
            return Err("The list changed. Review it again".into());
        }
        Ok(std::mem::take(&mut self.review))
    }
    pub(super) fn add(
        &mut self,
        row: Row,
        odd: &mut Vec<(String, String)>,
        source: &str,
        index: usize,
        original: Option<Id>,
    ) -> R<()> {
        let called = title(&row.title);
        let row = match checked(row) {
            Ok((row, bad)) => {
                self.parts += usize::from(bad);
                row
            }
            Err(e) => {
                odd.push((if called.is_empty() { "Something without a name".into() } else { called }, e.to_string()));
                return Ok(());
            }
        };
        // A replay of the same unlinked row is safe. A changed row sharing its title is a suggestion only.
        let key = ferry_core::Print::of(&serde_json::to_vec(&(source, index, original, &row))?).to_string();
        // Older lists used the plain title alone to mint an entry number. It is not an independent match.
        let original = original.filter(|id| *id != by_link(&format!("name:{}/{}", row.kind, plain(&row.title))));
        let picked = self.picks.remove(&key);
        let mut choices = vec![];
        let show = self.review.len() < self.limit;
        let id = by_link(&format!("list-row:{key}"));
        let change = self.reviewed(&row, id, original, picked.as_deref(), show.then_some(&mut choices))?;
        if matches!(change, "choose" | "conflict") {
            self.uncertain += 1;
            if show {
                self.review.push(json!({"id":key,"title":row.title,"state":row.state,"upto":row.upto,"choices":choices,"separate":change == "choose"}));
            }
        }
        Ok(())
    }
    fn update(&mut self, n: usize, row: &Row) {
        self.seen.insert(n);
        let Some(one) = self.all.get_mut(n).filter(|one| one.did != Did::Removed) else { return };
        one.learn(row);
        self.here.link.extend(one.links.iter().map(|link| (link.clone(), n)));
    }
    fn fresh(&mut self, id: Id, row: &Row) {
        let (links, places) = (BTreeSet::new(), BTreeSet::new());
        let mut one = One { id, did: Did::New, says: vec![], links, places, told: BTreeMap::new() };
        one.say("entry", row.kind.clone(), FIRST);
        one.say("title", row.title.clone(), FIRST);
        one.learn(row);
        let n = self.put(one, &[id]);
        self.seen.insert(n);
    }
    /// Entries seen in the list, existing ones in plan order followed by additions.
    pub(super) fn done(self) -> Vec<One> {
        let seen = self.seen;
        self.all.into_iter().enumerate().filter(|(n, _)| seen.contains(n)).map(|(_, one)| one).collect()
    }
}
