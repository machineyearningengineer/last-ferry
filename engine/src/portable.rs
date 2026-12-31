//! Portable links identify what to open. Neither a web reader nor an `at` hint chooses where to fetch it.
use crate::fetch::plainly;
use ferry_core::{Print, PublicKey};
use ureq::http::Uri;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Portable {
    pub(crate) key: PublicKey,
    pub(crate) release: Option<Print>,
    pub(crate) page: Option<Print>,
}

impl Portable {
    /// Read the link itself or the complete fragment of an HTTPS reader address.
    pub(crate) fn read(text: &str) -> Option<Self> {
        if text.len() > 4096 || text.contains(|c: char| c.is_whitespace() || c.is_control()) {
            return None;
        }
        // Reject incomplete escapes before decoding individual fields. Encoded separators are data.
        for part in text.split('%').skip(1) {
            if !part.get(..2)?.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
        }
        let inner = if let Some((wrapper, fragment)) = text.split_once('#') {
            let reader = wrapper.parse::<Uri>().ok()?;
            let host = reader.authority()?;
            if reader.scheme_str() != Some("https")
                || host.host().is_empty()
                || host.as_str().contains('@')
                || (host.as_str() != host.host() && host.port_u16().is_none())
            {
                return None;
            }
            fragment
        } else {
            text
        };
        let link = inner.strip_prefix("ferry:")?;
        if link.contains('#') {
            return None;
        }
        let (target, query) = link.split_once('?').map_or((link, None), |(id, q)| (id, Some(q)));
        let (publisher, release) = match target.split_once('/') {
            Some((key, print)) => (key, Some(Print::read(print)?)),
            None => (target, None),
        };
        let key = PublicKey::read(publisher)?;
        let mut page = None;
        if let Some(fields) = query {
            for field in fields.split('&') {
                let (name, value) = field.split_once('=')?;
                match plainly(name).as_str() {
                    "at" if !value.is_empty() => continue,
                    "page" if release.is_some() && page.is_none() => page = Some(Print::read(&plainly(value))?),
                    _ => return None,
                }
            }
        }
        Some(Self { key, release, page })
    }
}

/// The link to one release here. Nothing, if its signed list is gone.
pub(crate) fn link(shelf: &crate::shelf::Shelf, id: &Print) -> crate::R<Option<String>> {
    let Some(raw) = shelf.release(id)? else { return Ok(None) };
    let signed: ferry_core::format::Release = ferry_core::list::open_claimed(&raw)?;
    Ok(Some(format!("ferry:{}/{id}", signed.by)))
}
/// Return the requested position separately. Opening a link cannot mark a page read.
pub(crate) fn pages(a: &crate::action::Asked, shelf: &crate::shelf::Shelf) -> crate::R<serde_json::Value> {
    let input = a.text("release").unwrap_or_default();
    let portable = Portable::read(input);
    if portable.is_none() && !a.yes("portable") {
        return crate::reading::chapter(shelf, &crate::reading::work(a, shelf)?);
    }
    let id = portable.and_then(|p| p.release).or_else(|| Print::read(input)).ok_or("Choose one exact release")?;
    let work = shelf.work_of(&id)?.ok_or("There's no such work on this shelf")?;
    let raw = shelf.release(&id)?.ok_or("The signed release is unavailable")?;
    if Print::of(&raw) != id {
        return Err("The saved release has changed".into());
    }
    let signed: ferry_core::format::Release = ferry_core::list::open_claimed(&raw)?;
    if portable.is_some_and(|p| p.key != signed.by) {
        return Err("That publisher didn't sign this release".into());
    }
    let mut data = crate::reading::chapter(shelf, &work)?;
    if let Some(print) = portable.and_then(|p| p.page) {
        let at = signed.files.iter().position(|p| p.print == print).ok_or("That page isn't in this release")?;
        data["target_page"] = (at + 1).into();
    }
    if a.yes("portable") {
        let link = format!("ferry:{}/{id}", signed.by);
        for row in data["pages"].as_array_mut().ok_or("No pages")? {
            let print = row["print"].as_str().ok_or("Missing page fingerprint")?;
            row["portable"] = format!("{link}?page={print}").into();
        }
        data["portable"] = link.into();
    }
    Ok(data)
}

pub(crate) fn describe(data: &serde_json::Value, text: &mut String) -> crate::R<()> {
    use std::fmt::Write;
    if let Some(page) = data["target_page"].as_u64() {
        write!(text, "\nLinked page {page}")?;
    }
    if let Some(link) = data["portable"].as_str() {
        write!(text, "\n{link}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! A link names a publisher, optionally one release and one page in it. Addresses cannot change that identity.
    use super::*;

    const KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

    #[test]
    fn the_reader_and_hints_have_no_say_in_the_identity() -> Result<(), &'static str> {
        let key = PublicKey::read(KEY).ok_or("bad fixture key")?;
        let release = Print::of(b"edition");
        let page = Print::of(b"page");
        let author = Portable { key, release: None, page: None };
        let book = Portable { release: Some(release), ..author };
        let exact = Portable { page: Some(page), ..book };
        let encoded: String = format!("{page}").bytes().map(|b| format!("%{b:02X}")).collect();
        for wrapper in ["", "https://reader.example/#", "https://[::1]:8080/books?reader=1#"] {
            let link = format!("{wrapper}ferry:{KEY}");
            assert_eq!(Portable::read(&link), Some(author));
            assert_eq!(Portable::read(&format!("{link}?at=file:///tmp")), Some(author));
            let link = format!("{link}/{release}");
            assert_eq!(Portable::read(&link), Some(book));
            assert_eq!(Portable::read(&format!("{link}?page={page}")), Some(exact));
            let link = format!("{link}?at=https%3A%2F%2Fexample.org%3Fpage%3Dno&%70age={encoded}&at=http://localhost");
            assert_eq!(Portable::read(&link), Some(exact));
        }
        Ok(())
    }

    #[test]
    fn malformed_or_ambiguous_links_never_fall_back_to_a_different_target() {
        let print = Print::of(b"page");
        let book = format!("ferry:{KEY}/{print}");
        for wrong in [
            format!("ferry:{KEY}?page={print}"),
            format!("ferry:{KEY}/"),
            format!("ferry:{KEY}/bad"),
            format!("ferry:{KEY}A"),
            format!("ferry:{KEY}="),
            format!("ferry:{KEY}/{print}/{print}"),
            format!("{book}?page={print}&%70age={print}"),
            format!("{book}?page={print}&unknown=x"),
            format!("{book}?page="),
            format!("{book}?page=%xy"),
            format!("{book}?page={print}&"),
            format!("{book}?at=x%2"),
            format!("{book}#bad"),
            format!("file://example/#{book}"),
            format!("http://example/#{book}"),
            format!("https://#{book}"),
            format!("https://example:bad/#{book}"),
            format!("https://reader/#other#{book}"),
            format!("{book}\n"),
        ] {
            assert_eq!(Portable::read(&wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_limit_includes_the_wrapper_and_all_hints() {
        let mut link = format!("https://example/#ferry:{KEY}?at=");
        link.push_str(&"a".repeat(4096_usize.saturating_sub(link.len())));
        assert!(Portable::read(&link).is_some());
        link.push('a');
        assert!(Portable::read(&link).is_none());
    }
}
