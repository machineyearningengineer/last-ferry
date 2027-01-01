use super::*;
use crate::{
    discussion::{
        Folder,
        managed::{self, Message},
    },
    way::Way,
};
use ferry_core::{SecretKey, http::Caller, list};
use ferry_discussion::Comment;
use serde_json::json;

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
fn live(home: &Path) -> R<usize> {
    Ok(ways(home)?.iter().filter(|way| way.scope.is_some()).count())
}

#[test]
fn ending_an_invitation_ends_every_one_that_writer_uses() -> R<()> {
    let home = Home::new("end")?;
    let (one, two) = (home.community("One")?, home.community("Two")?);
    let writer = SecretKey::from_bytes([[7; 32]; 2]).public();
    for (community, name, n) in [(one, "Ben", 1), (one, "Ben's phone", 2), (one, "Cat", 3), (two, "Ben", 4)] {
        members::add(&home.0, community, name, way(n).key())?;
    }
    assert!(members::add(&home.0, one, "Ben", way(5).key()).is_err(), "one link for each name");
    for n in [1, 2, 4] {
        members::with(&home.0, way(n).key(), |row| {
            row["by"] = json!(writer.to_string());
            Ok(())
        })?;
    }
    assert_eq!(members::end(&home.0, one, "Ben")?, [writer]);
    assert_eq!(members::end(&home.0, one, "Ben")?, [writer], "doing it again finds the same writer");
    let left: Vec<_> = members::of(&home.0, one)?.iter().map(|row| word(row, "name").to_string()).collect();
    assert_eq!(left, ["Cat"]);
    assert_eq!(live(&home.0)?, 2, "the other community isn't touched");
    assert!(members::with(&home.0, way(1).key(), |_| Ok(()))?.is_none(), "nothing changes once it's over");
    assert!(members::end(&home.0, one, "Nobody").is_err());
    Ok(())
}
#[test]
fn a_theft_ends_every_invitation_even_with_a_damaged_list() -> R<()> {
    let home = Home::new("theft")?;
    assert!(!end_all(&home.0)?, "there's nothing to end");
    let community = home.community("One")?;
    members::add(&home.0, community, "Ben", way(1).key())?;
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
    let said = Comment {
        by: writer.public(),
        to: here,
        number: 1,
        about: Print::of(b"release"),
        name: "Ben".into(),
        say: "Hi".into(),
        page: None,
        place: None,
        reply: None,
        pass: None,
    };
    let raw = list::seal(&said, &writer)?;
    let message = Message::read(&raw, here).ok_or("it's a good message")?;
    assert!(message.by == writer.public() && Message::read(&raw, other).is_none(), "it's only for one community");
    assert!(Message::read(&[&raw[..], b" x"].concat(), here).is_none());
    let sent = [&b"{\"series\":\"Night\\u202e\\n Garden\",\"label\":7,\"more\":1}\n"[..], &raw].concat();
    let (hint, rest) = managed::open(&sent).ok_or("it has words")?;
    assert_eq!((hint, rest), (json!({ "series": "Night Garden", "label": null }), &raw[..]));
    assert!(managed::open(&raw).is_none() && managed::open(&[b' '; 2000]).is_none());

    let talk = Folder::managed(&home.0, here)?;
    talk.keep(&message, &json!({}), &raw)?;
    assert_eq!(talk.messages()?.len(), 1);
    assert!(talk.follow(&[raw]).is_err(), "a comment is never a decision");
    assert!(talk.hears(writer.public()).is_ok() && !talk.banned(writer.public())?);
    talk.ban(writer.public())?;
    talk.ban(writer.public())?;
    assert!(talk.hears(writer.public()).is_err() && talk.decisions()?.len() == 2, "banned once");
    Ok(())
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
