//! Signed chapter discussions in a folder the readers choose separately from their books.
mod govern;
mod inbox;
mod kept;
pub(crate) mod managed;
pub(crate) mod tidy;
use crate::{
    R,
    action::{Action, Answer, Asked, Does, Kind, Need, may},
    community, disk,
};
use ferry_core::{
    Print, PublicKey,
    list::{self, List},
};
use ferry_discussion::Visibility;
use ferry_discussion::{Comment, Response};
use govern::History;
pub(crate) use govern::{GROUP_ACTION, MODERATE, RULES};
pub(crate) use inbox::REPLIES;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const fn required(name: &'static str, says: &'static str) -> Need {
    Need { name, kind: Kind::Text, must: true, says }
}
const GROUP: Need = required("group", "The public key of the community, such as the publisher");
const DIR: Need = may(
    "discussion",
    Kind::Text,
    "An existing discussion folder, separate from your books and private data. Leave it out for a community from communities",
);
const RELEASE: Need = required("release", "The release from shelf");
pub(crate) const COMMENTS: Action = Action {
    name: "comments",
    says: "Read a chapter discussion. Comments beyond your page stay covered",
    needs: &[
        GROUP,
        DIR,
        required("release", "The release from shelf, or all for everything said in a community"),
        may("series", Kind::Yes, "Read discussions for all releases in this local series"),
        may("review", Kind::Yes, "Include waiting and hidden comments as a moderator"),
        may("top", Kind::Yes, "Most votes first"),
        may("reveal", Kind::Yes, "Show spoilers too"),
    ],
    does: Does::Keys,
    run: inbox::comments,
};
pub(crate) const COMMENT: Action = Action {
    name: "comment",
    says: "Sign a comment in the chosen discussion folder. Anyone with access can read it",
    needs: &[
        GROUP,
        DIR,
        RELEASE,
        required("name", "Choose a name up to 40 characters. Empty is the name you joined with"),
        required("say", "One to 2,000 characters of plain text"),
        may("page", Kind::Number, "Keep covered until this page"),
        may("place", Kind::Text, r#"A position instead of a page, such as {"file":1,"seconds":45}"#),
        may("reply", Kind::Text, "Answer a comment by its id, at the same place"),
    ],
    does: Does::Keys,
    run: comment,
};
pub(crate) const RESPOND: Action = Action {
    name: "respond",
    says: "Upvote a comment or take back one of your own",
    needs: &[GROUP, DIR, RELEASE, required("comment", "An id from comments"), required("action", "vote or retract")],
    does: Does::Keys,
    run: respond,
};
// Keep the cost of reading a folder bounded separately from admission. Leave room
// for a retraction per post, concurrent arrivals and damaged or duplicated files.
const ADMISSION: usize = 4096;
const CANDIDATES: usize = 4 * ADMISSION;
struct Thread {
    dir: PathBuf,
    identity: PathBuf,
    group: PublicKey,
    release: Print,
    posts: BTreeMap<Print, Comment>,
    votes: BTreeSet<(Print, PublicKey)>,
    removed: BTreeSet<Print>,
    ignored: usize,
    candidates: usize,
}

fn data(path: &Path) -> R<Vec<u8>> {
    let mut bytes = vec![];
    fs::File::open(path)?.take(Comment::MOST + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > Comment::MOST {
        return Err("The comment is too long".into());
    }
    Ok(bytes)
}
pub(crate) struct Folder {
    group: PublicKey,
    dir: PathBuf,
    identity: PathBuf,
    /// What's remembered about the community, if Ferry looks after this folder itself.
    row: Option<Value>,
}
impl Folder {
    fn open(a: &Asked) -> R<Self> {
        let Some(dir) = a.text("discussion") else { return Self::managed(a.home, community::named(a, "group")?) };
        let group = a.text("group").and_then(PublicKey::read).ok_or("Use the community’s public key")?;
        let dir = Path::new(Some(dir).filter(|s| !s.is_empty()).ok_or("Choose a discussion folder")?).canonicalize()?;
        let books = a.folder.canonicalize()?;
        if dir.starts_with(&books) || books.starts_with(&dir) {
            return Err("Choose a discussion folder separate from your books".into());
        }
        disk::make(a.home)?;
        let home = a.home.canonicalize()?;
        if dir.starts_with(&home) || home.starts_with(&dir) {
            return Err("Keep your private data outside the discussion folder".into());
        }
        let identity = govern::identity(&home, group)?;
        Ok(Self { group, dir, identity, row: None })
    }
    fn files(&self, only: Option<Print>) -> R<BTreeMap<Print, Vec<PathBuf>>> {
        self.selected(|release| only.is_none_or(|r| r == release))
    }
    fn selected(&self, keep: impl Fn(Print) -> bool) -> R<BTreeMap<Print, Vec<PathBuf>>> {
        let mut files = BTreeMap::<Print, Vec<PathBuf>>::new();
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some((prefix, _)) =
                name.to_str().and_then(|s| s.strip_suffix(".comment")).and_then(|s| s.split_once('-'))
            else {
                continue;
            };
            let Some(release) = Print::read(prefix) else { continue };
            if !keep(release) || !entry.file_type()?.is_file() {
                continue;
            }
            let batch = files.entry(release).or_default();
            if batch.len() >= CANDIDATES {
                return Err("Too many files for this chapter. Check for duplicate or damaged copies".into());
            }
            batch.push(entry.path());
        }
        Ok(files)
    }
}
impl Thread {
    fn open(a: &Asked) -> R<(Self, History, Folder)> {
        let release = a.text("release").and_then(Print::read).ok_or("Use a release from shelf")?;
        let folder = Folder::open(a)?;
        folder.open_still()?;
        let files = folder.files(Some(release))?.remove(&release).unwrap_or_default();
        let h = History::read(&folder)?;
        Ok((Self::load(&folder, release, files)?, h, folder))
    }
    fn load(folder: &Folder, release: Print, files: Vec<PathBuf>) -> R<Self> {
        let group = folder.group;
        let mut t = Self {
            dir: folder.dir.clone(),
            identity: folder.identity.clone(),
            group,
            release,
            posts: BTreeMap::new(),
            votes: BTreeSet::new(),
            removed: BTreeSet::new(),
            ignored: 0,
            candidates: files.len(),
        };
        let mut responses = vec![];
        for path in files {
            let Ok(raw) = data(&path) else {
                t.ignored += 1;
                continue;
            };
            if let Ok(post) = list::open_claimed::<Comment>(&raw)
                && post.to == group
                && post.about == release
            {
                t.posts.insert(post.id()?, post);
            } else if let Ok(action) = list::open_claimed::<Response>(&raw)
                && action.to == group
                && action.about == release
            {
                responses.push(action);
            } else {
                t.ignored += 1;
            }
        }
        for action in responses {
            if t.posts.get(&action.comment).is_some_and(|post| action.applies(post)) {
                if action.action == "vote" {
                    t.votes.insert((action.comment, action.by));
                } else {
                    t.removed.insert(action.comment);
                }
            } else {
                t.ignored += 1;
            }
        }
        Ok(t)
    }
    fn post(&self, id: &Print) -> R<&Comment> {
        self.posts
            .get(id)
            .filter(|_| !self.removed.contains(id))
            .ok_or_else(|| "That comment isn't here anymore".into())
    }
    fn write<L: List>(
        &self,
        h: &History,
        f: &Folder,
        retract: bool,
        before: impl FnOnce(Print) -> R<()>,
        make: impl FnOnce(PublicKey, u64) -> R<L>,
    ) -> R<Answer> {
        if self.candidates >= CANDIDATES {
            return Err("Too many files for this chapter. Check for duplicate or damaged copies".into());
        }
        // One vote per writer and post. A retraction never competes for the final place.
        let writers = || self.posts.values().map(|post| post.by).chain(self.votes.iter().map(|(_, by)| *by));
        if !retract && writers().filter(|by| !h.policy.banned(*by)).count() >= ADMISSION {
            return Err("This chapter has reached its 4,096 message limit".into());
        }
        let key = disk::key(&self.identity)?;
        // Their Ferry would turn it away, so say it now.
        if !retract && f.joined() && writers().filter(|by| *by == key.public()).count() >= kept::SHARE {
            return Err("You've said as much as one member can in this chapter".into());
        }
        let _lock = disk::turn(&self.identity, "sequence")?;
        let counter = self.identity.join("number");
        let last = if counter.try_exists()? { fs::read_to_string(&counter)?.parse::<u64>()? } else { 0 };
        let number = last.checked_add(1).ok_or("No more message numbers")?;
        let message = make(key.public(), number)?;
        if !message.sound() {
            return Err("Check the page, name and words. Use one line of plain text within the limits".into());
        }
        let raw = list::seal(&message, &key)?;
        let id = Print::of(&serde_json::to_vec(&message)?);
        disk::secret(&counter, number.to_string().as_bytes())?;
        before(id)?;
        disk::secret(&self.dir.join(format!("{}-{id}.comment", self.release)), &raw)?;
        Ok(Answer::new(json!({"id":id,"by":key.public()}), format!("Signed {id}")))
    }
}
/// What goes beside a message in a community: what it's about, for people without that copy, and that it hasn't been sent.
fn beside(a: &Asked, f: &Folder, release: Print, id: Print) -> R<()> {
    if f.row.is_none() {
        return Ok(());
    }
    if let Some(work) = a.shelf()?.work_of(&release)? {
        let (series, label) = (work.series.as_ref().unwrap_or(&work.title), &work.label);
        f.note(release, id, &json!({ "series": community::called(series), "label": community::called(label) }))?;
    }
    f.waits(id, f.joined())
}
fn comment(a: &Asked) -> R<Answer> {
    let (t, h, f) = Thread::open(a)?;
    let called = f.row.as_ref().and_then(|row| row["as"].as_str()).unwrap_or_default();
    let called = a.text("name").filter(|name| !name.is_empty()).unwrap_or(called);
    let reply = a.text("reply").map(|s| Print::read(s).ok_or("Use an id from comments")).transpose()?;
    let parent = reply.as_ref().map(|id| t.post(id)).transpose()?;
    let page = a.number("page").or_else(|| parent.and_then(|p| p.page));
    let place = a
        .text("place")
        .map(ferry_core::Place::read)
        .map(|p| p.ok_or("Use a valid place"))
        .transpose()?
        .or_else(|| parent.and_then(|p| p.place.clone()));
    if let Some(at) = &place {
        if page.is_some() {
            return Err("Give either a page or a place".into());
        }
        if let Some(raw) = a.shelf()?.release(&t.release)? {
            let signed = list::open_claimed::<ferry_core::format::Release>(&raw)?;
            at.target(&signed.files).ok_or("There’s no such place in this release")?;
        }
    }
    if let Some(n) = page
        && let Some(w) = a.shelf()?.work_of(&t.release)?
        && n > w.pages
    {
        return Err("There's no such page".into());
    }
    t.write(
        &h,
        &f,
        false,
        |id| beside(a, &f, t.release, id),
        |by, number| {
            h.policy.check_post(by)?;
            if let (Some(id), Some(p)) = (reply, parent)
                && h.policy.visibility(id, p) != Visibility::Shown
            {
                return Err("That comment is not visible".into());
            }
            let post = Comment {
                by,
                number,
                to: t.group,
                about: t.release,
                reply,
                page,
                place,
                pass: None,
                name: called.into(),
                say: a.text("say").unwrap_or_default().into(),
            };
            if parent.is_some_and(|p| !post.answers(p)) {
                return Err("A reply stays at the same place".into());
            }
            Ok(post)
        },
    )
}
fn respond(a: &Asked) -> R<Answer> {
    let (t, h, f) = Thread::open(a)?;
    let comment = a.text("comment").and_then(Print::read).ok_or("Use an id from comments")?;
    let post = t.post(&comment)?;
    let action = a.text("action").unwrap_or_default().to_owned();
    t.write(
        &h,
        &f,
        action == "retract",
        |id| beside(a, &f, t.release, id),
        |by, number| {
            if action == "vote" && (h.policy.banned(by) || h.policy.visibility(comment, post) != Visibility::Shown) {
                return Err("You cannot vote on this comment".into());
            }
            let response = Response { by, number, to: t.group, about: t.release, comment, action };
            if !response.applies(post) {
                return Err("Vote for another reader’s comment or retract one of your own".into());
            }
            if t.votes.contains(&(comment, by)) {
                return Err("You already voted for this comment".into());
            }
            Ok(response)
        },
    )
}

#[cfg(test)]
mod tests;
