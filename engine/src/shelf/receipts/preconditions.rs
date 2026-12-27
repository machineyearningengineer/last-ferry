//! A pending edit depends on its target, its source links and, for a new entry,
//! the same possible title matches the reader saw. Other history can change.
use super::{Entry, Id, Item, R};
use crate::find::plain;
use ferry_core::Print;
use std::collections::BTreeMap;

// Older writers compare this field to a whole-history fingerprint, so they refuse
// to resume a newer operation. Their own receipts still use the original check.
pub(super) const VERSION: &str = "item-v1";

#[derive(Default)]
pub(super) struct Index<'a> {
    ids: BTreeMap<Id, &'a Entry>,
    names: BTreeMap<(&'a str, String), Vec<&'a Entry>>,
    links: BTreeMap<&'a str, Vec<Id>>,
}
impl<'a> Index<'a> {
    pub(super) fn new(entries: &'a [Entry]) -> Self {
        let mut index = Self::default();
        for entry in entries {
            for id in &entry.every {
                index.ids.insert(*id, entry);
            }
            for link in &entry.links {
                index.links.entry(link).or_default().push(entry.id);
            }
            let key = (entry.told("entry"), plain(entry.told("title")));
            index.names.entry(key).or_default().push(entry);
        }
        index
    }

    pub(super) fn fingerprint(&self, item: &Item) -> R<String> {
        let current = self.ids.get(&item.id);
        let links = item.edits.iter().filter(|e| e.what == "link").collect::<Vec<_>>();
        let owners = links.iter().map(|e| self.links.get(e.value.as_str())).collect::<Vec<_>>();
        let mut choices = Vec::new();
        if item.group.is_empty() {
            let field = |what| item.edits.iter().find(|e| e.what == what).map_or("", |e| e.value.as_str());
            let key = (field("entry"), plain(field("title")));
            for candidate in self.names.get(&key).into_iter().flatten() {
                // Another identifier at a known provider rules out a title-only match.
                if !links.iter().any(|e| candidate.places.contains(&e.spot)) {
                    choices.push((candidate.id, candidate.off));
                }
            }
        }
        Ok(Print::of(&serde_json::to_vec(&(current, owners, choices))?).to_string())
    }
}
