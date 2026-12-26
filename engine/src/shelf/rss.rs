//! A local file for a site that already offers the public shelf in a browser.
use super::Shelf;
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need},
    answers::many,
    disk, history, invite, sign, sites,
};
use ferry_core::{
    Print,
    format::{Item, Library},
    list,
};
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
    path::Path,
};

pub(crate) const RSS: Action = Action {
    name: "rss",
    says: "Write the last 100 releases from a public shelf to a new RSS file. Nothing is posted",
    needs: &[
        Need {
            name: "site",
            kind: Kind::Text,
            must: true,
            says: "Where people read the public shelf, like https://comics.example",
        },
        Need { name: "file", kind: Kind::Text, must: true, says: "Where to put the file. Nothing is ever replaced" },
    ],
    does: Does::Changes,
    run: export,
};

fn public(shelf: &Shelf) -> R<()> {
    if !invite::is_public(shelf)? {
        return Err("This shelf isn't public. Only public shelves can have an RSS feed".into());
    }
    Ok(())
}

fn export(a: &Asked) -> R<Answer> {
    let site = a.text("site").and_then(sites::address).filter(|s| s.starts_with("https://")).ok_or(
        "Give the public reader’s HTTPS address, like https://comics.example, without a path or an invitation",
    )?;
    let at = Path::new(a.text("file").unwrap_or(""));
    let shelf = a.shelf()?;
    public(&shelf)?;
    sign::refresh(&shelf, a.home)?;
    // Recheck access in the same snapshot as the catalogue and the order. Never fall back to the owner's list.
    let turn = shelf.begin()?;
    public(&shelf)?;
    let missing = "The public shelf changed. Look at the folder again before writing the feed";
    let raw = shelf.own("library")?.ok_or(missing)?;
    let library = list::open::<Library>(raw.as_bytes(), disk::key(a.home)?.public())?;
    // Only the signed guest catalogue supplies text. The local index supplies order, never dates or reading history.
    let recent = newest(&shelf)?;
    let mut wanted: HashMap<_, _> = recent.iter().map(|print| (*print, None)).collect();
    let mut take = |item: Item| {
        if let Some(slot) = wanted.get_mut(&item.release) {
            slot.get_or_insert(item);
        }
    };
    library.items.into_iter().for_each(&mut take);
    for part in library.parts.unwrap_or_default() {
        let raw = shelf.mine(&part, false)?.ok_or(missing)?;
        list::part(raw.as_bytes(), part)?.into_iter().for_each(&mut take);
    }
    let items = recent.iter().map(|p| wanted.remove(p).flatten().ok_or(missing)).collect::<Result<Vec<_>, _>>()?;
    turn.finish()?;
    let xml = feed(&site, &library.name, &items)?;
    history::write_new(at, xml.as_bytes())?;
    let text = format!("Wrote {} to {}. Nothing was posted", many(items.len() as u64, "release"), at.display());
    Ok(Answer::new(json!({ "file": at, "releases": items.len() }), text))
}

/// Walk the index backwards in batches. A run of private works or duplicates can be arbitrarily long.
fn newest(shelf: &Shelf) -> R<Vec<Print>> {
    let sql = "select w.id, case when w.away = 0 and s.checked = 1 and s.private = 0 then w.release end
        from work w cross join series s on s.id = w.part where w.id <= ? order by w.id desc limit 256";
    let (mut before, mut seen, mut out) = (i64::MAX, HashSet::new(), vec![]);
    loop {
        let rows = shelf.db.all(sql, [before], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<[u8; 32]>>(1)?)))?;
        let Some((last, _)) = rows.last() else { break };
        let next = last.checked_sub(1);
        for release in rows.into_iter().filter_map(|(_, p)| p) {
            if seen.insert(release) {
                out.push(Print::from_bytes(release));
                if out.len() == 100 {
                    return Ok(out);
                }
            }
        }
        let Some(next) = next else { break };
        before = next;
    }
    Ok(out)
}

fn safe(text: &str) -> String {
    text.replace(|c: char| c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}'), " ")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn feed(site: &str, name: &str, items: &[Item]) -> R<String> {
    let name = safe(name);
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\"><channel>\n<title>{name}</title>\n<link>{site}/</link>\n<description>New releases from {name}</description>\n"
    );
    for item in items {
        let release = item.release;
        let title = item.label.as_deref().or(item.title.as_deref()).unwrap_or("New release");
        let mut title = safe(title);
        if let Some(series) = &item.series {
            let series = safe(series);
            if !series.is_empty() && series != title {
                title = format!("{series} — {title}");
            }
        }
        writeln!(
            out,
            "<item><title>{title}</title><link>{site}/#/{release}</link><guid isPermaLink=\"false\">{release}</guid></item>"
        )?;
    }
    out.push_str("</channel></rss>\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferry_core::SecretKey;

    #[test]
    fn names_stay_text_and_optional_addresses_stay_out() -> R<()> {
        let item = Item {
            release: Print::of(b"chapter"),
            from: SecretKey::from_bytes([[7; 32]; 2]).public(),
            title: Some("</title> & <link>\u{1}".into()),
            series: None,
            label: None,
            date: None,
            docks: Some(vec!["https://example.invalid/?invite=private".into()]),
        };
        let xml = feed("https://reader.example", "A & B\u{ffff}", &[item])?;
        let doc = roxmltree::Document::parse(&xml)?;
        assert_eq!(doc.root_element().attribute("version"), Some("2.0"));
        let titles: Vec<_> = doc.descendants().filter(|n| n.has_tag_name("title")).filter_map(|n| n.text()).collect();
        assert_eq!(titles, ["A & B ", "</title> & <link> "]);
        assert!(!xml.contains("private"));
        Ok(())
    }
}
