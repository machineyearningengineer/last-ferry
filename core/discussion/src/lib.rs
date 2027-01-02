//! Rules for signed discussions. No access to books, files or the network.
#![no_std]
extern crate alloc;
mod format;
mod policy;
use ferry_core::{Fault, Print, Sure};
pub use format::{Comment, Decision, Note, Response};
pub use policy::{Policy, Visibility};

fn plain(s: &str, limit: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= limit && !s.chars().any(char::is_control)
}
impl Comment {
    fn valid(&self) -> bool {
        self.number > 0
            && plain(&self.name, 40)
            && plain(&self.say, 2000)
            && self.page != Some(0)
            && self.pass.is_none()
            && self.place.as_ref().is_none_or(|p| self.page.is_none() && p.write().is_some())
    }
    /// Stable across transport framing, whitespace and equivalent signatures.
    pub fn id(&self) -> Sure<Print> {
        serde_json::to_vec(self).map(|bytes| Print::of(&bytes)).map_err(|_| Fault::BadList)
    }
    /// A reply stays behind the same spoiler boundary as its parent.
    pub fn answers(&self, parent: &Self) -> bool {
        self.to == parent.to
            && self.about == parent.about
            && self.page == parent.page
            && self.place == parent.place
            && self.reply.is_some_and(|id| parent.id() == Ok(id))
    }
    /// Without a reading position only chapter-wide comments are visible.
    pub fn visible(&self, through: u64) -> bool {
        self.place.as_ref().map_or_else(
            || self.page.unwrap_or(0) <= through,
            |place| place.page.is_none() && place.part.is_none() && place.seconds.is_none() && place.file <= through,
        )
    }
}
impl Response {
    fn valid(&self) -> bool {
        self.number > 0 && matches!(self.action.as_str(), "vote" | "retract")
    }
    /// Upvotes count once per reader. Retractions require the original writer.
    pub fn applies(&self, post: &Comment) -> bool {
        self.to == post.to
            && self.about == post.about
            && post.id() == Ok(self.comment)
            && match self.action.as_str() {
                "vote" => self.by != post.by,
                "retract" => self.by == post.by,
                _ => false,
            }
    }
}
impl Note {
    fn valid(&self) -> bool {
        let most = match self.action.as_str() {
            "report" => 200,
            "appeal" => 500,
            _ => return false,
        };
        self.number > 0 && plain(&self.say, most)
    }
}
