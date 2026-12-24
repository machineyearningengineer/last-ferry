//! All of your own devices. They share one secret, and everything else comes from it: a name that only they know, and what
//! closes the notes left under it. A note is every fact a device knows about what you've read. Whoever carries one can't
//! open it, and it doesn't matter how old it is or who brought it.
use crate::{
    R,
    answers::{hex, unhex},
    copy::link,
    disk,
    line::{Line, Stop},
    shelf::{Fact, Shelf},
};
use aws_lc_rs::{
    aead::{AES_256_GCM_SIV, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    hkdf::{HKDF_SHA512, KeyType, Salt},
};
use ferry_core::{
    Fault, Print, PublicKey, SecretKey,
    format::Latest,
    http::Thing,
    list::{self, List},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// The most one note may be. Finishing ten thousand chapters makes about an eighth of this.
pub(crate) const MOST: u64 = 16 << 20;
const FILE: &str = "ours";

struct Long(usize);
impl KeyType for Long {
    fn len(&self) -> usize {
        self.0
    }
}
pub(crate) struct Ours {
    key: SecretKey,
    seal: LessSafeKey,
}
/// A note, closed, and the notice that leads to it. Two devices that know the same things make exactly the same one, so one
/// small question says whether there's anything new.
pub(crate) struct Closed {
    pub(crate) notice: Vec<u8>,
    pub(crate) print: Print,
    pub(crate) note: Vec<u8>,
}

/// How a fact is written in a note: about, what, spot, value, at.
type Row = (String, String, i64, String, i64);
/// The shape of a note. Any other is from a newer Ferry.
const SHAPE: u32 = 1;

/// What this device shares with your others. Nothing, until you pair one.
pub(crate) fn ours(home: &Path) -> R<Option<Ours>> {
    match fs::read(home.join(FILE)) {
        Ok(secret) => Ours::from(&secret).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
/// The secret itself, to give to a new device. It's made the first time somebody asks, or when you start again.
pub(crate) fn secret(home: &Path, again: bool) -> R<Vec<u8>> {
    let at = home.join(FILE);
    if again || !at.exists() {
        let mut new = [0; 32];
        getrandom::fill(&mut new).map_err(|_| "couldn't make a secret")?;
        disk::secret(&at, &new)?;
    }
    Ok(fs::read(at)?)
}
pub(crate) fn join(home: &Path, secret: &[u8]) -> R<Ours> {
    let ours = Ours::from(secret)?;
    fs::create_dir_all(home)?;
    disk::secret(&home.join(FILE), secret)?;
    Ok(ours)
}

impl Ours {
    fn from(secret: &[u8]) -> R<Ours> {
        if secret.len() != 32 {
            return Err("What your devices share is damaged. Pair this one again".into());
        }
        let root = Salt::new(HKDF_SHA512, b"ferry devices 1").extract(secret);
        let made = |what: &[u8], to: &mut [u8]| {
            root.expand(&[what], Long(to.len())).and_then(|okm| okm.fill(to)).map_err(|_| "couldn't make a key")
        };
        let (mut name, mut seal) = ([[0; 32]; 2], [0; 32]);
        made(b"name", name.as_flattened_mut())?;
        made(b"seal", &mut seal)?;
        let seal = LessSafeKey::new(UnboundKey::new(&AES_256_GCM_SIV, &seal).map_err(|_| "couldn't make a key")?);
        Ok(Ours { key: SecretKey::from_bytes(name), seal })
    }
    pub(crate) fn name(&self) -> PublicKey {
        self.key.public()
    }
    /// The same facts always close to the same bytes. This cipher is made for that: all it gives away is that two notes are
    /// the same.
    pub(crate) fn close(&self, facts: &[Fact]) -> R<Closed> {
        let row = |f: &Fact| (hex(&f.about), f.what.clone(), f.spot, f.value.clone(), f.at);
        let mut note = serde_json::to_vec(&(SHAPE, facts.iter().map(row).collect::<Vec<Row>>()))?;
        self.seal
            .seal_in_place_append_tag(Nonce::assume_unique_for_key([0; NONCE_LEN]), Aad::empty(), &mut note)
            .map_err(|_| "couldn't close the note")?;
        let (by, print) = (self.name(), Print::of(&note));
        let number = facts.iter().map(|f| f.at).max().and_then(|at| at.try_into().ok()).unwrap_or(0);
        Ok(Closed { notice: list::seal(&Latest { by, number, list: print }, &self.key)?, print, note })
    }
    pub(crate) fn open(&self, mut note: Vec<u8>) -> R<Vec<Fact>> {
        let nonce = Nonce::assume_unique_for_key([0; NONCE_LEN]);
        let said = self.seal.open_in_place(nonce, Aad::empty(), &mut note).map_err(|_| Fault::NotSigned)?;
        let (shape, rows): (u32, serde_json::Value) = serde_json::from_slice(said)?;
        if shape != SHAPE {
            return Err(Fault::Newer.into());
        }
        let rows: Vec<Row> = serde_json::from_value(rows)?;
        let fact = |(about, what, spot, value, at): Row| Some(Fact { about: unhex(&about)?, what, spot, value, at });
        Ok(rows.into_iter().filter_map(fact).collect())
    }

    /// Swaps what's new with one place, and says how many facts were new here. A note that's
    /// lost or damaged is only written again, because every device has everything it knows.
    pub(crate) fn swap(&self, shelf: &Shelf, with: &mut dyn Spot) -> R<usize> {
        let (name, mut mine) = (Thing::Newest(self.name()), self.close(&shelf.facts()?)?);
        let (mut heard, mut same) = (0, false);
        let theirs = match with.get(name, Latest::MOST)?.map(|notice| list::open::<Latest>(&notice, self.name())) {
            Some(Err(Fault::Newer)) => return Err(Fault::Newer.into()),
            theirs => theirs.and_then(Result::ok).map(|notice| notice.list),
        };
        if let Some(theirs) = theirs {
            let note = if theirs == mine.print { None } else { with.get(Thing::File(theirs), MOST)? };
            if let Some(note) = note.filter(|note| Print::of(note) == theirs) {
                heard = shelf.hear(&self.open(note)?)?;
                mine = self.close(&shelf.facts()?)?;
            }
            same = theirs == mine.print;
        }
        if !same {
            with.put(name, &mine)?;
        }
        Ok(heard)
    }
}

/// Somewhere a note can be: another of your devices, or a folder that something else carries about.
pub(crate) trait Spot {
    fn get(&mut self, thing: Thing, most: u64) -> R<Option<Vec<u8>>>;
    fn put(&mut self, name: Thing, what: &Closed) -> R<()>;
}
/// Another of your devices, over a private line.
pub(crate) struct Device(pub(crate) Line);
impl Device {
    pub(crate) fn at(text: &str) -> R<Device> {
        let to = link(text)?;
        if to.plain { Err("A plain server can't be one of your devices".into()) } else { Ok(Device(Line::new(to))) }
    }
}
impl Spot for Device {
    fn get(&mut self, thing: Thing, most: u64) -> R<Option<Vec<u8>>> {
        match self.0.get(thing, most) {
            Err(e) if matches!(e.downcast_ref(), Some(Stop::Missing)) => match thing {
                // It changed since we asked.
                Thing::File(_) => Ok(None),
                _ => Err("it doesn't know this device. Pair them again".into()),
            },
            got => got.map(Some),
        }
    }
    fn put(&mut self, name: Thing, what: &Closed) -> R<()> {
        self.0.give(name, &what.note)
    }
}
/// A folder, laid out like any dock. iCloud, Dropbox or a USB stick can carry it, and none of them can read it.
pub(crate) struct Folder(pub(crate) PathBuf);
impl Folder {
    fn at(&self, thing: Thing) -> PathBuf {
        self.0.join(thing.path().trim_start_matches('/'))
    }
}
impl Spot for Folder {
    fn get(&mut self, thing: Thing, most: u64) -> R<Option<Vec<u8>>> {
        let at = self.at(thing);
        match fs::metadata(&at) {
            Ok(m) if m.len() > most => Err(Fault::TooBig.into()),
            Ok(_) => Ok(Some(fs::read(at)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && self.0.is_dir() => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    fn put(&mut self, name: Thing, what: &Closed) -> R<()> {
        let was = self.get(name, Latest::MOST)?;
        for (thing, bytes) in [(Thing::File(what.print), &what.note), (name, &what.notice)] {
            let at = self.at(thing);
            fs::create_dir_all(at.parent().unwrap_or(&self.0))?;
            disk::secret(&at, bytes)?;
        }
        // Only the note this one takes over from. Another device may be in the middle of leaving one.
        let Thing::Newest(by) = name else { return Ok(()) };
        let was = was.and_then(|was| list::open::<Latest>(&was, by).ok()).filter(|was| was.list != what.print);
        was.map_or(Ok(()), |was| match fs::remove_file(self.at(Thing::File(was.list))) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn fact(about: u8, value: &str, at: i64) -> Fact {
        Fact { about: vec![about; 32], what: "place".into(), spot: 0, value: value.into(), at }
    }
    struct Desk(std::path::PathBuf);
    impl Desk {
        fn new(name: &str) -> Desk {
            let at = std::env::temp_dir().join(format!("ferry-ours-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&at);
            fs::create_dir_all(at.join("notes")).unwrap();
            Desk(at)
        }
        fn shelf(&self, n: usize) -> Shelf {
            Shelf::open(&self.0.join(format!("home{n}")), &self.0.join(format!("shelf{n}"))).unwrap()
        }
    }
    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_note_opens_only_for_your_own_devices() {
        let (mine, theirs) = (Ours::from(&[1; 32]).unwrap(), Ours::from(&[2; 32]).unwrap());
        let facts = [fact(1, "12", 5), fact(2, "", 9)];
        let (one, two) = (mine.close(&facts).unwrap(), mine.close(&facts).unwrap());
        assert!(one.print == two.print && one.note == two.note && one.notice == two.notice);
        assert_eq!(mine.open(one.note.clone()).unwrap(), facts);
        assert!(theirs.open(one.note.clone()).is_err() && mine.name() != theirs.name());
        assert!(mine.close(&[fact(1, "13", 5), fact(2, "", 9)]).unwrap().print != one.print);
        for i in [0, one.note.len() / 2, one.note.len() - 1] {
            let mut bent = one.note.clone();
            bent[i] ^= 1;
            assert!(mine.open(bent).is_err());
        }
        assert!(Ours::from(&[1; 31]).is_err());
    }
    #[test]
    fn what_a_newer_app_says_is_passed_on() {
        let desk = Desk::new("newer");
        let (ours, old, last) = (Ours::from(&[5; 32]).unwrap(), desk.shelf(1), desk.shelf(2));
        let mut notes = Folder(desk.0.join("notes"));
        let new = Fact { what: "not-known-yet".into(), ..fact(1, "anything", 7) };
        old.hear(std::slice::from_ref(&new)).unwrap();
        ours.swap(&old, &mut notes).unwrap();
        ours.swap(&last, &mut notes).unwrap();
        assert_eq!(last.facts().unwrap(), [new]);
    }
    #[test]
    fn a_clock_that_is_years_wrong_changes_nothing() {
        let desk = Desk::new("clock");
        let (ours, ahead, right) = (Ours::from(&[6; 32]).unwrap(), desk.shelf(1), desk.shelf(2));
        let mut notes = Folder(desk.0.join("notes"));
        let (now, year) = (right.tick().unwrap(), 365 * 24 * 60 * 60 * 1000);
        ahead.hear(&[fact(1, "30", now + 9 * year)]).unwrap();
        ours.swap(&ahead, &mut notes).unwrap();
        ours.swap(&right, &mut notes).unwrap();
        // What you do next, on the one whose clock is right, still comes later. So does what the other does after that.
        let next = fact(1, "31", right.tick().unwrap());
        assert_eq!(right.hear(std::slice::from_ref(&next)).unwrap(), 1);
        ours.swap(&right, &mut notes).unwrap();
        ours.swap(&ahead, &mut notes).unwrap();
        assert!(ahead.tick().unwrap() > next.at);
        assert_eq!(ahead.facts().unwrap(), [next]);
    }
    #[test]
    fn a_folder_mends_itself_and_keeps_one_note() {
        let desk = Desk::new("folder");
        let (ours, a, b) = (Ours::from(&[3; 32]).unwrap(), desk.shelf(1), desk.shelf(2));
        let mut notes = Folder(desk.0.join("notes"));
        a.hear(&[fact(1, "3", 10)]).unwrap();
        ours.swap(&a, &mut notes).unwrap();
        assert_eq!(ours.swap(&b, &mut notes).unwrap(), 1);
        b.hear(&[fact(1, "", 11)]).unwrap();
        ours.swap(&b, &mut notes).unwrap();
        assert_eq!(ours.swap(&a, &mut notes).unwrap(), 1);
        assert_eq!(a.facts().unwrap(), [fact(1, "", 11)]);
        let kept = || fs::read_dir(notes.0.join("f")).unwrap().map(|f| f.unwrap().path()).collect::<Vec<_>>();
        assert_eq!(kept().len(), 1);
        // Half a file came across, then none of it, then a notice that's nonsense.
        let note = kept().remove(0);
        fs::write(&note, b"half").unwrap();
        assert_eq!(ours.swap(&a, &mut Folder(notes.0.clone())).unwrap(), 0);
        b.hear(&[fact(2, "7", 20)]).unwrap();
        fs::remove_file(&note).unwrap();
        assert_eq!(ours.swap(&b, &mut Folder(notes.0.clone())).unwrap(), 0);
        assert_eq!(ours.swap(&a, &mut Folder(notes.0.clone())).unwrap(), 1);
        let notice = notes.at(Thing::Newest(ours.name()));
        fs::write(notice, b"{}").unwrap();
        ours.swap(&a, &mut Folder(notes.0.clone())).unwrap();
        assert_eq!(ours.swap(&b, &mut Folder(notes.0.clone())).unwrap(), 0);
        assert!(ours.swap(&b, &mut Folder(desk.0.join("unplugged"))).is_err());
    }
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(24))]
        /// Three devices do things and swap in any order. Once they've all swapped, they agree, and on the latest of each.
        #[test]
        fn devices_agree(steps in prop::collection::vec((0usize..3, any::<bool>(), 0u8..4, 0u8..3, 0i64..6), 1..30)) {
            let desk = Desk::new("agree");
            let ours = Ours::from(&[4; 32]).unwrap();
            let all = [desk.shelf(0), desk.shelf(1), desk.shelf(2)];
            let mut notes = Folder(desk.0.join("notes"));
            let mut latest = std::collections::BTreeMap::<Vec<u8>, (i64, String)>::new();
            for (who, swap, about, value, at) in steps {
                if swap {
                    ours.swap(&all[who], &mut notes).unwrap();
                } else {
                    let f = fact(about, ["", "1", "2"][value as usize], at);
                    all[who].hear(std::slice::from_ref(&f)).unwrap();
                    let kept = latest.entry(f.about).or_default();
                    *kept = kept.clone().max((f.at, f.value));
                }
            }
            for who in [0, 1, 2, 0, 1] {
                ours.swap(&all[who], &mut notes).unwrap();
            }
            for shelf in &all {
                let has: std::collections::BTreeMap<_, _> =
                    shelf.facts().unwrap().into_iter().map(|f| (f.about, (f.at, f.value))).collect();
                prop_assert_eq!(&has, &latest);
            }
        }
    }
}
