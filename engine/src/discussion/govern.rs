//! Owner identity and the signed, ordered record of decisions for one discussion group.
use super::{Action, Answer, Asked, Does, Folder, Print, PublicKey, R, disk, fs, json, managed, required};
use crate::answers::now;
use ferry_core::{
    SecretKey,
    list::{self, List},
};
use ferry_discussion::{Decision, Policy};
use serde_json::Value;
use std::{
    collections::BTreeMap,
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
    pub(super) all: Vec<Decision>,
    pub(super) ignored: usize,
    candidates: usize,
    pub(super) tip: Option<Print>,
    _guard: File,
}
fn id(d: &Decision) -> R<Print> {
    Ok(d.id()?)
}
fn prefix(group: PublicKey) -> String {
    format!("{}-", Print::of(group.to_string().as_bytes()))
}
/// Ferrys from before these can't read a group with one of them in it any more, and nobody can tell who still has one.
fn plain(d: &Decision) -> R<()> {
    let (what, instead) = match d.action.as_str() {
        "undo" => ("take a decision back", ". Decide it again the other way instead"),
        "trust" => ("let somebody speak", ". Approve one of their comments instead"),
        _ if d.slow.is_some() => ("slow people down", ""),
        _ if d.why.is_some() => ("give a reason", ""),
        _ => return Ok(()),
    };
    let but = "in a discussion you share yourself, because older Ferrys couldn't read it any more";
    Err(format!("You can't {what} {but}{instead}").into())
}
/// Where it says when something was decided and why.
pub(super) fn beside(f: &Folder, id: Print) -> PathBuf {
    f.dir.join(format!("{}{id}.about", prefix(f.group)))
}
impl History {
    pub(super) fn read(f: &Folder) -> R<Self> {
        Self::checked(f, None)
    }
    pub(super) fn checked(f: &Folder, expected: Option<Print>) -> R<Self> {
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
    pub(super) fn append(&mut self, f: &Folder, mut d: Decision) -> R<()> {
        if self.candidates >= super::CANDIDATES {
            return Err("Too many decision files. Check for duplicate or damaged copies".into());
        }
        if self.all.len() >= super::ADMISSION {
            return Err("The group has reached 4,096 decisions".into());
        }
        let key = existing(&f.identity)?;
        d.by = key.public();
        if f.row.is_none() {
            plain(&d)?;
        }
        // Everybody in a community gets these beside the decision. In a folder of your own there's nothing beside it.
        let beside = f.row.is_some().then(|| json!({ "when": now(), "why": d.why.take() }));
        self.policy.apply(&d)?;
        let raw = list::seal(&d, &key)?;
        self.put(f, d, &raw, beside)
    }
    /// The next decision, from whoever keeps this community. It has to follow the last one here.
    pub(super) fn take(&mut self, f: &Folder, sent: &[u8]) -> R<()> {
        let (beside, raw) = managed::decided(sent).ok_or("a decision is damaged")?;
        let d = list::open_claimed::<Decision>(raw)?;
        if d.to != f.group || d.number != self.next() || d.previous != self.tip || self.all.len() >= super::ADMISSION {
            return Err("Missing or conflicting group decision".into());
        }
        self.policy.apply(&d)?;
        self.put(f, d, raw, Some(beside))
    }
    fn put(&mut self, f: &Folder, d: Decision, raw: &[u8], said: Option<Value>) -> R<()> {
        let head = id(&d)?;
        // First, because nobody asks for a decision again once it's here.
        if let Some(said) = said {
            disk::secret(&beside(f, head), said.to_string().as_bytes())?;
        }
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
    pub(super) fn decide(&mut self, f: &Folder, action: &str, target: String, why: Option<String>) -> R<()> {
        let d = Decision { target: Some(target), why, ..self.draft(f, action) };
        self.append(f, d)
    }
    /// The same rules as now, with another pace for members.
    pub(super) fn pace(&mut self, f: &Folder, slow: bool, pause: bool, why: Option<String>) -> R<()> {
        let now = self.policy.settings().cloned();
        let preset = now.as_ref().and_then(|d| d.preset.clone()).or_else(|| Some("lively".into()));
        let (blocked, off) = now.map_or((None, None), |d| (d.blocked, d.off));
        let (slow, pause) = (slow.then_some(1), Some(u64::from(pause)));
        let d = Decision { preset, blocked, off, slow, pause, why, ..self.draft(f, "rules") };
        self.append(f, d)
    }
    /// Every decision that counts, in order.
    pub(super) fn into_all(self) -> R<Vec<(Print, Decision)>> {
        self.all.into_iter().map(|d| id(&d).map(|id| (id, d))).collect()
    }
    pub(super) fn files(&self, f: &Folder) -> R<Vec<(Print, PathBuf)>> {
        let at = |d| id(d).map(|id| (id, f.dir.join(format!("{}{id}.decision", prefix(f.group)))));
        self.all.iter().map(at).collect()
    }
    pub(super) fn draft(&self, f: &Folder, action: &str) -> Decision {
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
            slow: None,
            why: None,
        }
    }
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
