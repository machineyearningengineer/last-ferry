//! What the record says after one decision meets another, and what an older Ferry can read of it.
use super::{
    care::{asks, joined, no, told},
    many::{decides, joins, run},
    *,
};
use crate::discussion::{COMMENT, MODERATE, RULES};

fn moderate(home: &Path, here: PublicKey, action: &str, target: String, why: Option<&str>) -> R<Value> {
    let why = why.unwrap_or("");
    told(home, &MODERATE, json!({ "group": here.to_string(), "action": action, "target": target, "why": why }))
}
fn log(home: &Path, here: PublicKey) -> R<Vec<Value>> {
    let all = told(home, &LOG, json!({ "community": here.to_string() }))?;
    Ok(all["log"].as_array().cloned().unwrap_or_default())
}
/// What's signed in the last decision, as any Ferry reads it.
fn signed(talk: &Folder) -> R<Value> {
    let (_, at) = talk.decisions()?.pop().ok_or("something was decided")?;
    let whole: Value = serde_json::from_slice(&std::fs::read(at)?)?;
    Ok(serde_json::from_str(whole["body"].as_str().ok_or("it has a body")?)?)
}

#[test]
fn nobody_can_tell_from_the_numbers_who_reported_something() -> R<()> {
    let (home, other) = (Home::new("gap")?, Home::new("gap-two")?);
    let here = home.community("One")?;
    let (talk, member) = (Folder::managed(&home.0, here)?, joins(&other.0, here, "One")?);
    let (cat, me, release) = (SecretKey::from_bytes([[9; 32]; 2]), member.key()?.public(), Print::of(b"one"));
    let (said, raw) = says(here, &cat, b"one", 1)?;
    member.store(&said, &raw)?;
    moderate(&home.0, here, "ban", me.to_string(), None)?;
    moderate(&home.0, here, "unban", me.to_string(), None)?;
    let ban = moderate(&home.0, here, "ban", me.to_string(), None)?["latest"].clone();
    let mut numbers = vec![];
    for asks in [None, Some((&REPORT, "comment", json!(said.id))), Some((&APPEAL, "decision", ban))] {
        if let Some((action, of, id)) = asks {
            if of == "decision" {
                decides(&talk, &member)?;
            }
            told(&other.0, action, json!({ "community": here.to_string(), of: id, "say": "Look at this" }))?;
            if of == "decision" {
                moderate(&home.0, here, "unban", me.to_string(), None)?;
                decides(&talk, &member)?;
            }
        }
        let say = json!({ "group": here.to_string(), "release": release.to_string(), "name": "Ben", "say": "Hi" });
        let id = told(&other.0, &COMMENT, say)?["id"].as_str().and_then(Print::read).ok_or("it has an id")?;
        numbers.push(member.kept()?.at(id).ok_or("it's here")?.0.number);
    }
    assert_eq!(numbers, [1, 2, 3], "everybody can read these");
    Ok(())
}
#[test]
fn removing_somebody_who_was_banned_is_a_decision_of_its_own() -> R<()> {
    let home = Home::new("owed")?;
    let here = home.community("One")?;
    let talk = Folder::managed(&home.0, here)?;
    let ben = joined(&home.0, here, 1, json!(5))?.public();
    let first = moderate(&home.0, here, "ban", ben.to_string(), Some("Too loud"))?["latest"].clone();
    // It breaks off after the way in ended, and is done again.
    assert!(members::remove(&home.0, here, "M1", |_, _, _| Err("the disk is full".into())).is_err());
    let remove = || told(&home.0, &REMOVE, json!({ "community": here.to_string(), "name": "M1", "why": "Threats" }));
    remove()?;
    let all = log(&home.0, here)?;
    assert!(all[0]["action"] == "ban" && all[0]["why"] == "Threats" && all[1]["why"] == "Too loud", "{all:?}");
    remove()?;
    assert_eq!(log(&home.0, here)?.len(), all.len(), "there was nothing left to end");
    let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
    let back = moderate(&home.0, here, "undo", text(&first), None)?;
    assert!(back["back"] == false && back["still"] == true && talk.banned(ben)?, "{back}");
    let gone = notes::removed(&home.0, here, ben)?;
    assert!(live(&home.0)? == 0 && gone["why"] == "Threats", "{} {gone}", live(&home.0)?);
    let back = moderate(&home.0, here, "undo", text(&all[0]["id"]), None)?;
    assert!(back["back"] == true && back["still"] == false && live(&home.0)? == 1, "{back}");
    // They're in again, so this is another removal.
    remove()?;
    assert!(talk.banned(ben)? && log(&home.0, here)?[0]["why"] == "Threats");
    Ok(())
}
#[test]
fn a_removal_that_stopped_after_its_ban_is_one_ban() -> R<()> {
    let home = Home::new("stopped")?;
    let here = home.community("One")?;
    let talk = Folder::managed(&home.0, here)?;
    let ben = joined(&home.0, here, 1, json!(5))?.public();
    // The ban is written down, and then it breaks off.
    let stops = members::remove(&home.0, here, "M1", |_, by, ended| {
        assert!(ended, "no decision says so yet");
        talk.ban_again(by, None)?;
        Err("the disk is full".into())
    });
    assert!(stops.is_err() && talk.banned(ben)?);
    told(&home.0, &REMOVE, json!({ "community": here.to_string(), "name": "M1" }))?;
    let all = log(&home.0, here)?;
    assert_eq!(all.iter().filter(|d| d["action"] == "ban").count(), 1, "{all:?}");
    let back = moderate(&home.0, here, "undo", all[0]["id"].as_str().unwrap_or("").into(), None)?;
    assert!(back["back"] == true && back["still"] == false && live(&home.0)? == 1, "{back}");
    Ok(())
}
#[test]
fn the_answer_says_what_really_happens_now() -> R<()> {
    let home = Home::new("says")?;
    let here = home.community("One")?;
    let group = here.to_string();
    let pace = |to: &str| run(&home.0, &PACE, json!({ "community": group, "pace": to }));
    assert!(pace("open")?.text.contains("as they like"));
    let off = run(&home.0, &RULES, json!({ "group": group, "preset": "lively", "off": true }))?.data["latest"].clone();
    for to in ["open", "slow", "trusted"] {
        let said = pace(to)?;
        assert!(said.data["pace"] == "off" && said.text.contains("Comments are off"), "{}", said.text);
    }
    let undo = |of: &Value| run(&home.0, &MODERATE, json!({ "group": group, "action": "undo", "target": of }));
    for _ in 0..2 {
        let back = undo(&off)?;
        assert!(back.data["still"] == true && back.text.contains("Comments are off"), "{}", back.text);
    }
    let newer: Vec<_> = log(&home.0, here)?.into_iter().filter(|d| d["action"] == "rules").collect();
    for d in newer.iter().filter(|d| d["undone"] == false && d["rules"]["off"] == true) {
        undo(&d["id"])?;
    }
    let back = undo(&off)?;
    assert!(back.data["still"] == false && !back.text.contains("Comments are off"), "{}", back.text);
    Ok(())
}
#[test]
fn an_older_ferry_reads_a_ban_and_everybody_hears_why() -> R<()> {
    let (home, other) = (Home::new("before")?, Home::new("older-two")?);
    let here = home.community("One")?;
    let (talk, member) = (Folder::managed(&home.0, here)?, joins(&other.0, here, "One")?);
    let eve = SecretKey::from_bytes([[8; 32]; 2]).public().to_string();
    let why = "猫".repeat(200);
    moderate(&home.0, here, "ban", eve.clone(), Some(&why))?;
    let old = ["v", "kind", "by", "to", "number", "previous", "action", "target", "author", "preset", "blocked"];
    let signed = signed(&talk)?;
    let keys: Vec<_> = signed.as_object().into_iter().flatten().map(|(key, _)| key.as_str()).collect();
    assert!(keys.iter().all(|key| old.contains(key)), "{keys:?}");
    decides(&talk, &member)?;
    for home in [&home.0, &other.0] {
        let last = log(home, here)?[0].clone();
        assert!(last["why"] == json!(why) && last["when"].as_u64().is_some_and(|when| when > 1_000_000_000), "{last}");
    }
    // A host can put anything beside a decision, and the first thing said about it is what stays.
    let odd = json!({ "when": "now", "why": format!("Lo\u{202e}ok\n{}", "x".repeat(400)), "series": "Other" });
    let ids: Vec<_> = (0..3).map(|n| SecretKey::from_bytes([[20 + n; 32]; 2]).public().to_string()).collect();
    for (id, hint) in ids.iter().zip([odd, json!([1]), json!({ "why": "\u{200b} ", "when": -1 })]) {
        moderate(&home.0, here, "ban", id.clone(), None)?;
        let (_, at) = talk.decisions()?.pop().ok_or("something was decided")?;
        let sent = [hint.to_string().as_bytes(), b"\n", &std::fs::read(at)?].concat();
        member.follow(&[sent], std::time::Instant::now() + std::time::Duration::from_secs(60))?;
    }
    let heard = log(&other.0, here)?;
    let long = heard[2]["why"].as_str().unwrap_or("");
    assert!(long.starts_with("Look ") && long.chars().count() == 200 && heard[2]["when"].is_null(), "{long}");
    assert!(heard[..2].iter().all(|d| d["why"].is_null() && d["when"].is_null() && d["action"] == "ban"));
    Ok(())
}
#[test]
fn what_ended_already_cannot_be_appealed() -> R<()> {
    let (home, other) = (Home::new("lifted")?, Home::new("lifted-two")?);
    let here = home.community("One")?;
    let (talk, member) = (Folder::managed(&home.0, here)?, joins(&other.0, here, "One")?);
    let ben = member.key()?;
    members::add(&home.0, here, "Ben", way(1).key(), false)?;
    members::with(&home.0, way(1).key(), |row| {
        row["by"] = json!(ben.public().to_string());
        Ok(())
    })?;
    let (said, raw) = says(here, &ben, b"one", 1)?;
    for talk in [&talk, &member] {
        talk.store(&said, &raw)?;
    }
    let review = |action: &str| -> R<Value> {
        let told_ = json!({
            "group": here.to_string(), "action": action, "target": said.id.to_string(), "release": said.release.to_string(),
        });
        Ok(told(&home.0, &MODERATE, told_)?["latest"].clone())
    };
    let of = |v: &Value| v.as_str().and_then(Print::read).ok_or("it has an id");
    let appeal = |n: u64, of: Print| -> R<Option<&'static str>> {
        let (id, raw) = asks(here, &ben, n, "appeal", of)?;
        Ok(no(notes::hear(&home.0, here, ben.public(), id, &raw, true)))
    };
    let ask = |of: Print| {
        told(&other.0, &APPEAL, json!({ "community": here.to_string(), "decision": of.to_string(), "say": "Please" }))
    };
    // One that was sent in time has nothing left to ask for either.
    let hide = of(&review("hide")?)?;
    assert_eq!(appeal(1, hide)?, None);
    let waiting =
        || -> R<Value> { Ok(told(&home.0, &REPORTS, json!({ "community": here.to_string() }))?["appeals"].clone()) };
    assert_eq!(waiting()?.as_array().map(Vec::len), Some(1));
    review("approve")?;
    assert_eq!(waiting()?, json!([]), "the comment is there again");
    let again = of(&review("hide")?)?;
    review("approve")?;
    let ban = of(&moderate(&home.0, here, "ban", ben.public().to_string(), None)?["latest"])?;
    moderate(&home.0, here, "unban", ben.public().to_string(), None)?;
    decides(&talk, &member)?;
    for (n, id) in [(2, again), (3, ban)] {
        assert_eq!(appeal(n, id)?, Some("gone"));
        assert!(ask(id).is_err());
        let mine = log(&other.0, here)?;
        let mine = mine.iter().find(|d| d["id"] == json!(id)).ok_or("it's in the record")?;
        assert!(mine["mine"] == true && mine["undone"] == false && mine["can_appeal"] == false, "{mine}");
    }
    Ok(())
}
#[test]
fn an_appeal_is_only_offered_while_somebody_can_answer_it() -> R<()> {
    let (home, other) = (Home::new("offered")?, Home::new("offered-two")?);
    let here = home.community("One")?;
    let (talk, member) = (Folder::managed(&home.0, here)?, joins(&other.0, here, "One")?);
    let me = member.key()?;
    let (said, raw) = says(here, &me, b"one", 1)?;
    for talk in [&talk, &member] {
        talk.store(&said, &raw)?;
    }
    let of = |v: &Value| v.as_str().and_then(Print::read).ok_or("it has an id");
    let hide = json!({ "group": here.to_string(), "action": "hide", "target": said.id.to_string(), "release": said.release.to_string() });
    let hide = of(&told(&home.0, &MODERATE, hide)?["latest"])?;
    decides(&talk, &member)?;
    let can = |id: Print| -> R<bool> {
        let all = log(&other.0, here)?;
        let row = all.iter().find(|d| d["id"] == json!(id)).ok_or("it's in the record")?;
        let can = row["can_appeal"] == true;
        // What isn't offered would be refused too.
        let asked = json!({ "community": here.to_string(), "decision": id.to_string(), "say": "Please" });
        assert!(can || told(&other.0, &APPEAL, asked).is_err());
        Ok(can)
    };
    assert!(can(hide)?);
    // It ended for everybody.
    set(&other.0, here, |row| row["state"] = json!("ended"))?;
    assert!(!can(hide)?, "nobody's there to answer");
    // They were taken out, and everybody else goes on. The record may not have the removal yet.
    let gone = Print::of(b"ban");
    set(&other.0, here, |row| row["removed"] = json!({ "decision": gone, "why": "Spam", "when": 1 }))?;
    assert!(!can(hide)? && can(gone)?, "only the removal itself");
    // Or it has it, and the link they had still works.
    let ban = of(&moderate(&home.0, here, "ban", me.public().to_string(), None)?["latest"])?;
    decides(&talk, &member)?;
    set(&other.0, here, |row| (row["state"], row["removed"]) = (json!("ok"), json!({ "decision": ban })))?;
    assert!(!can(hide)? && can(ban)?);
    // They're back in.
    set(&other.0, here, |row| row["removed"] = Value::Null)?;
    assert!(can(hide)?);
    Ok(())
}
#[test]
fn what_you_reported_says_which_comment_and_spoils_nothing() -> R<()> {
    let (home, other) = (Home::new("which")?, Home::new("which-two")?);
    let here = home.community("One")?;
    let (talk, member) = (Folder::managed(&home.0, here)?, joins(&other.0, here, "One")?);
    let ben = SecretKey::from_bytes([[7; 32]; 2]);
    let mut ids = vec![];
    for (number, page) in [(1, None), (2, Some(3)), (3, None)] {
        let (by, about, name, say) = (ben.public(), Print::of(b"one"), "Ben wins".into(), "They win".into());
        let said = Comment { by, to: here, number, about, name, say, page, place: None, reply: None, pass: None };
        let raw = list::seal(&said, &ben)?;
        let m = Message::read(&raw, here).ok_or("it's a good message")?;
        for talk in [&talk, &member] {
            talk.store(&m, &raw)?;
        }
        ids.push(m.id);
        told(
            &other.0,
            &REPORT,
            json!({ "community": here.to_string(), "comment": m.id.to_string(), "say": "Unkind" }),
        )?;
    }
    let hide = json!({ "group": here.to_string(), "action": "hide", "target": ids[2].to_string(), "release": Print::of(b"one") });
    told(&home.0, &MODERATE, hide)?;
    decides(&talk, &member)?;
    for reveal in [false, true] {
        let all = told(&other.0, &REPORTS, json!({ "community": here.to_string(), "reveal": reveal }))?;
        let row = |n: usize| all["mine"].as_array().into_iter().flatten().find(|r| r["of"] == json!(ids[n]));
        let (open, far, hidden) = (row(0).ok_or("one")?, row(1).ok_or("two")?, row(2).ok_or("three")?);
        assert!(open["about"] == "They win" && open["called"] == "Ben wins" && open["covered"] == false, "{open}");
        assert!(far["covered"] == !reveal && far["page"] == 3, "{far}");
        assert_eq!((far["about"].is_string(), far["called"].is_string()), (reveal, reveal), "{far}");
        // Asking for what's covered never shows what the host hid.
        assert!(hidden["state"] == "hidden" && hidden["about"].is_null() && hidden["called"].is_null(), "{hidden}");
    }
    Ok(())
}
#[test]
fn what_the_host_left_alone_is_remembered_longest() -> R<()> {
    let home = Home::new("longest")?;
    let here = home.community("One")?;
    let talk = Folder::managed(&home.0, here)?;
    let (ben, cat) = (joined(&home.0, here, 1, Value::Null)?, joined(&home.0, here, 2, Value::Null)?);
    let mut ids = vec![];
    for n in 1..=4 {
        let (said, raw) = says(here, &ben, b"one", n)?;
        talk.store(&said, &raw)?;
        ids.push(said.id);
    }
    told(
        &home.0,
        &MODERATE,
        json!({ "group": here.to_string(), "action": "hide", "target": ids[1].to_string(), "release": Print::of(b"one").to_string() }),
    )?;
    let row = |n: usize, of: Print, all: bool| {
        let by = SecretKey::from_bytes([[u8::try_from(10 + n % 200).unwrap_or(10); 32]; 2]).public().to_string();
        json!({ "id": Print::of(&n.to_be_bytes()), "action": "report", "of": of, "by": by, "say": "No", "when": 1,
            "closed": true, "all": all })
    };
    // The host left the first two alone, and one of those is hidden just now. Then one person's reports were closed, and one
    // is about something that isn't here.
    notes::change(&home.0, here, |rows| {
        rows.extend([row(0, ids[0], true), row(1, ids[1], true), row(2, ids[2], false)]);
        rows.extend((3..4999).map(|n| row(n, ids[2], false)));
        rows.push(row(4999, Print::of(b"gone"), true));
        Ok(())
    })?;
    let kept = |n: usize| -> R<bool> {
        Ok(notes::rows(&home.0, here)?.iter().any(|row| row["id"] == json!(Print::of(&n.to_be_bytes()))))
    };
    let report = |n: u64, of: Print| -> R<()> {
        let (id, raw) = asks(here, &cat, n, "report", of)?;
        notes::hear(&home.0, here, cat.public(), id, &raw, true)
    };
    report(1, ids[3])?;
    assert!(!kept(4999)? && kept(0)? && kept(1)? && kept(2)?, "what's gone goes first");
    report(2, ids[2])?;
    assert!(!kept(2)? && kept(0)? && kept(1)?, "then the oldest that was closed for another reason");
    Ok(())
}
#[test]
fn taking_something_back_says_who_is_still_kept_out() -> R<()> {
    let home = Home::new("kept-out")?;
    let here = home.community("One")?;
    let ben = joined(&home.0, here, 1, json!(5))?.public().to_string();
    let does = |action: &str, target: &Value| {
        run(&home.0, &MODERATE, json!({ "group": here.to_string(), "action": action, "target": target }))
    };
    let free = does("unban", &json!(ben))?.data["latest"].clone();
    let back = does("undo", &free)?;
    assert!(back.data["banned"] == false && back.text.contains("still aren't banned"), "{}", back.text);
    let ban = does("ban", &json!(ben))?.data["latest"].clone();
    let free = does("unban", &json!(ben))?.data["latest"].clone();
    let back = does("undo", &free)?;
    assert!(back.data["banned"] == true && back.text.contains("banned again"), "{}", back.text);
    // Whoever was removed before Ferry wrote down which links to open again needs another one.
    members::with(&home.0, way(1).key(), |row| {
        row["ended"] = json!(true);
        Ok(())
    })?;
    let back = does("undo", &ban)?;
    assert!(back.data["back"] == false && back.data["banned"] == false && back.data["still"] == false);
    assert!(back.text.contains("send them a new one"), "{}", back.text);
    Ok(())
}
#[test]
fn the_host_gets_no_spoilers_from_a_report_or_the_record() -> R<()> {
    let home = Home::new("spoiler")?;
    let here = home.community("One")?;
    let (talk, cat) = (Folder::managed(&home.0, here)?, joined(&home.0, here, 2, Value::Null)?);
    let ben = joined(&home.0, here, 1, Value::Null)?;
    let place = ferry_core::format::Place::read(r#"{"file":1,"seconds":45}"#).ok_or("it's a place")?;
    for (n, page, place) in [(1, None, None), (2, Some(3), None), (3, None, Some(place))] {
        let (by, about, name, say) = (ben.public(), Print::of(b"one"), "Ben wins".into(), "They win".into());
        let said = Comment { by, to: here, number: n, about, name, say, page, place, reply: None, pass: None };
        let raw = list::seal(&said, &ben)?;
        let m = Message::read(&raw, here).ok_or("it's a good message")?;
        talk.store(&m, &raw)?;
        let (id, raw) = asks(here, &cat, n, "report", m.id)?;
        notes::hear(&home.0, here, cat.public(), id, &raw, true)?;
    }
    let (covered, spoils) = (|row: &Value| row["page"] == 3 || row["place"]["seconds"] == 45, "They win");
    let check = |action: &crate::action::Action, list: &str| -> R<()> {
        for reveal in [false, true] {
            let all = run(&home.0, action, json!({ "community": here.to_string(), "reveal": reveal }))?;
            let rows: Vec<_> =
                all.data[list].as_array().into_iter().flatten().filter(|r| r["release"] != Value::Null).collect();
            assert!(rows.len() == 3 && rows.iter().filter(|row| covered(row)).count() == 2, "{rows:?}");
            for row in rows {
                let hides = covered(row) && !reveal;
                assert!(
                    row["covered"] == hides && row["say"] == if hides { Value::Null } else { json!(spoils) },
                    "{row}"
                );
            }
            if list == "reports" {
                assert_eq!(all.text.matches(spoils).count(), if reveal { 3 } else { 1 }, "{}", all.text);
                let named = |row: &&Value| row["called"] == "Ben wins";
                let rows = all.data[list].as_array().ok_or("it's a list")?;
                assert_eq!(rows.iter().filter(named).count(), if reveal { 3 } else { 1 }, "a name can be a spoiler");
                assert!(rows.iter().all(|row| row["covered"] == false || row["called"].is_null()));
                assert!(all.text.contains("Page 3") && all.text.contains("Covered until you read further") != reveal);
            }
        }
        Ok(())
    };
    check(&REPORTS, "reports")?;
    // The comics are on a drive that isn't connected, so nobody knows how far the host has read.
    let (away, told_here) = (home.0.join("away"), json!({ "community": here.to_string() }));
    let asked = Asked { folder: &away, home: &home.0, told: told_here.as_object().ok_or("it's a list")?, say: &|_| {} };
    let all = REPORTS.run(&asked)?.data;
    let shown = |row: &&Value| row["covered"] == false;
    assert!(
        all["reports"].as_array().is_some_and(|all| all.len() == 3 && all.iter().filter(shown).count() == 1),
        "{all}"
    );
    assert!(LOG.run(&asked).is_ok());
    for id in talk.kept()?.open().keys() {
        let hide = json!({ "group": here.to_string(), "action": "hide", "target": id, "release": Print::of(b"one") });
        told(&home.0, &MODERATE, hide)?;
    }
    check(&LOG, "log")
}
