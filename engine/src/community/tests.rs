use super::*;
use crate::{
    discussion::{
        Folder,
        managed::{self, Message},
    },
    way::Way,
};
use ferry_core::{SecretKey, http::Caller, list};
use ferry_discussion::{Comment, Response};
use serde_json::json;

mod appeal;
mod care;
mod fair;
mod many;
mod record;
mod said;

struct Home(PathBuf);
impl Home {
    fn new(name: &str) -> R<Home> {
        let at = std::env::temp_dir().join(format!("ferry-community-{name}-{}", std::process::id()));
        disk::make(&at)?;
        Ok(Home(at.canonicalize()?))
    }
    fn community(&self, name: &str) -> R<PublicKey> {
        let key = Folder::start(&self.0)?;
        change(&self.0, |all| {
            all.push(json!({ "community": key.to_string(), "name": name, "mine": true }));
            Ok(key)
        })
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn way(n: u8) -> Way {
    Way::from_link(Caller::Member, Print::from_bytes([n; 32]))
}
fn says(to: PublicKey, writer: &SecretKey, about: &[u8], number: u64) -> R<(Message, Vec<u8>)> {
    let (by, about) = (writer.public(), Print::of(about));
    let (name, say) = ("Ben".into(), "Hi".into());
    let said = Comment { by, to, number, about, name, say, page: None, place: None, reply: None, pass: None };
    let raw = list::seal(&said, writer)?;
    Ok((Message::read(&raw, to).ok_or("it's a good message")?, raw))
}
fn does(m: &Message, to: PublicKey, writer: &SecretKey, number: u64, action: &str) -> R<(Message, Vec<u8>)> {
    let (by, about, comment, action) = (writer.public(), m.release, m.id, action.into());
    let raw = list::seal(&Response { by, number, to, about, comment, action }, writer)?;
    Ok((Message::read(&raw, to).ok_or("it's a good answer")?, raw))
}
fn live(home: &Path) -> R<usize> {
    Ok(ways(home)?.iter().filter(|way| way.scope.is_some()).count())
}

#[test]
fn ending_an_invitation_ends_every_one_that_writer_uses() -> R<()> {
    let home = Home::new("end")?;
    let (one, two) = (home.community("One")?, home.community("Two")?);
    let writer = SecretKey::from_bytes([[7; 32]; 2]).public();
    for (community, name, n) in [(one, "Ben", 1), (one, "Ben's phone", 2), (one, "Cat", 3), (two, "Ben", 4)] {
        members::add(&home.0, community, name, way(n).key(), false)?;
    }
    assert!(members::add(&home.0, one, "Ben", way(5).key(), false).is_err(), "one link for each name");
    for n in [1, 2, 4] {
        members::with(&home.0, way(n).key(), |row| {
            row["by"] = json!(writer.to_string());
            Ok(())
        })?;
    }
    assert_eq!(members::end(&home.0, one, "Ben", "")?.by, Some(writer));
    assert_eq!(members::end(&home.0, one, "Ben", "")?.by, Some(writer), "doing it again finds the same writer");
    let left: Vec<_> = members::of(&home.0, one)?.iter().map(|row| word(row, "name").to_string()).collect();
    assert_eq!(left, ["Cat"]);
    assert_eq!(live(&home.0)?, 2, "the other community isn't touched");
    assert!(members::with(&home.0, way(1).key(), |_| Ok(()))?.is_none(), "nothing changes once it's over");
    assert!(members::end(&home.0, one, "Nobody", "").is_err());
    Ok(())
}
#[test]
fn a_theft_ends_every_invitation_even_with_a_damaged_list() -> R<()> {
    let home = Home::new("theft")?;
    assert!(!end_all(&home.0)?, "there's nothing to end");
    let community = home.community("One")?;
    members::add(&home.0, community, "Ben", way(1).key(), false)?;
    assert!(hosting(&home.0)?);
    assert!(crate::invite::end_all(&home.0)?);
    assert!(ways(&home.0)?.is_empty() && !hosting(&home.0)?);
    disk::secret(&home.0.join("members.json"), b"{")?;
    assert!(ways(&home.0).is_err());
    assert!(end_all(&home.0)?);
    assert!(ways(&home.0)?.is_empty() && home.0.join("members-damaged.json").exists());
    Ok(())
}
#[test]
fn what_arrives_is_checked_and_its_words_are_cleaned() -> R<()> {
    let home = Home::new("arrives")?;
    let (here, other) = (home.community("One")?, home.community("Two")?);
    let writer = SecretKey::from_bytes([[8; 32]; 2]);
    let (message, raw) = says(here, &writer, b"release", 1)?;
    assert!(message.by == writer.public() && Message::read(&raw, other).is_none(), "it's only for one community");
    assert!(Message::read(&[&raw[..], b" x"].concat(), here).is_none());
    let sent = [&b"{\"series\":\"Night\\u202e\\n Garden\",\"label\":7,\"more\":1}\n"[..], &raw].concat();
    let (hint, rest) = managed::open(&sent).ok_or("it has words")?;
    assert_eq!((hint, rest), (json!({ "series": "Night Garden", "label": null }), &raw[..]));
    assert!(managed::open(&raw).is_none() && managed::open(&[b' '; 2000]).is_none());

    let talk = Folder::managed(&home.0, here)?;
    talk.store(&message, &raw)?;
    assert_eq!(talk.messages()?.len(), 1);
    assert!(talk.follow(&[raw], std::time::Instant::now()).is_err(), "a comment is never a decision");
    assert!(talk.kept()?.hears(writer.public()).is_ok() && !talk.banned(writer.public())?);
    talk.ban(writer.public(), None)?;
    talk.ban(writer.public(), None)?;
    assert!(talk.kept()?.hears(writer.public()).is_err() && talk.decisions()?.len() == 2, "banned once");
    Ok(())
}
#[test]
fn somebody_who_was_removed_cannot_stay_through_another_link() -> R<()> {
    let home = Home::new("again")?;
    let community = home.community("One")?;
    let (ben, eve) = (SecretKey::from_bytes([[7; 32]; 2]).public(), SecretKey::from_bytes([[8; 32]; 2]).public());
    let sits = |n: u8, by: PublicKey| {
        members::with(&home.0, way(n).key(), |row| {
            row["by"] = json!(by.to_string());
            Ok(())
        })
    };
    members::add(&home.0, community, "Ben", way(1).key(), false)?;
    members::add(&home.0, community, "Ben's phone", way(2).key(), false)?;
    sits(1, ben)?;
    // They sit down with the other link after the first one ended, and before they're banned.
    let who = members::remove(&home.0, community, "Ben", |_, by, _| {
        assert!(by == ben);
        sits(2, ben).map(|_| ())
    })?;
    assert!(who.by == Some(ben) && live(&home.0)? == 0, "every link they hold has ended");
    // A member can have another link, and it replaces one they never used.
    members::add(&home.0, community, "Eve", way(3).key(), false)?;
    sits(3, eve)?;
    members::add(&home.0, community, "Eve", way(4).key(), false)?;
    members::add(&home.0, community, "Eve", way(5).key(), false)?;
    assert!(live(&home.0)? == 2 && sits(4, eve)?.is_none() && sits(5, eve)?.is_some());
    assert_eq!(host::joined(&home.0, community)?, 1, "two links are still one member");
    Ok(())
}
#[test]
fn one_member_cannot_fill_a_chapter_and_a_ban_makes_room() -> R<()> {
    let home = Home::new("room")?;
    let here = home.community("One")?;
    let talk = Folder::managed(&home.0, here)?;
    let keys: Vec<_> = (1..=17).map(|n| SecretKey::from_bytes([[n; 32]; 2])).collect();
    let mut kept = talk.kept()?;
    let (message, _) = says(here, &keys[0], b"one", 1)?;
    // Sixteen of them, and everything each can say here.
    for (n, key) in (0u64..).zip(&keys[..16]) {
        for number in 1..=256 {
            let id = Print::of(&[n, number].map(u64::to_le_bytes).concat());
            let m = Message { id, by: key.public(), number, ..message };
            if number == 256 || n == 0 {
                kept.admits(&m, here)?;
            }
            kept.add(m, PathBuf::new());
        }
        let more = Message { id: Print::of(b"more"), by: key.public(), number: 257, ..message };
        assert!(kept.admits(&more, here).is_err(), "nobody gets more than their share");
        assert!(kept.admits(&Message { release: Print::of(b"two"), ..more }, here).is_ok(), "the next chapter is open");
    }
    let last = Message { id: Print::of(b"last"), by: keys[16].public(), ..message };
    assert!(kept.admits(&last, here).is_err(), "the chapter is full");
    talk.ban(keys[0].public(), None)?;
    let mut after = talk.kept()?;
    kept.all().for_each(|(m, at)| after.add(*m, at.clone()));
    assert!(after.admits(&last, here).is_ok(), "a ban makes room");
    assert_eq!(after.all().filter(|(m, _)| !after.counts(m)).count(), 256);
    Ok(())
}
#[test]
fn a_vote_or_a_retraction_needs_its_comment_and_counts_once() -> R<()> {
    let home = Home::new("answers")?;
    let here = home.community("One")?;
    let talk = Folder::managed(&home.0, here)?;
    let (ben, cat) = (SecretKey::from_bytes([[7; 32]; 2]), SecretKey::from_bytes([[8; 32]; 2]));
    let fits = |m: &Message| -> R<bool> { Ok(talk.kept()?.admits(m, here).is_ok()) };
    let (said, raw) = says(here, &ben, b"one", 1)?;
    let (back, back_raw) = does(&said, here, &ben, 2, "retract")?;
    let (vote, vote_raw) = does(&said, here, &cat, 1, "vote")?;
    assert!(!fits(&back)? && !fits(&vote)?, "there's nothing to answer yet");
    talk.store(&said, &raw)?;
    assert!(fits(&back)? && fits(&vote)?, "right after its comment it's fine");
    assert!(!fits(&does(&said, here, &cat, 2, "retract")?.0)?, "only its writer takes it back");
    talk.store(&vote, &vote_raw)?;
    assert!(!fits(&does(&said, here, &cat, 9, "vote")?.0)?, "one vote each");
    assert!(!fits(&does(&vote, here, &cat, 3, "retract")?.0)?, "a vote isn't a comment");
    talk.store(&back, &back_raw)?;
    assert!(!fits(&does(&said, here, &ben, 9, "retract")?.0)?, "once is enough");
    // What's written down about them says the same as the messages do, and a damaged line is only read again.
    let list = dir(&home.0, here).join("talk/kept.txt");
    let all = |talk: &Folder| -> R<Vec<_>> {
        Ok(talk.kept()?.all().map(|(m, _)| (m.id, m.by, m.number, m.retracts, m.answers, m.release)).collect())
    };
    let before = all(&talk)?;
    std::fs::write(&list, "half a li")?;
    assert!(before.len() == 3 && all(&talk)? == before && all(&talk)? == before);
    Ok(())
}
#[test]
fn being_told_its_over_is_never_hidden_by_a_broken_line() {
    let (broke, over) = (|| Err("the line broke".into()), || Err(call::No("It has ended", None).into()));
    let told = |all: [R<()>; 2]| swap::worst(all).err().map(|e| e.is::<call::No>());
    assert_eq!(told([broke(), over()]), Some(true));
    assert_eq!(told([over(), broke()]), Some(true));
    assert_eq!(told([Ok(()), broke()]), Some(false));
    assert_eq!(told([Ok(()), Ok(())]), None);
}
#[test]
fn only_a_whole_link_to_a_community_is_one() -> R<()> {
    let key = SecretKey::from_bytes([[1; 32]; 2]).public();
    let secret = "ab".repeat(32);
    let to = call::link(&format!(" ferry://100.64.0.7:7077/?member={secret}#{key}\n"))?;
    assert!(to.host == "100.64.0.7:7077" && to.by == key);
    assert!(to.way.is_some_and(|way| way.caller == Caller::Member));
    for wrong in [
        format!("ferry://a:1/?invite={secret}#{key}"),
        format!("http://a:1/?member={secret}#{key}"),
        format!("ferry://a:1/?member={secret}"),
        format!("ferry://a:1/?member=abc#{key}"),
        format!("ferry://a:1/?member={secret}#abc"),
    ] {
        assert!(call::link(&wrong).is_err(), "{wrong}");
    }
    assert!(crate::copy::link(&format!("ferry://a:1/?member={secret}#{key}")).is_err(), "it never leads to a shelf");
    Ok(())
}
#[test]
fn whoever_starts_it_has_a_name_and_comments_come_in_the_order_they_got_here() -> R<()> {
    let home = Home::new("name")?;
    let books = Home::new("name-books")?;
    let ask = |action: &crate::action::Action, told: Value| {
        let told = told.as_object().cloned().unwrap_or_default();
        (action.run)(&Asked { folder: &books.0, home: &home.0, told: &told, say: &|_| {} }).map(|answer| answer.data)
    };
    assert!(ask(&actions::COMMUNITY, json!({ "name": "One", "as": "x".repeat(41) })).is_err());
    ask(&actions::COMMUNITY, json!({ "name": "One", "as": "Dawn" }))?;
    assert_eq!(ask(&actions::COMMUNITIES, json!({}))?["communities"][0]["as"], "Dawn");
    let about = Print::of(b"chapter").to_string();
    for (n, say) in ["first", "second", "third", "fourth"].iter().enumerate() {
        let said = ask(&crate::discussion::COMMENT, json!({ "group": "One", "release": about, "say": say }))?;
        let key = key(&rows(&home.0)?[0], "community").ok_or("it has a key")?;
        let file =
            dir(&home.0, key).join("talk").join(format!("{about}-{}.comment", said["id"].as_str().unwrap_or("")));
        let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000 + n as u64);
        std::fs::File::options().append(true).open(file)?.set_modified(when)?;
    }
    let all = ask(&crate::discussion::COMMENTS, json!({ "group": "One", "release": about }))?;
    let said: Vec<_> =
        all["comments"].as_array().into_iter().flatten().map(|c| (c["name"].as_str(), c["say"].as_str())).collect();
    assert_eq!(said, ["first", "second", "third", "fourth"].map(|say| (Some("Dawn"), Some(say))));
    Ok(())
}
