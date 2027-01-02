//! A point-in-time check of local chapters. Never use an earlier answer to authorize removal.
use super::{Other, others, verified};
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, may},
    alone::alone,
    answers::{hex, now, unhex},
    line::Stop,
    reading::since,
    shelf::Shelf,
};
use ferry_core::{Print, http::Thing};
use serde_json::json;
use std::{collections::HashSet, fmt::Write, path::Path};

pub(crate) const COPIES: Action = Action {
    name: "copies",
    says: "List local chapters without a confirmed second copy, and whose shelves listed them too. Reads pages and asks only your paired devices",
    needs: &[
        may("after", Kind::Text, "Continue from the previous answer's next, even when its list was empty"),
        may("most", Kind::Number, "How many shelf entries to check, up to 50. 10 unless you say otherwise"),
    ],
    does: Does::LooksFurther,
    run: copies,
};

fn copies(a: &Asked) -> R<Answer> {
    let after = a.text("after").map(|s| unhex(s).ok_or("Use the cursor from the previous answer")).transpose()?;
    let most = a.number("most").unwrap_or(10).clamp(1, 50) as usize;
    let shelf = a.shelf()?;
    let works = shelf.works(after.as_deref().unwrap_or_default(), most + 1)?;
    let next = (works.len() > most).then(|| hex(&works[most - 1].spot));
    let mut peers = others(&shelf, a.home)?;
    let mut offline = HashSet::new();
    let mut short = vec![];
    let mut checked = 0;
    let mut text = String::new();
    for w in works.iter().take(most).filter(|w| w.here()) {
        checked += 1;
        let state = match w.release {
            None => "unsigned",
            Some(release) if !verified(&shelf, a.home, &release).unwrap_or(false) => "unverified",
            Some(release) => {
                let files = shelf.files_of(w.id)?;
                if covered(&shelf, a.home, release, &files, &mut peers, &mut offline)? {
                    continue;
                }
                if offline.is_empty() { "unconfirmed" } else { "unreachable" }
            }
        };
        let reason = match state {
            "unsigned" => "no signed list yet",
            "unverified" => "check the local files and whether the folder is shared",
            "unreachable" => "no second copy confirmed, a device did not answer",
            _ => "no second copy confirmed",
        };
        let title = w.series.as_ref().map_or_else(|| w.title.clone(), |s| format!("{s}, {}", w.label));
        writeln!(text, "{title} ({reason})")?;
        let mut listed = vec![];
        for (name, heard) in w.same().map_or(Ok(vec![]), |same| shelf.listed_by(&same))? {
            let ago = heard.map(|at| now().saturating_sub(at));
            writeln!(text, "  on {name}’s shelf too, last heard from {}", since(ago))?;
            listed.push(json!({"name":name, "ago":ago, "when":since(ago)}));
        }
        let release = w.release.map(|p| p.to_string());
        short.push(json!({"title":title, "release":release, "state":state, "listed_by":listed}));
    }
    writeln!(text, "Checked {checked} local chapters. {} need attention.", short.len())?;
    if let Some(cursor) = &next {
        writeln!(text, "Continue with --after {cursor}")?;
    }
    Ok(Answer::new(json!({"short":short,"checked":checked,"next":next}), text.trim_end().into()))
}

fn covered(
    shelf: &Shelf,
    home: &Path,
    release: Print,
    files: &[std::path::PathBuf],
    peers: &mut [Other],
    offline: &mut HashSet<String>,
) -> R<bool> {
    for peer in peers {
        if offline.contains(&peer.key) {
            continue;
        }
        match peer.line.get(Thing::Verified(release), 32) {
            Ok(bytes) if bytes == release.as_bytes() => {
                // The responder can leave its device marker while answering. Check again afterwards.
                if alone(shelf, home, files, true)
                    .is_ok_and(|seen| !seen.iter().any(|s| s.lately || s.number == peer.key))
                    && verified(shelf, home, &release)?
                {
                    return Ok(true);
                }
            }
            Err(e) if !matches!(e.downcast_ref(), Some(Stop::Missing)) => {
                offline.insert(peer.key.clone());
            }
            _ => {}
        }
    }
    Ok(false)
}
