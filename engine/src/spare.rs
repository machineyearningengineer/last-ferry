//! Your name, kept somewhere else. The spare code makes every key your name can ever have, so it gets the name back if this
//! computer is lost, and replaces the key if it's stolen.
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    apps, disk, invite, ours, recover,
};
use ferry_core::{
    Print, SecretKey,
    key::{LOCKS, Spare},
};
use serde_json::json;
use std::{fs, path::Path};

pub(crate) const SPARE: Action = Action {
    name: "spare",
    says: "Move your spare code into a file. It gets your name back if this computer is lost or stolen",
    needs: &[Need {
        name: "to",
        kind: Kind::Text,
        must: true,
        says: "A new file. Best on something you keep elsewhere",
    }],
    does: Does::Keys,
    run: spare,
};
pub(crate) const RESTORE: Action = Action {
    name: "restore",
    says: "Be yourself again on this computer, from your spare code",
    needs: &[
        Need { name: "from", kind: Kind::Text, must: true, says: "The file with your spare code" },
        may("stolen", Kind::Yes, "Replace the old key, so whoever has it can't change your shelf"),
    ],
    does: Does::Keys,
    run: restore,
};

const SAYS: &str = "This is the spare code for your Ferry name. Keep it somewhere safe, away from this computer.\n\
    Whoever has it can be you. Without it, a lost or stolen key can't be replaced.\n\n";
/// Letters that can't be mistaken for each other when somebody copies them by hand.
const ABC: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Bytes in groups of four letters. Every five bytes are eight letters.
pub(crate) fn letters(raw: &[u8]) -> String {
    let eight = raw.chunks(5).flat_map(|five| {
        let bits = five.iter().fold(0u64, |all, b| all << 8 | u64::from(*b));
        (0..8).rev().map(move |n| char::from(ABC[(bits >> (n * 5) & 31) as usize]))
    });
    let all: Vec<char> = eight.collect();
    all.chunks(4).map(|four| four.iter().collect::<String>()).collect::<Vec<_>>().join("-")
}
/// Reads them back, however they were typed.
pub(crate) fn unletters(text: &str) -> Option<Vec<u8>> {
    let value = |c: char| {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        ABC.iter().position(|a| char::from(*a) == c)
    };
    let all = text.chars().filter(|c| *c != '-' && !c.is_whitespace()).map(value).collect::<Option<Vec<_>>>()?;
    let (eights, rest) = all.as_chunks::<8>();
    let five = |eight: &[usize; 8]| eight.iter().fold(0u64, |all, n| all << 5 | *n as u64).to_be_bytes();
    rest.is_empty().then(|| eights.iter().flat_map(|eight| five(eight).into_iter().skip(3)).collect())
}
/// The code: the spare, which key you're on, and two bytes that catch a slip of the pen.
fn write(spare: &Spare, lock: u8) -> String {
    let raw = [&spare[..], &[lock]].concat();
    letters(&[&raw[..], &Print::of(&raw).as_bytes()[..2]].concat())
}
pub(crate) fn read(text: &str) -> Option<(Spare, u8)> {
    let raw = unletters(text).filter(|raw| raw.len() == 35)?;
    let (said, check) = raw.split_at(33);
    let (spare, lock) = said.split_at(32);
    Print::of(said).as_bytes().starts_with(check).then(|| Some((spare.try_into().ok()?, lock[0])))?
}
/// The spare code that's still on this computer, if it's for this key.
pub(crate) fn here(home: &Path, key: &[u8]) -> Option<Spare> {
    let lock = SecretKey::read(key)?.lock();
    let kept: Spare = fs::read(home.join("spare")).ok()?.try_into().ok()?;
    (SecretKey::cut(&kept, lock)? == key).then_some(kept)
}

/// Count replacements, not restores. Only replacing a stolen key uses another one.
fn replacements(lock: u8) -> u8 {
    LOCKS.saturating_sub(lock.saturating_add(1))
}

/// Remind the owner on each share, even if they missed the message after restoring.
pub(crate) fn warn(mut answer: Answer, lock: u8) -> Answer {
    let left = replacements(lock);
    let warning = match left {
        2 => "Only two key replacements left for this name. Plan a new name before the last replacement.",
        1 => "One key replacement left for this name. Plan a new name now.",
        0 => "This is the last key for this name. You can still restore it, but if it’s stolen you’ll need a new name.",
        _ => return answer,
    };
    answer.text.push_str("\n\n");
    answer.text.push_str(warning);
    answer.data["replacements_left"] = json!(left);
    answer.data["warning"] = json!(warning);
    answer
}

/// Moves the code off this computer.
fn spare(a: &Asked) -> R<Answer> {
    let (here, to) = (a.home.join("spare"), Path::new(a.text("to").unwrap_or("")));
    let key = disk::key(a.home)?;
    let kept = match fs::read(&here) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(if recover::has_spare(a.home) {
                "Your spare code isn't on this device. It's in the copy your recovery code opens, so that code does all it did"
            } else {
                "Your spare code isn't here"
            }
            .into());
        }
        other => other?,
    };
    let kept: Spare = kept.try_into().map_err(|_| "The spare code is damaged")?;
    if SecretKey::cut(&kept, key.lock()) != Some(fs::read(a.home.join("key"))?) {
        return Err("The spare code here is for another name. Nothing was moved".into());
    }
    if to.exists() {
        return Err(format!("{} is already there. Choose another name", to.display()).into());
    }
    let text = format!("{SAYS}{}\n", write(&kept, key.lock()));
    disk::secret(to, text.as_bytes())?;
    if fs::read(to)? != text.as_bytes() {
        return Err("It wasn't written properly, so it's still here too. Try another disk".into());
    }
    fs::remove_file(&here)?;
    let to = fs::canonicalize(to)?.display().to_string();
    let text = format!("Your spare code is in {to}, and nowhere else. Move it off this computer");
    Ok(warn(Answer::new(json!({ "name": key.public().to_string(), "to": to }), text), key.lock()))
}

/// When something the thief knows still works.
fn still(home: &Path, what: &str, why: &dyn std::fmt::Display) -> String {
    format!(
        ". {what} couldn't be ended: {why}. Don't share until you've moved guests.json, members.json, apps.json and ours out of {}",
        home.display()
    )
}
/// Gets your name back from the code. If the old key was stolen, it moves on to the next one, and the old one stops
/// counting for everybody who hears about it.
fn restore(a: &Asked) -> R<Answer> {
    let from = Path::new(a.text("from").unwrap_or(""));
    let text = fs::read_to_string(from).map_err(|e| format!("Couldn't read {}: {e}", from.display()))?;
    if text.lines().any(recover::likely) {
        return Err(
            "That's a recovery code. Use `ferry recovery --back --at DIR --code FOLDER`, where DIR is the folder your \
                    devices leave notes in"
                .into(),
        );
    }
    let mut codes = text.lines().enumerate().filter_map(|(i, line)| read(line).map(|code| (i, code)));
    let (line, (spare, was)) = codes.next().ok_or("There's no spare code in that file, or a letter in it is wrong")?;
    let stolen = a.yes("stolen");
    if stolen && codes.next().is_some() {
        return Err("This file holds several spare codes. Put the one to replace in its own file first".into());
    }
    let lock = was.saturating_add(u8::from(stolen));
    let kept = SecretKey::cut(&spare, lock).ok_or("This name has used all of its keys. Start a new one")?;
    let key = SecretKey::read(&kept).ok_or("The spare code is damaged")?;
    if stolen {
        // Written first. If we stop here, doing it again only skips a key.
        let start: usize = text.split_inclusive('\n').take(line).map(str::len).sum();
        let end = start + text[start..].lines().next().ok_or("Missing spare code")?.len();
        let mut updated = text;
        updated.replace_range(start..end, &write(&spare, lock));
        disk::secret(from, updated.as_bytes())?;
    }
    disk::keep(a.home, &kept)?;
    // Whoever has the key has everything beside it, so nothing they could come in with counts any more.
    let left = if stolen { (invite::end_all(a.home), ours::leave(a.home)) } else { (Ok(false), Ok(false)) };
    let apps = if stolen { apps::end_all(a.home) } else { Ok(false) };
    if let Some(other) = Some(a.home.join("spare")).filter(|at| at.exists()) {
        fs::rename(other, disk::free_name(a.home, "spare-old"))?;
    }
    let mut text = if stolen {
        format!(
            "You're {} again, with a new key. Share once, so people hear about it. From then on the old key can't change \
             your shelf. Your spare code changed too, in the same file",
            key.public()
        )
    } else {
        format!("You're {} again", key.public())
    };
    if stolen && replacements(lock) > 2 {
        text.push_str(&format!(". You can replace the key {} more times", replacements(lock)));
    }
    // Your name is back whatever happened to these, and doing it all again would use up a key.
    let well = left.0.is_ok() && left.1.is_ok() && apps.is_ok();
    text += &match left.0 {
        Ok(false) => String::new(),
        Ok(true) => ". Everybody's invitation has ended, to your shelves and your communities, so make new ones".into(),
        Err(e) => still(a.home, "The invitations", &e),
    };
    text += &match apps {
        Ok(false) => String::new(),
        Ok(true) => ". Every other app's password has ended, so make new ones with `ferry password`".into(),
        Err(e) => still(a.home, "The other apps' passwords", &e),
    };
    text += &match left.1 {
        Ok(false) => String::new(),
        Ok(true) => {
            ". Pair each of your devices again with `ferry pair FOLDER`. Until you do, whoever has the old computer can \
                     still read from them"
                .into()
        }
        Err(e) => still(a.home, "What your devices share", &e),
    };
    Ok(warn(Answer { well, ..Answer::new(json!({ "name": key.public().to_string(), "key": lock }), text) }, lock))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn replacing_one_code_preserves_notes_and_refuses_ambiguous_files() {
        let home = crate::entry::tests::Home::new("several-spares");
        let code = home.0.join("codes.txt");
        let told = json!({"from": code, "stolen": true});
        let restore = || {
            RESTORE.run(&Asked {
                folder: &home.0.join("comics"),
                home: &home.0.join("home"),
                told: told.as_object().unwrap(),
                say: &|_| {},
            })
        };
        let one = |n| format!("My notes\r\n{}\r\nKeep these too", write(&[7; 32], n));
        let both = format!("{}\n{}", one(0), write(&[8; 32], 0));
        fs::write(&code, &both).unwrap();
        assert!(restore().is_err());
        assert!(fs::read_to_string(&code).unwrap() == both);
        fs::write(&code, one(0)).unwrap();
        assert!(restore().unwrap().well);
        assert!(fs::read_to_string(&code).unwrap() == one(1));
    }

    #[test]
    fn restoring_does_not_spend_the_last_replacement() {
        let home = crate::entry::tests::Home::new("last-replacement");
        let code = home.0.join("spare.txt");
        fs::write(&code, write(&[9; 32], LOCKS - 4)).unwrap();
        let restore = |stolen: bool| {
            let told = json!({ "from": code, "stolen": stolen });
            RESTORE.run(&Asked {
                folder: &home.0.join("comics"),
                home: &home.0.join("home"),
                told: told.as_object().unwrap(),
                say: &|_| {},
            })
        };
        let early = restore(false).unwrap();
        assert!(early.data.get("warning").is_none());
        for left in (0..=2).rev() {
            let next = restore(true).unwrap();
            assert!(next.well);
            assert_eq!(next.data["name"], early.data["name"]);
            assert_eq!(next.data["replacements_left"], left);
            assert!(next.text.contains(next.data["warning"].as_str().unwrap()));
            let again = restore(false).unwrap();
            assert_eq!(again.data, next.data);
        }
        let last = fs::read(&code).unwrap();
        assert!(restore(true).is_err());
        assert_eq!(fs::read(&code).unwrap(), last);
        assert_eq!(restore(false).unwrap().data["replacements_left"], 0);
    }

    #[test]
    fn missing_and_unreadable_spares_are_distinct() {
        let home = crate::entry::tests::Home::new("spare-errors");
        let to = home.0.join("copy");
        let here = home.0.join("spare");
        disk::key(&home.0).unwrap();
        let told = json!({ "to": to });
        let attempt = || {
            spare(&Asked { folder: &home.0, home: &home.0, told: told.as_object().unwrap(), say: &|_| {} })
                .err()
                .unwrap()
                .to_string()
        };
        fs::remove_file(&here).unwrap();
        assert_eq!(attempt(), "Your spare code isn't here");
        fs::create_dir(&here).unwrap();
        assert!(attempt().contains(&fs::read(&here).unwrap_err().to_string()));
        assert!(here.is_dir() && !to.exists());
    }

    proptest! {
        #[test]
        fn a_code_can_be_copied_by_hand(spare: [u8; 32], lock in 0..16u8, at in 0..69usize, new in "[0-9A-Z]") {
            let code = write(&spare, lock);
            prop_assert_eq!(read(&code), Some((spare, lock)));
            prop_assert_eq!(read(&code.to_lowercase().replace('0', "o").replace('1', "l").replace('-', " ")), Some((spare, lock)));
            let mut slip = code.clone();
            slip.replace_range(at..=at, &new);
            // A two-byte check can miss a payload typo. Every accepted spelling
            // must still round-trip, including the aliases used in handwriting.
            if let Some((got, key)) = read(&slip) {
                let canonical = slip.replace('O', "0").replace(['I', 'L'], "1");
                prop_assert_eq!(write(&got, key), canonical);
            }
            // The final symbol contains only check bits. Changing it while
            // keeping the payload intact must always be rejected.
            let mut wrong = code.clone();
            let last = wrong.pop().unwrap();
            wrong.push(if last == '0' { '1' } else { '0' });
            prop_assert_eq!(read(&wrong), None);
            prop_assert_eq!(read(&code[..code.len() - 1]), None);
        }
    }
}
