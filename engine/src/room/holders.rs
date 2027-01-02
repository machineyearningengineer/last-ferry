//! Which of your devices has a chapter. Each is asked, and it reads its own pages before it says yes. What it said last is
//! kept with the time, for when it's away. That's only to show. Nothing is ever removed because of it.
use super::{Other, meant, others, verified};
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    answers::now,
    line::Stop,
    whoami,
};
use ferry_core::{Print, http::Thing};
use serde_json::json;
use std::{collections::HashMap, fmt::Write, thread};

pub(crate) const WHERE: Action = Action {
    name: "where",
    says: "Which of your devices really has a chapter, and when each last said so",
    needs: &[
        Need { name: "id", kind: Kind::Text, must: true, says: "A `release`" },
        may("known", Kind::Yes, "Only what they said before. Nobody is asked"),
    ],
    does: Does::LooksFurther,
    run: holders,
};

fn holders(a: &Asked) -> R<Answer> {
    let shelf = a.shelf()?;
    let works = meant(&shelf, a.text("id").unwrap_or_default())?;
    let [work] = &works[..] else { return Err("Choose one chapter".into()) };
    let release = work.release.ok_or("This chapter has no signed list yet")?;
    let said = if a.yes("known") { HashMap::new() } else { ask(others(&shelf, a.home)?, release) };
    let me = whoami::device(a.home)?;
    let here = work.here() && (a.yes("known") || verified(&shelf, a.home, &release)?);
    let (mut all, mut text) = (vec![], format!("This device: {}\n", if here { "has it" } else { "doesn't have it" }));
    for (key, name) in shelf.devices()?.into_iter().filter(|(key, _)| *key != me) {
        let kept = format!("has {release} {key}");
        let (now, answered) = (now(), said.get(&key).copied());
        match answered {
            Some(true) => shelf.set(&kept, &now.to_string())?,
            Some(false) => shelf.unset(&kept)?,
            None => {}
        }
        let at = shelf.own(&kept)?.and_then(|at| at.parse::<u64>().ok());
        let ago = at.map(|at| now.saturating_sub(at));
        let has = answered.or(at.map(|_| true));
        let how = match (has, ago) {
            (Some(true), Some(ago)) if ago >= 60 => format!("had it {} ago", long(ago)),
            (Some(true), _) => "has it".into(),
            (Some(false), _) => "doesn't have it".into(),
            (None, _) => "hasn't said".into(),
        };
        writeln!(text, "{name}: {how}")?;
        all.push(json!({ "id": key, "name": name, "has": has, "ago": ago, "asked": answered.is_some() }));
    }
    Ok(Answer::new(json!({ "release": release.to_string(), "here": here, "devices": all }), text.trim_end().into()))
}
/// Asks them all at once, so one that's asleep doesn't hold up the rest. Whoever doesn't answer isn't in here.
fn ask(peers: Vec<Other>, release: Print) -> HashMap<String, bool> {
    let one = |mut peer: Other| {
        let has = match peer.line.get(Thing::Verified(release), 32) {
            Ok(bytes) => bytes == release.as_bytes(),
            Err(e) if matches!(e.downcast_ref(), Some(Stop::Missing)) => false,
            Err(_) => return None,
        };
        Some((peer.key, has))
    };
    thread::scope(|s| {
        let asked: Vec<_> = peers.into_iter().map(|peer| s.spawn(move || one(peer))).collect();
        asked.into_iter().filter_map(|said| said.join().ok().flatten()).collect()
    })
}
fn long(secs: u64) -> String {
    let (n, what) = match secs {
        0..3600 => (secs / 60, "minute"),
        3600..86400 => (secs / 3600, "hour"),
        _ => (secs / 86400, "day"),
    };
    crate::answers::many(n, what)
}
