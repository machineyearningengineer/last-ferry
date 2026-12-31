//! How each part of something you remember is written.
use crate::{R, history::STATES};

/// A kind of thing: one plain word.
pub(crate) fn kind(text: &str) -> R<String> {
    let text = text.trim().to_lowercase();
    let fine = (1..=20).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_lowercase());
    if fine { Ok(text) } else { Err("`kind` is one word in plain letters, like comic or film".into()) }
}
/// Where something is known, and what it goes by there. The second is empty to take it back.
pub(crate) fn link(text: &str) -> R<String> {
    let text = text.trim();
    let place = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'/' || b == b'-';
    let fine = text.split_once(':').is_some_and(|(at, id)| {
        (1..=40).contains(&at.len())
            && at.bytes().all(place)
            && id.len() <= 200
            && !id.starts_with("//")
            && !id.chars().any(|c| c.is_whitespace() || c.is_control())
    });
    if fine {
        Ok(text.into())
    } else {
        Err("`link` is a place and an id, like anilist:30013. It isn't an address".into())
    }
}
/// A page on a tracker's site, as the link it stands for. Any other address says nothing.
pub(crate) fn address(url: &str) -> Option<String> {
    let rest = url.trim().split_once("://").filter(|(how, _)| matches!(*how, "http" | "https"))?.1;
    let mut parts = rest.split(['?', '#']).next()?.split('/').filter(|part| !part.is_empty());
    let site = parts.next()?.to_ascii_lowercase();
    let (site, what, id) = (site.strip_prefix("www.").unwrap_or(&site), parts.next()?, parts.next()?);
    let number = !id.is_empty() && id.len() < 12 && id.bytes().all(|b| b.is_ascii_digit());
    let plain = id.len() <= 40 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    match (site, what) {
        ("anilist.co", "manga") if number => Some(format!("anilist:{id}")),
        ("myanimelist.net", "manga") if number => Some(format!("mal/manga:{id}")),
        ("kitsu.app" | "kitsu.io", "manga") if number => Some(format!("kitsu/manga:{id}")),
        // The site writes its numbers in letters. Backups have the number.
        ("mangaupdates.com", "series") if plain => {
            i64::from_str_radix(id, 36).ok().filter(|n| *n > 0).map(|n| format!("mangaupdates:{n}"))
        }
        ("mangadex.org", "title") if plain && id.len() == 36 => Some(format!("mangadex:{}", id.to_ascii_lowercase())),
        _ => None,
    }
}
/// "043.50" is "43.5".
pub(crate) fn upto(text: &str) -> R<String> {
    let text = text.trim();
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |text: &str, most: usize| (1..=most).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    if text.is_empty() {
        return Ok(String::new());
    }
    if !digits(whole, 6) || !digits(part, 3) {
        return Err("`upto` is a chapter's number, like 43 or 10.5".into());
    }
    let (whole, part) = (whole.trim_start_matches('0'), part.trim_end_matches('0'));
    let whole = if whole.is_empty() { "0" } else { whole };
    Ok(if part.is_empty() { whole.into() } else { format!("{whole}.{part}") })
}
/// A year, a month or a day.
pub(crate) fn date(text: &str) -> R<String> {
    let text = text.trim();
    let parts: Vec<&str> = text.split('-').collect();
    let long = parts.iter().map(|part| part.len()).eq([4, 2, 2].into_iter().take(parts.len()));
    let n = |at: usize| parts.get(at).map_or(Some(1), |part| part.parse::<u32>().ok()).unwrap_or(0);
    let (year, month, day) = (n(0), n(1), n(2));
    let days = match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    let fine = long && text.bytes().all(|b| b.is_ascii_digit() || b == b'-') && year > 0 && (1..=days).contains(&day);
    if text.is_empty() || fine { Ok(text.into()) } else { Err("A date is 2019, 2019-05 or 2019-05-03".into()) }
}
/// As much of a title as another device takes.
pub(crate) fn title(text: &str) -> String {
    let text = text.trim();
    let end = (0..=500).rev().find(|n| text.is_char_boundary(*n)).filter(|_| text.len() > 500);
    text[..end.unwrap_or(text.len())].trim_end().into()
}
/// How far along you are, in one of the words there are for it.
pub(crate) fn state(text: &str) -> R<String> {
    let text = text.trim().to_lowercase();
    let fine = text.is_empty() || STATES.contains(&text.as_str());
    if fine { Ok(text) } else { Err(format!("`state` can be {}", STATES.join(", ")).into()) }
}
