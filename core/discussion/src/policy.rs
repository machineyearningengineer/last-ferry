//! Rebuild one group's moderation state from authenticated decisions in the order accepted by its log.
use crate::{Comment, Decision, plain};
use alloc::{boxed::Box, collections::BTreeMap, string::String, vec::Vec};
use ferry_core::{Fault, Print, PublicKey, Sure};

impl Decision {
    pub(crate) fn valid(&self) -> bool {
        if self.number == 0 || self.why.as_deref().is_some_and(|why| !plain(why, 200)) {
            return false;
        }
        if self.action == "rules" {
            return self.target.is_none()
                && self.author.is_none()
                && matches!(self.preset.as_deref(), Some("quiet" | "normal" | "lively"))
                && self.pause.is_none_or(|n| n <= 1)
                && self.off.is_none_or(|n| n <= 1)
                && self.slow.is_none_or(|n| n <= 1)
                && self.blocked.as_deref().is_none_or(|terms| {
                    let mut lines = terms.split('\n');
                    lines.clone().take(101).count() <= 100 && lines.all(|line| plain(line, 80))
                });
        }
        if self.preset.is_some() || self.blocked.is_some() {
            return false;
        }
        if self.pause.is_some() || self.off.is_some() || self.slow.is_some() {
            return false;
        }
        match self.action.as_str() {
            "grant" | "revoke" | "ban" | "unban" | "trust" => {
                self.author.is_none() && self.target.as_deref().and_then(PublicKey::read).is_some()
            }
            "approve" | "hide" => self.author.is_some() && self.target.as_deref().and_then(Print::read).is_some(),
            "undo" => self.author.is_none() && self.target.as_deref().and_then(Print::read).is_some(),
            _ => false,
        }
    }
    /// Stable across equivalent signatures, like a comment's.
    pub fn id(&self) -> Sure<Print> {
        serde_json::to_vec(self).map(|bytes| Print::of(&bytes)).map_err(|_| Fault::BadList)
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

/// What a decision can be about. Everything about one of these is kept in order, so taking one decision away leaves what
/// the others say.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Matter {
    Rules,
    Moderator(PublicKey),
    Ban(PublicKey),
    Trust(PublicKey),
    Review(Print, PublicKey),
}
#[derive(Clone, Debug)]
enum Says {
    Rules(Box<Decision>, Vec<String>),
    Is(bool),
    Seen(Visibility),
}

/// A group's current rules, delegated powers and moderation decisions.
#[derive(Clone, Debug)]
pub struct Policy {
    group: PublicKey,
    /// The last one that's left about each matter is the one that counts.
    decided: BTreeMap<Matter, Vec<(Print, Says)>>,
    /// What each decision that can still be undone was about.
    about: BTreeMap<Print, Vec<Matter>>,
}

fn fold(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

impl Policy {
    /// Existing discussions stay open until the owner sets rules.
    pub fn new(group: PublicKey) -> Self {
        Self { group, decided: BTreeMap::new(), about: BTreeMap::new() }
    }
    fn last(&self, matter: Matter) -> Option<&Says> {
        self.decided.get(&matter)?.last().map(|(_, says)| says)
    }
    fn is(&self, matter: Matter) -> bool {
        matches!(self.last(matter), Some(Says::Is(true)))
    }
    /// The latest full settings, if the owner has chosen any.
    pub fn settings(&self) -> Option<&Decision> {
        if let Some(Says::Rules(settings, _)) = self.last(Matter::Rules) { Some(settings) } else { None }
    }
    /// Whether this person may see the review queue and act on it.
    pub fn can_review(&self, by: PublicKey) -> bool {
        by == self.group || self.is(Matter::Moderator(by)) && !self.banned(by)
    }
    /// Bans apply to the identity across its different signing keys.
    pub fn banned(&self, by: PublicKey) -> bool {
        self.is(Matter::Ban(by))
    }
    /// Whether somebody let this writer speak while newcomers wait.
    pub fn trusts(&self, by: PublicKey) -> bool {
        self.is(Matter::Trust(by))
    }
    /// Whether members wait between comments just now.
    pub fn slow(&self) -> bool {
        self.settings().is_some_and(|settings| settings.slow == Some(1))
    }
    /// Whether somebody hid this comment or banned its writer, and nobody took that back.
    pub fn hidden(&self, id: Print, by: PublicKey) -> bool {
        self.banned(by) || matches!(self.last(Matter::Review(id, by)), Some(Says::Seen(Visibility::Hidden)))
    }
    /// Whether this ban or hidden comment still counts: nobody undid it, and nothing after it let them back or showed it.
    pub fn stands(&self, id: Print) -> bool {
        self.about.get(&id).into_iter().flatten().any(|matter| {
            let against = |says: &Says| match matter {
                Matter::Ban(_) => matches!(says, Says::Is(true)),
                Matter::Review(..) => matches!(says, Says::Seen(Visibility::Hidden)),
                _ => false,
            };
            let from = self.decided.get(matter).into_iter().flatten().skip_while(|(one, _)| *one != id);
            let mut from = from.peekable();
            from.peek().is_some() && from.all(|(_, says)| against(says))
        })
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
        if !owner && matches!(d.action.as_str(), "rules" | "grant" | "revoke" | "undo") {
            return Err("Only the owner can change rules or moderators, or undo a decision");
        }
        if d.action == "rules" {
            let blocked = d.blocked.iter().flat_map(|terms| terms.split('\n')).map(fold).collect();
            return self.decide(d, [(Matter::Rules, Says::Rules(Box::new(d.clone()), blocked))]);
        }
        let target = d.target.as_deref().ok_or("Missing target")?;
        if d.action == "undo" {
            return self.undo(Print::read(target).ok_or("Invalid decision ID")?);
        }
        let who = d.author.or_else(|| PublicKey::read(target)).ok_or("Missing writer")?;
        if !owner && (who == self.group || self.is(Matter::Moderator(who))) {
            return Err("A moderator cannot overrule the owner or another moderator");
        }
        if who == self.group && d.author.is_none() {
            return Err("The owner cannot be banned or reassigned");
        }
        match d.action.as_str() {
            "grant" if self.banned(who) => Err("Lift the ban before granting moderation"),
            "grant" => self.decide(d, [(Matter::Moderator(who), Says::Is(true))]),
            "revoke" => self.decide(d, [(Matter::Moderator(who), Says::Is(false))]),
            "ban" => self.decide(d, [(Matter::Moderator(who), Says::Is(false)), (Matter::Ban(who), Says::Is(true))]),
            "unban" => self.decide(d, [(Matter::Ban(who), Says::Is(false))]),
            "trust" => self.decide(d, [(Matter::Trust(who), Says::Is(true))]),
            "approve" | "hide" => {
                let post = Matter::Review(Print::read(target).ok_or("Invalid comment ID")?, who);
                if d.action == "hide" {
                    return self.decide(d, [(post, Says::Seen(Visibility::Hidden))]);
                }
                self.decide(d, [(post, Says::Seen(Visibility::Shown)), (Matter::Trust(who), Says::Is(true))])
            }
            _ => Err("Unknown decision"),
        }
    }
    fn decide<const N: usize>(&mut self, d: &Decision, all: [(Matter, Says); N]) -> Result<(), &'static str> {
        let id = d.id().map_err(|_| "Invalid decision")?;
        self.about.insert(id, all.iter().map(|(matter, _)| *matter).collect());
        for (matter, says) in all {
            self.decided.entry(matter).or_default().push((id, says));
        }
        Ok(())
    }
    /// Takes one decision away, whatever came after it. What a moderator decided meanwhile still stands.
    fn undo(&mut self, id: Print) -> Result<(), &'static str> {
        for matter in self.about.remove(&id).ok_or("There's no such decision to undo")? {
            if let Some(all) = self.decided.get_mut(&matter) {
                all.retain(|(one, _)| *one != id);
            }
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
            if settings.pause == Some(1) && !self.can_review(by) && !self.trusts(by) {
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
        if let Some(Says::Seen(state)) = self.last(Matter::Review(id, post.by)) {
            return *state;
        }
        if let Some(Says::Rules(_, blocked)) = self.last(Matter::Rules)
            && !blocked.is_empty()
        {
            let (name, say) = (fold(&post.name), fold(&post.say));
            if blocked.iter().any(|term| name.contains(term) || say.contains(term)) {
                return Visibility::Waiting;
            }
        }
        if !self.can_review(post.by) {
            match self.settings().and_then(|d| d.preset.as_deref()) {
                Some("quiet") => return Visibility::Waiting,
                Some("normal") if !self.trusts(post.by) => return Visibility::Waiting,
                _ => {}
            }
        }
        Visibility::Shown
    }
}
