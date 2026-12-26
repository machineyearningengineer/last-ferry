//! Publishing something again. When a file you signed changes, or you add another try at the same chapter, the new release
//! says which one it's a fix of, and its number goes up. So whoever has the old one hears of it, and you do nothing extra.
use super::{
    Shelf,
    rows::{WORK, Work},
};
use crate::R;
use ferry_core::{Print, format::Release, verdict::line};
use rusqlite::{Row, params};
use serde_json::Value;

/// The most letters in a note.
const LONG: usize = 200;

/// What was signed. Whoever calls this has checked it, or read it from the index, where nothing else gets in.
pub(super) fn parse(raw: &[u8]) -> Option<Release> {
    let signed: Value = serde_json::from_slice(raw).ok()?;
    serde_json::from_str(signed["body"].as_str()?).ok()
}
/// What it says, whichever version it is.
fn said(release: &Release) -> R<String> {
    let plain = Release { number: 1, replaces: None, note: None, ..release.clone() };
    Ok(Print::of(&serde_json::to_vec(&plain)?).to_string())
}
fn key(what: &str, about: &[u8]) -> String {
    format!("{what} {}", Print::of(about))
}

/// A release of yours from before its file changed. `replaces` is always the first one of its line, even if that's itself.
pub(crate) struct Was {
    said: String,
    release: Release,
}
impl Was {
    fn new(mut release: Release, print: Print) -> R<Was> {
        let said = said(&release)?;
        release.replaces = Some(line(&release, print).0.1);
        Ok(Was { said, release })
    }
    fn read(text: &str) -> Option<Was> {
        let (said, release) = text.split_once(' ')?;
        Some(Was { said: said.into(), release: serde_json::from_str(release).ok()? })
    }
    fn write(&self) -> R<String> {
        Ok(format!("{} {}", self.said, serde_json::to_string(&self.release)?))
    }
}

impl Shelf {
    fn was(&self, name: &str) -> R<Option<Was>> {
        Ok(self.own(name)?.and_then(|text| Was::read(&text)))
    }
    /// Remembers what you signed for a work, just before that's taken back because its files changed.
    pub(super) fn changes(&self, work: i64) -> R<()> {
        let sql = "select release, revision, not exists(select 1 from file where work = work.id) from work where id = ?
            and release is not null and \"by\" = (select substr(value, 1, instr(value, ' ') - 1) from own where name = 'signer')";
        let read = |r: &Row| Ok((r.get(0)?, r.get::<_, u32>(1)?, r.get::<_, bool>(2)?));
        let Some((print, revision, gone)) = self.db.one(sql, [work], read)? else { return Ok(()) };
        let (Some(release), (place, chapter)) = (self.signed(work)?, self.known_as(work)?) else { return Ok(()) };
        let same = super::same(release.files.iter().map(|f| f.print));
        self.set(&place, &Was::new(release, Print::from_bytes(print))?.write()?)?;
        if gone {
            // Its file may have another name now, or there's a new try at the same chapter in its place.
            let at = format!("{revision} {place}");
            self.set(&key("moved", same.as_bytes()), &at)?;
            self.set(&key("tried", &chapter), &at)?;
        }
        Ok(())
    }
    /// What a work goes by in here: where it is, and which chapter it is.
    fn known_as(&self, work: i64) -> R<(String, Vec<u8>)> {
        let sql = "select work.place, series.place, front, solely, volume, number, work.maker, lang
            from work join series on series.id = part where work.id = ?";
        let read = |r: &Row| {
            let named: [String; 4] = [r.get(2)?, r.get(3)?, r.get(6)?, r.get(7)?];
            let numbers: [Option<u32>; 2] = [r.get(4)?, r.get(5)?];
            let chapter = format!("{:?}{named:?}{numbers:?}", r.get::<_, Vec<u8>>(1)?).into_bytes();
            Ok((key("was", &r.get::<_, Vec<u8>>(0)?), chapter))
        };
        self.db.one(sql, [work], read)?.ok_or_else(|| "there's no such work".into())
    }
    /// One that's gone, by what it's known as, and which try it was.
    fn left(&self, name: &str) -> R<Option<(u32, Was)>> {
        let Some(at) = self.own(name)? else { return Ok(None) };
        let Some((revision, name)) = at.split_once(' ') else { return Ok(None) };
        Ok(self.was(name)?.and_then(|was| Some((revision.parse().ok()?, was))))
    }
    /// Your other tries at the same chapter, by the same maker and in the same language.
    fn tries(&self, work: &Work) -> R<Vec<Work>> {
        // The plus keeps SQLite from going by language, which reads everything in it for each one that's signed.
        let sql = format!("{WORK} where chapter = ? and maker = ? and +lang = ? and id <> ?");
        self.db.all(&sql, params![work.chapter, work.maker, work.lang, work.id], Work::read)
    }
    /// The one to sign now. An earlier try that isn't signed yet goes first, so this can say it's a fix of it.
    pub(crate) fn before(&self, work: Work) -> R<Work> {
        if work.revision < 2 {
            return Ok(work);
        }
        let first = self.tries(&work)?.into_iter().filter(|w| w.by.is_none() && w.revision < work.revision);
        Ok(first.min_by_key(|w| w.revision).unwrap_or(work))
    }
    /// Writes down which version this is, and says what it was before if that's something else.
    pub(crate) fn number(&self, work: &Work, release: &mut Release, note: Option<&str>) -> R<Option<Was>> {
        let (by, said, (place, chapter)) = (release.by, said(release)?, self.known_as(work.id)?);
        let same = super::same(release.files.iter().map(|f| f.print));
        let mut was = None;
        for name in [place.clone(), place.replacen("was", "fix", 1)] {
            was = if was.is_none() { self.was(&name)? } else { was };
        }
        if was.is_none() {
            was = self.left(&key("moved", same.as_bytes()))?.map(|(_, was)| was);
        }
        let mine = |was: &Was| was.release.by == by;
        was = was.filter(mine);
        // Nothing changed, or it was put back. So it's the very same release.
        if let Some(Was { release: old, .. }) = was.as_ref().filter(|was| was.said == said) {
            if old.number > 1 {
                (release.number, release.replaces, release.note) = (old.number, old.replaces, old.note.clone());
            }
            return Ok(None);
        }
        let mut older = None::<(u32, Was)>;
        for one in self.tries(work)?.iter().filter(|w| w.by.as_deref() == Some(&by.to_string())) {
            let Some((list, print)) = self.signed(one.id)?.zip(one.release) else { continue };
            if one.revision > work.revision {
                // A later try is here already, so this one is only what came before it.
                if let Some(was) = was.as_ref().filter(|was| was.release.number < list.number)
                    && was.release.replaces == Some(line(&list, print).0.1)
                {
                    (release.number, release.replaces) = (was.release.number, was.release.replaces);
                }
                return Ok(was);
            }
            if one.revision < work.revision && older.as_ref().is_none_or(|(least, _)| *least < one.revision) {
                older = Some((one.revision, Was::new(list, print)?));
            }
        }
        if work.revision > 1 && was.is_none() {
            let gone = || self.left(&key("tried", &chapter));
            let older = if older.is_none() { gone()? } else { older };
            was = older.filter(|(revision, was)| *revision < work.revision && mine(was)).map(|(_, was)| was);
        }
        if let Some(Was { release: old, .. }) = &was
            && let Some(first) = old.replaces
        {
            let last = self.own(&format!("fix top {first}"))?.and_then(|n| n.parse().ok()).unwrap_or(0);
            (release.number, release.replaces) = (old.number.max(last).saturating_add(1), Some(first));
            let note = note.map(|note| note.trim().chars().take(LONG).collect::<String>());
            release.note = note.filter(|note| !note.is_empty());
        }
        Ok(was)
    }
    /// Remembers which version that was, and brings along where you were in the one before.
    pub(crate) fn numbered(&self, work: &Work, release: Release, was: Option<Was>) -> R<()> {
        let (place, _) = self.known_as(work.id)?;
        self.unset(&place)?;
        let prints = |list: &Release| Vec::from_iter(list.files.iter().map(|f| f.print));
        if let Some(Was { release: old, .. }) = was.filter(|was| !was.release.files.is_empty()) {
            let (old, new) = (prints(&old), prints(&release));
            let same = |pages: &[Print]| super::same(pages.iter().copied());
            // You fixed it yourself, so there's nothing to tell you.
            self.carry((same(&old).as_bytes(), &old), (same(&new).as_bytes(), &new), false)?;
        }
        if let Some(first) = release.replaces {
            let top = format!("fix top {first}");
            let last = self.own(&top)?.and_then(|n| n.parse().ok()).unwrap_or(0);
            self.set(&top, &release.number.max(last).to_string())?;
            // The index is thrown away now and then, and then this is signed again as it was.
            let was = Was { said: said(&release)?, release: Release { files: vec![], ..release } };
            self.set(&place.replacen("was", "fix", 1), &was.write()?)?;
            self.db.run("update series set stale = 1 where id = (select part from work where id = ?)", [work.id])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
