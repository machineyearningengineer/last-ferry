use super::{Fail, Feed, Line, R, USUAL, feed, kavita};

/// Goes there with what you gave, and says what it calls itself.
pub(super) fn meet(address: &str, login: Option<(&str, &str)>, kavita: bool) -> R<(Line, Feed)> {
    let first = Line::new(address, login)?.connected(kavita);
    if kavita {
        kavita::check(&first)?;
        let feed = kavita::read(&first, first.path(), true, false)?;
        return Ok((first, feed));
    }
    let asked = |line: Line| -> R<Option<(Line, Feed)>> {
        let path = if line.path().is_empty() { "/".into() } else { line.path().to_string() };
        Ok(feed::read(&line.page(&path)?).map(|feed| (line, feed)))
    };
    let bare = first.path().is_empty();
    let tries = if bare { USUAL.as_slice() } else { &[] };
    for path in tries {
        match asked(Line::new(address, login)?.at(path).connected(false)) {
            Ok(Some(found)) => return Ok(found),
            Err(e) if !matches!(e.downcast_ref(), Some(Fail::Nothing)) => return Err(e),
            _ => {}
        }
    }
    let lost = "There's no list of comics at that address. In Kavita, copy the OPDS link from your settings. For Komga and Suwayomi, the server's own address is enough";
    match asked(first) {
        Ok(found) => found.ok_or_else(|| lost.into()),
        Err(e) if matches!(e.downcast_ref(), Some(Fail::Nothing)) => Err(lost.into()),
        Err(e) => Err(e),
    }
}
