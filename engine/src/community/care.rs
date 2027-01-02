//! Keeping a community a good place: reports, appeals, how fast people can talk, and the record of what was decided.
use super::{
    actions::{WHICH, must},
    find, key,
    log::Seen,
    members, mine, named, notes, word,
};
use crate::{
    R,
    action::{Action, Answer, Asked, Does},
    answers::many,
    discussion::{Folder, REVEAL, Refused, WHY, location, reason, straight, tidy},
};
use ferry_core::{Print, PublicKey};
use ferry_discussion::{Decision, Policy};
use serde_json::{Value, json};
use std::{cmp::Reverse, collections::BTreeMap};

/// How many reported comments are shown in one go.
const SHOWN: usize = 200;

pub(crate) const REPORT: Action = Action {
    name: "community-report",
    says: "Tell whoever keeps a community about a comment. Nobody else sees it",
    needs: &[
        WHICH,
        must("comment", "The comment's id from comments"),
        must("say", "What's wrong with it, up to 200 characters"),
    ],
    does: Does::Keys,
    run: report,
};
pub(crate) const APPEAL: Action = Action {
    name: "community-appeal",
    says: "Ask whoever keeps a community to take back a decision about you. You can do it once for each",
    needs: &[
        WHICH,
        must("decision", "The decision's id from community-log"),
        must("say", "Your side of it, up to 500 characters"),
    ],
    does: Does::Keys,
    run: appeal,
};
pub(crate) const REPORTS: Action = Action {
    name: "community-reports",
    says: "What members reported or appealed in a community you started, or what you sent in one you joined",
    needs: &[WHICH, REVEAL],
    does: Does::Keys,
    run: reports,
};
pub(crate) const DISMISS: Action = Action {
    name: "community-dismiss",
    says: "Leave things as they are, and close the reports or the appeal",
    needs: &[
        WHICH,
        must("what", "A comment's id, one report's or appeal's id, or a member's id for all their reports"),
    ],
    does: Does::Keys,
    run: dismiss,
};
pub(crate) const PACE: Action = Action {
    name: "community-pace",
    says: "How fast people can talk in a community you started",
    needs: &[
        WHICH,
        must("pace", "open, slow for one comment each five minutes, or trusted for only people you've let speak"),
        WHY,
    ],
    does: Does::Keys,
    run: pace,
};

fn words(a: &Asked, most: usize) -> R<String> {
    let say = straight(tidy::typed(a.text("say").unwrap_or(""))?).trim().to_owned();
    if say.is_empty() || say.chars().count() > most {
        return Err(format!("Say it in your own words, in 1 to {most} characters").into());
    }
    Ok(say)
}
/// One somebody else keeps.
fn theirs(a: &Asked) -> R<(Value, Folder)> {
    let community = named(a, "community")?;
    let row = find(a.home, community)?;
    if row["mine"] == true {
        return Err("You keep this community, so you can decide that yourself".into());
    }
    Ok((row, Folder::managed(a.home, community)?))
}
fn queued(id: Print, text: &str) -> Answer {
    Answer::new(json!({ "id": id, "sent": false }), format!("{text}\n{id}"))
}
fn report(a: &Asked) -> R<Answer> {
    let (_, talk) = theirs(a)?;
    talk.open_still()?;
    let of = a.text("comment").and_then(Print::read).ok_or("Use the id of a comment")?;
    let say = words(a, 200)?;
    match talk.kept()?.open().get(&of) {
        None => return Err("That comment isn't here any more".into()),
        Some(by) if *by == talk.key()?.public() => {
            return Err("You wrote that one. You can take it back instead".into());
        }
        Some(_) => {}
    }
    let id = notes::queue(a.home, &talk, "report", of, &say)?;
    Ok(queued(id, "This goes to whoever keeps the community at the next sync. Nobody else sees it"))
}
fn appeal(a: &Asked) -> R<Answer> {
    let (row, talk) = theirs(a)?;
    let of = a.text("decision").and_then(Print::read).ok_or("Use the id of a decision")?;
    let say = words(a, 500)?;
    if notes::print(&row["removed"], "decision") != Some(of) {
        talk.open_still()?;
        let ((all, policy), me) = (talk.record()?, talk.key()?.public());
        if !policy.stands(of) || !all.iter().any(|(id, d)| *id == of && notes::against(d, me)) {
            return Err("That decision isn't about you, or it was taken back already".into());
        }
    }
    let id = notes::queue(a.home, &talk, "appeal", of, &say)?;
    Ok(queued(id, "This goes to whoever keeps the community at the next sync. They decide, and you can only ask once"))
}
/// What became of something you sent.
fn state(row: &Value, over: Option<&'static str>) -> (&'static str, Option<String>) {
    let no = row["no"].as_str().map(Refused::read);
    match (over, no) {
        (Some(over), _) => (over, None),
        _ if row["closed"] == true => ("dismissed", None),
        _ if row["sent"] == true => ("sent", None),
        (_, Some(no)) => (if no.passes() { "waiting" } else { "refused" }, Some(no.to_string())),
        _ => ("waiting", None),
    }
}
/// What became of your appeal against this decision, if you made one.
pub(super) fn appealed(sent: &[Value], of: &Value) -> Option<&'static str> {
    sent.iter().find(|row| row["action"] == "appeal" && row["of"] == *of).map(|row| state(row, None).0)
}
fn reports(a: &Asked) -> R<Answer> {
    let community = named(a, "community")?;
    let row = find(a.home, community)?;
    let talk = Folder::managed(a.home, community)?;
    let all = notes::rows(a.home, community)?;
    let record = talk.record()?;
    if row["mine"] == true { received(a, &talk, &all, &record) } else { sent(a, &talk, &all, &record) }
}
type Record = (Vec<(Print, Decision)>, Policy);
fn sent(a: &Asked, talk: &Folder, all: &[Value], (decided, policy): &Record) -> R<Answer> {
    let kept = talk.kept_by(policy.clone())?;
    let (here, mut seen) = (kept.open(), Seen::new(a));
    let (mut out, mut text) = (vec![], vec![]);
    for row in all {
        let Some(of) = notes::print(row, "of") else { continue };
        // What was decided is known here already, so the host never has to say which report did it.
        let over = if row["action"] == "appeal" {
            // Somebody who was removed can't read what was decided since.
            (!policy.stands(of) && decided.iter().any(|(id, _)| *id == of)).then_some("undone")
        } else {
            let hid = |(_, d): &(Print, Decision)| d.action == "hide" && d.target == Some(of.to_string());
            let hidden = kept.at(of).map_or_else(|| decided.iter().any(hid), |(m, _)| policy.hidden(of, m.by));
            hidden.then_some("hidden")
        };
        let (state, no) = state(row, over);
        // Which comment it was. What's hidden or taken back since isn't here to read any more.
        let found = kept.at(of).filter(|_| row["action"] == "report" && here.contains_key(&of));
        let about = found.and_then(|(_, path)| Folder::words(path));
        let covered = about.as_ref().map(|about| seen.covers(about)).transpose()?.unwrap_or(false);
        let open = about.as_ref().filter(|_| !covered);
        text.push(format!("{} · {state}\n{}", word(row, "action"), word(row, "say")));
        out.push(json!({
            "id": row["id"], "action": row["action"], "of": of, "say": row["say"], "when": row["when"],
            "state": state, "refused": no, "covered": covered, "page": about.as_ref().and_then(|about| about.page),
            "about": open.map(|about| tidy::words(&about.say)), "called": open.and_then(|about| super::called(&about.name)),
        }));
    }
    if out.is_empty() {
        text.push("You haven't reported or appealed anything here".into());
    }
    Ok(Answer::new(json!({ "mine": out }), text.join("\n\n")))
}
fn received(a: &Asked, talk: &Folder, all: &[Value], (decided, policy): &Record) -> R<Answer> {
    let (kept, rows) = (talk.kept_by(policy.clone())?, members::rows(a.home)?);
    let name = |by: PublicKey| members::known(&rows, talk.community(), by).1;
    let mut dismissed = BTreeMap::<&str, usize>::new();
    for row in all.iter().filter(|row| row["action"] == "report" && !notes::open(row)) {
        *dismissed.entry(word(row, "by")).or_default() += 1;
    }
    let here = kept.open();
    let mut about = BTreeMap::<Print, Vec<Value>>::new();
    for row in all.iter().filter(|row| row["action"] == "report" && notes::open(row)) {
        let (Some(of), Some(by)) = (notes::print(row, "of"), key(row, "by")) else { continue };
        // Nothing counts from somebody who was banned, and what's hidden or taken back needs nothing more.
        if here.contains_key(&of) && !policy.banned(by) {
            about.entry(of).or_default().push(json!({
                "id": row["id"], "by": row["by"], "name": name(by), "say": straight(word(row, "say")),
                "when": row["when"], "dismissed": dismissed.get(word(row, "by")).copied().unwrap_or(0),
            }));
        }
    }
    // Many false reports from one group never push down one from somebody who's been right before.
    let weight = |from: &[Value]| from.iter().filter(|one| one["dismissed"] == 0).count();
    let mut order: Vec<_> = about.into_iter().collect();
    order.sort_by_cached_key(|(_, from)| {
        (Reverse(weight(from)), Reverse(from.len()), from.first().map(|one| one["when"].as_u64()))
    });
    let more = order.len().saturating_sub(SHOWN);
    let (mut out, mut text, mut seen) = (vec![], vec![], Seen::new(a));
    for (of, from) in order.into_iter().take(SHOWN) {
        let Some((m, path)) = kept.at(of) else { continue };
        let (said, writer) = (Folder::words(path), name(m.by));
        let covered = said.as_ref().map(|said| seen.covers(said)).transpose()?.unwrap_or(false);
        let say = said.as_ref().filter(|_| !covered).map(|said| tidy::words(&said.say));
        let mut at = String::new();
        if let Some(said) = &said {
            location(&mut at, said)?;
        }
        // A name can say as much as the words do.
        let called = said.as_ref().filter(|_| !covered).and_then(|said| super::called(&said.name));
        text.push(format!(
            "{} · {}\n{at}{}\n{of}",
            many(from.len() as u64, "report"),
            writer.as_deref().or(called.as_deref()).unwrap_or("somebody"),
            if covered { "Covered until you read further" } else { say.as_deref().unwrap_or("") }
        ));
        text.extend(
            from.iter().map(|one| format!("  {}: {}", one["name"].as_str().unwrap_or("somebody"), word(one, "say"))),
        );
        out.push(json!({
            "comment": of, "release": m.release, "say": say, "covered": covered,
            "page": said.as_ref().and_then(|said| said.page), "place": said.as_ref().and_then(|said| said.place.as_ref()),
            "called": called, "by": m.by.to_string(),
            "name": writer, "reports": from,
        }));
    }
    let mut appeals = vec![];
    for row in all.iter().filter(|row| row["action"] == "appeal" && notes::open(row)) {
        let (Some(of), Some(by)) = (notes::print(row, "of"), key(row, "by")) else { continue };
        let Some((_, d)) = decided.iter().find(|(id, _)| *id == of && policy.stands(of)) else { continue };
        let (who, say) = (name(by), straight(word(row, "say")));
        text.push(format!("{} appeals {} {of}\n{say}", who.as_deref().unwrap_or("Somebody"), d.action));
        appeals.push(json!({
            "id": row["id"], "decision": of, "action": d.action, "why": talk.reasons(of, d)["why"], "target": d.target,
            "by": by.to_string(), "name": who, "say": say, "when": row["when"],
        }));
    }
    if text.is_empty() {
        text.push("There's nothing to look at".into());
    }
    Ok(Answer::new(json!({ "reports": out, "more": more, "appeals": appeals }), text.join("\n")))
}
fn dismiss(a: &Asked) -> R<Answer> {
    let (community, _) = mine(a)?;
    let what = a.text("what").unwrap_or("").trim();
    let n = notes::change(a.home, community, |rows| {
        let (mut found, mut n) = (false, 0);
        for row in rows.iter_mut() {
            let report = row["action"] == "report";
            let all = report && row["of"] == what;
            if !(all || row["id"] == what || report && row["by"] == what) {
                continue;
            }
            found = true;
            n += u64::from(notes::open(row));
            row["closed"] = json!(true);
            if all {
                row["all"] = json!(true);
            }
        }
        if found { Ok(n) } else { Err("There's no report or appeal like that".into()) }
    })?;
    Ok(Answer::new(json!({ "dismissed": n }), format!("Dismissed {n}")))
}
pub(crate) fn pace_of(policy: &Policy) -> &'static str {
    let on = |of: fn(&Decision) -> Option<u64>| policy.settings().is_some_and(|d| of(d) == Some(1));
    match () {
        () if on(|d| d.off) => "off",
        () if on(|d| d.pause) => "trusted",
        () if policy.slow() => "slow",
        () => "open",
    }
}
pub(crate) fn in_words(pace: &str) -> &'static str {
    match pace {
        "off" => "Comments are off",
        "trusted" => "Only people you've let speak can comment. To let somebody, use moderate with trust",
        "slow" => "Everybody waits five minutes between comments",
        _ => "People can talk as they like. New members still have a limit for each hour",
    }
}
fn pace(a: &Asked) -> R<Answer> {
    let (community, _) = mine(a)?;
    let (slow, trusted) = match a.text("pace").unwrap_or("") {
        "open" => (false, false),
        "slow" => (true, false),
        "trusted" => (false, true),
        _ => return Err("Choose open, slow or trusted".into()),
    };
    let talk = Folder::managed(a.home, community)?;
    let policy = talk.record()?.1;
    let set = policy.settings().is_some_and(|d| (d.slow == Some(1), d.pause == Some(1)) == (slow, trusted));
    // Choosing what's chosen already adds nothing to the record.
    if !set {
        talk.pace(slow, trusted, reason(a)?)?;
    }
    let now = pace_of(&talk.record()?.1);
    let more = if now == "off" { ", so the pace changes nothing yet. Set new rules to turn them on" } else { "" };
    Ok(Answer::new(json!({ "pace": now }), format!("{}{more}", in_words(now))))
}
