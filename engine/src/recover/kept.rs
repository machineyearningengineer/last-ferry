//! A recovery code, and the closed copy it opens. The code is chosen by Ferry and never kept, so a folder somebody else can
//! read gives them nothing to guess at.
use crate::{
    R,
    answers::{hex, unhex},
    disk,
    ours::{Long, Ours},
    spare,
};
use aws_lc_rs::{
    aead::{AES_256_GCM_SIV, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    hkdf::{HKDF_SHA512, Salt},
};
use ferry_core::{Fault, Print, SecretKey, key::Spare};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

/// What every copy is closed for, so nothing else closed with the same kind of key opens as one.
const LABEL: &[u8] = b"ferry recovery 1";
/// A copy is a few kilobytes. Anything longer isn't one.
const MOST: u64 = 64 << 10;
/// What's left where a copy was, once a newer code took over.
const REPLACED: &[u8] = b"replaced\n";
/// How many letters a code has, and how many its bytes are: 16 to guess, and 4 that catch a slip of the pen.
const LETTERS: usize = 32;
const BYTES: usize = 16;

pub(crate) struct Code([u8; BYTES]);
impl Code {
    pub(super) fn fresh() -> R<Code> {
        let mut new = [0; BYTES];
        getrandom::fill(&mut new).map_err(|_| "couldn't make a code")?;
        Ok(Code(new))
    }
    fn check(raw: &[u8]) -> [u8; 4] {
        let all = *Print::of(&[LABEL, raw].concat()).as_bytes();
        [all[0], all[1], all[2], all[3]]
    }
    pub(super) fn write(&self) -> String {
        spare::letters(&[&self.0[..], &Code::check(&self.0)].concat())
    }
    /// Reads what somebody typed, or says what's wrong with it.
    pub(super) fn read(text: &str) -> R<Code> {
        let typed = text.chars().filter(|c| *c != '-' && !c.is_whitespace()).count();
        if spare::read(text).is_some() {
            return Err("That's a spare code, not a recovery code. Use it with `ferry restore`".into());
        }
        if typed != LETTERS {
            return Err(format!("A recovery code has {LETTERS} letters and numbers. This has {typed}").into());
        }
        let raw = spare::unletters(text).unwrap_or_default();
        let (said, check) = raw.split_at_checked(BYTES).unwrap_or_default();
        match <[u8; BYTES]>::try_from(said) {
            Ok(code) if Code::check(said) == check => Ok(Code(code)),
            _ => {
                Err("A letter in that code is wrong, or two groups are swapped. Compare it with what you wrote down"
                    .into())
            }
        }
    }
    /// The name of its copy, and what opens it. Neither gives away the other.
    pub(super) fn lock(&self) -> R<Lock> {
        let root = Salt::new(HKDF_SHA512, LABEL).extract(&self.0);
        let made = |what: &[u8], to: &mut [u8]| {
            root.expand(&[what], Long(to.len())).and_then(|okm| okm.fill(to)).map_err(|_| "couldn't make a key")
        };
        let (mut id, mut seal) = ([0; 16], [0; 32]);
        made(b"id", &mut id)?;
        made(b"seal", &mut seal)?;
        let seal = LessSafeKey::new(UnboundKey::new(&AES_256_GCM_SIV, &seal).map_err(|_| "couldn't make a key")?);
        Ok(Lock { id: hex(&id), seal })
    }
}
/// Whether a line in a file is a recovery code.
pub(crate) fn likely(line: &str) -> bool {
    Code::read(line).is_ok()
}

pub(super) struct Lock {
    pub(super) id: String,
    seal: LessSafeKey,
}
/// What a code gets back.
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub(super) struct Copy {
    v: u32,
    /// What your devices share.
    ours: String,
    /// The key that signs as you, and what every later one is made from, if it was still on that device.
    key: String,
    spare: Option<String>,
    /// When it was made, in seconds.
    pub(super) made: u64,
    /// Whether the code was typed back. Until then the device may still have had the spare code itself.
    pub(super) checked: bool,
}
impl Copy {
    pub(super) fn new(ours: &[u8], key: &[u8], spare: Option<Spare>, made: u64) -> Copy {
        Copy { v: 1, ours: hex(ours), key: hex(key), spare: spare.map(|s| hex(&s)), made, checked: false }
    }
    pub(super) fn ours(&self) -> Vec<u8> {
        unhex(&self.ours).unwrap_or_default()
    }
    pub(super) fn key(&self) -> Vec<u8> {
        unhex(&self.key).unwrap_or_default()
    }
    pub(super) fn spare(&self) -> Option<Spare> {
        self.spare.as_ref().and_then(|s| unhex(s)?.try_into().ok())
    }
    /// It came out of a folder, so nothing in it is believed until all of it fits together.
    fn fits(&self) -> bool {
        let key = self.key();
        let lock = SecretKey::read(&key).map(|key| key.lock());
        let spare =
            self.spare.is_none() || self.spare().zip(lock).and_then(|(s, lock)| SecretKey::cut(&s, lock)) == Some(key);
        lock.is_some() && spare && Ours::from(&self.ours()).is_ok()
    }
}

fn at(folder: &Path, id: &str) -> PathBuf {
    folder.join("recovery").join(id)
}
impl Lock {
    pub(super) fn close(&self, folder: &Path, copy: &Copy) -> R<()> {
        let mut all = serde_json::to_vec(copy)?;
        self.seal
            .seal_in_place_append_tag(Nonce::assume_unique_for_key([0; NONCE_LEN]), self.about(), &mut all)
            .map_err(|_| "couldn't close the copy")?;
        // Only ever inside a folder that's there. Making that too would put the copy on this device, where a disk was.
        match fs::create_dir(folder.join("recovery")) {
            Err(e) if e.kind() != ErrorKind::AlreadyExists => {
                return Err(format!("I can't keep a copy in {}: {e}", folder.display()).into());
            }
            _ => {}
        }
        disk::secret(&at(folder, &self.id), &all)?;
        // What counts is that it opens, not that it was written.
        if self.open(folder)? == *copy {
            Ok(())
        } else {
            Err("The copy wasn't written properly. Try another folder".into())
        }
    }
    fn about(&self) -> Aad<Vec<u8>> {
        Aad::from([LABEL, self.id.as_bytes()].concat())
    }
    pub(super) fn open(&self, folder: &Path) -> R<Copy> {
        let file = match File::open(at(folder, &self.id)) {
            Err(e) if e.kind() == ErrorKind::NotFound && folder.is_dir() => {
                return Err(
                    "That code has nothing in this folder. Choose the folder you used when you made it, or wait until \
                            all of it has arrived here"
                        .into(),
                );
            }
            other => other.map_err(|e| format!("I can't read {}: {e}", folder.display()))?,
        };
        let mut all = vec![];
        file.take(MOST + 1).read_to_end(&mut all)?;
        if all == REPLACED {
            return Err("That's an old code. A newer one took its place".into());
        }
        let damaged = "The copy for that code is damaged. Nothing here changed";
        if all.len() as u64 > MOST {
            return Err(damaged.into());
        }
        let nonce = Nonce::assume_unique_for_key([0; NONCE_LEN]);
        let said = self.seal.open_in_place(nonce, self.about(), &mut all).map_err(|_| damaged)?;
        let shape: serde_json::Value = serde_json::from_slice(said)?;
        if shape["v"].as_u64().is_some_and(|v| v > 1) {
            return Err(Fault::Newer.into());
        }
        serde_json::from_value::<Copy>(shape).ok().filter(Copy::fits).ok_or_else(|| damaged.into())
    }
}
/// Whether there's still a copy with this name.
pub(super) fn there(folder: &Path, id: &str) -> bool {
    fs::metadata(at(folder, id)).is_ok_and(|m| m.is_file() && m.len() > REPLACED.len() as u64)
}
/// Takes a copy away, and leaves word that a newer one took its place. Says whether it's sure to be gone: a folder that isn't
/// there now may still have it.
pub(super) fn retired(folder: &Path, id: &str) -> bool {
    if there(folder, id) {
        disk::secret(&at(folder, id), REPLACED).is_ok()
    } else {
        fs::read_dir(folder.join("recovery")).is_ok()
    }
}
/// Where a folder says that what your devices shared was given up, because one was shut out. Only they can work out its name, so
/// nobody else can say so.
fn shut_at(folder: &Path, secret: &[u8]) -> R<PathBuf> {
    let mut id = [0; 16];
    let root = Salt::new(HKDF_SHA512, LABEL).extract(secret);
    root.expand(&[b"shut"], Long(16)).and_then(|okm| okm.fill(&mut id)).map_err(|_| "couldn't make a name")?;
    Ok(at(folder, &hex(&id)))
}
/// Every code from before still leads to what a stolen device has, also on a device that never heard of the theft.
pub(super) fn shut_out(folder: &Path, secret: &[u8]) -> R<()> {
    if !is_shut(folder, secret)? {
        disk::secret(&shut_at(folder, secret)?, REPLACED)?;
    }
    Ok(())
}
pub(super) fn is_shut(folder: &Path, secret: &[u8]) -> R<bool> {
    Ok(fs::symlink_metadata(shut_at(folder, secret)?).is_ok())
}
/// Takes away one that nobody typed the code of, and says whether it's gone.
pub(super) fn forget(folder: &Path, id: &str) -> bool {
    match fs::remove_file(at(folder, id)) {
        Err(e) => e.kind() == ErrorKind::NotFound && folder.is_dir(),
        Ok(()) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn folder(name: &str) -> PathBuf {
        let at = std::env::temp_dir().join(format!("ferry-kept-{name}-{}", std::process::id()));
        fs::create_dir_all(&at).unwrap();
        at
    }
    fn copy(spare: Option<Spare>) -> Copy {
        Copy::new(&[7; 32], &SecretKey::cut(&[5; 32], 1).unwrap(), spare, 9)
    }
    proptest! {
        #[test]
        fn a_code_is_read_back_and_a_slip_is_caught(raw: [u8; BYTES], at in 0usize..LETTERS, other in 0usize..32) {
            let text = Code(raw).write();
            prop_assert_eq!(Code::read(&text.to_lowercase()).unwrap().0, raw);
            let mut typed: Vec<char> = text.chars().filter(|c| *c != '-').collect();
            let new = char::from(b"0123456789ABCDEFGHJKMNPQRSTVWXYZ"[other]);
            prop_assume!(typed[at] != new);
            typed[at] = new;
            prop_assert!(Code::read(&typed.iter().collect::<String>()).is_err());
        }
        #[test]
        fn whatever_somebody_types_is_never_a_crash(text: String) {
            let _ = (Code::read(&text), likely(&text));
        }
        #[test]
        fn whatever_is_in_the_folder_is_never_a_crash(raw: Vec<u8>) {
            let (at, lock) = (folder("any"), Code([3; BYTES]).lock().unwrap());
            fs::create_dir_all(at.join("recovery")).unwrap();
            fs::write(super::at(&at, &lock.id), raw).unwrap();
            prop_assert!(lock.open(&at).is_err());
        }
    }
    #[test]
    fn a_copy_opens_with_its_own_code_only() -> R<()> {
        let (at, one, two) = (folder("own"), Code([1; BYTES]).lock()?, Code([2; BYTES]).lock()?);
        one.close(&at, &copy(Some([5; 32])))?;
        assert!(one.open(&at)?.spare() == Some([5; 32]));
        fs::copy(super::at(&at, &one.id), super::at(&at, &two.id))?;
        assert!(two.open(&at).is_err(), "a copy moved under another name");
        fs::remove_dir_all(at)?;
        Ok(())
    }
    #[test]
    fn a_copy_that_does_not_fit_together_is_refused() -> R<()> {
        let (at, lock) = (folder("fits"), Code([1; BYTES]).lock()?);
        assert!(lock.close(&at, &copy(Some([6; 32]))).is_err(), "another name's spare code");
        assert!(lock.close(&at, &Copy { ours: "07".into(), ..copy(None) }).is_err());
        assert!(lock.close(&at, &Copy { key: "zz".into(), ..copy(None) }).is_err());
        let newer = lock.close(&at, &Copy { v: 2, ..copy(None) }).unwrap_err();
        assert!(matches!(newer.downcast_ref(), Some(Fault::Newer)), "{newer}");
        fs::remove_dir_all(at)?;
        Ok(())
    }
}
