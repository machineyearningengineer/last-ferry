//! Which websites may read this ferry. Whoever owns it decides, one site at a time, and it starts with none. What a site
//! can never have is decided in `core/src/http.rs`.
use crate::{
    R,
    action::{Answer, Asked},
    shelf::Shelf,
};
use serde_json::json;

/// Enough for anybody, and few enough to look through.
const MOST: usize = 50;

/// A website's address, written the one way a browser writes it: `https://reader.example`, with nothing after the name.
fn address(text: &str) -> Option<String> {
    let text = text.trim().to_ascii_lowercase();
    let text = text.strip_suffix('/').unwrap_or(&text);
    let (kind, name) = text.split_once("://")?;
    let (host, port) = name.split_once(':').map_or((name, None), |(host, port)| (host, Some(port)));
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
    let fits = matches!(kind, "https" | "http") && (1..=253).contains(&host.len()) && host.chars().all(plain);
    // A browser leaves out the usual port, so an address with it would never match.
    let usual = if kind == "https" { 443 } else { 80 };
    let port = port.is_none_or(|p| p.parse::<u16>().is_ok_and(|n| n != usual && format!("{n}") == p));
    (fits && port).then(|| text.into())
}
/// The ones that were let in.
pub(crate) fn all(shelf: &Shelf) -> R<Vec<String>> {
    Ok(shelf.own("sites")?.map(|kept| serde_json::from_str(&kept)).transpose()?.unwrap_or_default())
}
fn says(all: &[String]) -> Answer {
    let text = if all.is_empty() { "No website can read this ferry".into() } else { all.join("\n") };
    Answer::new(json!({ "sites": all }), text)
}
pub(crate) fn sites(a: &Asked) -> R<Answer> {
    Ok(says(&all(&a.shelf()?)?))
}
pub(crate) fn allow(a: &Asked) -> R<Answer> {
    let site = address(a.text("site").unwrap_or(""))
        .ok_or("That isn't a website's address. Write it like https://reader.example, with nothing after the name")?;
    let shelf = a.shelf()?;
    let mut all = all(&shelf)?;
    all.retain(|s| *s != site);
    if !a.yes("off") {
        if all.len() >= MOST {
            return Err(format!("You've already let {MOST} websites in. Stop letting one first").into());
        }
        all.push(site.clone());
    }
    shelf.set("sites", &serde_json::to_string(&all)?)?;
    let mut said = says(&all);
    said.text = if a.yes("off") {
        format!("{site} can't read this ferry any more")
    } else {
        format!("{site} can read what you share. `ferry allow {site} --off` stops it")
    };
    Ok(said)
}

#[test]
fn an_address_is_written_one_way() {
    assert_eq!(address(" HTTPS://Reader.Example/ ").as_deref(), Some("https://reader.example"));
    assert_eq!(address("http://localhost:3000").as_deref(), Some("http://localhost:3000"));
    let bad = "reader.example https:// https://a/b https://a?b https://*.example https://a:443 https://a:0x1 https://a: ftp://a null https://me@a *";
    for bad in bad.split(' ').chain(["https://a\r\nx: y", "https://a\nx"]) {
        assert_eq!(address(bad), None, "{bad}");
    }
}
