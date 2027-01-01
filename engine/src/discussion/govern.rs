//! Owner identity and the signed, ordered record of decisions for one discussion group.
use super::{
    Action, Answer, Asked, DIR, Does, Folder, GROUP, Kind, Print, PublicKey, R, Thread, disk, fs, json, may, required,
};
use ferry_core::{
    SecretKey,
    list::{self, List},
};
use ferry_discussion::{Decision, Policy};
use std::{
    collections::BTreeMap,
    fmt::Write,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

pub(crate) const GROUP_ACTION: Action = Action {
    name: "group",
    says: "Create a private group identity or show its public key again",
    needs: &[required("name", "A local name for this group")],
    does: Does::Keys,
    run: group,
};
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
        required("action", "grant, revoke, ban, unban, approve or hide"),
        required("target", "Writer key or comment ID"),
        may("release", Kind::Text, "The release for approve and hide"),
    ],
    does: Does::Keys,
    run: moderate,
};
fn personal(home: &Path, group: PublicKey) -> PathBuf {
    home.join("discussion").join(Print::of(group.to_string().as_bytes()).to_string())
}
pub(super) fn existing(path: &Path) -> R<SecretKey> {
    SecretKey::read(&fs::read(path.join("key"))?).ok_or_else(|| "The group key is damaged".into())
}
pub(super) fn identity(home: &Path, group: PublicKey) -> R<PathBuf> {
    let path = personal(home, group);
    let owner = path.join("owner");
    if !owner.try_exists()? {
        return Ok(path);
    }
    let local = Print::read(&fs::read_to_string(owner)?).ok_or("The group name is damaged")?;
    let own = home.join("groups").join(local.to_string());
    if existing(&own)?.public() != group {
        return Err("The group key does not match".into());
    }
    Ok(own)
}
/// Your own group with this local name, made the first time.
pub(super) fn own(home: &Path, local: Print) -> R<PublicKey> {
    let group = disk::key(&home.join("groups").join(local.to_string()))?.public();
    let path = personal(home, group);
    disk::make(&path)?;
    let _lock = disk::turn(&path, "owner")?;
    disk::secret(&path.join("owner"), local.to_string().as_bytes())?;
    Ok(group)
}
fn group(a: &Asked) -> R<Answer> {
    let name = a
        .text("name")
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 200 && !s.chars().any(char::is_control))
        .ok_or("Choose a short group name")?;
    let group = own(a.home, Print::of(name.as_bytes()))?;
    Ok(Answer::new(json!({"group":group,"name":name}), format!("{name}\n{group}")))
}
pub(super) struct History {
    pub(super) policy: Policy,
    all: Vec<Decision>,
    ignored: usize,
    candidates: usize,
    tip: Option<Print>,
    _guard: File,
}
fn id(d: &Decision) -> R<Print> {
    Ok(Print::of(&serde_json::to_vec(d)?))
}
fn prefix(group: PublicKey) -> String {
    format!("{}-", Print::of(group.to_string().as_bytes()))
}
impl History {
    pub(super) fn read(f: &Folder) -> R<Self> {
        Self::checked(f, None)
    }
    fn checked(f: &Folder, expected: Option<Print>) -> R<Self> {
        disk::make(&f.identity)?;
        let guard = disk::turn(&f.identity, "decisions")?;
        let pin = f.identity.join("latest-decision");
        let known = if pin.try_exists()? {
            Some(Print::read(&fs::read_to_string(&pin)?).ok_or("The last decision record is damaged")?)
        } else {
            None
        };
        let start = prefix(f.group);
        let mut ordered = BTreeMap::<u64, Vec<Decision>>::new();
        let mut ignored = 0;
        let mut candidates = 0;
        for file in fs::read_dir(&f.dir)? {
            let file = file?;
            let name = file.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with(&start) || !name.ends_with(".decision") {
                continue;
            }
            candidates += 1;
            if candidates > super::CANDIDATES {
                return Err("Too many decision files. Check for duplicate or damaged copies".into());
            }
            if !file.file_type()?.is_file() {
                ignored += 1;
                continue;
            }
            let mut raw = vec![];
            File::open(file.path())?.take(Decision::MOST + 1).read_to_end(&mut raw)?;
            let Ok(d) = list::open_claimed::<Decision>(&raw) else {
                ignored += 1;
                continue;
            };
            if d.to != f.group || name != format!("{start}{}.decision", id(&d)?) {
                ignored += 1;
                continue;
            }
            ordered.entry(d.number).or_default().push(d);
        }
        let mut out = Self { policy: Policy::new(f.group), all: vec![], ignored, candidates, tip: None, _guard: guard };
        let mut confirmed = expected.is_none();
        let mut seen = known.is_none();
        for candidates in ordered.into_values() {
            // Siblings have exactly the same starting policy. A grant at this
            // position cannot turn its recipient into an authorised sibling.
            let mut chosen = None;
            let contested = candidates.len() > 1;
            for d in candidates {
                if !out.policy.can_review(d.by) || (contested && out.policy.clone().apply(&d).is_err()) {
                    out.ignored += 1;
                    continue;
                }
                if chosen.replace(d).is_some() {
                    return Err("Conflicting group decisions. Restore the agreed history".into());
                }
            }
            let Some(d) = chosen else { continue };
            if out.policy.apply(&d).is_err() {
                out.ignored += 1;
                continue;
            }
            if d.number != out.next() || d.previous != out.tip || out.all.len() >= super::ADMISSION {
                return Err("Missing or conflicting group decision".into());
            }
            out.tip = Some(id(&d)?);
            seen |= known == out.tip;
            confirmed |= expected == out.tip;
            out.all.push(d);
        }
        if !confirmed {
            return Err("The trusted decision is missing from this group history".into());
        }
        if !seen {
            return Err("This group history is older or has changed. Restore the last known decision".into());
        }
        if out.tip != known
            && let Some(head) = out.tip
        {
            disk::secret(&pin, head.to_string().as_bytes())?;
        }
        Ok(out)
    }
    fn next(&self) -> u64 {
        self.all.len() as u64 + 1
    }
    fn append(&mut self, f: &Folder, mut d: Decision) -> R<()> {
        if self.candidates >= super::CANDIDATES {
            return Err("Too many decision files. Check for duplicate or damaged copies".into());
        }
        if self.all.len() >= super::ADMISSION {
            return Err("The group has reached 4,096 decisions".into());
        }
        let key = existing(&f.identity)?;
        d.by = key.public();
        self.policy.apply(&d)?;
        let raw = list::seal(&d, &key)?;
        self.put(f, d, &raw)
    }
    /// The next decision, from whoever keeps this community. It has to follow the last one here.
    pub(super) fn take(&mut self, f: &Folder, raw: &[u8]) -> R<()> {
        let d = list::open_claimed::<Decision>(raw)?;
        if d.to != f.group || d.number != self.next() || d.previous != self.tip || self.all.len() >= super::ADMISSION {
            return Err("Missing or conflicting group decision".into());
        }
        self.policy.apply(&d)?;
        self.put(f, d, raw)
    }
    fn put(&mut self, f: &Folder, d: Decision, raw: &[u8]) -> R<()> {
        let head = id(&d)?;
        disk::secret(&f.dir.join(format!("{}{head}.decision", prefix(f.group))), raw)?;
        disk::secret(&f.identity.join("latest-decision"), head.to_string().as_bytes())?;
        self.tip = Some(head);
        self.candidates += 1;
        self.all.push(d);
        Ok(())
    }
    /// The rules a community starts with.
    pub(super) fn lively(&mut self, f: &Folder) -> R<()> {
        let (preset, zero) = (Some("lively".into()), Some(0));
        let d = Decision { preset, off: zero, pause: zero, ..self.draft(f, "rules") };
        self.append(f, d)
    }
    pub(super) fn decide(&mut self, f: &Folder, action: &str, target: PublicKey) -> R<()> {
        let d = Decision { target: Some(target.to_string()), ..self.draft(f, action) };
        self.append(f, d)
    }
    pub(super) fn files(&self, f: &Folder) -> R<Vec<(Print, PathBuf)>> {
        let at = |d| id(d).map(|id| (id, f.dir.join(format!("{}{id}.decision", prefix(f.group)))));
        self.all.iter().map(at).collect()
    }
    fn draft(&self, f: &Folder, action: &str) -> Decision {
        Decision {
            by: f.group,
            to: f.group,
            number: self.next(),
            previous: self.tip,
            action: action.into(),
            target: None,
            author: None,
            preset: None,
            blocked: None,
            pause: None,
            off: None,
        }
    }
}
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
        h.append(&f, d)?;
    } else if a.text("blocked").is_some() || a.yes("pause") || a.yes("off") {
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
    if !blocked.is_empty() {
        write!(text, "\nHold for review\n{blocked}")?;
    }
    if let Some(head) = h.tip {
        write!(text, "\nLatest decision · {head}")?;
    }
    if h.ignored > 0 {
        write!(text, "\nIgnored {} invalid or unauthorised decision files", h.ignored)?;
    }
    for d in &h.all {
        write!(text, "\n{} · {} · {} {}", d.number, d.by, d.action, d.target.as_deref().unwrap_or(""))?;
    }
    Ok(Answer::new(
        json!({"ignored":h.ignored,"preset":preset,"blocked":blocked.lines().collect::<Vec<_>>(),"pause":pause,"off":off,"history":h.all,"latest":h.tip}),
        text,
    ))
}
fn moderate(a: &Asked) -> R<Answer> {
    let f = Folder::open(a)?;
    keeps(&f)?;
    let mut h = History::read(&f)?;
    let action = a.text("action").ok_or("Choose a decision")?;
    let target = a.text("target").ok_or("Choose a writer or comment")?;
    let mut d = h.draft(&f, action);
    d.target = Some(target.to_owned());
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

#[cfg(test)]
mod tests {
    use super::*;

    use super::super::tests::Local;

    #[test]
    fn outsiders_cannot_manufacture_a_fork_or_a_gap() -> R<()> {
        let root = std::env::temp_dir().join(format!("ferry-govern-{}", getrandom::u64()?));
        fs::create_dir(&root)?;
        let tmp = Local(root);
        let identity = tmp.0.join("owner");
        disk::make(&identity)?;
        let owner = disk::key(&identity)?;
        let f = Folder { group: owner.public(), dir: tmp.0.join("talk"), identity, row: None };
        fs::create_dir(&f.dir)?;
        let mut h = History::read(&f)?;
        let mut d = h.draft(&f, "rules");
        d.preset = Some("quiet".into());
        h.append(&f, d.clone())?;
        let first = h.tip;
        drop(h);
        let outsider = SecretKey::from_bytes([[17; 32], [6; 32]]);
        d.by = outsider.public();
        for n in [1, 9000] {
            d.number = n;
            let path = f.dir.join(format!("{}{}.decision", prefix(f.group), id(&d)?));
            fs::write(path, list::seal(&d, &outsider)?)?;
        }
        let mut h = History::read(&f)?;
        assert_eq!(h.tip, first);
        assert_eq!(h.ignored, 2);
        let mut grant = h.draft(&f, "grant");
        grant.target = Some(outsider.public().to_string());
        h.append(&f, grant)?;
        // A moderator can review posts but cannot change the group rules.
        let mut next = h.draft(&f, "rules");
        next.preset = Some("lively".into());
        let mut forbidden = next.clone();
        forbidden.by = outsider.public();
        let path = f.dir.join(format!("{}{}.decision", prefix(f.group), id(&forbidden)?));
        fs::write(path, list::seal(&forbidden, &outsider)?)?;
        h.append(&f, next)?;
        drop(h);
        let h = History::read(&f)?;
        assert_eq!(h.ignored, 3);
        assert_eq!(h.all.len(), 3);
        Ok(())
    }
}
