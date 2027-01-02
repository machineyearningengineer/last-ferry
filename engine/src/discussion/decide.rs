//! What the owner and moderators decide: the rules, and one decision at a time.
use super::{
    Action, Answer, Asked, DIR, Does, Folder, GROUP, History, Kind, Need, Print, PublicKey, R, Thread, community, json,
    may, required, tidy,
};
use ferry_discussion::{Decision, Policy};
use std::fmt::Write;

pub(crate) const RULES: Action = Action {
    name: "rules",
    says: "Read the signed decisions or replace the group policy as its owner",
    needs: &[
        GROUP,
        DIR,
        may("expect", Kind::Text, "Require a trusted decision ID in this history"),
        may("preset", Kind::Text, "quiet, normal or lively. Start again from this preset"),
        may("blocked", Kind::Text, "Phrases that wait for review, one per line"),
        may("pause", Kind::Yes, "Pause newcomers"),
        may("off", Kind::Yes, "Stop new comments without deleting any"),
        may("slow", Kind::Yes, "Members wait five minutes between comments in a community Ferry looks after"),
        WHY,
    ],
    does: Does::Keys,
    run: rules,
};
pub(crate) const MODERATE: Action = Action {
    name: "moderate",
    says: "Sign one decision as the owner or a moderator",
    needs: &[
        GROUP,
        DIR,
        required(
            "action",
            "grant, revoke, ban, unban, approve or hide. In a community Ferry looks after, trust or undo too",
        ),
        required("target", "Writer key, comment ID, or the ID of the decision to undo"),
        may("release", Kind::Text, "The release for approve and hide"),
        WHY,
    ],
    does: Does::Keys,
    run: moderate,
};
pub(crate) const WHY: Need = may(
    "why",
    Kind::Text,
    "The reason, up to 200 characters. Only in a community Ferry looks after, and everybody there can read it",
);
/// A decision made anywhere but at the host would never reach anybody.
fn keeps(f: &Folder) -> R<()> {
    if f.joined() { Err("Only whoever started this community can decide that".into()) } else { f.open_still() }
}
fn rules(a: &Asked) -> R<Answer> {
    let f = Folder::open(a)?;
    let expected = a.text("expect").map(|s| Print::read(s).ok_or("Use the trusted decision ID")).transpose()?;
    let mut h = History::checked(&f, expected)?;
    if let Some(preset) = a.text("preset") {
        keeps(&f)?;
        let mut d = h.draft(&f, "rules");
        d.preset = Some(preset.into());
        d.blocked = a.text("blocked").map(str::to_owned);
        d.off = Some(u64::from(a.yes("off")));
        d.pause = Some(u64::from(a.yes("pause")));
        d.slow = a.yes("slow").then_some(1);
        d.why = reason(a)?;
        h.append(&f, d)?;
    } else if a.text("blocked").is_some()
        || ["pause", "off", "slow", "why"].iter().any(|need| a.told.contains_key(*need))
    {
        return Err("Choose a preset for the new rules".into());
    }
    let settings = h.policy.settings();
    let preset = settings.and_then(|s| s.preset.as_deref()).unwrap_or("lively");
    let blocked = settings.and_then(|s| s.blocked.as_deref()).unwrap_or("");
    let off = settings.is_some_and(|s| s.off == Some(1));
    let pause = settings.is_some_and(|s| s.pause == Some(1));
    let mut text = format!("Review policy · {preset}");
    if off {
        text.push_str("\nComments are off");
    }
    if pause {
        text.push_str("\nNewcomers are paused");
    }
    let slow = h.policy.slow();
    if slow {
        text.push_str("\nMembers wait between comments");
    }
    if !blocked.is_empty() {
        write!(text, "\nHold for review\n{blocked}")?;
    }
    if let Some(head) = h.tip {
        write!(text, "\nLatest decision · {head}")?;
    }
    if h.ignored > 0 {
        write!(text, "\nIgnored {} invalid or unauthorised decision files", h.ignored)?;
    }
    let mut history = vec![];
    for d in &h.all {
        write!(text, "\n{} · {} · {} {}", d.number, d.by, d.action, d.target.as_deref().unwrap_or(""))?;
        let mut one = json!(d);
        if f.row.is_some() {
            let said = f.reasons(d.id()?, d);
            (one["when"], one["why"]) = (said["when"].clone(), said["why"].clone());
        }
        history.push(one);
    }
    Ok(Answer::new(
        json!({"ignored":h.ignored,"preset":preset,"blocked":blocked.lines().collect::<Vec<_>>(),"pause":pause,"off":off,"slow":slow,"history":history,"latest":h.tip}),
        text,
    ))
}
fn moderate(a: &Asked) -> R<Answer> {
    let f = Folder::open(a)?;
    keeps(&f)?;
    let mut h = History::read(&f)?;
    let action = a.text("action").ok_or("Choose a decision")?;
    let target = a.text("target").ok_or("Choose a writer or comment")?;
    if action == "undo" {
        return undo(a, &f, h, target);
    }
    let mut d = h.draft(&f, action);
    d.target = Some(target.to_owned());
    d.why = reason(a)?;
    if matches!(action, "approve" | "hide") {
        let release = a.text("release").and_then(Print::read).ok_or("Choose the release with --release")?;
        let files = f.files(Some(release))?.remove(&release).unwrap_or_default();
        let t = Thread::load(&f, release, files)?;
        d.author = Some(t.post(&Print::read(target).ok_or("Use a comment ID")?)?.by);
    } else if a.text("release").is_some() {
        return Err("Only approve and hide take a release".into());
    }
    h.append(&f, d)?;
    Ok(Answer::new(json!({"action":action,"target":target,"latest":h.tip}), format!("Signed {action} for {target}")))
}
/// Why, in the words of whoever decides.
pub(crate) fn reason(a: &Asked) -> R<Option<String>> {
    let why = a.text("why").map(tidy::typed).transpose()?.map(str::trim).filter(|why| !why.is_empty());
    if why.is_some_and(|why| why.chars().count() > 200 || why.chars().any(char::is_control)) {
        return Err("Give the reason in one line, up to 200 characters".into());
    }
    Ok(why.map(str::to_owned))
}
/// Takes a decision back. It can be done twice, so one that stopped halfway can be finished.
fn undo(a: &Asked, f: &Folder, mut h: History, target: &str) -> R<Answer> {
    let of = Print::read(target).ok_or("Use the ID of a decision")?;
    let again = h.all.iter().any(|d| d.action == "undo" && d.target.as_deref() == Some(target));
    let mut found = None;
    for d in &h.all {
        if d.id()? == of {
            found = Some(d.clone());
        }
    }
    let d = found.ok_or("There's no such decision here")?;
    let action = d.action.as_str();
    if action == "undo" {
        return Err("That only took something back. Decide it again instead".into());
    }
    if !again {
        h.decide(f, "undo", target.to_owned(), reason(a)?)?;
    }
    // Somebody who was removed gets their own way in back, unless something else still keeps them out.
    let about = |is: &str| d.target.as_deref().filter(|_| action == is && f.row.is_some()).and_then(PublicKey::read);
    let who = about("ban");
    let banned = who.or_else(|| about("unban")).map(|who| h.policy.banned(who));
    let back = who.map(|who| Ok(!h.policy.banned(who) && community::let_back(a.home, f.group, who)?)).transpose();
    let back: Option<bool> = back.map_err(|e: Box<dyn std::error::Error + Send + Sync>| e)?;
    let still = still(&h.policy, &d);
    let mut text = format!("Took back {action}");
    if let Some(still) = &still {
        write!(text, ". {still}")?;
    } else if back == Some(true) {
        text.push_str(". They can come in again with the same link");
    } else if back == Some(false) {
        text.push_str(". Their old link doesn't work any more, so send them a new one");
    } else if banned == Some(true) {
        text.push_str(". They're banned again");
    }
    Ok(Answer::new(
        json!({"action":"undo","target":target,"latest":h.tip,"undid":action,"back":back,"banned":banned,"still":still.is_some()}),
        text,
    ))
}
/// What another decision still does, though this one was taken back.
fn still(policy: &Policy, d: &Decision) -> Option<String> {
    let who = d.author.or_else(|| PublicKey::read(d.target.as_deref()?));
    let is = |how: fn(&Policy, PublicKey) -> bool| who.is_some_and(|who| how(policy, who));
    let same = |yes: bool, text: &str| yes.then(|| text.to_owned());
    match d.action.as_str() {
        "rules" => policy.settings().filter(|now| now.number > d.number).map(|_| {
            let now = community::in_words(community::pace_of(policy));
            format!("Newer rules still count, so take those back too or set new ones. For now: {now}")
        }),
        "ban" => same(is(Policy::banned), "Another decision still keeps them out"),
        "hide" => {
            let of = d.target.as_deref().and_then(Print::read);
            same(of.zip(who).is_some_and(|(of, who)| policy.hidden(of, who)), "Another decision still hides it")
        }
        "trust" | "approve" => same(is(Policy::trusts), "Another decision still lets them speak"),
        "grant" => same(is(Policy::can_review), "Another decision still makes them a moderator"),
        "unban" => same(!is(Policy::banned), "They still aren't banned"),
        "revoke" => same(!is(Policy::can_review), "They still aren't a moderator"),
        _ => None,
    }
}
