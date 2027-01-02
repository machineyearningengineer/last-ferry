//! Whose pages these were before somebody changed them.
//!
//! A publisher's seal says what every page was. When it doesn't fit its file any more, or somebody took it out, it's kept
//! beside the index. If every page is what it says, the file is still that publisher's, so their seal counts again. If not,
//! it's signed as yours, and says what it was changed from.
//!
//! Only a seal that was in this very file counts. If a list with the same pages were enough, whoever copies your comic and
//! signs it again could take your name off it.
use super::{
    Shelf,
    again::parse,
    rows::{Found, Opened, Sealed, Work},
    same,
};
use crate::{R, about::About, scan};
use ferry_core::{Print, PublicKey, format::Item};
use std::path::Path;

fn name(pages: &[Found]) -> String {
    format!("seal {}", same(pages.iter().map(|f| f.print)))
}
fn read(raw: Vec<u8>) -> Option<Sealed> {
    parse(&raw).map(|list| Sealed { raw, list })
}
impl Sealed {
    /// Every page it lists is here, in the same order, and nothing else is.
    pub(crate) fn fits(&self, pages: &[Found]) -> bool {
        self.list.files.iter().map(|p| p.print).eq(pages.iter().map(|f| f.print))
    }
}

impl Shelf {
    /// The key you sign with, once you've signed something.
    pub(crate) fn signer(&self) -> R<Option<String>> {
        Ok(self.own("signer")?.and_then(|both| both.split(' ').next().map(String::from)))
    }
    fn seal_of(&self, pages: &[Found]) -> R<Option<Sealed>> {
        Ok(self.own(&name(pages))?.and_then(|raw| read(raw.into_bytes())))
    }
    /// The seal that belongs to a file that came without one. `work` is what the file was until now.
    pub(super) fn unsealed(&self, at: &Path, o: &Opened, work: Option<i64>) -> R<Option<Sealed>> {
        if o.sealed.is_some() || o.pages.is_empty() || !scan::archive(at) {
            return Ok(None);
        }
        let last = match &o.broken {
            Some(raw) => read(raw.clone()),
            None => match work {
                Some(work) => self.last_seal(work, &self.pages(at)?)?,
                None => None,
            },
        };
        // Not one page the same: that's something else with the same name. And your own fixes are followed in again.rs.
        let kin = |s: &Sealed| s.list.files.iter().any(|p| o.pages.iter().any(|f| f.print == p.print));
        let mine = self.signer()?;
        if let Some(s) = last.filter(|s| kin(s) && mine != Some(s.list.by.to_string())) {
            self.set(&name(&o.pages), std::str::from_utf8(&s.raw)?)?;
        }
        Ok(self.seal_of(&o.pages)?.filter(|s| s.fits(&o.pages)))
    }
    /// The seal on this edition, never one from a previous version of its file.
    pub(crate) fn current_seal(&self, work: i64) -> R<Option<Sealed>> {
        let sql = "select release from work where id = ? and sealed = 1";
        Ok(self.list_bytes(sql, [work])?.and_then(read))
    }
    /// The last seal this work had, however often its file was changed since.
    fn last_seal(&self, work: i64, was: &[Found]) -> R<Option<Sealed>> {
        Ok(self.current_seal(work)?.or(self.seal_of(was)?))
    }
    /// What to say these pages were changed from, when they're signed as yours.
    pub(crate) fn changed_from(&self, pages: &[Found], by: PublicKey) -> R<Option<Item>> {
        let was = self.seal_of(pages)?.filter(|s| s.list.by != by && !s.fits(pages));
        Ok(was.map(|s| Item {
            from: s.list.by,
            release: Print::of(&s.raw),
            title: None,
            series: None,
            label: None,
            date: None,
            docks: None,
        }))
    }
    /// The same, in words. It's as much as whoever signed it says.
    pub(super) fn changed(&self, work: &Work) -> R<Option<String>> {
        if work.was.is_empty() {
            return Ok(None);
        }
        let sql = "select 1 from yours.fact where what = 'ferry' and value like '%#' || ? limit 1";
        let yours = self.signer()?.as_ref() == Some(&work.was) || self.db.one(sql, [&work.was], |_| Ok(()))?.is_some();
        if yours {
            return Ok(Some("Changed from your version".into()));
        }
        let heard = self.own(&format!("heard {}", work.was))?;
        let name = heard.as_deref().and_then(|said| said.split_once(' ')).map(|(_, name)| name.trim());
        Ok(Some(match name.filter(|name| !name.is_empty()) {
            Some(name) => format!("Changed from the version by {name}"),
            None => "Changed from the publisher’s version".into(),
        }))
    }
}
/// What a file says about itself, or else what its seal does.
pub(super) fn told(o: &Opened, back: Option<&Sealed>) -> Option<About> {
    let signed = || back.and_then(|s| s.list.about.as_ref()).map(crate::about::signed);
    let own = o.about.clone().filter(|about| back.is_none() || *about != About::default());
    own.or_else(signed).or_else(|| o.about.clone())
}
