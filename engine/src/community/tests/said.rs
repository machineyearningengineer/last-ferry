//! Links asked for again, names with something hidden in them, hosts without a name, and comments sent twice.
use super::*;
use crate::{
    action::Action,
    discussion::{COMMENT, COMMENTS, RESPOND},
};

fn told(home: &Path, action: &Action, told: Value) -> R<Value> {
    let told = told.as_object().cloned().unwrap_or_default();
    Ok(action.run(&Asked { folder: home, home, told: &told, say: &|_| {} })?.data)
}
fn refuses(home: &Path, action: &Action, asked: Value) -> bool {
    told(home, action, asked).is_err_and(|e| e.to_string().contains("nobody can see"))
}

#[test]
fn a_new_link_never_hurts_somebody_who_just_joined() -> R<()> {
    let home = Home::new("another")?;
    let here = home.community("One")?;
    let ask = |name: &str, n: u8| members::add(&home.0, here, name, way(n).key(), true);
    let sits = |n: u8, by: PublicKey| {
        members::with(&home.0, way(n).key(), |row| {
            row["by"] = json!(by.to_string());
            Ok(())
        })
    };
    let (ben, cat) = (SecretKey::from_bytes([[7; 32]; 2]).public(), SecretKey::from_bytes([[8; 32]; 2]).public());
    // Nobody used the first, so it ends. Pressing it again with what the list said before changes nothing.
    let (_, first) = ask("Ben", 1)?;
    let (name, second) = ask(&first, 2)?;
    assert!(name == "Ben" && first != second && live(&home.0)? == 1);
    assert!(ask(&first, 3).is_err() && live(&home.0)? == 1, "an id that's gone is never somebody's name");
    assert!(sits(1, ben)?.is_none(), "the old link is over");
    // Ben joins after the list was read, so Ben stays and gets another way in, by id or by name.
    assert!(sits(2, ben)?.is_some());
    ask(&second, 4)?;
    ask("Ben", 5)?;
    assert!(sits(2, ben)?.is_some() && sits(4, ben)?.is_some() && sits(5, cat)?.is_some());
    let talk = Folder::managed(&home.0, here)?;
    assert!(!talk.banned(ben)? && talk.decisions()?.len() == 1 && host::joined(&home.0, here)? == 2);
    Ok(())
}
#[test]
fn nothing_hidden_goes_in_and_old_comments_are_cleaned_when_shown() -> R<()> {
    let home = Home::new("hidden")?;
    let here = home.community("One")?;
    let (talk, to) = (Folder::managed(&home.0, here)?, here.to_string());
    let about = Print::of(b"one");
    let mut ids = vec![];
    for (n, name) in [(7, "Ben"), (8, "B\u{200b}e\u{2060}n\u{202e}")] {
        let writer = SecretKey::from_bytes([[n; 32]; 2]);
        let say = "Hi\u{2066}\u{3164} there\u{e0041}".into();
        let (by, name) = (writer.public(), name.into());
        let said =
            Comment { by, to: here, number: 1, about, name, say, page: None, place: None, reply: None, pass: None };
        let raw = list::seal(&said, &writer)?;
        let message = Message::read(&raw, here).ok_or("an old comment still counts")?;
        talk.store(&message, &raw)?;
        ids.push(message.id.to_string());
    }
    let shown = told(&home.0, &COMMENTS, json!({ "group": to, "release": about.to_string() }))?;
    let shown = shown["comments"].as_array().ok_or("a list")?;
    assert!(shown.len() == 2 && shown.iter().all(|c| c["name"] == "Ben" && c["say"] == "Hi there"), "{shown:?}");
    assert!(ids.iter().all(|id| shown.iter().any(|c| c["id"] == id[..])), "they keep their ids");

    let odd = "Be\u{2066}n";
    for (name, say) in [(odd, "Hi"), ("Ben", odd)] {
        let asked = json!({ "group": to, "release": about.to_string(), "name": name, "say": say });
        assert!(refuses(&home.0, &COMMENT, asked));
    }
    for asked in [json!({ "name": odd }), json!({ "name": "A", "about": odd }), json!({ "name": "A", "as": odd })] {
        assert!(refuses(&home.0, &COMMUNITY, asked));
    }
    assert_eq!(rows(&home.0)?.len(), 1);
    Ok(())
}
#[test]
fn a_host_always_has_a_name() -> R<()> {
    let home = Home::new("host")?;
    let long = told(&home.0, &COMMUNITY, json!({ "name": "A", "as": "x".repeat(41) }));
    assert!(long.is_err_and(|e| e.to_string().contains("40")));
    let dawn = told(&home.0, &COMMUNITY, json!({ "name": "Night Garden", "as": "Dawn" }))?;
    let plain = told(&home.0, &COMMUNITY, json!({ "name": "Plain ".repeat(10) }))?;
    assert!(dawn["as"] == "Dawn" && plain["as"] == "Plain Plain Plain Plain Plain Plain Plai", "{plain}");
    // One from before there was a name to choose.
    let old = json!(home.community("Old")?.to_string());
    let about = Print::of(b"one").to_string();
    let says = |to: &Value, name: &str, say: &str| -> R<Value> {
        told(&home.0, &COMMENT, json!({ "group": to, "release": about, "name": name, "say": say }))?;
        let all = told(&home.0, &COMMENTS, json!({ "group": to, "release": about }))?;
        let all = all["comments"].as_array().ok_or("a list")?;
        Ok(all.iter().find(|c| c["say"] == say).ok_or("it's there")?["name"].clone())
    };
    assert_eq!(says(&dawn["community"], "", "one")?, "Dawn");
    assert_eq!(says(&dawn["community"], "Eve", "two")?, "Eve");
    assert_eq!(says(&dawn["community"], "", "three")?, "Dawn", "a name you chose stays");
    assert_eq!(says(&plain["community"], "", "one")?, plain["as"]);
    assert_eq!(says(&old, "", "one")?, "Old");
    assert_eq!(says(&old, "Robin", "two")?, "Robin");
    assert_eq!(says(&old, "", "three")?, "Robin", "the first name you give is kept");
    let all = told(&home.0, &COMMUNITIES, json!({}))?;
    let names: Vec<_> = all["communities"].as_array().into_iter().flatten().map(|row| &row["as"]).collect();
    assert_eq!(names, [&json!("Dawn"), &plain["as"], &json!("Robin")]);
    Ok(())
}
#[test]
fn a_comment_sent_twice_is_said_once() -> R<()> {
    let home = Home::new("once")?;
    let to = home.community("One")?.to_string();
    let talk = Folder::managed(&home.0, PublicKey::read(&to).ok_or("a key")?)?;
    let say = |about: &str, once: &str| -> R<Value> {
        let about = Print::of(about.as_bytes()).to_string();
        told(&home.0, &COMMENT, json!({ "group": to, "release": about, "name": "Ann", "say": "Hi", "once": once }))
    };
    // Two presses at the same moment.
    let both: Vec<_> = std::thread::scope(|s| {
        let all: Vec<_> = (0..4).map(|_| s.spawn(|| say("one", "a").ok())).collect();
        all.into_iter().map(|one| one.join().ok().flatten()).collect()
    });
    let first = say("one", "a")?;
    assert!(both.iter().all(|one| one.as_ref() == Some(&first)) && talk.messages()?.len() == 1, "{both:?}");
    for (about, once) in [("one", "b"), ("two", "a")] {
        assert_ne!(say(about, once)?["id"], first["id"]);
    }
    assert_ne!(say("one", "")?["id"], say("one", "")?["id"], "saying nothing about it changes nothing");
    assert_eq!(talk.messages()?.len(), 5);
    // Up to 4,096 characters of any kind, and only their print is kept.
    let long = "é\n".repeat(2048);
    assert_eq!(say("two", &long)?, say("two", &long)?);
    assert!(say("two", &format!("{long}!")).is_err() && talk.messages()?.len() == 6);
    // Ferry stopped after writing the id down and before the comment.
    let (about, id) = (Print::of(b"one"), first["id"].as_str().ok_or("an id")?);
    let (_, at) = talk.messages()?.into_iter().find(|(one, _)| one.to_string() == id).ok_or("it's there")?;
    std::fs::remove_file(at)?;
    let again = say("one", "a")?;
    assert!(again["id"] != first["id"] && say("one", "a")? == again);
    // You can change your mind and say it after all.
    told(
        &home.0,
        &RESPOND,
        json!({ "group": to, "release": about.to_string(), "comment": again["id"], "action": "retract" }),
    )?;
    assert_ne!(say("one", "a")?["id"], again["id"]);
    Ok(())
}
#[test]
fn taking_back_that_stopped_halfway_never_loses_the_comment() -> R<()> {
    let home = Home::new("halfway")?;
    let here = home.community("One")?;
    change(&home.0, |rows| {
        rows.iter_mut().for_each(|row| row["mine"] = json!(false));
        Ok(())
    })?;
    let (to, about, talk) = (here.to_string(), Print::of(b"one"), Folder::managed(&home.0, here)?);
    let said =
        told(&home.0, &COMMENT, json!({ "group": to, "release": about.to_string(), "name": "Ben", "say": "Hi" }))?;
    let id = said["id"].as_str().and_then(Print::read).ok_or("an id")?;
    assert_eq!(talk.waiting()?, (1, 0));
    // Ferry stopped before what takes it back was written.
    let at = dir(&home.0, here).join("talk").join(format!("{id}.back"));
    for half in [String::new(), Print::of(b"never written").to_string()] {
        std::fs::write(&at, half)?;
        assert!(!talk.taken_back(about, id) && talk.waiting()? == (1, 0), "it still waits to be sent");
    }
    told(
        &home.0,
        &RESPOND,
        json!({ "group": to, "release": about.to_string(), "comment": id.to_string(), "action": "retract" }),
    )?;
    assert!(talk.taken_back(about, id) && talk.waiting()? == (0, 0));
    Ok(())
}
