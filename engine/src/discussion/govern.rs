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
fn group(a: &Asked) -> R<Answer> {
    let name = a
        .text("name")
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 200 && !s.chars().any(char::is_control))
        .ok_or("Choose a short group name")?;
    let local = Print::of(name.as_bytes());
    let key = disk::key(&a.home.join("groups").join(local.to_string()))?;
    let group = key.public();
    let path = personal(a.home, group);
    disk::make(&path)?;
    let _lock = disk::turn(&path, "owner")?;
    disk::secret(&path.join("owner"), local.to_string().as_bytes())?;
    Ok(Answer::new(json!({"group":group,"name":name}), format!("{name}\n{group}")))
}
pub(super) struct History {
    pub(super) policy: Policy,
    all: Vec<Decision>,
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
        let mut ordered = BTreeMap::new();
        for file in fs::read_dir(&f.dir)? {
            let file = file?;
            let name = file.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with(&start) || !name.ends_with(".decision") {
                continue;
            }
            if !file.file_type()?.is_file() || ordered.len() >= 4096 {
                return Err("Check the group decision files".into());
            }
            let mut raw = vec![];
            File::open(file.path())?.take(Decision::MOST + 1).read_to_end(&mut raw)?;
            let d = list::open_claimed::<Decision>(&raw)?;
            if d.to != f.group || name != format!("{start}{}.decision", id(&d)?) {
                return Err("This decision is in the wrong place".into());
            }
            if ordered.insert(d.number, d).is_some() {
                return Err("Conflicting group decisions. Restore the agreed history".into());
            }
        }
        let mut out = Self { policy: Policy::new(f.group), all: vec![], tip: None, _guard: guard };
        let mut confirmed = expected.is_none();
        let mut seen = known.is_none();
        for d in ordered.into_values() {
            if d.number != out.next() || d.previous != out.tip {
                return Err("Missing or conflicting group decision".into());
            }
            out.policy.apply(&d)?;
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
        if self.all.len() >= 4096 {
            return Err("The group has reached 4,096 decisions".into());
        }
        let key = existing(&f.identity)?;
        d.by = key.public();
        self.policy.apply(&d)?;
        let raw = list::seal(&d, &key)?;
        let head = id(&d)?;
        let file = f.dir.join(format!("{}{head}.decision", prefix(f.group)));
        disk::secret(&file, &raw)?;
        disk::secret(&f.identity.join("latest-decision"), head.to_string().as_bytes())?;
        self.tip = Some(head);
        self.all.push(d);
        Ok(())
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
fn rules(a: &Asked) -> R<Answer> {
    let f = Folder::open(a)?;
    let expected = a.text("expect").map(|s| Print::read(s).ok_or("Use the trusted decision ID")).transpose()?;
    let mut h = History::checked(&f, expected)?;
    if let Some(preset) = a.text("preset") {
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
    for d in &h.all {
        write!(text, "\n{} · {} · {} {}", d.number, d.by, d.action, d.target.as_deref().unwrap_or(""))?;
    }
    Ok(Answer::new(
        json!({"preset":preset,"blocked":blocked.lines().collect::<Vec<_>>(),"pause":pause,"off":off,"history":h.all,"latest":h.tip}),
        text,
    ))
}
fn moderate(a: &Asked) -> R<Answer> {
    let f = Folder::open(a)?;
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
