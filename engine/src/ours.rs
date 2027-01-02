//! All of your own devices. They share one secret, and everything else comes from it: a name that only they know, and what
//! closes the notes left under it. A note is every fact a device knows about what you've read. Whoever carries one can't
//! open it, and it doesn't matter how old it is or who brought it.
use crate::{
    R,
    answers::{hex, unhex},
    copy::link,
    disk,
    line::{Line, Place, Stop},
    shelf::{Fact, Shelf},
    way::Way,
};
use aws_lc_rs::{
    aead::{AES_256_GCM_SIV, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    hkdf::{HKDF_SHA512, KeyType, Salt},
};
use ferry_core::{
    Fault, Print, PublicKey, SecretKey,
    format::Latest,
    http::{Caller, Thing},
    list::{self, List},
};
use std::{collections::HashSet, fs, path::Path};

/// The most one note may be. Finishing ten thousand chapters makes about an eighth of this.
pub(crate) const MOST: u64 = 16 << 20;
/// The most pieces one can be in.
const PIECES: usize = 256;
const FILE: &str = "ours";

pub(crate) struct Long(pub(crate) usize);
impl KeyType for Long {
    fn len(&self) -> usize {
        self.0
    }
}
pub(crate) struct Ours {
    key: SecretKey,
    seal: LessSafeKey,
    /// How one of your devices proves to another that it's yours.
    way: Way,
}
/// A note, closed, and the notice that leads to it. Two devices that know the same things make exactly the same one, so one
/// small question says whether there's anything new. A long one is split, and then only the pieces that differ are fetched.
pub(crate) struct Closed {
    pub(crate) notice: Vec<u8>,
    pub(crate) print: Print,
    /// The pieces it's in, if it's a long one, and then the note itself.
    notes: Vec<(Print, Vec<u8>)>,
}
impl Closed {
    pub(crate) fn note(&self, print: &Print) -> Option<&Vec<u8>> {
        self.notes.iter().find(|(p, _)| p == print).map(|(_, note)| note)
    }
}
/// What somebody's note says, as much as we could get of it.
#[derive(Default)]
struct Heard {
    /// Facts that may be new to us.
    said: Vec<Fact>,
    missing: bool,
    /// Every note it's made of. We didn't ask for the ones we have too.
    notes: Vec<Print>,
}
/// What's in a note: things you did, or the notes that hold them.
enum Inside {
    Facts(Vec<Fact>),
    Notes(Vec<Print>),
}
/// Facts that are always kept together, whatever else you do. They're sorted, so a piece is a stretch of the list.
fn pieces(facts: &[Fact]) -> Vec<&[Fact]> {
    let first = |f: &Fact| f.about.first().copied().unwrap_or(0);
    match facts.len() {
        0..=256 => vec![facts],
        257..=8192 => facts.chunk_by(|a, b| first(a) >> 4 == first(b) >> 4).collect(),
        _ => facts.chunk_by(|a, b| first(a) == first(b)).collect(),
    }
}

/// How a fact is written in a note: about, what, spot, value, at.
type Row = (String, String, i64, String, i64);
fn row(f: &Fact) -> Row {
    (hex(&f.about), f.what.clone(), f.spot, f.value.clone(), f.at)
}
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
    let (at, _turn) = (home.join(FILE), disk::turn(home, "ours")?);
    if again || !at.exists() {
        let mut new = [0; 32];
        getrandom::fill(&mut new).map_err(|_| "couldn't make a secret")?;
        disk::secret(&at, &new)?;
    }
    Ok(fs::read(at)?)
}
/// Stops being one of your devices, until it's paired again. What they shared is set aside.
pub(crate) fn leave(home: &Path) -> R<bool> {
    let at = home.join(FILE);
    let was = at.exists();
    if was {
        fs::rename(at, disk::free_name(home, "ours-old"))?;
    }
    Ok(was)
}
pub(crate) fn join(home: &Path, secret: &[u8]) -> R<Ours> {
    let ours = Ours::from(secret)?;
    disk::make(home)?;
    disk::secret(&home.join(FILE), secret)?;
    Ok(ours)
}

/// Made by itself, because the rest takes long and this is asked for with every page.
fn way_in(secret: &[u8]) -> R<Way> {
    let (root, mut way) = (Salt::new(HKDF_SHA512, b"ferry devices 1").extract(secret), [0; 32]);
    let made = root.expand(&[b"way in"], Long(32)).and_then(|okm| okm.fill(&mut way));
    made.map_err(|_| "couldn't make a key")?;
    Ok(Way::new(Caller::Mine, Print::from_bytes(way)))
}
/// What your other devices come in with.
pub(crate) fn way(home: &Path) -> R<Option<Way>> {
    match fs::read(home.join(FILE)) {
        Ok(secret) if secret.len() == 32 => way_in(&secret).map(Some),
        Ok(_) => Err("What your devices share is damaged. Pair this one again".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl Ours {
    pub(crate) fn from(secret: &[u8]) -> R<Ours> {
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
        Ok(Ours { key: SecretKey::from_bytes(name), seal, way: way_in(secret)? })
    }
    pub(crate) fn way(&self) -> Way {
        self.way.clone()
    }
    pub(crate) fn name(&self) -> PublicKey {
        self.key.public()
    }
    /// The same words always close to the same bytes. This cipher is made for that: all it gives away is that two notes are
    /// the same.
    fn shut(&self, inside: serde_json::Value) -> R<(Print, Vec<u8>)> {
        self.sealed(serde_json::to_vec(&(SHAPE, inside))?)
    }
    fn sealed(&self, mut note: Vec<u8>) -> R<(Print, Vec<u8>)> {
        self.seal
            .seal_in_place_append_tag(Nonce::assume_unique_for_key([0; NONCE_LEN]), Aad::empty(), &mut note)
            .map_err(|_| "couldn't close the note")?;
        Ok((Print::of(&note), note))
    }
    fn shut_facts<'a>(&self, facts: impl IntoIterator<Item = &'a Fact>) -> R<(Print, Vec<u8>)> {
        self.shut(facts.into_iter().map(|f| serde_json::json!(row(f))).collect())
    }
    pub(crate) fn close(&self, facts: &[Fact]) -> R<Closed> {
        let mut all = pieces(facts).into_iter().map(|some| self.shut_facts(some)).collect::<R<Vec<_>>>()?;
        if all.len() > 1 {
            all.push(self.shut(all.iter().map(|(print, _)| print.to_string()).collect())?);
        }
        let (by, print) = (self.name(), all.last().ok_or("a note is never nothing")?.0);
        let number = facts.iter().map(|f| f.at).max().and_then(|at| at.try_into().ok()).unwrap_or(0);
        let notice = list::seal(&Latest { shelf: None, by, number, list: print }, &self.key)?;
        Ok(Closed { notice, print, notes: all })
    }
    fn unseal<'a>(&self, note: &'a mut [u8]) -> R<&'a [u8]> {
        let nonce = Nonce::assume_unique_for_key([0; NONCE_LEN]);
        Ok(self.seal.open_in_place(nonce, Aad::empty(), note).map_err(|_| Fault::NotSigned)?)
    }
    fn look_in(&self, mut note: Vec<u8>) -> R<Inside> {
        Self::json_note(self.unseal(&mut note)?)
    }
    fn json_note(said: &[u8]) -> R<Inside> {
        let (shape, inside): (u32, Vec<serde_json::Value>) = serde_json::from_slice(said)?;
        if shape != SHAPE {
            return Err(Fault::Newer.into());
        }
        if inside.first().is_some_and(serde_json::Value::is_string) {
            let prints = inside.iter().map(|p| Print::read(p.as_str()?)).collect::<Option<Vec<_>>>();
            return prints.filter(|all| all.len() <= PIECES).map(Inside::Notes).ok_or_else(|| Fault::BadList.into());
        }
        let rows: Vec<Row> = serde_json::from_value(inside.into())?;
        let fact = |(about, what, spot, value, at): Row| Some(Fact { about: unhex(&about)?, what, spot, value, at });
        Ok(Inside::Facts(rows.into_iter().filter_map(fact).collect()))
    }
    /// What another of your devices gave us, which is only ever what's new to us.
    pub(crate) fn open(&self, mut note: Vec<u8>) -> R<Vec<Fact>> {
        let said = self.unseal(&mut note)?;
        if let Some(rows) = said.strip_prefix(&[compact::VERSION]) {
            return compact::read(rows);
        }
        match Self::json_note(said)? {
            Inside::Facts(facts) => Ok(facts),
            Inside::Notes(_) => Err(Fault::BadList.into()),
        }
    }
    /// Reads somebody's note, except for the pieces we have too.
    fn fetch(&self, top: Print, mine: &Closed, with: &mut dyn Spot) -> R<Heard> {
        let mut heard = Heard { notes: vec![top], ..Heard::default() };
        let (mut turn, mut next) = (0, Some(top));
        while let Some(print) = next {
            let local = mine.note(&print).is_some();
            let note = if local { None } else { with.get(Thing::File(print), MOST)? };
            match note.filter(|note| Print::of(note) == print).map(|note| self.look_in(note)).transpose()? {
                Some(Inside::Facts(facts)) => heard.said.extend(facts),
                Some(Inside::Notes(some)) if turn == 0 => heard.notes.extend(some),
                Some(Inside::Notes(_)) => return Err(Fault::BadList.into()),
                None => heard.missing |= !local,
            }
            turn += 1;
            next = heard.notes.get(turn).copied();
        }
        Ok(heard)
    }

    /// Swaps what's new with one place, and says how many facts were new here. Only what the other doesn't have is given. A
    /// note that's lost or damaged is only written again, because every device has everything it knows.
    pub(crate) fn swap(&self, shelf: &Shelf, with: &mut dyn Spot) -> R<usize> {
        self.swap_limit(shelf, with, MOST as usize)
    }
    fn swap_limit(&self, shelf: &Shelf, with: &mut dyn Spot, limit: usize) -> R<usize> {
        // An unreachable device or folder needs no copy of our reading history.
        let name = Thing::Newest(self.name());
        let theirs = match with.get(name, Latest::MOST)?.map(|notice| list::open::<Latest>(&notice, self.name())) {
            Some(Err(Fault::Newer)) => return Err(Fault::Newer.into()),
            theirs => theirs.and_then(Result::ok).map(|notice| notice.list),
        };
        let facts = shelf.facts()?;
        let mine = self.close(&facts)?;
        // A folder can deliver the notice before its files. Only a shelf that already had
        // the complete snapshot can safely replace it when one of those files is absent.
        let folder = with.folder().is_some();
        let last = if folder { shelf.own("complete note")? } else { None };
        let remember = |print: Print| -> R<()> {
            if folder {
                let value = print.to_string();
                if last.as_ref() != Some(&value) {
                    shelf.set("complete note", &value)?;
                }
            }
            Ok(())
        };
        if theirs == Some(mine.print) {
            remember(mine.print)?;
            return Ok(0);
        }
        if let Some(f) = with.folder() {
            f.load(shelf)?;
        }
        let Heard { said, notes, missing } = theirs.map_or(Ok(Heard::default()), |top| self.fetch(top, &mine, with))?;
        if folder && missing && theirs.map(|p| p.to_string()) != last {
            return Err("Part of the shared folder is missing. Try again when it arrives, or sync from a device with the complete history.".into());
        }
        let news = shelf.hear(&said)?;
        let now = shelf.facts()?;
        let all = self.close(&now)?;
        if theirs != Some(all.print) {
            // They have what they told us, and every piece that was the same.
            let ours = pieces(&facts).into_iter().zip(&mine.notes).filter(|(_, (print, _))| notes.contains(print));
            let known: HashSet<&Fact> = said.iter().chain(ours.flat_map(|(some, _)| some)).collect();
            let new = now.iter().filter(|f| !known.contains(f));
            if folder {
                with.put(name, &all, &self.shut_facts(new)?.1, &notes)?;
            } else {
                self.push(new, limit, with.push_format(), |bytes| with.put(name, &all, bytes, &notes))?;
            }
        }
        if let Some(f) = with.folder() {
            f.save(shelf, &all)?;
        }
        remember(all.print)?;
        Ok(news)
    }
}

/// Somewhere a note can be: another of your devices, or a folder that something else carries about.
pub(crate) trait Spot {
    fn push_format(&self) -> PushFormat {
        PushFormat::Json
    }
    fn folder(&mut self) -> Option<&mut Folder> {
        None
    }
    fn get(&mut self, thing: Thing, most: u64) -> R<Option<Vec<u8>>>;
    /// Gives `all` of it, or only what's `new` there. `old` is the notes it takes over from.
    fn put(&mut self, name: Thing, all: &Closed, new: &[u8], old: &[Print]) -> R<()>;
}
/// Another of your devices, over a private line.
pub(crate) struct Device(pub(crate) Line);
impl Device {
    pub(crate) fn at(text: &str, ours: &Ours) -> R<Device> {
        let to = Place { way: Some(ours.way()), ..link(text)? };
        if to.plain { Err("A plain server can't be one of your devices".into()) } else { Ok(Device(Line::new(to))) }
    }
}
impl Spot for Device {
    fn push_format(&self) -> PushFormat {
        if self.0.compact_push { PushFormat::Cbor } else { PushFormat::Json }
    }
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
    fn put(&mut self, name: Thing, _: &Closed, new: &[u8], _: &[Print]) -> R<()> {
        self.0.give(name, new)
    }
}
mod compact;
mod folder;
#[cfg(test)]
mod measure;
mod push;
pub(crate) use folder::{Folder, Left};
use push::PushFormat;

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn fact(about: u8, value: &str, at: i64) -> Fact {
        Fact { about: vec![about; 32], what: "place".into(), spot: 0, value: value.into(), at }
    }
    #[test]
    fn direct_batches_include_escaping_commas_and_seal_in_the_limit() -> R<()> {
        let ours = Ours::from(&[3; 32])?;
        let facts = (1..=5).map(|n| Fact { what: "note".into(), ..fact(n, "海\n\"\\", 9) }).collect::<Vec<_>>();
        let limit = ours.shut_facts(&facts[..2])?.1.len();
        let mut received = vec![];
        ours.push(facts.iter(), limit, PushFormat::Json, |bytes| {
            assert!(bytes.len() <= limit);
            received.push(bytes.to_vec());
            Ok(())
        })?;
        assert_eq!(received.len(), 3);
        for (bytes, expected) in received.iter().zip(facts.chunks(2)) {
            assert_eq!(*bytes, ours.shut_facts(expected)?.1);
            assert_eq!(ours.open(bytes.clone())?, expected);
        }
        let small = ours.shut_facts(&facts[..1])?.1.len() - 1;
        assert!(ours.push(facts.iter(), small, PushFormat::Json, |_| panic!("oversized request")).is_err());
        ours.push([].iter(), limit, PushFormat::Json, |_| panic!("empty request"))
    }

    #[test]
    fn only_the_shelf_decides_whether_a_page_makes_sense() -> R<()> {
        let desk = Desk::new("push-meaning");
        let ours = Ours::from(&[3; 32])?;
        let facts = [fact(1, "0", 9), fact(2, "4", 9)];
        assert!(!facts[0].fits());
        for (n, format) in [PushFormat::Json, PushFormat::Cbor].into_iter().enumerate() {
            let shelf = desk.shelf(n);
            ours.push(facts.iter(), 250, format, |bytes| {
                let received = ours.open(bytes.to_vec())?;
                assert_eq!(received, facts);
                shelf.hear(&received)?;
                Ok(())
            })?;
            assert_eq!(shelf.facts()?, facts[1..]);
        }
        Ok(())
    }

    #[test]
    fn interrupted_direct_push_retries_only_missing_facts_and_keeps_removals() -> R<()> {
        for format in [PushFormat::Json, PushFormat::Cbor] {
            interrupted_push(format)?;
        }
        Ok(())
    }
    fn interrupted_push(format: PushFormat) -> R<()> {
        struct Direct<'a> {
            format: PushFormat,
            ours: &'a Ours,
            peer: &'a Shelf,
            snapshot: Option<Closed>,
            sent: Vec<Fact>,
            interrupt: bool,
        }
        impl Spot for Direct<'_> {
            fn push_format(&self) -> PushFormat {
                self.format
            }
            fn get(&mut self, thing: Thing, _: u64) -> R<Option<Vec<u8>>> {
                Ok(match thing {
                    Thing::Newest(_) => {
                        Some(self.snapshot.insert(self.ours.close(&self.peer.facts()?)?).notice.clone())
                    }
                    Thing::File(p) => self.snapshot.as_ref().and_then(|s| s.note(&p).cloned()),
                    _ => None,
                })
            }
            fn put(&mut self, _: Thing, _: &Closed, new: &[u8], _: &[Print]) -> R<()> {
                assert!(new.len() as u64 <= MOST);
                let marker = if self.format == PushFormat::Cbor { 2 } else { b'[' };
                assert_eq!(self.ours.unseal(&mut new.to_vec())?.first(), Some(&marker));
                let facts = self.ours.open(new.to_vec())?;
                self.peer.hear(&facts)?;
                self.sent.extend(facts);
                if self.interrupt {
                    return Err("reply lost".into());
                }
                Ok(())
            }
        }
        let desk = Desk::new("direct-retry");
        let (ours, here, there) = (Ours::from(&[3; 32])?, desk.shelf(1), desk.shelf(2));
        let facts = (1..=12).map(|n| fact(n, if n == 1 || n == 12 { "" } else { "4" }, 9)).collect::<Vec<_>>();
        here.hear(&facts)?;
        there.hear(&[fact(1, "8", 2), fact(12, "8", 2)])?;
        let mut direct = Direct { format, ours: &ours, peer: &there, snapshot: None, sent: vec![], interrupt: true };
        assert!(ours.swap_limit(&here, &mut direct, 250).is_err());
        assert!(!direct.sent.is_empty() && direct.sent.len() < facts.len());
        direct.interrupt = false;
        ours.swap_limit(&here, &mut direct, 250)?;
        assert_eq!(direct.sent, facts);
        assert_eq!(here.facts()?, there.facts()?);
        direct.sent.clear();
        ours.swap(&here, &mut direct)?;
        assert!(direct.sent.is_empty());
        Ok(())
    }
    struct Desk(std::path::PathBuf);
    impl Desk {
        fn new(name: &str) -> Desk {
            let at = std::env::temp_dir().join(format!("ferry-ours-{name}-{}", getrandom::u64().unwrap()));
            fs::create_dir(&at).unwrap();
            fs::create_dir(at.join("notes")).unwrap();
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
        assert!(one.print == two.print && one.notes == two.notes && one.notice == two.notice);
        let note = &one.notes[0].1;
        assert_eq!(mine.open(note.clone()).unwrap(), facts);
        assert!(theirs.open(note.clone()).is_err() && mine.name() != theirs.name());
        assert!(mine.close(&[fact(1, "13", 5), fact(2, "", 9)]).unwrap().print != one.print);
        for i in [0, note.len() / 2, note.len() - 1] {
            let mut bent = note.clone();
            bent[i] ^= 1;
            assert!(mine.open(bent).is_err());
        }
        assert!(Ours::from(&[1; 31]).is_err());
    }
    /// Counts what goes over the line.
    struct Counted(Folder, usize, usize);
    impl Spot for Counted {
        fn folder(&mut self) -> Option<&mut Folder> {
            Some(&mut self.0)
        }
        fn get(&mut self, thing: Thing, most: u64) -> R<Option<Vec<u8>>> {
            let got = self.0.get(thing, most)?;
            self.1 += got.as_ref().map_or(0, Vec::len);
            Ok(got)
        }
        fn put(&mut self, name: Thing, all: &Closed, new: &[u8], old: &[Print]) -> R<()> {
            self.2 += new.len();
            self.0.put(name, all, new, old)
        }
    }
    #[test]
    fn one_change_among_thousands_is_a_small_answer() {
        let desk = Desk::new("long");
        let (ours, a, b) = (Ours::from(&[7; 32]).unwrap(), desk.shelf(1), desk.shelf(2));
        let some =
            |n: u32| Fact { about: Print::of(&n.to_le_bytes()).as_bytes().into(), ..fact(0, "123", 1_800_000_000_000) };
        // More than 8,192, so it's in 256 pieces.
        let large = std::env::var("FERRY_LARGE_SYNC").as_deref() == Ok("1");
        let count = if large { 20_000 } else { 8_500 };
        let all: Vec<Fact> = (0..count).map(some).collect();
        a.hear(&all).unwrap();
        let mut notes = Counted(Folder::new(desk.0.join("notes")), 0, 0);
        ours.swap(&a, &mut notes).unwrap();
        assert_eq!(ours.swap(&b, &mut notes).unwrap(), all.len());
        assert_eq!(notes.2, ours.shut_facts(&a.facts().unwrap()).unwrap().1.len(), "the second had nothing to give");
        // Reopen both the shelf and the folder. No in-memory cache survives.
        drop(b);
        let b = desk.shelf(2);
        let mut notes = Counted(Folder::new(desk.0.join("notes")), 0, 0);
        b.hear(&[Fact { value: "124".into(), at: 1_800_000_000_001, ..some(5) }]).unwrap();
        ours.swap(&b, &mut notes).unwrap();
        let (read, written) = notes.0.traffic;
        eprintln!("{count} entries, one edit: {read} folder bytes read, {written} written");
        assert!(read < 50_000 && written < 50_000);
        if large {
            // Repeat exactly the same edit against a second copy with no cached stamps.
            let mut cold = Folder::new(desk.0.join("cold"));
            let original = ours.close(&a.facts().unwrap()).unwrap();
            cold.put(Thing::Newest(ours.name()), &original, &[], &[]).unwrap();
            cold.traffic = (0, 0);
            let fresh = desk.shelf(4);
            fresh.hear(&b.facts().unwrap()).unwrap();
            ours.swap(&fresh, &mut cold).unwrap();
            let (uncached, sent) = cold.traffic;
            eprintln!("without stamps: {uncached} folder bytes read, {sent} written");
            assert_eq!(sent, written);
            assert!(uncached > read * 50);
            let name = Thing::Newest(ours.name());
            assert_eq!(cold.get(name, Latest::MOST).unwrap(), notes.0.get(name, Latest::MOST).unwrap());
            assert_eq!(fresh.facts().unwrap(), b.facts().unwrap());
        }
        assert_eq!(ours.swap(&a, &mut notes).unwrap(), 1);
        assert_eq!(a.facts().unwrap(), b.facts().unwrap());
        assert!(notes.1 < 100_000 && notes.2 < 1000, "{} came and {} went", notes.1, notes.2);
        let kept = || fs::read_dir(desk.0.join("notes/f")).unwrap().count();
        assert_eq!(kept(), 257, "nothing old is left behind");
        // Replacing an unchanged piece with equally many wrong bytes invalidates its stamp.
        let closed = ours.close(&b.facts().unwrap()).unwrap();
        let (p, bytes) = &closed.notes[0];
        let at = notes.0.at(Thing::File(*p));
        disk::secret(&at, &vec![0; bytes.len()]).unwrap();
        let other = (0..count).find(|&n| some(n).about[0] == 255).unwrap();
        b.hear(&[Fact { value: "126".into(), at: 1_800_000_000_002, ..some(other) }]).unwrap();
        ours.swap(&b, &mut notes).unwrap();
        assert_eq!(fs::read(&at).unwrap(), *bytes);
        assert_eq!(ours.swap(&a, &mut notes).unwrap(), 1);
        // A piece and the list of them are lost. Whoever has something to say puts them back.
        let mut files: Vec<_> = fs::read_dir(desk.0.join("notes/f")).unwrap().map(|f| f.unwrap().path()).collect();
        files.sort_by_key(|f| fs::metadata(f).unwrap().len());
        fs::remove_file(&files[0]).unwrap();
        fs::write(&files[256], b"half").unwrap();
        b.hear(&[Fact { value: "125".into(), at: 1_800_000_000_002, ..some(5) }]).unwrap();
        ours.swap(&b, &mut notes).unwrap();
        assert_eq!(ours.swap(&a, &mut notes).unwrap(), 1);
        assert_eq!(ours.swap(&desk.shelf(3), &mut notes).unwrap(), all.len());
    }
    #[test]
    fn what_a_newer_app_says_is_passed_on() {
        let desk = Desk::new("newer");
        let (ours, old, last) = (Ours::from(&[5; 32]).unwrap(), desk.shelf(1), desk.shelf(2));
        let mut notes = Folder::new(desk.0.join("notes"));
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
        let mut notes = Folder::new(desk.0.join("notes"));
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
    fn a_new_notice_arriving_during_publication_survives() -> R<()> {
        let desk = Desk::new("racing");
        let ours = Ours::from(&[8; 32])?;
        let mut folder = Folder::new(desk.0.join("notes"));
        let name = Thing::Newest(ours.name());
        let a = ours.close(&[fact(1, "1", 10)])?;
        let b = ours.close(&[fact(2, "2", 11)])?;
        assert!(folder.get(name, Latest::MOST)?.is_none());
        folder.put(name, &a, &[], &[])?;
        assert!(folder.get(name, Latest::MOST)?.is_some());
        let mut other = Folder::new(folder.root.clone());
        other.get(name, Latest::MOST)?;
        other.put(name, &b, &[], &[])?;
        assert!(folder.put(name, &a, &[], &[b.print]).is_err());
        assert_eq!(folder.get(name, Latest::MOST)?, Some(b.notice));
        assert!(folder.at(Thing::File(b.print)).exists());
        Ok(())
    }
    #[test]
    fn a_late_piece_cannot_replace_the_complete_history() -> R<()> {
        let desk = Desk::new("late");
        let (ours, a, b) = (Ours::from(&[8; 32])?, desk.shelf(1), desk.shelf(2));
        let mut folder = Folder::new(desk.0.join("notes"));
        let facts: Vec<_> = (0u32..300)
            .map(|n| Fact { about: Print::of(&n.to_le_bytes()).as_bytes().into(), ..fact(1, "4", 10) })
            .collect();
        a.hear(&facts)?;
        // Both devices use the same window number. Neither draft belongs to the shared history.
        let draft = |text: &str| {
            serde_json::json!({
                "op": "save", "window": 1, "revision": 0,
                "record": {"version": 2, "intent": "draft", "draft": text,
                           "primary": {"release": "a".repeat(64), "place": "1"}}
            })
            .to_string()
        };
        let load = r#"{"op":"load","window":1}"#;
        let mine = a.window_state(&draft("Desk only"))?;
        let other = b.window_state(&draft("Phone only"))?;
        ours.swap(&a, &mut folder)?;
        let notice = folder.at(Thing::Newest(ours.name()));
        let original = fs::read(&notice)?;
        let late = folder.at(Thing::File(ours.close(&a.facts()?)?.notes[0].0));
        let piece = fs::read(&late)?;
        fs::remove_file(&late)?;
        b.hear(&[fact(2, "6", 20)])?;
        let result = ours.swap(&b, &mut folder);
        assert!(fs::read(&notice)? == original, "a partial download replaced the complete notice");
        assert!(result.is_err());
        assert_eq!(b.window_state(load)?, other);
        fs::write(&late, piece)?;
        ours.swap(&b, &mut folder)?;
        let c = desk.shelf(3);
        assert_eq!(ours.swap(&c, &mut folder)?, 301);
        assert_eq!(b.facts()?, c.facts()?);
        // The cache is local and disposable. A damaged cache cannot change the facts.
        c.set("note stamps", "incomplete")?;
        folder.traffic = (0, 0);
        assert_eq!(ours.swap(&c, &mut folder)?, 0);
        assert_eq!(folder.traffic, (fs::metadata(&notice)?.len() as usize, 0));
        c.hear(&[fact(2, "8", 21)])?;
        ours.swap(&c, &mut folder)?;
        assert_eq!(ours.swap(&b, &mut folder)?, 1);
        assert_eq!(b.facts()?, c.facts()?);
        ours.swap(&a, &mut folder)?;
        assert_eq!(a.facts()?, c.facts()?);
        assert_eq!(a.window_state(load)?, mine);
        assert_eq!(b.window_state(load)?, other);
        assert!(c.window_state(load)?["record"].is_null());
        Ok(())
    }
    #[test]
    fn a_folder_mends_itself_and_keeps_one_note() {
        let desk = Desk::new("folder");
        let (ours, a, b) = (Ours::from(&[3; 32]).unwrap(), desk.shelf(1), desk.shelf(2));
        let mut notes = Folder::new(desk.0.join("notes"));
        a.hear(&[fact(1, "3", 10)]).unwrap();
        ours.swap(&a, &mut notes).unwrap();
        assert_eq!(ours.swap(&b, &mut notes).unwrap(), 1);
        b.hear(&[fact(1, "", 11)]).unwrap();
        ours.swap(&b, &mut notes).unwrap();
        assert_eq!(ours.swap(&a, &mut notes).unwrap(), 1);
        assert_eq!(a.facts().unwrap(), [fact(1, "", 11)]);
        let kept = || fs::read_dir(notes.root.join("f")).unwrap().map(|f| f.unwrap().path()).collect::<Vec<_>>();
        assert_eq!(kept().len(), 1);
        // Half a file came across, then none of it, then a notice that's nonsense.
        let note = kept().remove(0);
        fs::write(&note, b"half").unwrap();
        assert_eq!(ours.swap(&a, &mut Folder::new(notes.root.clone())).unwrap(), 0);
        b.hear(&[fact(2, "7", 20)]).unwrap();
        fs::remove_file(&note).unwrap();
        assert_eq!(ours.swap(&b, &mut Folder::new(notes.root.clone())).unwrap(), 0);
        assert_eq!(ours.swap(&a, &mut Folder::new(notes.root.clone())).unwrap(), 1);
        let notice = notes.at(Thing::Newest(ours.name()));
        fs::write(notice, b"{}").unwrap();
        ours.swap(&a, &mut Folder::new(notes.root.clone())).unwrap();
        assert_eq!(ours.swap(&b, &mut Folder::new(notes.root.clone())).unwrap(), 0);
        assert!(ours.swap(&b, &mut Folder::new(desk.0.join("unplugged"))).is_err());
    }
    #[test]
    fn a_newer_notice_is_left_alone() -> R<()> {
        let desk = Desk::new("newer");
        let ours = Ours::from(&[3; 32])?;
        let mut folder = Folder::new(desk.0.join("notes"));
        let at = folder.at(Thing::Newest(ours.name()));
        fs::create_dir_all(at.parent().ok_or("missing parent")?)?;
        let body = serde_json::json!({"v": list::VERSION + 1}).to_string();
        let notice = serde_json::to_vec(&serde_json::json!({
            "body": body, "key": ours.key.full(), "sig": ours.key.sign(body.as_bytes())?
        }))?;
        fs::write(&at, &notice)?;
        let error = ours.swap(&desk.shelf(1), &mut folder).unwrap_err();
        assert!(matches!(error.downcast_ref(), Some(Fault::Newer)));
        assert_eq!(fs::read(at)?, notice);
        Ok(())
    }

    #[test]
    fn changes_during_the_swap_reach_the_other_device() -> R<()> {
        struct Changing<'a>(&'a Shelf, Folder, &'a Ours);
        impl Spot for Changing<'_> {
            fn folder(&mut self) -> Option<&mut Folder> {
                Some(&mut self.1)
            }
            fn get(&mut self, thing: Thing, most: u64) -> R<Option<Vec<u8>>> {
                let got = self.1.get(thing, most)?;
                let n = if matches!(thing, Thing::Newest(_)) { 2 } else { 3 };
                self.0.hear(&[fact(n, "4", 10)])?;
                Ok(got)
            }
            fn put(&mut self, name: Thing, all: &Closed, new: &[u8], old: &[Print]) -> R<()> {
                assert_eq!(self.2.open(new.to_vec())?, [fact(2, "4", 10), fact(3, "4", 10)]);
                self.1.put(name, all, new, old)
            }
        }
        let desk = Desk::new("changing");
        let (ours, a, b) = (Ours::from(&[3; 32])?, desk.shelf(1), desk.shelf(2));
        let mut notes = Changing(&a, Folder::new(desk.0.join("notes")), &ours);
        b.hear(&[fact(1, "3", 9)])?;
        ours.swap(&b, &mut notes.1)?;
        assert_eq!(ours.swap(&a, &mut notes)?, 1);
        assert_eq!(ours.swap(&b, &mut notes.1)?, 2);
        assert_eq!(a.facts()?, b.facts()?);
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(16))]
        /// Three devices do things and swap in any order. Once they've all swapped, they agree, and on the latest of each.
        #[test]
        fn devices_agree(steps in prop::collection::vec((0usize..3, any::<bool>(), 0u8..4, 0u8..3, 0i64..6), 1..30), before in prop::sample::select(vec![0i64, 254, 300])) {
            let desk = Desk::new("agree");
            let ours = Ours::from(&[4; 32]).unwrap();
            let all = [desk.shelf(0), desk.shelf(1), desk.shelf(2)];
            // Sometimes there's enough already for a note in pieces, and one more makes it so.
            let many: Vec<Fact> = (0..before).map(|n| Fact { spot: 1 + n, ..fact((n % 251) as u8, "1", 1) }).collect();
            all[0].hear(&many).unwrap();
            let mut notes = Folder::new(desk.0.join("notes"));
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
                    shelf.facts().unwrap().into_iter().filter(|f| f.spot == 0).map(|f| (f.about, (f.at, f.value))).collect();
                prop_assert_eq!(shelf.facts().unwrap().len(), has.len() + many.len());
                prop_assert_eq!(&has, &latest);
            }
        }
    }
}
