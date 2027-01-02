//! Raids, false reports and mistakes, against the clock and against the files.
use super::*;
use crate::discussion::Refused;
use ferry_discussion::Note;

const DAY: u64 = 24 * 60 * 60;

pub(super) fn no(went: R<()>) -> Option<&'static str> {
    went.err().and_then(|e| e.downcast_ref::<Refused>().map(|no| no.0))
}
pub(super) fn joined(home: &Path, community: PublicKey, n: u8, since: Value) -> R<SecretKey> {
    let key = SecretKey::from_bytes([[n; 32]; 2]);
    members::add(home, community, &format!("M{n}"), way(n).key(), false)?;
    members::with(home, way(n).key(), |row| {
        (row["by"], row["since"]) = (json!(key.public().to_string()), since);
        Ok(())
    })?;
    Ok(key)
}
pub(super) fn told(home: &Path, action: &crate::action::Action, told: Value) -> R<Value> {
    let told = told.as_object().cloned().unwrap_or_default();
    Ok(action.run(&Asked { folder: home, home, told: &told, say: &|_| {} })?.data)
}
pub(super) fn asks(to: PublicKey, who: &SecretKey, number: u64, action: &str, of: Print) -> R<(Print, Vec<u8>)> {
    let note = Note { by: who.public(), to, number, action: action.into(), of, say: "Look at this".into() };
    Ok((Print::of(&serde_json::to_vec(&note)?), list::seal(&note, who)?))
}

#[test]
fn a_raid_slows_down_and_nobody_else_waits() -> R<()> {
    let home = Home::new("raid")?;
    let here = home.community("One")?;
    let talk = Folder::managed(&home.0, here)?;
    let now = 1_000 * DAY;
    let new: Vec<_> = (1..=6).map(|n| joined(&home.0, here, n, json!(now - DAY))).collect::<R<_>>()?;
    let old = joined(&home.0, here, 7, json!(now - 7 * DAY))?;
    let early = joined(&home.0, here, 8, Value::Null)?;
    let say = |who: &SecretKey, at: u64| -> R<Option<&'static str>> {
        Ok(no(pace::count(&home.0, here, &talk.record()?.1, who.public(), at)))
    };
    for who in &new[..5] {
        for _ in 0..20 {
            assert_eq!(say(who, now)?, None);
        }
        assert_eq!(say(who, now + 20)?, Some("slow"), "twenty each");
    }
    assert_eq!(say(&new[5], now + 20)?, Some("slow"), "and a hundred together");
    for _ in 0..30 {
        assert!(say(&old, now + 20)?.is_none() && say(&early, now + 20)?.is_none(), "whoever was here before talks on");
    }
    told(
        &home.0,
        &crate::discussion::MODERATE,
        json!({
            "group": here.to_string(), "action": "trust", "target": new[5].public().to_string()
        }),
    )?;
    assert_eq!(say(&new[5], now + 21)?, None, "somebody the host lets speak doesn't wait either");
    let late = joined(&home.0, here, 9, json!(now - DAY))?;
    assert_eq!(say(&late, now + 22)?, Some("slow"));
    let ban = json!({ "group": here.to_string(), "action": "ban", "target": new[1].public().to_string() });
    told(&home.0, &crate::discussion::MODERATE, ban)?;
    assert_eq!(say(&late, now + 22)?, None, "nobody waits for somebody who was removed");
    assert_eq!(say(&new[0], now + 3600)?, None, "an hour later there's room again");
    // Everybody waits once the host slows it down, and only as long as they must.
    told(&home.0, &PACE, json!({ "community": here.to_string(), "pace": "slow" }))?;
    let later = now + DAY;
    assert!(
        say(&old, later)?.is_none() && say(&old, later + 299)? == Some("slow") && say(&old, later + 300)?.is_none()
    );
    assert!(say(&early, later + 1)?.is_none(), "each has their own turn");
    let owner = talk.key()?;
    assert!(say(&owner, later)?.is_none() && say(&owner, later)?.is_none(), "the host never waits");
    // A clock that was wrong never holds anybody up.
    assert!(say(&early, now)?.is_none());
    Ok(())
}
#[test]
fn false_reports_never_bury_a_true_one_or_hide_anything() -> R<()> {
    let home = Home::new("reports")?;
    let here = home.community("One")?;
    let talk = Folder::managed(&home.0, here)?;
    let writer = joined(&home.0, here, 1, Value::Null)?;
    let (liar, fair) = (joined(&home.0, here, 2, Value::Null)?, joined(&home.0, here, 3, Value::Null)?);
    let mut said = vec![];
    for n in 1..=30 {
        let (m, raw) = says(here, &writer, b"one", n)?;
        talk.store(&m, &raw)?;
        said.push(m.id);
    }
    let report = |who: &SecretKey, n: u64, of: Print| -> R<Option<&'static str>> {
        let (id, raw) = asks(here, who, n, "report", of)?;
        Ok(no(notes::hear(&home.0, here, who.public(), id, &raw, true)))
    };
    for n in 0..20 {
        assert_eq!(report(&liar, n + 1, said[n as usize])?, None);
    }
    assert_eq!(report(&liar, 1, said[0])?, None, "the same one again is the same one");
    assert_eq!(report(&liar, 50, said[0])?, Some("twice"));
    assert_eq!(report(&liar, 21, said[20])?, Some("many"), "twenty can wait");
    assert_eq!(report(&writer, 1, said[0])?, Some("gone"), "nobody reports themselves");
    assert_eq!(report(&fair, 9, Print::of(b"nothing"))?, Some("gone"));
    let (id, raw) = asks(here, &liar, 99, "report", said[22])?;
    assert_eq!(no(notes::hear(&home.0, here, fair.public(), id, &raw, true)), Some("wrong"), "nor for somebody else");
    let which = || json!({ "community": here.to_string() });
    let list = || told(&home.0, &REPORTS, which());
    let dismiss = |what: String| told(&home.0, &DISMISS, json!({ "community": here.to_string(), "what": what }));
    assert_eq!(list()?["reports"].as_array().map(Vec::len), Some(20));
    assert!(
        said.iter().all(|id| talk.kept().is_ok_and(|kept| kept.open().contains_key(id))),
        "nothing is hidden by it"
    );
    // One comment is fine, so nobody asks about it again. Then the rest of what the liar sent goes at once.
    assert_eq!(dismiss(said[0].to_string())?["dismissed"], 1);
    assert_eq!(report(&fair, 1, said[0])?, None);
    assert_eq!(list()?["reports"].as_array().map(Vec::len), Some(19));
    assert_eq!(dismiss(liar.public().to_string())?["dismissed"], 19);
    for n in 20..30 {
        assert_eq!(report(&liar, n + 100, said[n as usize])?, None);
    }
    assert_eq!(report(&fair, 3, said[5])?, None, "somebody else can still report what the liar did");
    // The fair one has had one left alone too, so who was first decides between them, and how many.
    assert_eq!(report(&writer, 5, said[5])?, Some("gone"));
    let honest = joined(&home.0, here, 4, Value::Null)?;
    assert_eq!(report(&honest, 1, said[29])?, None);
    let first = &list()?["reports"][0];
    assert!(first["comment"] == json!(said[29]) && first["reports"].as_array().is_some_and(|all| all.len() == 2));
    assert!(dismiss("nothing".into()).is_err());
    talk.ban(writer.public(), None)?;
    assert_eq!(report(&honest, 2, said[28])?, Some("aside"), "it may come back, so it's asked again");
    told(
        &home.0,
        &crate::discussion::MODERATE,
        json!({ "group": here.to_string(), "action": "unban", "target": writer.public().to_string() }),
    )?;
    assert_eq!(report(&honest, 2, said[28])?, None);
    told(&home.0, &DISMISS, json!({ "community": here.to_string(), "what": said[28].to_string() }))?;
    talk.ban(liar.public(), None)?;
    assert_eq!(list()?["reports"].as_array().map(Vec::len), Some(2), "nothing counts from somebody who's gone");
    Ok(())
}
#[test]
fn a_mistake_can_be_taken_back_and_an_appeal_is_heard_once() -> R<()> {
    let home = Home::new("mistake")?;
    let here = home.community("One")?;
    let talk = Folder::managed(&home.0, here)?;
    let (ben, cat) = (joined(&home.0, here, 1, json!(5))?, joined(&home.0, here, 2, Value::Null)?);
    let (said, raw) = says(here, &ben, b"one", 1)?;
    talk.store(&said, &raw)?;
    let which = |more: (&str, String)| json!({ "community": here.to_string(), "name": more.0, "why": more.1 });
    told(&home.0, &REMOVE, which(("M1", "Spam".into())))?;
    assert!(live(&home.0)? == 1 && talk.kept()?.all().count() == 0);
    let gone = notes::removed(&home.0, here, ben.public())?;
    assert!(gone["why"] == "Spam" && gone["when"].is_u64() && notes::removed(&home.0, here, cat.public())?.is_null());
    let ban = notes::print(&gone, "decision").ok_or("it has an id")?;
    let appeal = |who: &SecretKey, n: u64| -> R<Option<&'static str>> {
        let (id, raw) = asks(here, who, n, "appeal", ban)?;
        Ok(no(notes::hear(&home.0, here, who.public(), id, &raw, true)))
    };
    assert_eq!((appeal(&cat, 1)?, appeal(&ben, 1)?, appeal(&ben, 2)?), (Some("gone"), None, Some("twice")));
    let list = told(&home.0, &REPORTS, json!({ "community": here.to_string() }))?;
    assert!(list["appeals"][0]["name"] == "M1" && list["appeals"][0]["say"] == "Look at this", "{list}");
    let undo = || {
        told(
            &home.0,
            &crate::discussion::MODERATE,
            json!({
                "group": here.to_string(), "action": "undo", "target": ban.to_string()
            }),
        )
    };
    // As if it stopped halfway: the ban is gone, and the way in is still closed.
    assert_eq!(undo()?["back"], true);
    members::with(&home.0, way(1).key(), |row| {
        members::put_out(row);
        Ok(())
    })?;
    assert!(live(&home.0)? == 1 && undo()?["back"] == true && live(&home.0)? == 2, "doing it again finishes it");
    assert!(talk.kept()?.has(said.id) && talk.decisions()?.len() == 3, "what they said is back, and nothing twice");
    let log = told(&home.0, &LOG, json!({ "community": here.to_string() }))?;
    assert!(log["log"][0]["action"] == "undo" && log["log"][1]["undone"] == true && log["log"][1]["why"] == "Spam");
    assert!(told(&home.0, &REPORTS, json!({ "community": here.to_string() }))?["appeals"] == json!([]));
    assert_eq!(appeal(&ben, 3)?, Some("gone"), "there's nothing left to appeal");
    // Somebody who was taken out because everything ended isn't let in again by undoing something old.
    members::end_every(&home.0, here)?;
    assert_eq!(undo()?["back"], false);
    Ok(())
}
#[test]
fn nothing_hidden_gets_into_a_report_or_a_reason() -> R<()> {
    let home = Home::new("plain")?;
    let (here, odd) = (home.community("One")?, "Lo\u{202e}ok\u{200b}");
    let talk = Folder::managed(&home.0, here)?;
    let (ben, cat) = (joined(&home.0, here, 1, Value::Null)?, joined(&home.0, here, 2, Value::Null)?);
    let (said, raw) = says(here, &ben, b"one", 1)?;
    talk.store(&said, &raw)?;
    let note = Note { by: cat.public(), to: here, number: 1, action: "report".into(), of: said.id, say: odd.into() };
    let id = Print::of(&serde_json::to_vec(&note)?);
    notes::hear(&home.0, here, cat.public(), id, &list::seal(&note, &cat)?, true)?;
    let all = told(&home.0, &REPORTS, json!({ "community": here.to_string() }))?;
    assert_eq!(all["reports"][0]["reports"][0]["say"], "Look", "somebody else's program can send anything");
    let pace = json!({ "community": here.to_string(), "pace": "slow", "why": odd });
    assert!(told(&home.0, &PACE, pace).is_err_and(|e| e.to_string().contains("nobody can see")));
    Ok(())
}
