//! The menu, typed search and saved views use the same language. Each choice gives the query a press would make.
use super::{Asks, Filter, Key, Shelf, quote};
use crate::R;
use serde_json::{Value, json};

const SHOW: usize = 40;

impl Asks {
    fn has(&self, key: Key, value: &str, not: bool) -> bool {
        self.all.iter().any(|f| f.key == key && f.not == not && f.any.iter().any(|v| v.eq_ignore_ascii_case(value)))
    }

    // Tags narrow the results together. A choice of languages or translators means any of them.
    // Toggling the other way moves that one value, leaving the rest of a typed group alone.
    fn toggle(&self, key: Key, value: &str, not: bool) -> String {
        let mut add = !self.has(key, value, not);
        let mut words = vec![];
        for f in &self.all {
            let mut part = f.clone();
            if part.key == key {
                part.any.retain(|v| !v.eq_ignore_ascii_case(value));
                if add && !not && !part.not && key != Key::Tag {
                    part.any.push(value.into());
                    add = false;
                }
            }
            if !part.any.is_empty() {
                words.push(part.text());
            }
        }
        if add {
            words.push(Filter { key, not, any: vec![value.into()] }.text());
        }
        if !self.words.is_empty() {
            words.push(self.words.clone());
        }
        words.join(" ")
    }
    fn menu(&self, key: Key, available: impl Iterator<Item = String>) -> Vec<Value> {
        let current = self.all.iter().filter(|f| f.key == key).flat_map(|f| f.any.iter().cloned());
        let mut seen = std::collections::BTreeSet::new();
        current
            .chain(available)
            .filter(|s| !s.contains(quote) && seen.insert(s.to_ascii_lowercase()))
            .take(SHOW)
            .map(|value| {
                let text = Filter { key, not: false, any: vec![value.clone()] }.text();
                json!({"value":value,"text":text,"on":self.has(key,&value,false),"off":self.has(key,&value,true),
                    "include":self.toggle(key,&value,false),"exclude":self.toggle(key,&value,true)})
            })
            .collect()
    }
}

impl Shelf {
    /// The most common values on this shelf. Already chosen ones always stay within reach.
    pub(crate) fn offers(&self, asks: &Asks) -> R<Value> {
        let available = |column: &str| -> R<Vec<String>> {
            let sql = format!("select min({column}), count(*) from work where {column} > '' group by {column}");
            let mut all = self.db.all(&sql, [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
            all.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            Ok(all.into_iter().map(|(name, _)| name).collect())
        };
        let languages = asks.menu(Key::Lang, available("lang")?.into_iter());
        let translators = asks.menu(Key::Translator, available("maker collate nocase")?.into_iter());
        let tags = asks.menu(Key::Tag, self.tags()?.into_iter().map(|(name, _)| name));
        Ok(json!({"languages":languages,"translators":translators,"tags":tags}))
    }
}
