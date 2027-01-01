//! Rules for signed discussions. No access to books, files or the network.
#![no_std]
extern crate alloc;
mod format;
mod policy;
use alloc::{format, string::String};
use ferry_core::{
    Fault, Print, Sure,
    list::{self, List},
};
pub use format::{Comment, Decision, Response};
pub use policy::{Policy, Visibility};

#[derive(serde::Deserialize)]
struct Signed {
    body: String,
}
/// What a message says and its ID: the print of the exact text that was signed, without the version and kind in front.
/// It covers fields this reader has never heard of, so an old reader and a new one always give a message the same ID.
pub fn open<L: List>(raw: &[u8]) -> Sure<(Print, L)> {
    let message = list::open_claimed(raw)?;
    let Signed { body } = serde_json::from_slice(raw).map_err(|_| Fault::NotSigned)?;
    let front = format!("{{\"v\":{},\"kind\":\"{}\",", list::VERSION, L::KIND);
    let rest = body.strip_prefix(&front).ok_or(Fault::BadList)?;
    Ok((Print::of(format!("{{{rest}").as_bytes()), message))
}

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
    /// A reply stays behind the same spoiler boundary as its parent. `id` is the parent's, from [`open`].
    pub fn answers(&self, id: Print, parent: &Self) -> bool {
        self.to == parent.to
            && self.about == parent.about
            && self.page == parent.page
            && self.place == parent.place
            && self.reply == Some(id)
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
    /// Upvotes count once per reader. Retractions require the original writer. `id` is the comment's.
    pub fn applies(&self, id: Print, post: &Comment) -> bool {
        self.to == post.to
            && self.about == post.about
            && self.comment == id
            && match self.action.as_str() {
                "vote" => self.by != post.by,
                "retract" => self.by == post.by,
                _ => false,
            }
    }
}
