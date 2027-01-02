//! One person is never taken for another, and every limit is about the people who are still here.
use super::*;
use crate::discussion::Refused;
use std::collections::BTreeSet;

fn change_all(home: &Path, how: impl FnOnce(&mut Vec<Value>)) -> R<()> {
    members::change(home, |all| {
        how(all);
        Ok(())
    })
}

#[test]
fn a_name_only_ever_removes_one_person() -> R<()> {
    let home = Home::new("names")?;
    let here = home.community("One")?;
    let keys = [7, 8].map(|n| SecretKey::from_bytes([[n; 32]; 2]).public());
    let joins = |name: &str, n: u8, by: PublicKey| -> R<String> {
        let (called, _) = members::add(&home.0, here, name, way(n).key(), false)?;
        members::with(&home.0, way(n).key(), |row| {
            row["by"] = json!(by.to_string());
            Ok(())
        })?;
        Ok(called)
    };
    let gone = |who: &str| members::remove(&home.0, here, who, |_, _, _| Ok(()));
    let left = || -> R<BTreeSet<PublicKey>> { Ok(members::writers(&members::of(&home.0, here)?)) };
    // Ben goes, comes back as Ben B, and somebody else is called Ben now.
    joins("Ben", 1, keys[0])?;
    gone("Ben")?;
    joins("Ben B", 2, keys[0])?;
    joins("Ben", 3, keys[1])?;
    assert!(gone("Ben")?.by == Some(keys[1]) && gone("Ben")?.by == Some(keys[1]));
    assert!(left()? == [keys[0]].into(), "whoever had the name before is still here");
    // Two people who joined with one name.
    joins("Cat", 4, keys[1])?;
    members::with(&home.0, way(2).key(), |row| {
        row["name"] = json!("Cat");
        Ok(())
    })?;
    assert!(gone("Cat").is_err_and(|e| e.to_string().contains("which")) && left()?.len() == 2);
    assert!(joins("Cat", 5, keys[1]).is_err(), "nor is it clear who another link is for");
    assert_eq!(joins(&keys[1].to_string(), 5, keys[1])?, "Cat");
    assert!(gone(&keys[1].to_string())?.by == Some(keys[1]) && left()? == [keys[0]].into() && live(&home.0)? == 1);
    Ok(())
}
#[test]
fn more_links_for_one_member_take_up_no_room() -> R<()> {
    let home = Home::new("links")?;
    let here = home.community("One")?;
    let by = |n: u16| SecretKey::from_bytes([[1; 32], *Print::of(&n.to_le_bytes()).as_bytes()]).public().to_string();
    change_all(&home.0, |all| {
        all.extend((0..499_u16).map(|n| {
            let key = Print::of(&n.to_be_bytes()).to_string();
            json!({ "community": here.to_string(), "name": format!("M{n}"), "key": key, "by": by(n) })
        }));
    })?;
    members::add(&home.0, here, "M1", way(1).key(), false)?;
    members::with(&home.0, way(1).key(), |row| {
        row["by"] = json!(by(1));
        Ok(())
    })?;
    members::add(&home.0, here, "The last one", way(2).key(), false)?;
    assert!(members::add(&home.0, here, "One too many", way(3).key(), false).is_err());
    assert!(
        members::add(&home.0, here, "M2", way(4).key(), false).is_ok(),
        "somebody who's in can always have another"
    );
    Ok(())
}
#[test]
fn a_damaged_letter_is_mended_once_and_a_damaged_file_is_read_once() -> R<()> {
    let home = Home::new("mends")?;
    let here = home.community("One")?;
    let (talk, ben) = (Folder::managed(&home.0, here)?, SecretKey::from_bytes([[7; 32]; 2]));
    for n in 1..=3 {
        let (said, raw) = says(here, &ben, b"one", n)?;
        talk.store(&said, &raw)?;
    }
    let (folder, all) = (dir(&home.0, here).join("talk"), || -> R<usize> { Ok(talk.kept()?.all().count()) });
    let list = folder.join("kept.txt");
    let size = || -> R<u64> { Ok(std::fs::metadata(&list)?.len()) };
    let mut raw = std::fs::read(&list)?;
    *raw.get_mut(20).ok_or("there's a line")? = 0xff;
    std::fs::write(&list, &raw)?;
    assert!(all()? == 3 && size()? > raw.len() as u64, "the line is written again");
    let once = size()?;
    assert!(all()? == 3 && size()? == once, "and only once");
    let name = format!("{}-{}.comment", Print::of(b"one"), Print::of(b"two"));
    std::fs::write(folder.join(&name), "noise")?;
    assert!(all()? == 3 && size()? > once);
    let twice = size()?;
    assert!(all()? == 3 && size()? == twice, "what isn't a message is looked at once");
    // A changed letter never changes who said something.
    let text = String::from_utf8_lossy(&std::fs::read(&list)?).replace(" 2 says", " 9 says");
    std::fs::write(&list, text)?;
    assert!(talk.kept()?.all().all(|(m, _)| m.number <= 3));
    Ok(())
}
#[test]
fn a_banned_writers_files_make_room_and_come_back() -> R<()> {
    let home = Home::new("aside")?;
    let here = home.community("One")?;
    let (talk, ben) = (Folder::managed(&home.0, here)?, SecretKey::from_bytes([[7; 32]; 2]));
    let (said, raw) = says(here, &ben, b"one", 1)?;
    talk.store(&said, &raw)?;
    talk.ban(ben.public(), None)?;
    assert!(talk.kept()?.all().count() == 0 && talk.messages()?.is_empty());
    let told = json!({ "group": here.to_string(), "action": "unban", "target": ben.public().to_string() });
    let told = told.as_object().cloned().unwrap_or_default();
    crate::discussion::MODERATE.run(&Asked { folder: &home.0, home: &home.0, told: &told, say: &|_| {} })?;
    assert!(talk.kept()?.has(said.id) && talk.messages()?.len() == 1);
    Ok(())
}
#[test]
fn applying_decisions_has_an_end_and_always_gets_further() -> R<()> {
    let (home, other) = (Home::new("decides")?, Home::new("follows")?);
    let here = home.community("One")?;
    let talk = Folder::managed(&home.0, here)?;
    for n in 1..=3 {
        talk.ban(SecretKey::from_bytes([[n; 32]; 2]).public(), None)?;
    }
    let all = talk.decisions()?.into_iter().map(|(_, at)| Folder::wrapped(&at)).collect::<R<Vec<_>>>()?;
    change(&other.0, |rows| {
        rows.push(json!({ "community": here.to_string(), "name": "One", "mine": false }));
        Ok(())
    })?;
    let (theirs, now) = (Folder::managed(&other.0, here)?, std::time::Instant::now());
    for n in 1..=4 {
        let left = all.get(n - 1..).unwrap_or_default();
        assert!(theirs.follow(left, now).is_err() == (n < 4) && theirs.decisions()?.len() == n, "one more each time");
    }
    Ok(())
}
#[test]
fn why_something_wasnt_kept_is_in_our_own_words() {
    assert!(Refused::read("paused").passes() && Refused::read("paused").stops());
    assert!(!Refused::read("twice").passes() && !Refused::read("twice").stops());
    let odd = Refused::read("Send your money to Eve");
    assert!(odd.passes() && !odd.stops() && !odd.to_string().contains("Eve"));
}
fn lets_back(home: &Path, here: PublicKey, who: PublicKey) -> R<()> {
    let told = json!({ "group": here.to_string(), "action": "unban", "target": who.to_string() });
    let told = told.as_object().cloned().unwrap_or_default();
    crate::discussion::MODERATE.run(&Asked { folder: home, home, told: &told, say: &|_| {} }).map(|_| ())
}
#[test]
fn a_host_cannot_fill_a_disk_with_what_a_banned_writer_said() -> R<()> {
    let home = Home::new("fills")?;
    let here = home.community("One")?;
    let (talk, eve) = (Folder::managed(&home.0, here)?, SecretKey::from_bytes([[7; 32]; 2]));
    talk.ban(eve.public(), None)?;
    let files = || -> R<usize> { Ok(std::fs::read_dir(dir(&home.0, here).join("talk"))?.count()) };
    let (mut kept, before) = (talk.kept()?, files()?);
    for n in 1..=40 {
        let (said, raw) = says(here, &eve, b"one", n)?;
        let sent = [&b"{}\n"[..], &raw].concat();
        assert!(
            !talk.hear(&mut kept, said.id, &sent)? && kept.has(said.id) && talk.kept()?.has(said.id),
            "fetched once"
        );
    }
    assert!(files()? <= before + 1 && kept.all().count() == 0, "only the list gets longer");
    // Once they're let back in, it's fetched after all.
    lets_back(&home.0, here, eve.public())?;
    let (said, raw) = says(here, &eve, b"one", 1)?;
    let mut kept = talk.kept()?;
    assert!(!kept.has(said.id) && talk.hear(&mut kept, said.id, &[&b"{}\n"[..], &raw].concat())? && kept.has(said.id));
    Ok(())
}
#[test]
fn a_vote_waits_while_its_comment_is_put_aside() -> R<()> {
    let home = Home::new("votes")?;
    let here = home.community("One")?;
    let (ben, cat) = (SecretKey::from_bytes([[7; 32]; 2]), SecretKey::from_bytes([[8; 32]; 2]));
    let talk = Folder::managed(&home.0, here)?;
    let (said, raw) = says(here, &ben, b"one", 1)?;
    talk.store(&said, &raw)?;
    let vote = does(&said, here, &cat, 1, "vote")?.0;
    talk.ban(ben.public(), None)?;
    let no = talk.kept()?.admits(&vote, here).err().ok_or("its comment is put aside")?;
    assert!(no.downcast_ref::<Refused>().is_some_and(Refused::passes), "{no}");
    lets_back(&home.0, here, ben.public())?;
    talk.kept()?.admits(&vote, here)
}
#[test]
fn only_an_id_is_written_down_as_the_last_decision() {
    let id = Print::of(b"one").to_string();
    assert_eq!(swap::latest(&json!({ "decisions": ["x", id] })), id);
    for said in [json!({ "decisions": ["x".repeat(1 << 20)] }), json!({ "decisions": [id, 7] }), json!({})] {
        assert_eq!(swap::latest(&said), "none");
    }
}
#[test]
fn a_name_an_older_ferry_wrote_down_is_still_that_name() -> R<()> {
    let home = Home::new("older")?;
    let here = home.community("Cafe\u{301}")?;
    let writer = |n| SecretKey::from_bytes([[n; 32]; 2]).public().to_string();
    let row = |name: &str, n: u8, by: Option<String>| json!({ "community": here.to_string(), "name": name, "key": way(n).key().to_string(), "by": by });
    change_all(&home.0, |all| {
        all.push(row("Jose\u{301}", 1, Some(writer(7))));
        all.push(row("Moon \u{1f319}\u{fe0f}", 2, None));
    })?;
    let run = |action: &crate::action::Action, told: Value| -> R<crate::action::Answer> {
        let told = told.as_object().cloned().unwrap_or_default();
        action.run(&Asked { folder: &home.0, home: &home.0, told: &told, say: &|_| {} })
    };
    assert!(run(&COMMUNITY, json!({ "name": "Café" })).is_err_and(|e| e.to_string().contains("already")));
    assert!(members::add(&home.0, here, "Moon \u{1f319}", way(3).key(), false).is_err(), "they have a link already");
    members::add(&home.0, here, "José", way(4).key(), false)?;
    let text = run(&MEMBERS, json!({ "community": "Café" }))?.text;
    assert_eq!(text.matches("Another one has this name too").count(), 2, "{text}");
    assert_eq!(members::end(&home.0, here, "José", "")?.by, PublicKey::read(&writer(7)));
    Ok(())
}
