//! When somebody can ask the host to think again.
use super::record::{log, moderate};
use super::{
    care::{asks, no, told},
    many::{decides, joins},
    *,
};
use crate::discussion::MODERATE;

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
