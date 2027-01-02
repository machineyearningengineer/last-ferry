//! Who is in a community you started, and how somebody is removed.
use super::{
    actions::{WHICH, must},
    key, members, mine, pace, word,
};
use crate::{
    R,
    action::{Action, Answer, Asked, Does},
    answers::now,
    discussion::{Folder, WHY, reason},
};
use serde_json::{Value, json};

pub(crate) const MEMBERS: Action = Action {
    name: "community-members",
    says: "Who you've invited to a community, and whether they've joined",
    needs: &[WHICH],
    does: Does::Keys,
    run: list,
};
pub(crate) const REMOVE: Action = Action {
    name: "community-remove",
    says: "End one person's invitation at once and hide what they said",
    needs: &[WHICH, must("name", "The name you gave them, or their id from community-members"), WHY],
    does: Does::Keys,
    run: remove,
};
fn list(a: &Asked) -> R<Answer> {
    let (community, row) = mine(a)?;
    let all = members::of(a.home, community)?;
    let mut rows: Vec<(&Value, Vec<&str>)> = vec![];
    for row in &all {
        // Another link for the same member is still one member.
        match rows.iter_mut().find(|(one, _)| members::id(one) == members::id(row)) {
            Some((one, also)) => also.extend(Some(word(row, "name")).filter(|name| !super::same(one, name))),
            None => rows.push((row, vec![])),
        }
    }
    let (_, policy) = Folder::managed(a.home, community)?.record()?;
    let every = members::rows(a.home)?;
    let (mut out, mut text) = (vec![], vec![]);
    for (row, also) in &rows {
        let by = key(row, "by");
        let new = by.is_some_and(|by| pace::is_new(&every, community, &policy, by, now()));
        let (id, name, used) = (members::id(row), word(row, "name"), row["by"].is_string());
        let twice = used && members::writers(all.iter().filter(|row| super::same(row, name))).len() > 1;
        let clash = rows.iter().filter(|(row, _)| super::same(row, name)).count() > 1;
        let how = if used { "joined" } else { "hasn't used the link yet" };
        text.push(format!(
            "{name}, {how}{}",
            if clash { format!(". Another one has this name too\n  {id}") } else { String::new() }
        ));
        out.push(json!({
            "name": name, "joined": used, "made": row["made"], "by": row["by"], "id": id, "since": row["since"],
            "twice": twice, "also": also, "for": row["for"], "new": new,
            "trusted": by.is_some_and(|by| policy.trusts(by)),
        }));
    }
    if out.is_empty() {
        text.push(format!("Nobody is invited to {} yet", word(&row, "name")));
    }
    Ok(Answer::new(json!({ "members": out }), text.join("\n")))
}
fn remove(a: &Asked) -> R<Answer> {
    let (community, _) = mine(a)?;
    let (talk, why) = (Folder::managed(a.home, community)?, reason(a)?);
    // The way in goes first, so nothing more arrives while the rest is written down.
    let gone = members::remove(
        a.home,
        community,
        &super::called(a.text("name").unwrap_or("")).unwrap_or_default(),
        |who, by, ended| {
            let but = |e| format!("{who} can't come in any more, but what they said isn't hidden yet: {e}");
            let why = why.clone();
            Ok(if ended { talk.ban_again(by, why) } else { talk.ban(by, why) }.map_err(but)?)
        },
    )?;
    let mut text = format!("{} can't come in any more, and what they said is hidden", gone.name);
    if gone.unused > 0 {
        text.push_str(". Another link with that name hasn't been used, and it still works");
    }
    let data = json!({ "removed": gone.name, "by": gone.by.map(|by| by.to_string()), "unused": gone.unused });
    Ok(Answer::new(data, text))
}
