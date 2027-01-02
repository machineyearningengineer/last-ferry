//! Reading discussions and replies. Read receipts stay outside the shared discussion.
use super::{
    Action, Answer, Asked, BTreeMap, BTreeSet, Comment, DIR, Does, Folder, GROUP, History, Kind, Print, R, Thread,
    Visibility, disk, fs, govern, json, may, tidy,
};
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
                        let called = folder.shown(&p.name);
                        location(&mut text, p)?;
                        let say = tidy::words(&p.say);
                        writeln!(text, "{called} · {} replied on {release}\n{say}\n{id}", p.by)?;
                        alerts.push(json!({"id":id,"release":release,"reply":p.reply,"page":p.page,"place":p.place,"by":p.by,"name":called,"say":say}));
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

fn location(text: &mut String, post: &Comment) -> R<()> {
    if let Some(page) = post.page {
        writeln!(text, "Page {page}")?;
    }
    if let Some(place) = &post.place {
        if let Some(seconds) = place.seconds {
            writeln!(text, "File {} · {seconds} seconds", place.file)?;
        } else if let Some(raw) = place.write() {
            writeln!(text, "Place {raw}")?;
        }
    }
    Ok(())
}

const WHICH: &str = "Use a release from shelf";
pub(super) fn comments(a: &Asked) -> R<Answer> {
    let folder = Folder::open(a)?;
    let all = folder.row.is_some() && a.text("release") == Some("all");
    let anchor = a.text("release").and_then(Print::read);
    let me = govern::existing(&folder.identity).ok().map(|key| key.public());
    let h = History::read(&folder)?;
    // It reads what hasn't moved yet just the same.
    folder.bring_back(&h.policy)?;
    let review = a.yes("review");
    if review && !govern::existing(&folder.identity).is_ok_and(|k| h.policy.can_review(k.public())) {
        return Err("Only a moderator can review comments".into());
    }
    let shelf = a.shelf()?;
    let series = a.yes("series");
    // Membership is local. A series title never becomes an identifier in the signed discussion.
    let releases = if all {
        folder.files(None)?.into_keys().collect()
    } else if series {
        let work = shelf.work_of(&anchor.ok_or(WHICH)?)?.ok_or("Choose a release on this shelf for the series view")?;
        let group = shelf.series_of(work.id)?.ok_or("That release is not in a series")?;
        shelf.all_in(&group)?.into_iter().filter_map(|w| w.release).collect::<Vec<_>>()
    } else {
        vec![anchor.ok_or(WHICH)?]
    };
    let selected: BTreeSet<_> = releases.iter().copied().collect();
    let mut files = folder.selected(|p| selected.contains(&p))?;
    let (mut covered, mut ignored) = (0, 0);
    let mut rows = vec![];
    for release in releases {
        let Some(paths) = files.remove(&release) else { continue };
        let t = Thread::load(&folder, release, paths)?;
        ignored += t.ignored;
        let work = shelf.work_of(&release)?;
        let through = work.as_ref().map_or(0, |w| if w.at.done { w.pages } else { u64::from(w.at.page.unwrap_or(0)) });
        let about = work.map(|w| json!({"series":w.series.unwrap_or(w.title),"label":w.label}));
        let mut totals = BTreeMap::new();
        for (id, voter) in &t.votes {
            if h.policy.banned(*voter) {
                continue;
            }
            *totals.entry(*id).or_insert(0usize) += 1;
        }
        for (id, p) in &t.posts {
            if t.removed.contains(id) {
                continue;
            }
            if p.reply.is_some_and(|parent| !t.posts.get(&parent).is_some_and(|original| p.answers(original))) {
                continue;
            }
            let state = match h.policy.visibility(*id, p) {
                Visibility::Shown => "shown",
                Visibility::Waiting if review => "waiting",
                Visibility::Hidden if review => "hidden",
                _ => continue,
            };
            if !a.yes("reveal") && !p.visible(through) {
                covered += 1;
                continue;
            }
            let about = about.clone().unwrap_or_else(|| folder.hint(release, *id));
            rows.push((
                totals.get(id).copied().unwrap_or(0),
                *id,
                p.clone(),
                state,
                about,
                folder.came(release, *id),
                me.is_some_and(|me| t.votes.contains(&(*id, me))),
            ));
        }
    }
    // Nobody signs a time, so a community's are in the order they got here.
    rows.sort_by_key(|row| row.5);
    if a.yes("top") {
        rows.sort_by_key(|row| std::cmp::Reverse(row.0));
    }
    let mut text = String::new();
    let mut out = vec![];
    for (votes, id, p, state, about, _, voted) in rows {
        if review {
            writeln!(text, "{state}")?;
        }
        if series || all {
            writeln!(text, "Release {}", p.about)?;
        }
        location(&mut text, &p)?;
        if let Some(reply) = p.reply {
            writeln!(text, "Reply to {reply}")?;
        }
        let (called, say) = (folder.shown(&p.name), tidy::words(&p.say));
        writeln!(text, "{called} · {} · {votes} votes\n{say}\n{id}", p.by)?;
        let sent = !folder.is_waiting(id);
        let refused = if sent { None } else { folder.refused(id, "") };
        if let Some((why, _)) = &refused {
            writeln!(text, "Not sent. {why}")?;
        }
        let (refused, later) = refused.map_or((None, false), |(why, _)| (Some(why.to_string()), why.passes()));
        out.push(json!({"release":p.about,"id":id,"by":p.by,"name":called,"say":say,"page":p.page,"place":p.place,"reply":p.reply,"votes":votes,"voted":voted,"state":state,"mine":me == Some(p.by),"sent":sent,"refused":refused,"later":later,"series":about["series"],"label":about["label"]}));
    }
    if out.is_empty() {
        text.push_str("No visible comments yet\n");
    }
    if covered > 0 {
        writeln!(text, "{covered} covered until you read further")?;
    }
    if ignored > 0 {
        writeln!(text, "{} messages could not be verified here", ignored)?;
    }
    Ok(Answer::new(json!({"comments":out,"covered":covered,"ignored":ignored}), text.trim_end().into()))
}
impl Folder {
    /// The name somebody gave themselves. In a folder of your own it stays as written, without anything hidden in it.
    fn shown(&self, name: &str) -> String {
        let name = tidy::name(name);
        if self.row.is_some() || name.is_empty() { ferry_core::name::clean(&name) } else { name }
    }
}
