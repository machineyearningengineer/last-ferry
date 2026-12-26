//! Rebuild one group's moderation state from authenticated decisions in the order accepted by its log.
use crate::{Comment, Decision, plain};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::String,
    vec::Vec,
};
use ferry_core::{Print, PublicKey};

impl Decision {
    pub(crate) fn valid(&self) -> bool {
        if self.number == 0 {
            return false;
        }
        if self.action == "rules" {
            return self.target.is_none()
                && self.author.is_none()
                && matches!(self.preset.as_deref(), Some("quiet" | "normal" | "lively"))
                && self.pause.is_none_or(|n| n <= 1)
                && self.off.is_none_or(|n| n <= 1)
                && self.blocked.as_deref().is_none_or(|terms| {
                    let mut lines = terms.split('\n');
                    lines.clone().take(101).count() <= 100 && lines.all(|line| plain(line, 80))
                });
        }
        if self.preset.is_some() || self.blocked.is_some() || self.pause.is_some() || self.off.is_some() {
            return false;
        }
        match self.action.as_str() {
            "grant" | "revoke" | "ban" | "unban" => {
                self.author.is_none() && self.target.as_deref().and_then(PublicKey::read).is_some()
            }
            "approve" | "hide" => self.author.is_some() && self.target.as_deref().and_then(Print::read).is_some(),
            _ => false,
        }
    }
}

/// A group's decision about the words. Reading progress and retractions are checked separately.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Visibility {
    /// Readers can see the words.
    Shown,
    /// Only a reviewer can see the words until someone decides.
    Waiting,
    /// A moderator hid the words or the writer was banned.
    Hidden,
}

/// A group's current rules, delegated powers and moderation decisions.
#[derive(Clone, Debug)]
pub struct Policy {
    group: PublicKey,
    moderators: BTreeSet<PublicKey>,
    bans: BTreeSet<PublicKey>,
    trusted: BTreeSet<PublicKey>,
    reviews: BTreeMap<(Print, PublicKey), Visibility>,
    settings: Option<Decision>,
    blocked: Vec<String>,
}

fn fold(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

impl Policy {
    /// Existing discussions stay open until the owner sets rules.
    pub fn new(group: PublicKey) -> Self {
        Self {
            group,
            moderators: BTreeSet::new(),
            bans: BTreeSet::new(),
            trusted: BTreeSet::new(),
            reviews: BTreeMap::new(),
            settings: None,
            blocked: Vec::new(),
        }
    }
    /// The latest full settings, if the owner has chosen any.
    pub fn settings(&self) -> Option<&Decision> {
        self.settings.as_ref()
    }
    /// Whether this person may see the review queue and act on it.
    pub fn can_review(&self, by: PublicKey) -> bool {
        by == self.group || self.moderators.contains(&by) && !self.banned(by)
    }
    /// Bans apply to the identity across its different signing keys.
    pub fn banned(&self, by: PublicKey) -> bool {
        self.bans.contains(&by)
    }
    /// Apply an authenticated decision. The caller verifies the log links and the authorship of review targets.
    pub fn apply(&mut self, d: &Decision) -> Result<(), &'static str> {
        if d.to != self.group || !d.valid() {
            return Err("Invalid decision for this group");
        }
        if !self.can_review(d.by) {
            return Err("Only a moderator can do that");
        }
        let owner = d.by == self.group;
        if !owner && matches!(d.action.as_str(), "rules" | "grant" | "revoke") {
            return Err("Only the owner can change rules or moderators");
        }
        if d.action == "rules" {
            self.blocked = d.blocked.iter().flat_map(|terms| terms.split('\n')).map(fold).collect();
            self.settings = Some(d.clone());
            return Ok(());
        }
        let target = d.target.as_deref().ok_or("Missing target")?;
        let who = d.author.or_else(|| PublicKey::read(target)).ok_or("Missing writer")?;
        if !owner && (who == self.group || self.moderators.contains(&who)) {
            return Err("A moderator cannot overrule the owner or another moderator");
        }
        if who == self.group && d.author.is_none() {
            return Err("The owner cannot be banned or reassigned");
        }
        match d.action.as_str() {
            "grant" => {
                if self.banned(who) {
                    return Err("Lift the ban before granting moderation");
                }
                self.moderators.insert(who);
            }
            "revoke" => {
                self.moderators.remove(&who);
            }
            "ban" => {
                self.moderators.remove(&who);
                self.bans.insert(who);
            }
            "unban" => {
                self.bans.remove(&who);
            }
            "approve" | "hide" => {
                let id = Print::read(target).ok_or("Invalid comment ID")?;
                let state = if d.action == "approve" {
                    self.trusted.insert(who);
                    Visibility::Shown
                } else {
                    Visibility::Hidden
                };
                self.reviews.insert((id, who), state);
            }
            _ => return Err("Unknown decision"),
        }
        Ok(())
    }
    /// Check new posts only. Switching comments off does not erase old posts or prevent retractions.
    pub fn check_post(&self, by: PublicKey) -> Result<(), &'static str> {
        if self.banned(by) {
            return Err("This writer is banned");
        }
        if let Some(settings) = self.settings() {
            if settings.off == Some(1) {
                return Err("Comments are off");
            }
            if settings.pause == Some(1) && !self.can_review(by) && !self.trusted.contains(&by) {
                return Err("Newcomer comments are paused");
            }
        }
        Ok(())
    }
    /// Apply bans before individual reviews, then hold matching phrases and unreviewed posts as requested.
    pub fn visibility(&self, id: Print, post: &Comment) -> Visibility {
        if post.to != self.group || self.banned(post.by) {
            return Visibility::Hidden;
        }
        if let Some(state) = self.reviews.get(&(id, post.by)) {
            return *state;
        }
        if !self.blocked.is_empty() {
            let (name, say) = (fold(&post.name), fold(&post.say));
            if self.blocked.iter().any(|term| name.contains(term) || say.contains(term)) {
                return Visibility::Waiting;
            }
        }
        if !self.can_review(post.by) {
            match self.settings().and_then(|d| d.preset.as_deref()) {
                Some("quiet") => return Visibility::Waiting,
                Some("normal") if !self.trusted.contains(&post.by) => return Visibility::Waiting,
                _ => {}
            }
        }
        Visibility::Shown
    }
}
