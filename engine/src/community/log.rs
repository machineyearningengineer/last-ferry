//! What was decided in a community, for everybody in it.
use super::{actions::WHICH, care, find, members, named, notes, word};
use crate::{
    R,
    action::{Action, Answer, Asked, Does},
    discussion::{Folder, REVEAL, straight, tidy},
    shelf::Shelf,
};
use ferry_core::{Print, PublicKey};
use ferry_discussion::Comment;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const LOG: Action = Action {
    name: "community-log",
    says: "Everything that was decided in a community: what, when and why. It never shows hidden words",
    needs: &[WHICH, REVEAL],
    does: Does::Keys,
    run: log,
};
/// What the host sees of somebody's comment. Spoilers stay covered here too.
pub(super) struct Seen<'a> {
    a: &'a Asked<'a>,
    /// Without it nobody knows how far they've read, so anything about a page stays covered.
    shelf: Option<Shelf>,
    through: BTreeMap<Print, u64>,
}
impl<'a> Seen<'a> {
    pub(super) fn new(a: &'a Asked<'a>) -> Self {
        Self { a, shelf: a.shelf().ok(), through: BTreeMap::new() }
    }
    pub(super) fn covers(&mut self, said: &Comment) -> R<bool> {
        let through = match self.through.get(&said.about) {
            Some(through) => *through,
            None => {
                let work = match &self.shelf {
                    Some(shelf) => shelf.work_of(&said.about)?,
                    None => None,
                };
                let through = work.map_or(0, |work| work.through());
                self.through.insert(said.about, through);
                through
            }
        };
        Ok(!self.a.yes("reveal") && !said.visible(through))
    }
}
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
    // Once they're out or it's over, nobody is there to answer, except about the removal itself.
    let gone = &row["removed"];
    let (open, removal) = (talk.open_still().is_ok(), notes::print(gone, "decision"));
    let mut seen = own.then(|| Seen::new(a));
    let (mut out, mut text) = (vec![], vec![]);
    for (id, d) in &all {
        let who = d.author.or_else(|| PublicKey::read(d.target.as_deref()?));
        let mine = who == Some(me) && !own;
        // Members hear that something was hidden, and only its writer and the host hear whose it was.
        let tells = own || mine;
        let hides = d.author.is_some();
        let found = d.target.as_deref().and_then(Print::read).filter(|_| hides && tells).and_then(|of| kept.at(of));
        let words = found.and_then(|(_, path)| Folder::words(path));
        // Whoever wrote it knows what it says.
        let covered = match (&mut seen, &words) {
            (Some(seen), Some(words)) => seen.covers(words)?,
            _ => false,
        };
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
            "can_appeal": mine && (open || removal == Some(*id)) && policy.stands(*id) && appeal.is_none() && notes::against(d, me),
            "rules": (d.action == "rules").then(|| json!({
                "preset": d.preset, "off": d.off == Some(1), "slow": d.slow == Some(1), "trusted": d.pause == Some(1),
            })),
            "name": who.filter(|_| own).and_then(|who| members::known(&rows, community, who).1),
            "say": words.as_ref().filter(|_| !covered).map(|words| tidy::words(&words.say)),
            "page": words.as_ref().and_then(|words| words.page), "place": words.as_ref().and_then(|words| words.place.as_ref()),
            "covered": covered,
            "release": found.map(|(m, _)| m.release),
        }));
    }
    // Somebody who was removed can't read the record any more, and still knows about their own.
    if let Some(id) = removal.filter(|id| !listed.contains(id)) {
        let appeal = appealed(id);
        text.push(format!("You were removed. {}", word(gone, "why")));
        out.push(json!({
            "id": id, "number": null, "action": "ban", "when": gone["when"], "why": gone["why"],
            "by": community.to_string(), "who": me.to_string(), "target": me.to_string(), "of": null, "mine": true,
            "undone": false, "appeal": appeal, "can_appeal": appeal.is_none(), "rules": null, "name": null,
            "say": null, "page": null, "place": null, "covered": false, "release": null,
        }));
    }
    out.reverse();
    text.reverse();
    Ok(Answer::new(json!({ "log": out, "pace": care::pace_of(&policy) }), text.join("\n")))
}
