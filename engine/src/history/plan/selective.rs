//! A backup can suggest several connections. Only the reader chooses by title.
//! The ordinary import and this review share validation and field precedence.
use super::{Did, Entry, Id, One, Plan, Row, by_link, checked, plain};
use crate::{R, answers::hex, shelf::receipts::Item};
use ferry_core::Print;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::history) struct Review {
    pub(in crate::history) rows: Vec<Value>,
    pub(in crate::history) next: usize,
    pub(in crate::history) items: Vec<Item>,
    pub(in crate::history) skipped: usize,
    pub(in crate::history) uncertain: usize,
}

fn choice(one: &One) -> Value {
    json!({"id":hex(&one.id),"title":one.is("title"),"state":one.is("state"),"upto":one.is("upto")})
}

impl Plan {
    pub(super) fn reviewed(
        &mut self,
        row: &Row,
        code: Id,
        original: Option<Id>,
        picked: Option<&str>,
        choices: Option<&mut Vec<Value>>,
    ) -> R<&'static str> {
        let mut linked: BTreeSet<_> = row
            .links
            .iter()
            .flat_map(|link| [&self.here, &self.off].into_iter().filter_map(|all| all.link.get(link).copied()))
            .collect();
        if picked == Some("skip") {
            return Ok("skip");
        }
        // Restoring a Ferry export preserves the entry identifier, even without tracker links.
        linked.extend(original.and_then(|id| self.ids.get(&id).copied()));
        if row.links.is_empty() && original.is_none() {
            linked.extend(self.ids.get(&code).copied());
        }
        if linked.len() > 1 {
            // A source claims links that would join unrelated entries. Never attach one to the other.
            return Ok("conflict");
        }
        let name = (row.kind.clone(), plain(&row.title));
        let mut target = linked.first().copied();
        if target.is_none() {
            let possible = self
                .here
                .name
                .get(&name)
                .into_iter()
                .flatten()
                .copied()
                .filter(|&n| !self.all[n].apart(&row.links))
                .take(51)
                .collect::<Vec<_>>();
            // Too many plausible matches to present safely. Never make a choice from a truncated list.
            if possible.len() > 50 {
                return Ok("conflict");
            }
            let removed =
                self.off.name.get(&name).is_some_and(|off| off.iter().any(|&n| !self.all[n].apart(&row.links)));
            if removed || !possible.is_empty() {
                if let Some(choices) = choices {
                    choices.extend(possible.iter().map(|&n| choice(&self.all[n])));
                }
                match picked {
                    None => return Ok("choose"),
                    Some("new") => {}
                    Some(id) => {
                        target = possible.iter().copied().find(|&n| hex(&self.all[n].id) == id);
                        if target.is_none() {
                            return Err("That match changed. Review the backup again".into());
                        }
                    }
                }
            } else if picked.is_some() {
                return Err("The available matches changed. Review the backup again".into());
            }
        } else if picked.is_some() {
            return Err("That title already has a source match. Review the backup again".into());
        }
        if let Some(n) = target {
            let before = &self.all[n];
            if before.did == Did::Removed {
                self.seen.insert(n);
                return Ok("removed");
            }
            let (was, state) = (before.is("upto").to_owned(), before.is("state").to_owned());
            let prior = before.says.len();
            self.update(n, row);
            let after = &self.all[n];
            return Ok(if was != after.is("upto") || state != after.is("state") {
                "more"
            } else if prior != after.says.len() {
                "filled"
            } else {
                "same"
            });
        }
        let mut id = original.unwrap_or_else(|| row.links.first().map_or(code, |link| by_link(link)));
        if self.ids.contains_key(&id) {
            // The reader withdrew that tracker link. Leave their existing entry alone.
            id = code;
            if self.ids.contains_key(&id) {
                return Err("A source match changed. Review the list and skip that row".into());
            }
        }
        self.fresh(id, row);
        Ok("new")
    }
}

pub(in crate::history) fn select(
    entries: &[Entry],
    rows: Vec<Row>,
    source: Print,
    mut picks: BTreeMap<String, String>,
    page: std::ops::Range<usize>,
) -> R<Review> {
    let mut plan = Plan::new(entries);
    let next = if page.end < rows.len() { page.end } else { 0 };
    let mut review = Review { next, rows: vec![], items: vec![], skipped: 0, uncertain: 0 };
    for (i, row) in rows.into_iter().enumerate() {
        let id = Print::of(format!("{source}/{i}").as_bytes()).to_string();
        let picked = picks.remove(&id);
        let mut choices = vec![];
        let Ok((mut row, _)) = checked(row) else {
            review.skipped += 1;
            if page.contains(&i) {
                review.rows.push(json!({"id":id,"title":"Untitled","state":"","upto":"","change":"skip","choices":[]}));
            }
            continue;
        };
        // A reader's internal source path can contain a private query. Only keep an opaque identifier.
        for link in &mut row.links {
            if link.starts_with("mihon/") && !plan.here.link.contains_key(link) && !plan.off.link.contains_key(link) {
                let (provider, _) = link.split_once(':').ok_or("Missing source identifier")?;
                *link = format!("{provider}:{}", Print::of(link.as_bytes()));
            }
        }
        let code = by_link(&format!("mihon-row:{id}"));
        let change = plan.reviewed(&row, code, None, picked.as_deref(), page.contains(&i).then_some(&mut choices))?;
        let change = if change == "conflict" { "choose" } else { change };
        review.skipped += usize::from(matches!(change, "removed" | "skip" | "same"));
        review.uncertain += usize::from(change == "choose");
        if page.contains(&i) {
            review.rows.push(
                json!({"id":id,"title":row.title,"state":row.state,"upto":row.upto,"change":change,"choices":choices}),
            );
        }
    }
    if !picks.is_empty() {
        return Err("The backup changed. Review it again".into());
    }
    let original = entries.iter().map(|e| (e.id, e)).collect::<BTreeMap<_, _>>();
    for one in plan.done().into_iter().filter(|one| !one.says.is_empty()) {
        review.items.push(Item::new(one.id, original.get(&one.id).copied(), one.says));
    }
    Ok(review)
}
