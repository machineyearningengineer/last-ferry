//! What was decided in a community, for everybody in it.
use super::{actions::WHICH, care, find, members, named, notes, word};
use crate::{
    R,
    action::{Action, Answer, Asked, Does},
    discussion::{Folder, straight, tidy},
};
use ferry_core::{Print, PublicKey};
use serde_json::json;
use std::collections::BTreeSet;

pub(crate) const LOG: Action = Action {
    name: "community-log",
    says: "Everything that was decided in a community: what, when and why. It never shows hidden words",
    needs: &[WHICH],
    does: Does::Keys,
    run: log,
};
fn log(a: &Asked) -> R<Answer> {
    let community = named(a, "community")?;
    let row = find(a.home, community)?;
    let own = row["mine"] == true;
    let talk = Folder::managed(a.home, community)?;
    let (me, (all, policy)) = (talk.key()?.public(), talk.record()?);
    let (kept, back) = (talk.kept_by(policy.clone())?, notes::undone(&all));
    let sent = if own { vec![] } else { notes::rows(a.home, community)? };
    let rows = if own { members::rows(a.home)? } else { vec![] };
    let listed: BTreeSet<_> = all.iter().map(|(id, _)| *id).collect();
    let appealed = |of: Print| {
        let found = care::appealed(&sent, &json!(of));
        if listed.contains(&of) && !policy.stands(of) { found.map(|_| "undone") } else { found }
    };
    let (mut out, mut text) = (vec![], vec![]);
    for (id, d) in &all {
        let who = d.author.or_else(|| PublicKey::read(d.target.as_deref()?));
        let mine = who == Some(me) && !own;
        // Members hear that something was hidden, and only its writer and the host hear whose it was.
        let tells = own || mine;
        let hides = d.author.is_some();
        let found = d.target.as_deref().and_then(Print::read).filter(|_| hides && tells).and_then(|of| kept.at(of));
        let words = found.and_then(|(_, path)| Folder::words(path));
        let undone = back.contains(id);
        let said = talk.reasons(*id, d);
        let why = said["why"].as_str().map(straight);
        let appeal = appealed(*id);
        text.push(format!(
            "{} · {}{}{}",
            d.number,
            d.action,
            if undone { ", taken back" } else { "" },
            why.as_ref().map_or_else(String::new, |why| format!(" · {why}"))
        ));
        out.push(json!({
            "id": id, "number": d.number, "action": d.action, "when": said["when"], "why": why, "by": d.by.to_string(),
            "who": who.filter(|_| tells || !hides).map(|who| who.to_string()),
            "target": if d.action == "undo" { None } else { d.target.as_ref() },
            "of": if d.action == "undo" { d.target.as_ref() } else { None },
            "mine": mine, "undone": undone, "appeal": appeal,
            "can_appeal": mine && policy.stands(*id) && appeal.is_none() && notes::against(d, me),
            "rules": (d.action == "rules").then(|| json!({
                "preset": d.preset, "off": d.off == Some(1), "slow": d.slow == Some(1), "trusted": d.pause == Some(1),
            })),
            "name": who.filter(|_| own).and_then(|who| members::known(&rows, community, who).1),
            "say": words.map(|words| tidy::words(&words.say)),
            "release": found.map(|(m, _)| m.release),
        }));
    }
    // Somebody who was removed can't read the record any more, and still knows about their own.
    let gone = &row["removed"];
    if let Some(id) = notes::print(gone, "decision").filter(|id| !listed.contains(id)) {
        let appeal = appealed(id);
        text.push(format!("You were removed. {}", word(gone, "why")));
        out.push(json!({
            "id": id, "number": null, "action": "ban", "when": gone["when"], "why": gone["why"],
            "by": community.to_string(), "who": me.to_string(), "target": me.to_string(), "of": null, "mine": true,
            "undone": false, "appeal": appeal, "can_appeal": appeal.is_none(), "rules": null, "name": null,
            "say": null, "release": null,
        }));
    }
    out.reverse();
    text.reverse();
    Ok(Answer::new(json!({ "log": out, "pace": care::pace_of(&policy) }), text.join("\n")))
}
