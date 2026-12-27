//! Experimental Kavita Atom profile. The key and the origin both belong to one explicit connection.
//! Only the synthetic loopback journey uses HTTP. There is no LAN exception or automatic downgrade.
use super::{Feed, Line, R, Server, feed, progress};
use crate::fetch::plainly;
use ferry_integrations::allows;

pub(super) const PROFILE: &str = "opds:kavita-atom:0";
const WRONG: &str = "Check the private Kavita OPDS link and the signed-in server’s catalogue";
const UNSUPPORTED: &str = "This server profile doesn’t allow that action";

impl Server {
    pub(crate) fn require(&self, effect: &str) -> R<()> {
        if !self.kavita || allows(PROFILE, effect) { Ok(()) } else { Err(UNSUPPORTED.into()) }
    }
    pub(crate) fn check_title(&self, title: &str) -> R<()> {
        if self.kavita {
            public(&self.line, title)?;
        }
        Ok(())
    }
}

fn token(line: &Line) -> Option<&str> {
    let (prefix, key) = line.path().rsplit_once("/api/opds/")?;
    let clean = |v: &str| !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
    if !prefix.is_empty() && !prefix.strip_prefix('/')?.split('/').all(clean) {
        return None;
    }
    clean(key).then_some(key)
}

pub(super) fn check(line: &Line) -> R<()> {
    if !line.origin().starts_with("https://") && !matches!(line.host(), "127.0.0.1" | "[::1]") {
        return Err("Use a private Kavita link starting with https://".into());
    }
    token(line).ok_or(WRONG)?;
    Ok(())
}

pub(super) fn public(line: &Line, text: &str) -> R<()> {
    let key = token(line).ok_or(WRONG)?;
    if text.contains(key) || plainly(text).contains(key) {
        return Err(WRONG.into());
    }
    Ok(())
}

fn numeric(v: &str) -> bool {
    !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) && v.parse::<u32>().is_ok()
}

fn navigation(line: &Line, path: &str) -> bool {
    let Some(rest) = path.strip_prefix(line.path()) else { return false };
    let route = if let Some((route, query)) = rest.split_once('?') {
        let Some(("page" | "pageNumber", n)) = query.split_once('=') else { return false };
        if !numeric(n) {
            return false;
        }
        route
    } else {
        rest
    };
    match route.split('/').collect::<Vec<_>>().as_slice() {
        [""]
        | [
            "",
            "on-deck" | "recently-updated" | "recently-added" | "reading-list" | "want-to-read" | "libraries"
            | "collections",
        ] => true,
        ["", "series" | "libraries" | "collections" | "reading-list", id] => numeric(id),
        _ => false,
    }
}

// Ignore any invitation to mark an archive read, even if it was percent-encoded or repeated.
pub(super) fn archive(line: &Line, path: &str) -> Option<String> {
    let (path, options) = path.split_once('?').unwrap_or((path, ""));
    if !options.is_empty()
        && !options.split('&').all(|field| {
            let name = field.split_once('=').map_or(field, |(name, _)| name);
            plainly(name).eq_ignore_ascii_case("markAsRead")
        })
    {
        return None;
    }
    let pieces: Vec<_> = path.strip_prefix(line.path())?.split('/').collect();
    let ["", "series", s, "volume", v, "chapter", c, "download", filename] = pieces.as_slice() else { return None };
    let filename = plainly(filename);
    if ![s, v, c].iter().all(|id| numeric(id))
        || filename.contains(['/', '\\', '%', '?', '#'])
        || !filename.to_ascii_lowercase().ends_with(".cbz")
        || public(line, &filename).is_err()
    {
        return None;
    }
    Some(format!("{path}?markAsRead=false"))
}

fn image(line: &Line, from: &str, link: &str) -> bool {
    let Some(path) = line.follow(from, link) else { return false };
    let Some(query) = path.strip_prefix(line.path()).and_then(|s| s.strip_prefix("/image?")) else { return false };
    let mut seen = std::collections::BTreeSet::new();
    for field in query.split('&') {
        let Some((name, value)) = field.split_once('=') else { return false };
        if plainly(name).eq_ignore_ascii_case("saveProgress") {
            continue;
        }
        if !seen.insert(name) {
            return false;
        }
        match name {
            "libraryId" | "seriesId" | "volumeId" | "chapterId" if numeric(value) => (),
            "pageNumber" if plainly(value) == "{pageNumber}" => (),
            _ => return false,
        }
    }
    seen.len() == 5 && link.contains("{pageNumber}")
}

pub(super) fn read(line: &Line, path: &str, strict: bool, search: bool) -> R<Feed> {
    if strict && (!allows(PROFILE, "catalogue.read") || !navigation(line, path)) {
        return Err(WRONG.into());
    }
    let raw = line.page(path)?;
    let mut data = feed::catalogue(&raw, search && !strict)
        .ok_or("The server answered with something that isn't a list of comics")?;
    if !strict {
        return Ok(data);
    }
    let xml = std::str::from_utf8(&raw).map_err(|_| WRONG)?;
    if xml.contains("<!") {
        return Err(WRONG.into());
    }
    let doc = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions { nodes_limit: 200_000, ..Default::default() },
    )
    .map_err(|_| WRONG)?;
    if !doc.root_element().has_tag_name(("http://www.w3.org/2005/Atom", "feed")) || data.by != "Kavita" {
        return Err(WRONG.into());
    }
    // The legacy OPDS parser accepts several other formats. This opt-in profile has a narrower contract.
    for node in doc.descendants().filter(|n| n.is_element()) {
        if matches!(node.tag_name().name(), "link" | "entry" | "author" | "title" | "name")
            && node.tag_name().namespace() != Some("http://www.w3.org/2005/Atom")
        {
            return Err(WRONG.into());
        }
        if node.tag_name().name() != "link" {
            continue;
        }
        let rel = node.attribute("rel").unwrap_or_default();
        let mime = node.attribute("type").unwrap_or_default().split(';').next().unwrap_or_default();
        let ok = match rel {
            "http://opds-spec.org/acquisition" | "http://opds-spec.org/acquisition/open-access" => {
                matches!(mime, "application/x-cbz" | "application/zip")
            }
            "http://vaemendis.net/opds-pse/stream" => matches!(mime, "image/png" | "image/jpeg"),
            "subsection" | "next" => mime == "application/atom+xml",
            _ => !rel.ends_with("/acquisition") && !rel.ends_with("/acquisition/open-access"),
        };
        if !ok {
            return Err(WRONG.into());
        }
    }
    public(line, &data.title)?;
    let leads = |link: &str| line.follow(path, link).is_some_and(|to| navigation(line, &to));
    data.search = None;
    data.next = data.next.filter(|link| leads(link));
    data.folders.retain(|(title, link)| public(line, title).is_ok() && leads(link));
    data.books.retain_mut(|book| {
        let Some(archive) = line.follow(path, &book.link).and_then(|p| archive(line, &p)) else { return false };
        if !progress::supported(line, &archive, book)
            || !book.stream.as_ref().is_some_and(|(link, count)| (1..=5000).contains(count) && image(line, path, link))
        {
            book.stream = None;
        }
        public(line, &book.title).is_ok()
    });
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_trials_can_use_http() {
        for (address, allowed) in [
            ("https://shelf.invalid/api/opds/EXAMPLE_KEY", true),
            ("http://192.168.1.22/api/opds/EXAMPLE_KEY", false),
            ("http://127.0.0.1:1234/api/opds/EXAMPLE_KEY", true),
            ("https://shelf.invalid/api/opds/EXAMPLE_KEY?query=1", false),
            ("https://shelf.invalid/api/opds/EXAMPLE_KEY/series/1", false),
        ] {
            assert_eq!(check(&Line::new(address, None).unwrap()).is_ok(), allowed);
        }
    }

    #[test]
    fn archive_never_accepts_a_progress_change() {
        let line = Line::new("https://shelf.invalid/api/opds/EXAMPLE_KEY", None).unwrap();
        let file = "/api/opds/EXAMPLE_KEY/series/2/volume/1/chapter/4/download/a.cbz";
        let expected = format!("{file}?markAsRead=false");
        for suffix in ["", "?markAsRead=true", "?%6DarkAsRead=1&MARKASREAD"] {
            assert_eq!(archive(&line, &format!("{file}{suffix}")).as_ref(), Some(&expected));
        }
        assert_eq!(archive(&line, &format!("{file}?another=true")), None);
    }
}
