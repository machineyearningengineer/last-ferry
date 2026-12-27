//! A private search across a reader's explicit list of trusted catalogues.
use super::*;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

/// A later shelf may have a direct match. Discard provisional guesses then, even
/// if they already filled the page. Never reopen a shelf or keep all its items.
pub(super) struct Filter {
    asked: String,
    direct: bool,
}
impl Filter {
    pub(super) fn new(a: &Asked) -> Self {
        Self { asked: find::query(a.text("words").unwrap_or_default()), direct: false }
    }

    pub(super) fn answer(&self, mut data: Value, mut text: String, total: usize) -> Answer {
        if !self.asked.is_empty() && !self.direct && total > 0 {
            data["guess"] = json!(true);
            text.insert_str(0, "Showing nearby spellings.\n");
        }
        Answer::new(data, text)
    }

    pub(super) fn accepts(&mut self, fields: [&Option<String>; 3], reset: impl FnOnce()) -> bool {
        let asked = &self.asked;
        if asked.is_empty() {
            return true;
        }
        let mut guess = false;
        for shown in fields.into_iter().flatten() {
            let folded = find::fold(shown);
            if find::fit(asked, &folded).or_else(|| find::reading(asked, shown)).is_some() {
                if !self.direct {
                    self.direct = true;
                    reset();
                }
                return true;
            }
            if !self.direct && !guess {
                guess = find::guess(asked, &folded, shown).is_some();
            }
        }
        guess
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    by: PublicKey,
    path: PathBuf,
    expect: Option<Print>,
}

pub(super) fn together(a: &Asked, key: PublicKey, path: PathBuf, expected: Option<Print>, file: &Path) -> R<Answer> {
    let extra: Vec<Source> = serde_json::from_slice(&limited(file, 128 * 1024)?)?;
    if extra.is_empty() || extra.len() > 31 {
        return Err("List between 1 and 31 other catalogues".into());
    }
    let mut sources = vec![Source { by: key, path, expect: expected }];
    let mut keys = HashSet::from([key]);
    for mut entry in extra {
        if !keys.insert(entry.by) {
            return Err("Use each shelf key only once".into());
        }
        if entry.path.as_os_str().is_empty() {
            return Err("Choose a catalogue folder".into());
        }
        let dir = file.parent().unwrap_or(Path::new(".")).join(entry.path);
        entry.path = destination(a, dir.to_str().ok_or("Expected a folder name")?, false)?;
        sources.push(entry);
    }
    let mut filter = Filter::new(a);
    let skip = usize::try_from(a.number("skip").unwrap_or_default()).unwrap_or(usize::MAX);
    let limit = most(a);
    let mut page: Vec<Value> = vec![];
    let mut seen: HashMap<Print, usize> = HashMap::new();
    let mut text = String::new();
    let mut notices = BTreeMap::new();
    let mut lists = vec![];
    // Keep only one complete shelf in memory. The index maps a release to its position on this page.
    for Source { by, path, expect } in sources {
        let c = local(by, &path, expect, false, None)?;
        lists.push(json!({"by":by,"list":c.latest.1.list,"name":c.name,"number":c.latest.1.number}));
        notices.insert(by.to_string(), (c.latest, c.notice));
        for item in c.items {
            let fields = [&item.series, &item.title, &item.label];
            if !filter.accepts(fields, || {
                seen.clear();
                page.clear();
                text.clear();
            }) {
                continue;
            }
            if let Some(&index) = seen.get(&item.release) {
                if let Some(row) = page.get_mut(index) {
                    let shelves = row["shelves"].as_array_mut().ok_or("Expected a list of shelves")?;
                    if shelves.last() != Some(&json!(by)) {
                        shelves.push(json!(by));
                    }
                }
                continue;
            }
            if seen.len() >= 1_000_000 {
                return Err("Search fewer catalogues at a time".into());
            }
            if seen.len() < skip || page.len() >= limit {
                seen.insert(item.release, usize::MAX);
                continue;
            }
            seen.insert(item.release, page.len());
            let words = fields.into_iter().flatten().map(|v| name::clean(v)).collect::<Vec<_>>().join(" · ");
            writeln!(text, "{words} · {}\n{}", name::clean(&c.name), item.release)?;
            let mut row = json!(item);
            row["shelves"] = json!([by]);
            page.push(row);
        }
    }
    // Lock in key order, regardless of search priority. A failed verification cannot advance a pin.
    let pins = a.home.join("catalogues");
    disk::make(&pins)?;
    let mut locks = vec![];
    for (id, (now, _)) in &notices {
        locks.push(disk::turn(&pins, id)?);
        check_pin(a.home, now.1.by, now)?;
        follows(known::seen(a.home, now.1.by)?.as_ref(), now)?;
    }
    for (id, (_, bytes)) in notices {
        disk::secret(&pins.join(id), &bytes)?;
    }
    let total = seen.len();
    let end = skip.saturating_add(page.len());
    let next = (end < total).then_some(end);
    write!(text, "{} of {total} matches across {} shelves", page.len(), lists.len())?;
    if let Some(offset) = next {
        write!(text, " · continue with --skip {offset}")?;
    }
    Ok(filter.answer(json!({"catalogues":lists,"items":page,"total":total,"next":next}), text, total))
}
