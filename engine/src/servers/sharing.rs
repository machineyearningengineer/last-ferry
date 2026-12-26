//! Review the existing series from one connected server. New series always start private.
use super::{Action, Answer, Asked, Does, Kind, Need, Print, R, Server, Value, json, may};
use crate::{answers::hex, invite, sign};
use std::fmt::Write;

pub(crate) const SHARING: Action = Action {
    name: "server-sharing",
    says: "Review series kept from one server. Preview a change, then repeat with --confirm and the fingerprint shown",
    needs: &[
        Need { name: "server", kind: Kind::Text, must: true, says: "The server name or ID from browse" },
        may("share", Kind::Yes, "Let people with access to this shelf see these series"),
        may("hide", Kind::Yes, "Keep these series on your own devices"),
        may("confirm", Kind::Text, "The fingerprint of the preview you checked"),
    ],
    does: Does::Keys,
    run: sharing,
};

fn sharing(a: &Asked) -> R<Answer> {
    let target = match (a.yes("share"), a.yes("hide")) {
        (true, true) => return Err("Choose --share or --hide".into()),
        (false, false) => None,
        (_, hide) => Some(hide),
    };
    let confirm = a.text("confirm");
    if target.is_none() && confirm.is_some() {
        return Err("Repeat the preview with the same --share or --hide option".into());
    }
    let name = a.text("server").unwrap_or_default();
    let connection = crate::disk::turn(a.home, super::FILE)?;
    let (server, _) = Server::find(a.home, name)?;
    if name != server.id && !name.eq_ignore_ascii_case(&server.name) {
        return Err("Choose a server from browse, not an individual catalogue page".into());
    }
    let shelf = a.shelf()?;
    let (guests, audience) = invite::audience(&shelf, a.home)?;
    let change = shelf.begin()?;
    shelf.complete()?;
    shelf.veil()?;
    let all = shelf.series_from_server(&server.id)?;
    let public = invite::is_public(&shelf)?;
    let mut hidden = shelf.private_ids()?;
    let rows = |private: &std::collections::HashSet<i64>| -> Vec<Value> {
        all.iter().map(|s| json!({"id": hex(&s.place), "title": s.title, "private": private.contains(&s.id)})).collect()
    };
    let mut result = json!({"server":server.name,"public":public,"series":rows(&hidden),"applied":false});
    let mut text = format!("{} — {} series. New series start private.", server.name, all.len());
    for s in &all {
        let state = if hidden.contains(&s.id) { "Private" } else { "Shared" };
        write!(text, "\n  {state}  {}", s.title)?;
    }
    let Some(hide) = target else { return Ok(Answer::new(result, text)) };
    if !hide && shelf.held()? {
        return Err("Finish checking this shelf with `ferry look` before sharing".into());
    }
    let kept = shelf.kept_from(&server.id)?;
    let mut chapters = Vec::new();
    let mut count = 0;
    for s in &all {
        let works = shelf.server_chapters(s)?;
        if !hide
            && hidden.contains(&s.id)
            && (works.is_empty() || works.iter().any(|(same, release)| !kept.contains(same) || release.is_empty()))
        {
            return Err(format!(
                "{} includes chapters I can't trace to this server. Review that series separately",
                s.title
            )
            .into());
        }
        chapters.push(works);
        if hidden.contains(&s.id) != hide {
            count += 1;
        }
    }
    let snapshot = (&server.id, shelf.folder(), &result, hide, chapters, audience.to_string());
    let token = Print::of(&serde_json::to_vec(&snapshot)?).to_string();
    if confirm.is_some_and(|given| given != token) {
        return Err("This preview no longer matches. Review the series and who can see them again".into());
    }
    if count == 0 {
        write!(text, "\nNothing to change.")?;
        return Ok(Answer::new(result, text));
    }
    // Run the identical decision for a preview and let its transaction roll back.
    for s in &all {
        if hidden.contains(&s.id) != hide {
            shelf.choose_private(s, hide)?;
            if hide {
                hidden.insert(s.id);
            } else {
                hidden.remove(&s.id);
            }
        }
    }
    shelf.veil()?;
    if hidden != shelf.private_ids()? {
        return Err("Another series shares a name or chapter with these. Review them individually".into());
    }
    if confirm.is_none() {
        result["confirm"] = token.clone().into();
        let effect = if hide {
            "Keep private on your devices"
        } else if public {
            "Share publicly"
        } else {
            "Share with guests who have access"
        };
        write!(
            text,
            "\n{effect}: {count} series, including later chapters. Other devices may follow. Existing copies stay.\nRepeat with --confirm {token}"
        )?;
        return Ok(Answer::new(result, text));
    }
    change.finish()?;
    drop((guests, connection));
    sign::refresh(&shelf, a.home)?;
    result["series"] = rows(&hidden).into();
    result["applied"] = true.into();
    Ok(Answer::new(result, format!("Updated {count} series from {}. New series start private.", server.name)))
}
