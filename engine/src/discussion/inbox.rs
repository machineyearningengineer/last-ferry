//! Read receipts stay with the local identity, outside the shared discussion.
use super::{Action, Answer, Asked, DIR, Does, Folder, GROUP, Kind, Print, R, Thread, disk, fs, json, may};
use ferry_core::SecretKey;
use std::{
    fmt::Write,
    thread,
    time::{Duration, Instant},
};

pub(crate) const REPLIES: Action = Action {
    name: "replies",
    says: "New replies to your comments across this group’s chapters",
    needs: &[
        GROUP,
        DIR,
        may("seen", Kind::Text, "Mark one visible reply as read by its id"),
        may("wait", Kind::Number, "Wait up to this many seconds for a reply, up to 300"),
        may("reveal", Kind::Yes, "Include replies beyond your saved reading position"),
    ],
    does: Does::Keys,
    run: replies,
};
fn replies(a: &Asked) -> R<Answer> {
    let folder = Folder::open(a)?;
    let seen = a.text("seen").map(|s| Print::read(s).ok_or("Use the id of a reply")).transpose()?;
    let wait = a.number("wait").unwrap_or(0);
    if wait > 300 || (wait > 0 && seen.is_some()) {
        return Err("Wait up to 300 seconds or mark one reply as read".into());
    }
    let start = Instant::now();
    let key = folder.identity.join("key");
    let me = if key.try_exists()? {
        Some(SecretKey::read(&fs::read(key)?).ok_or("The discussion key is damaged")?.public())
    } else {
        None
    };
    let receipts = folder.identity.join("seen");
    loop {
        let mut alerts = vec![];
        let mut text = String::new();
        let mut found = false;
        if let Some(me) = me {
            let history = super::History::read(&folder)?;
            let shelf = a.shelf()?;
            for (release, files) in folder.files(None)? {
                let t = Thread::load(&folder, release, files)?;
                let through = shelf
                    .work_of(&release)?
                    .map_or(0, |w| if w.at.done { w.pages } else { u64::from(w.at.page.unwrap_or(0)) });
                for (id, p) in &t.posts {
                    let Some(parent) = p.reply.and_then(|id| t.posts.get(&id).filter(|_| !t.removed.contains(&id)))
                    else {
                        continue;
                    };
                    if parent.by != me
                        || p.by == me
                        || t.removed.contains(id)
                        || history.policy.visibility(*id, p) != super::Visibility::Shown
                        || p.reply.is_none_or(|id| history.policy.visibility(id, parent) != super::Visibility::Shown)
                        || !p.answers(parent)
                        || (!a.yes("reveal") && !p.visible(through))
                    {
                        continue;
                    }
                    let marker = receipts.join(id.to_string());
                    if seen == Some(*id) {
                        disk::make(&receipts)?;
                        let _lock = disk::turn(&receipts, "write")?;
                        disk::secret(&marker, b"")?;
                        found = true;
                    } else if !marker.try_exists()? {
                        writeln!(text, "{} · {} replied on {release}\n{}\n{id}", p.name, p.by, p.say)?;
                        alerts.push(json!({"id":id,"release":release,"reply":p.reply,"page":p.page,"by":p.by,"name":p.name,"say":p.say}));
                    }
                }
            }
        }
        if seen.is_some() && !found {
            return Err("That reply isn't visible in your inbox".into());
        }
        let left = Duration::from_secs(wait).saturating_sub(start.elapsed());
        if !alerts.is_empty() || left.is_zero() || me.is_none() {
            if alerts.is_empty() {
                text.push_str("No new replies");
            }
            return Ok(Answer::new(json!({"replies":alerts,"seen":seen}), text.trim_end().into()));
        }
        thread::sleep(left.min(Duration::from_secs(2)));
    }
}
